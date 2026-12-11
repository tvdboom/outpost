use std::io;

#[cfg(not(target_arch = "wasm32"))]
use std::{
    env, fs,
    io::Write,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::combat::{
    Battle, CAMP_MOUNT_COUNT, Gun, MOUNT_COUNT, Material, NIGHT_DURATION, Phase, WALL_MOUNT_COUNT,
};

const VERSION: u32 = 17;
const FILE_MAGIC: &[u8] = b"OUTPOST\0";
const LEGACY_FIELD_MOUNT_COUNT: usize = CAMP_MOUNT_COUNT + 4;
pub(crate) const EXTENSION: &str = "outpost";

#[derive(Serialize, Deserialize)]
struct Snapshot<B> {
    version: u32,
    title: String,
    battle: B,
}

#[cfg(not(target_arch = "wasm32"))]
fn data_dir() -> io::Result<PathBuf> {
    if let Some(path) = env::var_os("LOCALAPPDATA").or_else(|| env::var_os("XDG_DATA_HOME")) {
        return Ok(PathBuf::from(path));
    }
    let relative = if cfg!(target_os = "macos") {
        "Library/Application Support"
    } else {
        ".local/share"
    };
    env::home_dir()
        .map(|path| path.join(relative))
        .ok_or_else(|| io::Error::other("Could not find a local save folder"))
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn save_folder(loading: bool) -> io::Result<PathBuf> {
    let data = data_dir()?;
    let folder = data.join("Outpost").join("Saves");
    // Older Mac builds used the XDG-style directory.
    let old_data = if cfg!(target_os = "macos") {
        env::home_dir().map(|path| path.join(".local/share"))
    } else {
        None
    };
    if loading
        && !folder.is_dir()
        && let Some(legacy) = old_data.map(|root| root.join("Outpost").join("Saves"))
        && legacy.is_dir()
    {
        return Ok(legacy);
    }
    fs::create_dir_all(&folder)?;
    Ok(folder)
}

#[cfg(not(target_arch = "wasm32"))]
fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = tempfile::NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    file.persist(path).map_err(|error| error.error)?;
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn write_path(path: &Path, battle: &Battle) -> io::Result<()> {
    let title = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("Outpost");
    write_atomic(path, &encode_binary(title, battle)?)
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn load_path(path: &Path) -> io::Result<Battle> {
    load_bytes(&fs::read(path)?)
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn write_autosave(battle: &Battle) -> io::Result<()> {
    write_path(&save_folder(false)?.join("Autosave.outpost"), battle)
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn autosave_enabled() -> bool {
    data_dir()
        .and_then(|dir| fs::read(dir.join("Outpost/autosave")))
        .is_ok_and(|value| value == b"true")
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn set_autosave(enabled: bool) -> io::Result<()> {
    let folder = data_dir()?.join("Outpost");
    fs::create_dir_all(&folder)?;
    write_atomic(
        &folder.join("autosave"),
        if enabled { b"true" } else { b"false" },
    )
}

pub(crate) fn suggested_name(battle: &Battle) -> String {
    format!("Outpost Day {}.{EXTENSION}", battle.night)
}

pub(crate) fn encode_binary(title: &str, battle: &Battle) -> io::Result<Vec<u8>> {
    if battle.phase != Phase::Day {
        return Err(io::Error::other("Games can only be saved during the day"));
    }
    let mut bytes = FILE_MAGIC.to_vec();
    ciborium::into_writer(
        &Snapshot {
            version: VERSION,
            title: title.to_owned(),
            battle,
        },
        &mut bytes,
    )
    .map_err(io::Error::other)?;
    Ok(bytes)
}

pub(crate) fn load_bytes(bytes: &[u8]) -> io::Result<Battle> {
    let snapshot = if let Some(mut body) = bytes.strip_prefix(FILE_MAGIC) {
        let snapshot = ciborium::from_reader(&mut body).map_err(io::Error::other)?;
        if !body.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Extra data in save file",
            ));
        }
        restore(snapshot)?
    } else {
        decode(std::str::from_utf8(bytes).map_err(io::Error::other)?)?
    };
    let mut battle = snapshot.battle;
    battle.keep_saved_traps_clear();
    Ok(battle)
}

#[cfg(test)]
fn encode(title: &str, battle: &Battle) -> io::Result<String> {
    ron::to_string(&Snapshot {
        version: VERSION,
        title: title.trim().to_owned(),
        battle,
    })
    .map_err(io::Error::other)
}

#[cfg(all(test, not(target_arch = "wasm32")))]
fn read(path: &Path) -> io::Result<Snapshot<Battle>> {
    decode(&fs::read_to_string(path)?)
}

fn decode(encoded: &str) -> io::Result<Snapshot<Battle>> {
    restore(ron::from_str(encoded).map_err(io::Error::other)?)
}

fn restore(mut snapshot: Snapshot<Battle>) -> io::Result<Snapshot<Battle>> {
    if !(1..=VERSION).contains(&snapshot.version)
        || snapshot.battle.night == 0
        || !matches!(
            snapshot.battle.mounts.len(),
            WALL_MOUNT_COUNT | CAMP_MOUNT_COUNT | LEGACY_FIELD_MOUNT_COUNT | MOUNT_COUNT
        )
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Incompatible saved game",
        ));
    }
    if snapshot.version < 3 {
        snapshot.battle.resize_legacy_fort();
    }
    snapshot.battle.destroy_weapons_on_breached_walls();
    if snapshot.battle.mounts.len() == WALL_MOUNT_COUNT {
        snapshot.battle.restore_legacy_mounts();
    }
    if snapshot.battle.mounts.len() < MOUNT_COUNT {
        snapshot.battle.restore_field_emplacements();
    }
    if snapshot.version < 13 {
        for mount in &mut snapshot.battle.mounts {
            if mount.gun == Some(Gun::HeavyMachineGun) {
                mount.restore_legacy_anti_air_mode();
            }
        }
    }
    if snapshot.version < 6 {
        snapshot.battle.restore_legacy_gun_levels();
    }
    if snapshot.version == 1 {
        snapshot.battle.material = match snapshot.battle.material {
            Material::Wood => Material::Wood,
            Material::Stone => Material::Metal,
            Material::Metal => Material::Stone,
        };
    }
    snapshot.battle.restore_legacy_watchtower();
    snapshot.battle.restore_legacy_searchlight();
    snapshot.battle.restore_workforce();
    if snapshot.version < 8 {
        snapshot.battle.restore_legacy_jeep();
    }
    snapshot.battle.replace_wooden_stakes();
    if snapshot.version < 11
        && snapshot.battle.phase == Phase::Day
        && let Some(hive) = &mut snapshot.battle.hive
    {
        hive.restore_legacy_brood_plan();
    }
    if snapshot.version < 17 {
        for enemy in &mut snapshot.battle.enemies {
            let fraction = (enemy.life / enemy.max_life).clamp(0., 1.);
            enemy.max_life =
                enemy
                    .kind
                    .starting_health(enemy.boss, enemy.mutation, enemy.adaptations);
            enemy.life = fraction * enemy.max_life;
        }
    }
    if snapshot.battle.phase == Phase::Night {
        snapshot.battle.duration = NIGHT_DURATION;
        snapshot.battle.time = snapshot.battle.time.clamp(0., NIGHT_DURATION);
        snapshot.battle.sync_guard_roster();
    }
    Ok(snapshot)
}

#[cfg(target_arch = "wasm32")]
pub use browser::{
    BrowserSave, autosave_enabled, has_autosave, legacy_saves, load_autosave, set_autosave,
    write_autosave,
};

#[cfg(target_arch = "wasm32")]
mod browser {
    use super::*;
    use base64::{Engine, engine::general_purpose::STANDARD};

    const AUTOSAVE: &str = "outpost.autosave";
    const AUTOSAVE_SETTING: &str = "outpost.autosave.enabled";
    const LEGACY_PREFIX: &str = "outpost.save.";
    const UNAVAILABLE: &str = "Browser storage is unavailable";

    pub struct BrowserSave {
        key: String,
        pub label: String,
    }

    impl BrowserSave {
        pub fn load(&self) -> io::Result<Battle> {
            let encoded = get(&self.key)?
                .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Save no longer exists"))?;
            load_bytes(encoded.as_bytes())
        }
    }

    fn storage() -> io::Result<web_sys::Storage> {
        web_sys::window()
            .and_then(|window| window.local_storage().ok().flatten())
            .ok_or_else(|| io::Error::other(UNAVAILABLE))
    }

    fn get(key: &str) -> io::Result<Option<String>> {
        storage()?
            .get_item(key)
            .map_err(|_| io::Error::other(UNAVAILABLE))
    }

    fn set(key: &str, value: &str) -> io::Result<()> {
        storage()?
            .set_item(key, value)
            .map_err(|_| io::Error::other("Browser storage rejected the write"))
    }

    pub fn autosave_enabled() -> bool {
        get(AUTOSAVE_SETTING).is_ok_and(|value| value.as_deref() == Some("true"))
    }

    pub fn set_autosave(enabled: bool) -> io::Result<()> {
        set(AUTOSAVE_SETTING, if enabled { "true" } else { "false" })
    }

    pub fn has_autosave() -> bool {
        get(AUTOSAVE).is_ok_and(|value| value.is_some())
    }

    pub fn write_autosave(battle: &Battle) -> io::Result<()> {
        set(
            AUTOSAVE,
            &STANDARD.encode(encode_binary("Autosave", battle)?),
        )
    }

    pub fn load_autosave() -> io::Result<Battle> {
        let encoded = get(AUTOSAVE)?
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "No autosave found"))?;
        let bytes = STANDARD.decode(encoded).map_err(io::Error::other)?;
        load_bytes(&bytes)
    }

    pub fn legacy_saves() -> Vec<BrowserSave> {
        let Ok(storage) = storage() else {
            return Vec::new();
        };
        let mut saves: Vec<_> = (0..storage.length().unwrap_or_default())
            .filter_map(|index| {
                let key = storage.key(index).ok().flatten()?;
                if !key.starts_with(LEGACY_PREFIX) {
                    return None;
                }
                let encoded = storage.get_item(&key).ok().flatten()?;
                let snapshot = decode(&encoded).ok()?;
                let label = format!(
                    "{} · {:?} {}",
                    snapshot.title, snapshot.battle.phase, snapshot.battle.night
                );
                Some(BrowserSave { key, label })
            })
            .collect();
        saves.sort_by(|first, second| second.key.cmp(&first.key));
        saves
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::{
        combat::{
            CannonRange, EnemySize, FORT, Job, Rate, Target, TrapKind, TrapTrigger,
            orders::FortOrder,
        },
        outposts::{expeditions::Route, research::Research},
    };
    use bevy::math::Vec2;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn binary_save_replaces_the_file_during_the_day_and_preserves_it_at_night() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Road camp.outpost");
        let mut battle = Battle::new(true);
        write_path(&path, &battle).unwrap();
        battle.scrap = 301;
        let settings = [
            (TrapKind::Mine, TrapTrigger::AtLeast(EnemySize::Medium)),
            (TrapKind::Fire, TrapTrigger::Never),
            (TrapKind::Shock, TrapTrigger::AtLeast(EnemySize::Large)),
        ];
        for (kind, trigger) in settings {
            assert!(battle.issue_fort(FortOrder::TrapTrigger(kind, trigger)));
        }
        battle.research_points = 3;
        battle.complete_research(Research::Jeep);
        assert!(battle.launch_expedition(Route::Scout));
        write_path(&path, &battle).unwrap();

        let saved = fs::read(&path).unwrap();
        assert!(saved.starts_with(FILE_MAGIC));
        let restored = load_path(&path).unwrap();
        assert_eq!(restored.phase, Phase::Day);
        assert!(restored.practice);
        assert_eq!(restored.scrap, battle.scrap);
        for (kind, trigger) in settings {
            assert_eq!(restored.trap_trigger(kind), Some(trigger));
        }
        assert!(restored.researched(Research::Jeep));
        assert!(restored.expeditions.routes[Route::Scout as usize].is_some());

        let legacy = encode("Road camp", &battle)
            .unwrap()
            .replace("fire_trap_trigger:Never,", "")
            .replace("shock_trap_trigger:AtLeast(Large),", "");
        let restored = load_bytes(legacy.as_bytes()).unwrap();
        assert_eq!(restored.trap_trigger(TrapKind::Mine), Some(settings[0].1));
        for kind in [TrapKind::Fire, TrapKind::Shock] {
            assert_eq!(restored.trap_trigger(kind), Some(TrapTrigger::default()));
        }

        battle.start_night();
        assert!(write_path(&path, &battle).is_err());
        assert_eq!(fs::read(&path).unwrap(), saved);
    }

    #[test]
    fn an_old_outpost_victory_resumes_at_the_next_dawn() {
        use crate::hive::Side;

        let mut battle = Battle::siege(Side::Hive);
        battle.night = 7;
        battle.start_night();
        battle.time = battle.duration;
        let legacy = encode("Night 7", &battle).unwrap().replacen(
            "soldier_kills:",
            "winner:Some(Outpost),soldier_kills:",
            1,
        );

        let mut restored = load_bytes(legacy.as_bytes()).unwrap();
        restored.tick(0.05);

        assert_eq!(restored.phase, Phase::Day);
        assert_eq!(restored.night, 8);
        assert_eq!(restored.winner(), None);
    }

    #[test]
    fn legacy_enemies_get_fixed_health_once_and_keep_their_health_fraction() {
        use crate::{
            combat::Kind,
            hive::{Approach, Hatch, Side},
        };

        let mut battle = Battle::siege(Side::Outpost);
        battle.start_night();
        let hive = battle.hive.as_mut().unwrap();
        hive.wave = vec![Hatch {
            kind: Kind::CrownTarantula,
            approach: Approach::North,
        }];
        let first_hatch = hive.next_hatch;
        battle.tick(first_hatch);
        let enemy = &mut battle.enemies[0];
        enemy.life = 450.;
        enemy.max_life = 900.;

        let old_save = encode("Crown encounter", &battle).unwrap().replacen(
            &format!("version:{VERSION}"),
            "version:14",
            1,
        );
        let restored = load_bytes(old_save.as_bytes()).unwrap();
        let new_save = encode("Crown encounter", &restored).unwrap();
        let reloaded = load_bytes(new_save.as_bytes()).unwrap();
        for battle in [restored, reloaded] {
            assert_eq!(battle.enemies[0].life, 10000.);
            assert_eq!(battle.enemies[0].max_life, 20000.);
        }
    }

    #[test]
    fn legacy_hatch_queue_becomes_daily_assignments_without_paying_twice() {
        use crate::{
            combat::Kind,
            hive::{Approach, Hatch, Side},
        };

        let mut battle = Battle::siege(Side::Hive);
        let hive = battle.hive.as_mut().unwrap();
        hive.resources[0] = 52;
        hive.wave.push(Hatch {
            kind: Kind::StagBeetle,
            approach: Approach::East,
        });
        let mut legacy = encode("Legacy Hive", &battle)
            .unwrap()
            .replacen(&format!("version:{VERSION}"), "version:9", 1)
            .replacen("legacy_tier:0", "tier:2", 1);
        let evolution_start = legacy.find("evolution:").unwrap();
        let mutation_start = legacy.find("mutation:").unwrap();
        legacy.replace_range(evolution_start..mutation_start, "");
        let plan_start = legacy.find("brood_plan:").unwrap();
        let wave_start = legacy.find("wave:").unwrap();
        legacy.replace_range(plan_start..wave_start + "wave".len(), "queue");

        let migrated = load_bytes(legacy.as_bytes()).unwrap();
        let hive = migrated.hive.as_ref().unwrap();
        assert!(hive.wave.is_empty());
        assert_eq!(hive.planned_at(Kind::StagBeetle, Approach::East), 1);
        assert!(hive.can_add_brood(Kind::FireWasp));
        assert!(!hive.can_add_brood(Kind::VenomTick));
        assert_eq!(hive.resources[0], 60);
        let mut restored = load_bytes(&encode_binary("Hive", &migrated).unwrap()).unwrap();
        restored.start_night();
        let hive = restored.hive.as_ref().unwrap();
        assert_eq!(hive.resources[0], 52);
        assert_eq!(hive.planned_at(Kind::StagBeetle, Approach::East), 1);
        assert_eq!(hive.wave.len(), 1);
        assert_eq!(hive.wave[0].approach, Approach::East);
    }

    #[test]
    fn saves_keep_current_and_legacy_anti_air_modes() {
        use crate::combat::AntiAirMode;

        let mut battle = Battle::new(true);
        for mount in &mut battle.mounts[..3] {
            mount.gun = Some(Gun::HeavyMachineGun);
        }
        battle.mounts[1].rate = Rate::Hold;
        let legacy = encode("Targeting", &battle)
            .unwrap()
            .replacen(&format!("version:{VERSION}"), "version:12", 1)
            .replacen(
                "gun:Some(HeavyMachineGun),",
                "gun:Some(HeavyMachineGun),air_only:true,",
                1,
            );
        let mut migrated = load_bytes(legacy.as_bytes()).unwrap();
        assert_eq!(migrated.mounts[0].anti_air_mode, AntiAirMode::Airborne);
        assert_eq!(migrated.mounts[1].anti_air_mode, AntiAirMode::All);
        assert!(migrated.mounts[1].rate == Rate::Hold);
        migrated.mounts[2].set_anti_air_mode(AntiAirMode::Ground);

        let restored = load_bytes(&encode_binary("Targeting", &migrated).unwrap()).unwrap();
        assert_eq!(restored.mounts[0].anti_air_mode, AntiAirMode::Airborne);
        assert_eq!(restored.mounts[1].anti_air_mode, AntiAirMode::All);
        assert!(restored.mounts[1].rate == Rate::Hold);
        assert_eq!(restored.mounts[2].anti_air_mode, AntiAirMode::Ground);
    }

    #[test]
    fn loading_a_breached_wall_clears_its_weapon_before_repair() {
        let battle = Battle::new(false);
        let slot = 1;
        let tile = battle.mounts[slot].wall_tile().unwrap();
        let section = ron::to_string(&battle.wall_section(tile)).unwrap();
        let preceding_sections = format!("{section},").repeat(tile.index());
        let prefix = format!("wall_sections:[{preceding_sections}");
        let saved = encode("Road camp", &battle).unwrap().replacen(
            &format!("{prefix}(integrity:1.0"),
            &format!("{prefix}(integrity:0.0"),
            1,
        );

        let mut restored = decode(&saved).unwrap().battle;
        assert!(restored.wall_section(tile).open());
        assert_eq!(restored.mounts[slot].gun, None);
        assert_eq!(restored.mounts[4].gun, Some(Gun::MachineGun));
        restored.repair();
        assert!(restored.mount_supported(&restored.mounts[slot]));
        assert_eq!(restored.mounts[slot].gun, None);
    }

    #[test]
    fn older_saves_convert_wooden_stakes_when_metal_barriers_are_researched() {
        let mut battle = Battle::new(true);
        assert!(battle.place_trap(TrapKind::Stakes, Vec2::Y * (FORT + 66.)));
        battle.start_night();
        let saved = encode("Road camp", &battle).unwrap();
        assert!(decode(&saved).unwrap().battle.traps[0].kind == TrapKind::Stakes);

        // Existing saves could have researched metal barriers without upgrading their stakes.
        let saved = saved.replacen("battle:(", "battle:(research_upgrades:[MetalBarriers],", 1);
        let restored = decode(&saved).unwrap().battle;
        assert!(restored.researched(Research::MetalBarriers));
        assert!(restored.traps[0].kind == TrapKind::MetalBarrier);
        assert_eq!(restored.traps[0].id, battle.traps[0].id);
        assert_eq!(restored.traps[0].condition(), 1.);
        assert_eq!(restored.scrap, battle.scrap);
    }

    #[test]
    fn legacy_snapshot_preserves_an_active_night_and_the_outpost() {
        let mut battle = Battle::new(true);
        battle.scrap = 300;
        battle.research_points = 15;
        battle.complete_research(Research::Rangefinders);
        battle.grant_blueprint_for_test(Gun::Flamethrower);
        battle.complete_research(Research::FieldEmplacements);
        assert!(battle.launch_expedition(Route::Scout));
        for gun in [
            Gun::MachineGun,
            Gun::Cannon,
            Gun::Mortar,
            Gun::HeavyMachineGun,
        ] {
            battle.grant_blueprint_for_test(gun);
        }
        assert!(battle.install(0, Gun::MachineGun));
        assert!(battle.install(2, Gun::Cannon));
        battle.mounts[2].cannon_range = CannonRange::Extended;
        assert!(battle.install(WALL_MOUNT_COUNT, Gun::Mortar));
        assert!(battle.install(MOUNT_COUNT - 1, Gun::HeavyMachineGun));
        battle.mounts[MOUNT_COUNT - 1].target = Target::Strongest;
        battle.scrap = Gun::Turret.spec().build;
        battle.grant_blueprint_for_test(Gun::Turret);
        battle.upgrade_gun(Gun::Turret);
        battle.start_night();
        for _ in 0..5 {
            battle.tick(0.05);
        }
        assert!(battle.hostiles() > 0);
        battle.duration = 60.; // A save from before the countdown was shortened.

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Road camp.ron");
        fs::write(&path, encode("Road camp", &battle).unwrap()).unwrap();
        let mut restored = load_path(&path).unwrap();
        assert_eq!(restored.phase, Phase::Night);

        assert_eq!(restored.time, battle.time);
        assert_eq!(restored.duration, 40.);
        assert_eq!(restored.hostiles(), battle.hostiles());
        assert_eq!(restored.mounts[0].outward, Vec2::Y);
        assert_eq!(restored.mounts[0].gun, Some(Gun::MachineGun));
        assert_eq!(restored.mounts.len(), MOUNT_COUNT);
        assert_eq!(restored.mounts[WALL_MOUNT_COUNT].gun, Some(Gun::Mortar));
        assert!(restored.mounts[2].cannon_range == CannonRange::Extended);
        assert_eq!(
            restored.mounts[MOUNT_COUNT - 1].gun,
            Some(Gun::HeavyMachineGun)
        );
        assert!(restored.mounts[MOUNT_COUNT - 1].target == Target::Strongest);
        assert!(restored.researched(Research::FieldEmplacements));
        assert!(restored.researched(Research::Rangefinders));
        assert!(restored.gun_unlocked(Gun::Cannon));
        assert_eq!(restored.gun_level(Gun::Turret), 2);
        assert!(
            restored
                .mounts
                .iter()
                .all(|mount| mount.gun != Some(Gun::Turret))
        );
        assert_eq!(restored.research_points, 4);
        assert_eq!(restored.assigned(Job::Soldiers), 2);
        assert_eq!(restored.guards.len(), 2);
        assert_eq!(restored.guards[0].pos, battle.guards[0].pos);
        let scout = restored.expeditions.routes[Route::Scout as usize]
            .as_ref()
            .unwrap();
        assert_eq!(scout.crew, 2);
        assert_eq!(scout.return_window(Route::Scout, 2), (2, 3));
        restored.tick(0.05);
        assert!(restored.time > battle.time);
    }

    #[test]
    fn legacy_jeep_research_and_repairs_unlock_the_jeep() {
        let mut battle = Battle::new(true);
        battle.research_points = 3;
        battle.complete_research(Research::Jeep);
        assert!(battle.launch_expedition(Route::Scout));
        let current = encode("Scouts away", &battle).unwrap();
        let restored = decode(&current).unwrap().battle;
        let scout = restored.expeditions.routes[Route::Scout as usize]
            .as_ref()
            .unwrap();
        assert_eq!(scout.return_day, battle.night + 1);

        let legacy = current
            .replacen(&format!("version:{VERSION}"), "version:7", 1)
            .replace("return_day:", "dawn:")
            .replace(",dispatched_on:Some(1)", "")
            .replace(
                "technology:0",
                concat!(
                    "recent:[(route:Scout,returning:2,crew:2,recruits:1,",
                    "resources:(24,21,15,2),missing:false)],technology:0"
                ),
            );
        let legacy = [
            legacy.replace(
                "research_upgrades:[Jeep]",
                "research_upgrades:[FieldLogistics,FleetDispatch]",
            ),
            legacy
                .replace(",research_upgrades:[Jeep]", "")
                .replace("technology:0", "technology:0,jeeps:1,prefer_jeep:false"),
        ];

        for save in legacy {
            let restored = decode(&save).unwrap().battle;
            assert!(restored.researched(Research::Jeep));
            assert!(restored.expeditions.returns.is_empty());
            let scout = restored.expeditions.routes[Route::Scout as usize]
                .as_ref()
                .unwrap();
            assert!(scout.jeep);
            assert_eq!(scout.return_day, battle.night + 1);
            assert_eq!(scout.return_window(Route::Scout, battle.night), (2, 2));
            let updated = encode("Restored", &restored).unwrap();
            assert!(updated.contains("research_upgrades:[Jeep]"));
            assert!(!updated.contains("jeeps:"));
        }
    }

    #[test]
    fn legacy_snapshot_restores_the_original_wall_equipment() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = env::temp_dir().join(format!("outpost-searchlight-{stamp}.ron"));
        let mut battle = Battle::new(true);
        battle.mounts.truncate(CAMP_MOUNT_COUNT);
        battle.start_night();
        battle.material = Material::Stone;
        let snapshot = Snapshot {
            version: 1,
            title: "Old camp".into(),
            battle,
        };
        let encoded = ron::to_string(&snapshot).unwrap();
        let (before, equipment_and_after) = encoded.split_once("wall_watchtowers:").unwrap();
        let (_, after) = equipment_and_after.split_once(",population:").unwrap();
        let encoded = format!(
            "{before}tower:true,tower_material:Wood,tower_damage:11.0,\
             name:\"Old ranger\",searchlight:true,beam:true,beam_aim:(0.0,1.0),beam_fuel:3.0,\
             population:{after}"
        );
        assert!(encoded.contains("searchlight:true"));
        fs::write(&path, encoded).unwrap();
        let loaded = read(&path);
        fs::remove_file(path).unwrap();
        let battle = loaded.unwrap().battle;
        let light = battle.searchlights().next().unwrap();
        assert!(battle.material == Material::Metal);
        assert_eq!(battle.searchlights().count(), 1);
        let tower = battle.watchtowers().next().unwrap();
        assert_eq!(battle.watchtowers().count(), 1);
        assert_eq!(battle.weapon_range_bonus(), 117.);
        assert_eq!(tower.integrity(), 0.8);
        assert_eq!(tower.tile.outward(), Vec2::Y);
        assert_ne!(tower.tile.center(), light.tile.center());
        assert_eq!(light.tile.outward(), Vec2::Y);
        assert_eq!(light.range(), 880.);
        assert!(light.active);
        assert!(light.covers(light.position() + Vec2::Y * 500.));
    }

    #[test]
    fn version_eight_saves_restore_equipment_to_its_wall_positions() {
        use crate::combat::WallEquipment;

        let mut battle = Battle::new(true);
        battle.material = Material::Stone;
        let tower_tile = WallEquipment::tiles()
            .find(|tile| tile.side() == 0)
            .unwrap();
        let light_tile = WallEquipment::tiles()
            .find(|tile| tile.side() == 1)
            .unwrap();
        let snapshot = Snapshot {
            version: 8,
            title: "Wall equipment".into(),
            battle,
        };
        let encoded = ron::to_string(&snapshot).unwrap();
        let (before, equipment_and_after) = encoded.split_once("wall_watchtowers:").unwrap();
        let (_, after) = equipment_and_after.split_once(",population:").unwrap();
        let tower_tile_ron = ron::to_string(&tower_tile).unwrap();
        let light_tile_ron = ron::to_string(&light_tile).unwrap();
        let encoded = format!(
            "{before}watchtowers:(Some((tile:{tower_tile_ron},material:Wood,damage:11.0)),None,None,None),\
             searchlights:(None,Some((tile:{light_tile_ron},aim:(1.0,0.0),active:false,fuel_remaining:2.0,\
             range_rank:1,clarity_rank:1)),None,None),population:{after}"
        );
        let battle = decode(&encoded).unwrap().battle;
        let tower = battle.watchtowers().next().unwrap();
        assert_eq!(tower.tile, tower_tile);
        assert_eq!(tower.integrity(), 0.8);
        assert_eq!(battle.weapon_range_bonus(), 142.);
        let light = battle.searchlights().next().unwrap();
        assert_eq!(light.tile, light_tile);
        assert_eq!(light.range(), 965.);
        assert_eq!(light.clarity().slow, 10);
        let saved = encode("Wall equipment", &battle).unwrap();
        let restored = decode(&saved).unwrap().battle;
        let light = restored.searchlight(light_tile).unwrap();
        assert_eq!(light.range(), 965.);
        assert_eq!(light.clarity().slow, 10);
    }

    #[test]
    fn old_saves_move_guns_and_traps_with_the_expanded_fort() {
        use crate::combat::{FORT, FORT_SCALE, TrapKind};

        let dir = env::temp_dir().join(format!("outpost-layout-test-{}", std::process::id()));
        let path = dir.join("old-layout.ron");
        let mut battle = Battle::new(true);
        battle.mounts.truncate(CAMP_MOUNT_COUNT);
        battle.mounts[0].gun = Some(Gun::HeavyMachineGun);
        for mount in &mut battle.mounts {
            mount.pos /= FORT_SCALE;
        }
        let old_trap_pos = Vec2::new(0., 275.);
        assert!(battle.place_trap(TrapKind::Mine, old_trap_pos * FORT_SCALE));
        battle.traps[0].pos = old_trap_pos;
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            &path,
            ron::to_string(&Snapshot {
                version: 2,
                title: "Old layout".into(),
                battle,
            })
            .unwrap()
            .replace("HeavyMachineGun", "Flak")
            .replace("target:Closest", "target:Nearest"),
        )
        .unwrap();
        let restored = read(&path).unwrap().battle;
        fs::remove_file(&path).unwrap();
        fs::remove_dir(&dir).unwrap();

        let mount = restored.mounts[1];
        assert_eq!(mount.pos, Vec2::Y * FORT);
        assert_eq!(mount.gun, Some(Gun::MachineGun));
        assert_eq!(restored.mounts[0].gun, Some(Gun::HeavyMachineGun));
        assert_eq!(restored.traps[0].pos, old_trap_pos * FORT_SCALE);
        assert_eq!(restored.mounts.len(), MOUNT_COUNT);
        assert!(
            restored.mounts[CAMP_MOUNT_COUNT..]
                .iter()
                .all(|mount| mount.in_field() && mount.gun.is_none())
        );
    }

    #[test]
    fn legacy_field_launchers_move_to_free_camp_mounts_or_refund_their_cost() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = env::temp_dir().join(format!("outpost-field-launchers-{stamp}.ron"));
        let mut battle = Battle::new(true);
        battle.mounts.truncate(LEGACY_FIELD_MOUNT_COUNT);
        battle.mounts[WALL_MOUNT_COUNT].gun = Some(Gun::Artillery);
        battle.mounts[WALL_MOUNT_COUNT + 2].gun = Some(Gun::Turret);
        battle.mounts[CAMP_MOUNT_COUNT].gun = Some(Gun::Missile);
        battle.mounts[CAMP_MOUNT_COUNT].salvo_size = Some(6);
        battle.mounts[CAMP_MOUNT_COUNT + 1].gun = Some(Gun::Mortar);
        let snapshot = Snapshot {
            version: 4,
            title: "Field launchers".into(),
            battle: &battle,
        };

        let encoded = ron::to_string(&snapshot)
            .unwrap()
            .replace("gun:Some(Missile),", "gun:Some(Missile),level:3,")
            .replace("gun:Some(Mortar),", "gun:Some(Mortar),level:2,")
            .replacen(
                "gun:Some(MachineGun),target:",
                "gun:Some(MachineGun),level:4,target:",
                1,
            )
            .replacen(
                "gun:Some(MachineGun),target:",
                "gun:Some(MachineGun),level:2,target:",
                1,
            );
        fs::write(&path, encoded).unwrap();
        let loaded = read(&path);
        fs::remove_file(&path).unwrap();
        let restored = loaded.unwrap().battle;

        assert_eq!(restored.mounts.len(), MOUNT_COUNT);
        assert_eq!(restored.mounts[WALL_MOUNT_COUNT].gun, Some(Gun::Artillery));
        assert_eq!(restored.mounts[WALL_MOUNT_COUNT + 2].gun, Some(Gun::Turret));
        let missile = restored.mounts[WALL_MOUNT_COUNT + 1];
        assert!(missile.in_camp());
        assert_eq!(missile.gun, Some(Gun::Missile));
        assert_eq!(missile.shots_per_salvo(&restored.gun_spec(Gun::Missile)), 6);
        assert_eq!(restored.gun_level(Gun::Missile), 3);
        assert_eq!(restored.gun_level(Gun::MachineGun), 4);
        assert_eq!(restored.gun_level(Gun::Mortar), 1);
        assert_eq!(restored.scrap, battle.scrap + Gun::Mortar.spec().build + 25);
        assert!(
            restored.mounts[CAMP_MOUNT_COUNT..]
                .iter()
                .all(|mount| mount.gun.is_none())
        );
        assert!(!restored.researched(Research::FieldEmplacements));
    }

    #[test]
    fn legacy_snapshot_keeps_wall_artillery_and_rehouses_launchers() {
        let dir = tempfile::tempdir().unwrap();
        let mut battle = Battle::new(true);
        battle.mounts.truncate(WALL_MOUNT_COUNT);
        for (slot, gun) in [
            (0, Gun::Missile),
            (1, Gun::Mortar),
            (2, Gun::Artillery),
            (3, Gun::Mortar),
            (5, Gun::Mortar),
        ] {
            let mount = &mut battle.mounts[slot];
            mount.gun = Some(gun);
            mount.rate = Rate::Economy;
            mount.target = Target::Density;
        }
        let encoded = ron::to_string(&Snapshot {
            version: 5,
            title: "Old camp".into(),
            battle: &battle,
        })
        .unwrap();
        let encoded = [Gun::Missile, Gun::Mortar, Gun::Artillery]
            .into_iter()
            .fold(encoded, |text, gun| {
                text.replace(
                    &format!("gun:Some({gun:?}),"),
                    &format!("gun:Some({gun:?}),level:3,"),
                )
            });
        let path = dir.path().join("legacy.ron");
        fs::write(&path, encoded).unwrap();
        let restored = load_path(&path).unwrap();

        assert_eq!(restored.mounts.len(), MOUNT_COUNT);
        for slot in [0, 1, 3, 5] {
            assert!(restored.mounts[slot].gun.is_none());
        }
        let artillery = restored.mounts[2];
        assert!(artillery.wall_tile().is_some());
        assert_eq!(artillery.gun, Some(Gun::Artillery));
        assert_eq!(restored.gun_level(Gun::Artillery), 3);
        assert!(artillery.rate == Rate::Economy);
        assert!(artillery.target == Target::Density);
        assert_eq!(restored.mounts[4].gun, Some(Gun::MachineGun));
        let camp = &restored.mounts[WALL_MOUNT_COUNT..CAMP_MOUNT_COUNT];
        for (mount, gun) in camp.iter().zip([Gun::Missile, Gun::Mortar, Gun::Mortar]) {
            assert!(mount.in_camp());
            assert_eq!(mount.gun, Some(gun));
            assert_eq!(restored.gun_level(gun), 3);
            assert!(mount.rate == Rate::Economy);
            assert!(mount.target == Target::Density);
        }
        assert_eq!(restored.scrap, battle.scrap + Gun::Mortar.spec().build + 75);
    }
}

use std::io;

#[cfg(not(target_arch = "wasm32"))]
use std::{
    env, fs,
    io::Write,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::combat::{
    Battle, CAMP_MOUNT_COUNT, FxKind, Gun, MOUNT_COUNT, Material, NIGHT_DURATION, Phase, TrapKind,
    WALL_MOUNT_COUNT,
};

const VERSION: u32 = 40;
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
    if battle.lan {
        format!("Outpost Multiplayer Day {}.{EXTENSION}", battle.night)
    } else {
        format!("Outpost Day {}.{EXTENSION}", battle.night)
    }
}

pub(crate) fn is_default_title(title: &str) -> bool {
    title.eq_ignore_ascii_case("Autosave")
        || title
            .strip_prefix("Outpost Day ")
            .or_else(|| title.strip_prefix("Outpost Multiplayer Day "))
            .is_some_and(|day| day.parse::<u32>().is_ok())
}

pub(crate) fn encode_binary(title: &str, battle: &Battle) -> io::Result<Vec<u8>> {
    if battle.phase != Phase::Day && !(battle.lan && battle.phase == Phase::Night) {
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
    if battle.lan
        && let Some(hive) = &mut battle.hive
    {
        hive.ready = [false; 2];
    }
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
    snapshot.battle.restore_shared_firing_settings();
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
    snapshot.battle.discard_retired_combat_research();
    snapshot.battle.restore_workforce();
    if snapshot.version < 8 {
        snapshot.battle.restore_legacy_jeep();
    }
    snapshot.battle.replace_wooden_stakes();
    if snapshot.version < 24 {
        snapshot.battle.restore_legacy_brood_scale();
    }
    if snapshot.version < 23 {
        for trap in &mut snapshot.battle.traps {
            trap.restore_legacy_stone_barrier_health();
        }
    }
    if snapshot.version < 22 {
        for trap in &mut snapshot.battle.traps {
            let old_capacity = match trap.kind {
                TrapKind::Fire => 1,
                TrapKind::Pit => 8,
                TrapKind::Shock => 3,
                _ => continue,
            };
            if (1..=old_capacity).contains(&trap.charges) {
                trap.charges += trap.kind.charges() - old_capacity;
            }
        }
    }
    if !snapshot.battle.lan || snapshot.battle.phase == Phase::Day {
        snapshot.battle.restore_single_use_mines();
    }
    if snapshot.version < 20
        && let Some(hive) = &mut snapshot.battle.hive
    {
        hive.restore_legacy_essence(snapshot.version < 19);
        if snapshot.version < 19 {
            hive.restore_legacy_colony();
            if snapshot.version < 11 {
                hive.restore_legacy_hatch_queue(snapshot.battle.phase == Phase::Day);
            }
        }
    }
    if snapshot.version < 21
        && let Some(hive) = &mut snapshot.battle.hive
    {
        hive.restore_legacy_brood_counts();
    }
    if snapshot.version < 25
        && let Some(hive) = &mut snapshot.battle.hive
    {
        hive.restore_split_evolutions();
    }
    if snapshot.version < 28 {
        snapshot.battle.restore_consolidated_brood(snapshot.version);
    }
    if snapshot.version < 30
        && let Some(hive) = &mut snapshot.battle.hive
    {
        hive.restore_legacy_assault_tactics(
            snapshot.battle.night,
            snapshot.battle.phase != Phase::Day,
        );
    }
    if snapshot.version < 34
        && let Some(hive) = &mut snapshot.battle.hive
    {
        hive.restore_legacy_orders(snapshot.version, snapshot.battle.phase == Phase::Day);
    }
    if snapshot.version < 33
        && let Some(hive) = &mut snapshot.battle.hive
    {
        hive.restore_assault_history();
    }
    if snapshot.version < 36
        && let Some(hive) = &mut snapshot.battle.hive
    {
        hive.refund_retired_utility();
    }
    if snapshot.version < 17
        || (snapshot.version < 21
            && snapshot.battle.solo_opponent() == Some(crate::hive::Side::Hive))
    {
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
        snapshot.battle.restore_hatch_sites();
    } else if snapshot.battle.phase == Phase::Day {
        // Older daytime saves can still contain openings from previous nights.
        snapshot
            .battle
            .effects
            .retain(|fx| !matches!(fx.kind, FxKind::DisturbedGround));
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
        pub title: String,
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
                Some(BrowserSave {
                    key,
                    title: snapshot.title,
                    label,
                })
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
        combat::{CannonRange, EnemySize, FORT, Job, Rate, Target, TrapTrigger, orders::FortOrder},
        outposts::{expeditions::Route, research::Research},
    };
    use bevy::math::Vec2;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn multiplayer_saves_preserve_faction_and_combat_state() {
        use crate::hive::Side;

        for side in Side::ALL {
            let mut battle = Battle::siege(side);
            battle.lan = true;
            battle.lan_guest = true;
            battle.lan_offline = true;
            battle.ammo = 4321;
            battle.hive.as_mut().unwrap().resources[0] = 1234;
            battle.hive.as_mut().unwrap().ready = [true; 2];
            for phase in [Phase::Day, Phase::Night] {
                if phase == Phase::Night {
                    battle.start_night();
                    battle.tick(0.25);
                }
                let bytes = encode_binary("LAN match", &battle).unwrap();
                let restored = load_bytes(&bytes).unwrap();
                assert!(restored.lan);
                assert!(!restored.lan_guest && !restored.lan_offline);
                assert_eq!(restored.local_side, side);
                assert_eq!(
                    (restored.night, restored.phase, restored.time),
                    (battle.night, phase, battle.time)
                );
                assert_eq!(restored.ammo, battle.ammo);
                assert_eq!(
                    restored.hive.as_ref().unwrap().resources,
                    battle.hive.as_ref().unwrap().resources
                );
                assert_eq!(restored.hive.as_ref().unwrap().ready, [false; 2]);
            }
        }
    }

    #[test]
    fn existing_traps_gain_uses_without_resetting_uses_already_spent() {
        let mut battle = Battle::new(true);
        battle.scrap = 1_000;
        let distance = FORT + 66.;
        for (kind, direction, old_uses) in [
            (TrapKind::Mine, Vec2::Y, 1),
            (TrapKind::Pit, Vec2::NEG_Y, 5),
            (TrapKind::Fire, Vec2::X, 1),
            (TrapKind::Shock, Vec2::NEG_X, 1),
        ] {
            assert!(
                battle.place_trap(kind, direction * distance),
                "{}",
                kind.name()
            );
            battle.traps.last_mut().unwrap().charges = old_uses;
        }
        let legacy = Snapshot {
            version: 21,
            title: "Older traps".to_owned(),
            battle: &battle,
        };
        let mut binary = FILE_MAGIC.to_vec();
        ciborium::into_writer(&legacy, &mut binary).unwrap();
        for bytes in [binary, ron::to_string(&legacy).unwrap().into_bytes()] {
            let mut restored = load_bytes(&bytes).unwrap();
            let uses: Vec<_> = restored.traps.iter().map(|trap| trap.charges).collect();
            assert_eq!(uses, [1, 27, 12, 18]);

            restored.traps[1].charges = 1;
            restored.traps[0].charges = 7;
            let saved = encode_binary("Current traps", &restored).unwrap();
            let restored = load_bytes(&saved).unwrap();
            assert_eq!(restored.traps[0].charges, 1);
            assert_eq!(restored.traps[1].charges, 1);
        }
    }

    #[test]
    fn older_saves_keep_unlocked_projects_and_drop_retired_combat_research() {
        let mut battle = Battle::new(true);
        battle.mark_researched(Research::SearchlightDesign);
        battle.mark_researched(Research::RetiredSearchlightUpgrade);
        battle.mark_researched(Research::AreaDenial);
        battle.mark_researched(Research::RetiredSustainedBarrage);
        battle.mark_researched(Research::FieldEmplacements);

        for bytes in [
            encode_binary("Old research", &battle).unwrap(),
            encode("Old research", &battle).unwrap().into_bytes(),
        ] {
            let restored = load_bytes(&bytes).unwrap();
            assert!(restored.researched(Research::SearchlightDesign));
            assert!(!restored.researched(Research::RetiredSearchlightUpgrade));
            assert!(!restored.can_research(Research::RetiredSearchlightUpgrade));
            assert!(restored.researched(Research::AreaDenial));
            assert!(!restored.researched(Research::RetiredSustainedBarrage));
            assert!(!restored.can_research(Research::RetiredSustainedBarrage));
            assert!(restored.researched(Research::FieldEmplacements));
            assert!(!restored.researched(Research::SurveyOptics));
        }
    }

    #[test]
    fn a_legacy_pending_hatch_relocates_before_it_emerges() {
        use crate::combat::{EnemyState, FIELD};

        let mut battle = Battle::new(true);
        battle.start_night();
        battle.tick(0.16);
        let enemy = &mut battle.enemies[0];
        enemy.pos = Vec2::X * FIELD;
        enemy.facing = Vec2::NEG_X;
        enemy.state = EnemyState::Emerging(0.3);
        let id = enemy.id;

        let saved = encode("Pending hatch", &battle).unwrap();
        let restored = load_bytes(saved.as_bytes()).unwrap();
        let enemy = &restored.enemies[0];
        assert_eq!(enemy.id, id);
        assert!(matches!(enemy.state, EnemyState::Emerging(0.3)));
        assert!(restored.can_see(enemy.emergence_pos()));
    }

    #[test]
    fn legacy_melee_attackers_close_the_gap_after_brood_shrink() {
        use crate::combat::{Barrier, EnemyState, Fx, FxKind, Kind};

        let mut battle = Battle::new(true);
        battle.start_night();
        battle.tick(0.16);
        let enemy = &mut battle.enemies[0];
        enemy.kind = Kind::CrownTarantula;
        enemy.boss = true;
        enemy.pos = Vec2::Y * (FORT + 12. + 348. * 0.34);
        enemy.state = EnemyState::Attack {
            time: 0.,
            landed: false,
            barrier: Barrier::Wall,
        };
        battle.effects.push(Fx {
            id: 100,
            kind: FxKind::DisturbedGround,
            pos: enemy.pos,
            facing: Vec2::NEG_Y,
            age: 2.,
            life: 1.4,
            size: 348.,
        });
        let restored = restore(Snapshot {
            version: 23,
            title: "Older siege".to_owned(),
            battle,
        })
        .unwrap()
        .battle;
        assert!(matches!(restored.enemies[0].state, EnemyState::Advance));
        assert_eq!(restored.effects[0].size, 174.);
    }

    #[test]
    fn saved_daytime_emergence_holes_are_discarded() {
        use crate::combat::Fx;

        for phase in [Phase::Day, Phase::Night] {
            let mut battle = Battle::new(true);
            if phase == Phase::Night {
                battle.start_night();
            }
            for (id, kind, age) in [(100, FxKind::DisturbedGround, 2.), (101, FxKind::Dirt, 0.)] {
                battle.effects.push(Fx {
                    id,
                    kind,
                    pos: Vec2::Y * (FORT + 100.),
                    facing: Vec2::NEG_Y,
                    age,
                    life: 1.4,
                    size: 50.,
                });
            }

            let saved = encode("Emergence holes", &battle).unwrap();
            let restored = load_bytes(saved.as_bytes()).unwrap();
            assert_eq!(restored.phase, phase);
            assert_eq!(
                restored
                    .effects
                    .iter()
                    .any(|fx| matches!(fx.kind, FxKind::DisturbedGround)),
                phase == Phase::Night
            );
            assert!(
                restored
                    .effects
                    .iter()
                    .any(|fx| matches!(fx.kind, FxKind::Dirt))
            );
        }
    }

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
        let hive = battle.hive.as_mut().unwrap();
        hive.spawned = hive.wave.len();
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
    fn legacy_wave_orders_keep_discoveries_and_refund_day_reservations_once() {
        use crate::hive::{Approach, AssaultPhase, Formation, Order, Side, Tactic, WaveOrder};

        let mut battle = Battle::siege(Side::Hive);
        let hive = battle.hive.as_mut().unwrap();
        let phase = AssaultPhase::Opening;
        let wave = hive.wave_settings(phase).toggle_approach(Approach::West);
        assert!(hive.apply(Order::ChangeWave(phase, wave), false, 0.));
        let mut legacy = encode("Prepared assault", &battle)
            .unwrap()
            .replacen(&format!("version:{VERSION}"), "version:33", 1)
            .replacen(
                "formation:Skirmish,tactic:Rush",
                "formation:Pincer,ability:Rally",
                1,
            )
            .replace("tactic:Rush", "ability:None");
        let start = legacy.find("tactic_progress:(").unwrap();
        let end = start + legacy[start..].find(')').unwrap() + 1;
        legacy.replace_range(
            start..end,
            "tactic_progress:(unlocked:1544,latest:Some(Ability(Frenzy)))",
        );

        let migrated = load_bytes(legacy.as_bytes()).unwrap();
        let saved = encode_binary("Migrated assault", &migrated).unwrap();
        for game in [migrated, load_bytes(&saved).unwrap()] {
            let hive = game.hive.unwrap();
            assert_eq!(hive.essence(), 8 + 16 + 8);
            assert_eq!(
                hive.wave_settings(phase),
                wave.with_formation(Formation::Pincer)
                    .with_tactic(Tactic::Stampede)
            );
            assert_eq!(hive.wave_settings(AssaultPhase::Main).tactic, Tactic::Rush);
            assert!(hive.order_unlocked(WaveOrder::Tactic(Tactic::Frenzy)));
            assert!(!hive.order_unlocked(WaveOrder::Tactic(Tactic::Harden)));
        }
    }

    #[test]
    fn legacy_assault_shares_seed_one_night_of_direction_memory_only() {
        use crate::hive::{Approach, AssaultPhase, Side};

        let battle = Battle::siege(Side::Hive);
        let legacy = encode("Legacy directions", &battle)
            .unwrap()
            .replacen(&format!("version:{VERSION}"), "version:32", 1)
            .replacen(
                "soldier_kills:",
                "previous_assault_directions:(3,0,1,0),soldier_kills:",
                1,
            );
        let restored = load_bytes(legacy.as_bytes()).unwrap();
        let saved = encode_binary("Migrated directions", &restored).unwrap();
        let reloaded = load_bytes(&saved).unwrap();
        for game in [restored, reloaded] {
            let hive = game.hive.unwrap();
            assert_eq!(
                Approach::ALL.map(|side| hive.memory.direction_bonus(side)),
                [3, 0, 1, 0]
            );
            assert!(hive.memory.last_tactics(AssaultPhase::Opening).is_none());
        }
    }

    #[test]
    fn legacy_hatch_queue_joins_the_army_without_paying_twice() {
        use crate::{
            combat::Kind,
            hive::{Approach, Hatch, Side},
        };

        let mut battle = Battle::siege(Side::Hive);
        let hive = battle.hive.as_mut().unwrap();
        hive.resources[0] = 52;
        let hatch = Hatch {
            kind: Kind::StagBeetle,
            approach: Approach::East,
        };
        hive.wave.push(hatch);
        let mut legacy = encode("Legacy Hive", &battle)
            .unwrap()
            .replacen(&format!("version:{VERSION}"), "version:9", 1)
            .replacen("legacy_tier:0", "tier:2", 1);
        let evolution_start = legacy.find("evolution:").unwrap();
        let mutation_start = legacy.find("mutation:").unwrap();
        legacy.replace_range(evolution_start..mutation_start, "");
        let plan_start = legacy.find("army:").unwrap();
        let wave_start = legacy.find(",wave:").unwrap() + 1;
        legacy.replace_range(plan_start..wave_start + "wave".len(), "queue");

        let migrated = load_bytes(legacy.as_bytes()).unwrap();
        let hive = migrated.hive.as_ref().unwrap();
        assert!(hive.wave.is_empty());
        assert_eq!(hive.army_at(hatch), 1);
        assert!(hive.affordable_brood(Kind::FireWasp) > 0);
        assert_eq!(hive.affordable_brood(Kind::VenomTick), 0);
        assert_eq!(hive.resources[0], 52);
        let mut restored = load_bytes(&encode_binary("Hive", &migrated).unwrap()).unwrap();
        restored.start_night();
        let hive = restored.hive.as_ref().unwrap();
        assert_eq!(hive.resources[0], 52);
        assert_eq!(hive.army_at(hatch), 1);
        assert_eq!(hive.wave.len(), 1);
        assert_eq!(hive.wave[0].approach, Approach::East);
    }

    #[test]
    fn legacy_evolution_points_become_essence_in_both_save_formats() {
        use crate::hive::{Side, WorkerRole};

        let battle = Battle::siege(Side::Hive);
        let assert_migrated = |battle: Battle, essence, attendants, foragers| {
            let hive = battle.hive.as_ref().unwrap();
            assert_eq!(hive.resources, [60, 25, essence]);
            assert_eq!(hive.evolution_points(), 8);
            assert_eq!(hive.assigned(WorkerRole::Queen), attendants);
            assert_eq!(hive.assigned(WorkerRole::Evolution), 2);
            assert_eq!(hive.assigned(WorkerRole::Essence), foragers);
            let round_trip = load_bytes(&encode_binary("Migrated Hive", &battle).unwrap()).unwrap();
            let restored = round_trip.hive.as_ref().unwrap();
            assert_eq!(restored.resources, hive.resources);
            assert_eq!(restored.assigned(WorkerRole::Queen), attendants);
        };
        for (version, legacy_essence, attendants, foragers) in
            [(18u32, Some(16u32), 0, 1), (19, None, 1, 0)]
        {
            let legacy_queen_slot = u32::from(version == 18);
            let resources = legacy_essence.map_or_else(
                || "resources:(60,25)".to_owned(),
                |essence| format!("resources:(60,25,{essence})"),
            );
            let ron = encode("Legacy Hive", &battle)
                .unwrap()
                .replacen(
                    &format!("version:{VERSION}"),
                    &format!("version:{version}"),
                    1,
                )
                .replace("resources:(60,25,8)", &resources)
                .replace(
                    "workers:(3,2,0,1,1)",
                    &format!("workers:(3,2,{legacy_queen_slot},2),research_points:11"),
                );
            let essence = legacy_essence.unwrap_or_default() + 11;
            assert_migrated(
                load_bytes(ron.as_bytes()).unwrap(),
                essence,
                attendants,
                foragers,
            );

            let mut saved_battle = ciborium::value::Value::serialized(&battle).unwrap();
            let (_, hive) = saved_battle
                .as_map_mut()
                .unwrap()
                .iter_mut()
                .find(|(key, _)| key.as_text() == Some("hive"))
                .unwrap();
            let hive = hive.as_map_mut().unwrap();
            for (name, field) in hive.iter_mut() {
                match name.as_text() {
                    Some("resources") => {
                        let amounts = field.as_array_mut().unwrap();
                        amounts.truncate(2);
                        amounts.extend(legacy_essence.map(Into::into));
                    }
                    Some("workers") => {
                        let workers = field.as_array_mut().unwrap();
                        workers.truncate(4);
                        workers[2] = legacy_queen_slot.into();
                        workers[3] = 2u32.into();
                    }
                    _ => {}
                }
            }
            hive.push(("research_points".into(), 11u32.into()));
            let mut bytes = FILE_MAGIC.to_vec();
            ciborium::into_writer(
                &Snapshot {
                    version,
                    title: "Legacy Hive".to_owned(),
                    battle: saved_battle,
                },
                &mut bytes,
            )
            .unwrap();
            assert_migrated(load_bytes(&bytes).unwrap(), essence, attendants, foragers);
        }
    }

    #[test]
    fn legacy_evolution_flags_keep_unlocked_species_and_forage_upgrades() {
        use crate::{
            combat::Kind,
            hive::{Evolution, Side},
        };

        let battle = Battle::siege(Side::Hive);
        let mut legacy = encode("Legacy Hive", &battle)
            .unwrap()
            .replacen(&format!("version:{VERSION}"), "version:24", 1)
            .replace("evolution_points:8,", "");
        let start = legacy.find("evolution:").unwrap() + "evolution:".len();
        let end = legacy[start..].find(')').unwrap() + start + 1;
        let mut flags = [false; 28];
        for project in [
            Evolution::ChitinBrood,
            Evolution::SiegeBrood,
            Evolution::DeepBrood,
            Evolution::Slipstream,
            Evolution::ScavengerCastes,
        ] {
            flags[project as usize] = true;
        }
        legacy.replace_range(start..end, &ron::to_string(&flags).unwrap());

        let restored = load_bytes(legacy.as_bytes()).unwrap();
        let binary = encode_binary("Migrated Hive", &restored).unwrap();
        for battle in [restored, load_bytes(&binary).unwrap()] {
            let hive = battle.hive.as_ref().unwrap();
            assert_eq!((hive.essence(), hive.evolution_points()), (8, 8));
            for kind in [
                Kind::MossWeevil,
                Kind::VenomTick,
                Kind::RootGrub,
                Kind::RhinoBeetle,
                Kind::LanternMoth,
            ] {
                assert_eq!(hive.unlock_requirement(kind), None);
            }
            assert_eq!(
                hive.unlock_requirement(Kind::DiveDragonfly),
                Some(Evolution::SkyBrood)
            );
            assert_eq!(hive.income(), [48, 16, 4]);
            assert!(!hive.researched(Evolution::EggStudies));
        }
    }

    #[test]
    fn retired_hive_utility_refunds_once_without_unlocking_new_projects() {
        use crate::hive::{Evolution::*, Order, Side};

        let battle = Battle::siege(Side::Hive);
        let mut legacy = encode("Old Utility tree", &battle).unwrap().replacen(
            &format!("version:{VERSION}"),
            "version:35",
            1,
        );
        let start = legacy.find("evolution:").unwrap() + "evolution:".len();
        let end = legacy[start..].find(')').unwrap() + start + 1;
        let mut flags = [false; 57];
        for slot in [9, 10, 11, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 56] {
            flags[slot] = true;
        }
        let flags = flags.map(|flag| flag.to_string()).join(",");
        legacy.replace_range(start..end, &format!("({flags})"));
        let restored = load_bytes(legacy.as_bytes()).unwrap();
        let binary = encode_binary("Migrated Hive", &restored).unwrap();
        for mut battle in [restored, load_bytes(&binary).unwrap()] {
            let hive = battle.hive.as_mut().unwrap();
            assert_eq!((hive.essence(), hive.evolution_points()), (80, 73));
            assert_eq!(hive.income(), [48, 12, 2]);
            assert_eq!(hive.worker_growth(), 1);
            assert_eq!(hive.breeding_capacity(), 21);
            assert!(hive.researched(FlintwingBrood));
            assert!(hive.researched(FermentationChamber));
            assert!(!hive.researched(ScentTrails));
            assert!(!hive.researched(SafePassage));
            assert!(!hive.researched(GuidedSearch));
            let old: crate::hive::Evolution = ron::from_str("HatcheryTunnels").unwrap();
            assert!(!hive.apply(Order::Research(old), false, 0.));
            hive.begin_night();
            assert_eq!(hive.charges, 2);
        }
    }

    #[test]
    fn retired_brood_merge_into_the_original_roster_in_both_save_formats() {
        use crate::{
            combat::Kind,
            hive::{Approach, Hatch, Side},
        };
        use ciborium::value::Value;

        #[derive(Serialize)]
        enum RetiredKind {
            WaxHauler,
            DuskMoth,
        }

        #[derive(Serialize)]
        struct RetiredHatch {
            kind: RetiredKind,
            approach: Approach,
        }

        let battle = Battle::siege(Side::Hive);
        let ash = Kind::LanternMoth.brood_index();
        let west = Approach::West as usize;
        let mut army = [[0_u32; 4]; 25];
        army[ash][west] = 2;
        army[19][west] = 1;
        army[20][west] = 3;
        army[24][west] = 4;
        let mut mutations = [1_u8; 25];
        mutations[ash] = 2;
        mutations[19] = 3;
        mutations[24] = 4;
        let mut evolution = vec![false; 56];
        evolution[52] = true;
        let hatched = [RetiredKind::WaxHauler, RetiredKind::DuskMoth].map(|kind| RetiredHatch {
            kind,
            approach: Approach::West,
        });

        let mut ron = encode("Retired brood", &battle).unwrap().replacen(
            &format!("version:{VERSION}"),
            "version:27",
            1,
        );
        let flags = evolution
            .iter()
            .map(bool::to_string)
            .collect::<Vec<_>>()
            .join(",");
        for (field, encoded) in [
            ("army", ron::to_string(&army).unwrap()),
            ("mutation", ron::to_string(&mutations).unwrap()),
            ("evolution", format!("({flags})")),
            ("wave", ron::to_string(&hatched.as_slice()).unwrap()),
        ] {
            let start = ron.find(&format!("{field}:")).unwrap() + field.len() + 1;
            let end = match field {
                "army" => ron[start..].find(",wave:").unwrap(),
                "wave" => ron[start..].find(']').unwrap() + 1,
                _ => ron[start..].find(')').unwrap() + 1,
            };
            ron.replace_range(start..start + end, &encoded);
        }

        let mut battle = Value::serialized(&battle).unwrap();
        let hive = battle
            .as_map_mut()
            .unwrap()
            .iter_mut()
            .find(|(key, _)| key.as_text() == Some("hive"))
            .unwrap();
        for (key, value) in hive.1.as_map_mut().unwrap() {
            match key.as_text().unwrap() {
                "army" => *value = Value::serialized(&army).unwrap(),
                "mutation" => *value = Value::serialized(&mutations).unwrap(),
                "evolution" => *value = Value::serialized(&evolution).unwrap(),
                "wave" => *value = Value::serialized(&hatched.as_slice()).unwrap(),
                _ => {}
            }
        }
        let mut binary = FILE_MAGIC.to_vec();
        ciborium::into_writer(
            &Snapshot {
                version: 27,
                title: "Retired brood".into(),
                battle,
            },
            &mut binary,
        )
        .unwrap();

        for save in [ron.as_bytes(), &binary] {
            let restored = load_bytes(save).unwrap();
            let hive = restored.hive.as_ref().unwrap();
            let ash_shroud = Hatch {
                kind: Kind::LanternMoth,
                approach: Approach::West,
            };
            assert_eq!(hive.army_at(ash_shroud), 9);
            assert_eq!(hive.mutation_level(Kind::LanternMoth), 4);
            assert_eq!(hive.unlock_requirement(Kind::LanternMoth), None);
            assert_eq!(hive.army_kind(Kind::DiveDragonfly), 1);
            assert_eq!(hive.mutation_level(Kind::DiveDragonfly), 3);
            assert_eq!(hive.army_kind(Kind::Flintwing), 0);
            assert_eq!(hive.mutation_level(Kind::Flintwing), 1);
            assert_eq!(hive.wave, [ash_shroud; 2]);
        }
    }

    #[test]
    fn legacy_swarm_packs_keep_their_creatures_and_total_refund() {
        use crate::{
            combat::Kind,
            hive::{Approach, Hatch, Order, Side},
        };

        let mut battle = Battle::siege(Side::Hive);
        battle.hive = Some(Default::default());
        let hive = battle.hive.as_mut().unwrap();
        let hatch = Hatch {
            kind: Kind::DustMite,
            approach: Approach::North,
        };
        assert!(hive.apply(Order::AddBrood(hatch, 1), false, 0.));
        hive.resources[0] = 54;
        let legacy = encode("Legacy Hatchery", &battle)
            .unwrap()
            .replacen(&format!("version:{VERSION}"), "version:20", 1)
            .replacen("paid:(1,0),breeding:1", "paid:(6,0)", 1);
        let mut restored = load_bytes(legacy.as_bytes()).unwrap();
        let hive = restored.hive.as_mut().unwrap();
        assert_eq!(hive.army_at(hatch), 12);
        assert_eq!(hive.breeding_used(), 2);
        assert!(hive.apply(Order::RemoveBrood(hatch.kind, 1), false, 0.));
        assert_eq!(hive.army_at(hatch), 11);

        let current = encode_binary("Hatchery", &restored).unwrap();
        let mut restored = load_bytes(&current).unwrap();
        let hive = restored.hive.as_mut().unwrap();
        assert_eq!(hive.army_at(hatch), 11);
        assert!(hive.apply(Order::UndoBroodPurchases, false, 0.));
        assert_eq!(hive.army_size(), 0);
        assert_eq!(hive.breeding_used(), 0);
        assert_eq!(hive.resources[0], 60);
    }

    #[test]
    fn old_egg_stock_adds_capacity_once_including_already_assigned_eggs() {
        let battle = Battle::siege(crate::hive::Side::Hive);
        let legacy = encode("Old chamber", &battle)
            .unwrap()
            .replacen(&format!("version:{VERSION}"), "version:37", 1)
            .replacen(
                "legacy_breeding_bonus:0",
                "fermented_today:true,preserved_eggs:5,hatchery_eggs:2",
                1,
            );
        let restored = load_bytes(legacy.as_bytes()).unwrap();
        let binary = encode_binary("Migrated Hive", &restored).unwrap();
        for mut battle in [restored, load_bytes(&binary).unwrap()] {
            let hive = battle.hive.as_mut().unwrap();
            assert_eq!(hive.breeding_remaining(), 15);
            hive.begin_night();
            hive.dawn();
            assert_eq!(hive.breeding_remaining(), 10);
        }
    }

    #[test]
    fn saved_hatchery_purchases_refund_the_original_prices() {
        use crate::{
            combat::Kind,
            hive::{Approach, Evolution, Hatch, Order, Side},
        };

        let mut battle = Battle::siege(Side::Hive);
        let hive = battle.hive.as_mut().unwrap();
        hive.apply_cheat(false);
        hive.resources = [150, 200, 100];
        let hatch = Hatch {
            kind: Kind::FireWasp,
            approach: Approach::East,
        };
        assert!(hive.apply(Order::Research(Evolution::WingedBrood), false, 0.));
        let full_price = hive.hatch_price(hatch.kind);
        assert!(hive.apply(Order::AddBrood(hatch, 1), false, 0.));
        assert!(hive.apply(Order::AddBrood(hatch, 1), false, 0.));
        // Simulate the second purchase made at the old Brood Provisions price.
        let discounted = [full_price[0] - 1, full_price[1]];
        hive.resources[0] += 1;
        let after_purchase = hive.resources;
        let mut legacy = ron::to_string(&battle).unwrap();
        let paid = format!("paid:{}", ron::to_string(&full_price).unwrap());
        let index = legacy.rfind(&paid).unwrap();
        legacy.replace_range(
            index..index + paid.len(),
            &format!("paid:{}", ron::to_string(&discounted).unwrap()),
        );
        let battle = ron::from_str(&legacy).unwrap();

        for bytes in [
            encode_binary("Hatchery", &battle).unwrap(),
            encode("Hatchery", &battle).unwrap().into_bytes(),
        ] {
            let mut restored = load_bytes(&bytes).unwrap();
            let hive = restored.hive.as_mut().unwrap();
            assert_eq!(hive.army_at(hatch), 2);
            assert!(hive.apply(Order::RemoveBrood(hatch.kind, 1), false, 0.));
            let partial = [
                after_purchase[0] + discounted[0],
                after_purchase[1] + discounted[1],
                after_purchase[2],
            ];
            assert_eq!(hive.resources, partial);
            assert!(hive.apply(Order::UndoBroodPurchases, false, 0.));
            assert_eq!(
                hive.resources,
                [
                    partial[0] + full_price[0],
                    partial[1] + full_price[1],
                    partial[2]
                ]
            );
            assert_eq!(hive.army_size(), 5);
            assert_eq!(hive.breeding_used(), 0);
        }
    }

    #[test]
    fn flintwing_research_and_deployment_survive_both_save_formats() {
        use crate::{
            combat::Kind,
            hive::{Approach, AssaultPhase, Evolution, Hatch, Order, Side},
        };

        let mut battle = Battle::siege(Side::Hive);
        battle.hive = Some(Default::default());
        let hive = battle.hive.as_mut().unwrap();
        hive.apply_cheat(false);
        let kind = Kind::Flintwing;
        let hatch = Hatch {
            kind,
            approach: Approach::East,
        };
        assert!(kind.flies());
        assert!(!hive.apply(Order::AddBrood(hatch, 1), false, 0.));
        for project in [
            Evolution::WingedBrood,
            Evolution::SkyBrood,
            Evolution::ShroudedBrood,
            Evolution::Slipstream,
            Evolution::FlintwingBrood,
        ] {
            assert!(hive.apply(Order::Research(project), false, 0.));
        }
        assert!(hive.apply(Order::AddBrood(hatch, 1), false, 0.));
        assert!(hive.apply(Order::Evolve(kind), false, 0.));
        let order = Order::MoveBrood {
            kind,
            from: AssaultPhase::Opening,
            to: AssaultPhase::Main,
            count: 1,
        };
        assert!(hive.apply(order, false, 0.));

        for bytes in [
            encode_binary("Flintwing Brood", &battle).unwrap(),
            encode("Flintwing Brood", &battle).unwrap().into_bytes(),
        ] {
            let restored = load_bytes(&bytes).unwrap();
            let hive = restored.hive.as_ref().unwrap();
            assert_eq!(hive.unlock_requirement(kind), None);
            assert_eq!(hive.army_at(hatch), 1);
            assert_eq!(hive.mutation_level(kind), 2);
            assert_eq!(hive.deployment()[AssaultPhase::Main as usize], [hatch]);
        }
    }

    #[test]
    fn saves_restore_a_shared_anti_air_mode_and_hold_setting() {
        use crate::combat::{AntiAirMode, FiringSetting};

        let mut battle = Battle::new(true);
        for mount in &mut battle.mounts[..3] {
            mount.gun = Some(Gun::HeavyMachineGun);
        }
        battle.mounts[0].rate = Rate::Hold;
        let legacy = encode("Targeting", &battle).unwrap().replacen(
            &format!("version:{VERSION}"),
            "version:12",
            1,
        );
        let airborne = legacy
            .replacen(
                "gun:Some(HeavyMachineGun),",
                "gun:Some(HeavyMachineGun),air_only:true,",
                1,
            )
            .replacen("rate:Hold", "rate:Hold,cadence:FiveEighths", 1);
        let gun = Gun::HeavyMachineGun;
        let spec = battle.gun_spec(gun);
        for (encoded, mode) in [
            (legacy, AntiAirMode::All),
            (airborne, AntiAirMode::Airborne),
        ] {
            let migrated = load_bytes(encoded.as_bytes()).unwrap();
            for mount in &migrated.mounts[..3] {
                assert_eq!(mount.anti_air_mode, mode);
                assert_eq!(
                    FiringSetting::focus(*mount, gun, &spec),
                    FiringSetting::Hold
                );
            }
            if mode == AntiAirMode::Airborne {
                assert_eq!(
                    FiringSetting::tuning(migrated.mounts[0], gun, &spec),
                    FiringSetting::Speed(2.5)
                );
            }
        }

        let ground = FiringSetting::AntiAir(AntiAirMode::Ground);
        assert!(battle.issue_fort(FortOrder::Firing(gun, ground)));
        let speed = FiringSetting::Speed(2.5);
        assert!(battle.issue_fort(FortOrder::Firing(gun, speed)));
        let mut restored = load_bytes(&encode_binary("Targeting", &battle).unwrap()).unwrap();
        assert!(restored.issue_fort(FortOrder::Firing(
            gun,
            FiringSetting::AntiAir(AntiAirMode::Airborne)
        )));
        for mount in &restored.mounts[..3] {
            assert_eq!(
                FiringSetting::tuning(*mount, gun, &spec),
                FiringSetting::Speed(3.5)
            );
        }
        assert!(restored.issue_fort(FortOrder::Firing(gun, ground)));
        for mount in &restored.mounts[..3] {
            assert_eq!(FiringSetting::focus(*mount, gun, &spec), ground);
            assert_eq!(FiringSetting::tuning(*mount, gun, &spec), speed);
        }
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
    fn older_stone_barriers_keep_their_condition_at_the_new_maximum_health() {
        let mut battle = Battle::new(true);
        battle.mark_researched(Research::StoneBarriers);
        let pos = Vec2::Y * (FORT + 66.);
        assert!(battle.issue_fort(FortOrder::PlaceBarrierLine(
            TrapKind::StoneBarrier,
            pos,
            pos
        )));
        let legacy = encode("Road camp", &battle)
            .unwrap()
            .replacen(&format!("version:{VERSION}"), "version:22", 1)
            .replacen("research_upgrades:[StoneBarriers],", "", 1)
            .replacen("stake_health:Some(325.0)", "stake_health:Some(87.5)", 1);

        let restored = load_bytes(legacy.as_bytes()).unwrap();
        assert!(!restored.researched(Research::StoneBarriers));
        assert_eq!(restored.traps[0].condition(), 0.5);
        assert_eq!(restored.traps[0].barrier_health(), 162.5);

        let saved = encode_binary("Road camp", &restored).unwrap();
        let reloaded = load_bytes(&saved).unwrap();
        assert_eq!(reloaded.traps[0].barrier_health(), 162.5);
    }

    #[test]
    fn legacy_snapshot_preserves_an_active_night_and_the_outpost() {
        let mut battle = Battle::new(true);
        let optics = Research::SurveyOptics.spec();
        battle.scrap = 300 + optics.scrap;
        battle.research_points = 15 + optics.points;
        battle.complete_research(Research::Rangefinders);
        battle.complete_research(Research::SurveyOptics);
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

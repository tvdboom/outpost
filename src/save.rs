use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

use crate::battle::{Battle, MOUNT_COUNT, Phase, WALL_MOUNT_COUNT};

const VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct Snapshot<B> {
    version: u32,
    title: String,
    battle: B,
}

pub struct Entry {
    path: PathBuf,
    pub title: String,
    pub player: String,
    pub night: u32,
    pub phase: Phase,
    pub practice: bool,
}

pub struct Library {
    pub entries: Vec<Entry>,
    pub unreadable: usize,
}

fn folder() -> io::Result<PathBuf> {
    if let Some(path) = env::var_os("LOCALAPPDATA").or_else(|| env::var_os("XDG_DATA_HOME")) {
        return Ok(PathBuf::from(path).join("Zombo").join("Saves"));
    }
    env::home_dir()
        .map(|path| path.join(".local/share/Zombo/Saves"))
        .ok_or_else(|| io::Error::other("Could not find a local save folder"))
}

pub fn write(title: &str, battle: &Battle) -> io::Result<()> {
    write_to(&folder()?, title, battle)
}

fn write_to(folder: &Path, title: &str, battle: &Battle) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_nanos();
    let stem = format!("{stamp:020}-{}", std::process::id());
    let pending = folder.join(format!("{stem}.tmp"));
    let final_path = folder.join(format!("{stem}.ron"));
    let snapshot = Snapshot {
        version: VERSION,
        title: title.trim().to_owned(),
        battle,
    };
    let encoded = ron::to_string(&snapshot).map_err(io::Error::other)?;
    let mut file = fs::File::create_new(&pending)?;
    let written = file
        .write_all(encoded.as_bytes())
        .and_then(|_| file.sync_all());
    drop(file);
    let result = written.and_then(|_| fs::rename(&pending, final_path));
    if result.is_err() {
        let _ = fs::remove_file(pending);
    }
    result
}

fn read(path: &Path) -> io::Result<Snapshot<Battle>> {
    let encoded = fs::read_to_string(path)?;
    let mut snapshot: Snapshot<Battle> = ron::from_str(&encoded).map_err(io::Error::other)?;
    if snapshot.version != VERSION
        || snapshot.battle.night == 0
        || !matches!(snapshot.battle.mounts.len(), WALL_MOUNT_COUNT | MOUNT_COUNT)
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Incompatible saved game",
        ));
    }
    if snapshot.battle.mounts.len() == WALL_MOUNT_COUNT {
        snapshot.battle.restore_legacy_mounts();
    }
    snapshot.battle.restore_legacy_searchlight();
    snapshot.battle.restore_legacy_workforce();
    Ok(snapshot)
}

pub fn list() -> io::Result<Library> {
    list_at(&folder()?)
}

fn list_at(folder: &Path) -> io::Result<Library> {
    let mut library = Library {
        entries: Vec::new(),
        unreadable: 0,
    };
    let files = match fs::read_dir(folder) {
        Ok(files) => files,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(library),
        Err(error) => return Err(error),
    };
    for file in files {
        let path = file?.path();
        if path.extension().is_none_or(|extension| extension != "ron") {
            continue;
        }
        match read(&path) {
            Ok(snapshot) => library.entries.push(Entry {
                path,
                title: snapshot.title,
                player: snapshot.battle.name,
                night: snapshot.battle.night,
                phase: snapshot.battle.phase,
                practice: snapshot.battle.practice,
            }),
            Err(_) => library.unreadable += 1,
        }
    }
    library
        .entries
        .sort_by(|first, second| second.path.cmp(&first.path));
    Ok(library)
}

impl Entry {
    pub fn load(&self) -> io::Result<Battle> {
        let mut battle = read(&self.path)?.battle;
        battle.keep_saved_traps_clear();
        Ok(battle)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        battle::{Gun, Job, Rate, Research, Target},
        expeditions::Route,
    };
    use bevy::math::Vec2;

    #[test]
    fn snapshot_preserves_an_active_night_and_the_outpost() {
        let dir = env::temp_dir().join(format!("zombo-save-test-{}", std::process::id()));
        let mut battle = Battle::new("Ranger".into(), true);
        battle.research_points = 10;
        battle.complete_research(Research::Rangefinders);
        battle.assign(Job::Soldiers, 2);
        assert!(battle.launch_expedition(Route::Scout));
        assert!(battle.install(0, Gun::MachineGun));
        battle.start_night();
        for _ in 0..5 {
            battle.tick(0.05);
        }
        assert!(battle.hostiles() > 0);

        write_to(&dir, "Road camp", &battle).unwrap();
        let library = list_at(&dir).unwrap();
        let entry = &library.entries[0];
        assert_eq!(entry.title, "Road camp");
        assert_eq!(entry.phase, Phase::Night);
        let mut restored = entry.load().unwrap();
        fs::remove_file(&entry.path).unwrap();
        fs::remove_dir(dir).unwrap();

        assert_eq!(restored.time, battle.time);
        assert_eq!(restored.hostiles(), battle.hostiles());
        assert_eq!(restored.mounts[0].outward, Vec2::Y);
        assert_eq!(restored.mounts[0].gun, Some(Gun::MachineGun));
        assert_eq!(restored.mounts.len(), MOUNT_COUNT);
        assert_eq!(restored.mounts[WALL_MOUNT_COUNT].gun, Some(Gun::Mortar));
        assert!(restored.researched(Research::Rangefinders));
        assert_eq!(restored.research_points, 4);
        assert_eq!(restored.assigned(Job::Soldiers), 2);
        assert_eq!(restored.guards.len(), 2);
        assert_eq!(restored.guards[0].pos, battle.guards[0].pos);
        assert_eq!(restored.expeditions.routes[0].as_ref().unwrap().crew, 2);
        restored.tick(0.05);
        assert!(restored.time > battle.time);
    }

    #[test]
    fn legacy_snapshot_restores_the_original_searchlight() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = env::temp_dir().join(format!("zombo-searchlight-{stamp}.ron"));
        let mut battle = Battle::new("Ranger".into(), true);
        battle.start_night();
        let snapshot = Snapshot {
            version: VERSION,
            title: "Old camp".into(),
            battle,
        };
        let encoded = ron::to_string(&snapshot).unwrap().replace(
            "searchlights:(None,None,None,None)",
            "searchlight:true,beam:true,beam_aim:(0.0,1.0),beam_fuel:3.0",
        );
        assert!(encoded.contains("searchlight:true"));
        fs::write(&path, encoded).unwrap();
        let loaded = read(&path);
        fs::remove_file(path).unwrap();
        let battle = loaded.unwrap().battle;
        let light = battle.searchlights().next().unwrap();
        assert_eq!(battle.searchlights().count(), 1);
        assert_eq!(light.tile.outward(), Vec2::Y);
        assert_eq!(light.range(), 605.);
        assert!(light.active);
        assert!(light.covers(light.position() + Vec2::Y * 500.));
    }

    #[test]
    fn legacy_snapshot_rehouses_indirect_weapons_and_refunds_overflow() {
        let dir = env::temp_dir().join(format!("zombo-legacy-save-test-{}", std::process::id()));
        let mut battle = Battle::new("Ranger".into(), true);
        battle.mounts.truncate(WALL_MOUNT_COUNT);
        for (slot, gun) in [Gun::Missile, Gun::Mortar, Gun::Artillery, Gun::Mortar]
            .into_iter()
            .enumerate()
        {
            let mount = &mut battle.mounts[slot];
            mount.gun = Some(gun);
            mount.level = 3;
            mount.rate = Rate::Economy;
            mount.target = Target::Cluster;
        }
        write_to(&dir, "Old camp", &battle).unwrap();
        let library = list_at(&dir).unwrap();
        let entry = &library.entries[0];
        let restored = entry.load().unwrap();
        fs::remove_file(&entry.path).unwrap();
        fs::remove_dir(dir).unwrap();

        assert_eq!(restored.mounts.len(), MOUNT_COUNT);
        assert!(restored.mounts[..4].iter().all(|mount| mount.gun.is_none()));
        assert_eq!(restored.mounts[4].gun, Some(Gun::MachineGun));
        let camp = &restored.mounts[WALL_MOUNT_COUNT..];
        for (mount, gun) in camp.iter().zip([Gun::Missile, Gun::Mortar, Gun::Artillery]) {
            assert!(mount.in_camp());
            assert_eq!(mount.gun, Some(gun));
            assert_eq!(mount.level, 3);
            assert!(mount.rate == Rate::Economy);
            assert!(mount.target == Target::Cluster);
        }
        assert_eq!(restored.scrap, battle.scrap + Gun::Mortar.spec().build + 75);
    }
}

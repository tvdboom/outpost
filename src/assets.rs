use bevy::{asset::LoadState, prelude::*};
use bevy_kira_audio::AudioSource;

use crate::battle::{Gun, Kind};

#[derive(Resource)]
pub struct Covers {
    pub menu: Handle<Image>,
    pub loading: Handle<Image>,
}

impl FromWorld for Covers {
    fn from_world(world: &mut World) -> Self {
        let server = world.resource::<AssetServer>();
        Self {
            menu: server.load("art/menu.jpg"),
            loading: server.load("art/loading.jpg"),
        }
    }
}

pub struct UnitArt {
    pub movement: Handle<Image>,
    pub actions: Handle<Image>,
    pub frames: usize,
    pub fps: f32,
}

#[derive(Resource)]
pub struct Art {
    pub terrain: Handle<Image>,
    pub wall: Handle<Image>,
    pub stone: Handle<Image>,
    pub metal: Handle<Image>,
    pub fence: Handle<Image>,
    pub post: Handle<Image>,
    pub stone_post: Handle<Image>,
    pub metal_post: Handle<Image>,
    pub mount: Handle<Image>,
    pub glow: Handle<Image>,
    pub shadow: Handle<Image>,
    pub dirt: Handle<Image>,
    pub stain: Handle<Image>,
    pub props: [Handle<Image>; 4],
    pub tower: Handle<Image>,
    pub searchlight: Handle<Image>,
    pub beam: Handle<Image>,
    pub mine: Handle<Image>,
    pub pit: Handle<Image>,
    pub fire_pot: Handle<Image>,
    pub guns: [Handle<Image>; 8],
    pub bullet: Handle<Image>,
    pub burst: Handle<Image>,
    pub shell: Handle<Image>,
    pub grenade: Handle<Image>,
    pub flashes: Handle<Image>,
    pub flame: Handle<Image>,
    pub explosions: [Handle<Image>; 3],
    pub units: [UnitArt; 10],
    pub sounds: [Handle<AudioSource>; 3],
    tracked: Vec<(UntypedHandle, String)>,
}

impl Art {
    pub fn load(server: &AssetServer) -> Self {
        let mut tracked = Vec::new();
        let mut img = |path: String| {
            let handle = server.load::<Image>(path.clone());
            tracked.push((handle.clone().untyped(), path));
            handle
        };
        macro_rules! image {
            ($path:literal) => {
                img($path.to_owned())
            };
        }
        let mut art = Self {
            terrain: image!("art/field.jpg"),
            wall: image!("art/wall.png"),
            stone: image!("art/stone.png"),
            metal: image!("art/metal.png"),
            fence: image!("art/fence.png"),
            post: image!("art/post.png"),
            stone_post: image!("art/stone-post.png"),
            metal_post: image!("art/metal-post.png"),
            mount: image!("art/mount.png"),
            glow: image!("art/glow.png"),
            shadow: image!("art/shadow.png"),
            dirt: image!("art/dirt.png"),
            stain: image!("art/stain.png"),
            props: [
                image!("art/shelter.png"),
                image!("art/sandbags.png"),
                image!("art/crates.png"),
                image!("art/generator.png"),
            ],
            tower: image!("art/tower.png"),
            searchlight: image!("art/searchlight.png"),
            beam: image!("art/beam.png"),
            mine: image!("art/mine.png"),
            pit: image!("art/pit.png"),
            fire_pot: image!("art/fire-pot.png"),
            guns: Gun::ALL.map(|gun| img(format!("weapons/{}.png", gun.spec().image))),
            bullet: image!("weapons/bullet.png"),
            burst: image!("weapons/triple-bullet.png"),
            shell: image!("weapons/shell.png"),
            grenade: image!("weapons/grenade.png"),
            flashes: image!("weapons/flashes.png"),
            flame: image!("weapons/flame.png"),
            explosions: [
                image!("weapons/explosion1.png"),
                image!("weapons/explosion2.png"),
                image!("weapons/explosion3.png"),
            ],
            units: Kind::ALL.map(|kind| {
                let name = kind.spec().image;
                let (frames, fps) = match kind {
                    Kind::Walker => (30, 24.),
                    Kind::Hound => (18, 30.),
                    Kind::Crawler => (18, 13.),
                    Kind::Ogre | Kind::Bear => (18, 15.),
                    Kind::Runner | Kind::Feral => (18, 26.),
                    _ => (18, 18.),
                };
                UnitArt {
                    movement: img(format!("enemies/{name}.png")),
                    actions: img(format!("enemies/{name}-actions.png")),
                    frames,
                    fps,
                }
            }),
            sounds: ["turret", "turret2", "explosion"]
                .map(|name| server.load(format!("audio/{name}.ogg"))),
            tracked: Vec::new(),
        };
        tracked.extend(
            art.sounds
                .iter()
                .zip(["turret", "turret2", "explosion"])
                .map(|(handle, name)| (handle.clone().untyped(), format!("audio/{name}.ogg"))),
        );
        art.tracked = tracked;
        art
    }

    pub fn progress(&self, server: &AssetServer) -> (f32, Option<String>) {
        let mut loaded = 0;
        for (asset, path) in &self.tracked {
            match server.load_state(asset.id()) {
                LoadState::Loaded => loaded += 1,
                LoadState::Failed(error) => {
                    return (
                        loaded as f32 / self.tracked.len() as f32,
                        Some(format!("{path}: {error}")),
                    );
                }
                _ => {}
            }
        }
        (loaded as f32 / self.tracked.len() as f32, None)
    }
}

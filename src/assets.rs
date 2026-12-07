use bevy::{asset::LoadState, prelude::*};
use bevy_kira_audio::AudioSource;

use crate::{
    battle::{Gun, Kind, Research},
    expeditions::Route,
    fort::Site,
};

pub const LOADING_COVERS: &[&str] = &[
    "art/loading.jpg",
    "art/loading/armored-warden.jpg",
    "art/loading/zombie-hounds.jpg",
    "art/loading/riot-husk.jpg",
    "art/loading/reinforced-outpost.jpg",
    "art/loading/workshop.jpg",
    "art/loading/woodland-horde.jpg",
];

#[derive(Resource)]
pub struct Covers {
    pub menu: Handle<Image>,
    pub menu_wordmark: Handle<Image>,
    pub menu_music: Handle<AudioSource>,
    pub night_music: Handle<AudioSource>,
    pub menu_click: Handle<AudioSource>,
}

impl FromWorld for Covers {
    fn from_world(world: &mut World) -> Self {
        let server = world.resource::<AssetServer>();
        Self {
            menu: server.load("art/menu.jpg"),
            menu_wordmark: server.load("art/menu-wordmark.png"),
            menu_music: server.load("audio/menu-music.ogg"),
            night_music: server.load("audio/night-music.ogg"),
            menu_click: server.load("audio/menu-click.ogg"),
        }
    }
}

pub struct UnitArt {
    pub movement: Handle<Image>,
    pub actions: Handle<Image>,
    pub emergence: Option<Handle<Image>>,
}

pub struct InteractiveArt {
    pub idle: Handle<Image>,
    pub lit: Handle<Image>,
}

#[derive(Resource)]
pub struct Art {
    pub terrain: Handle<Image>,
    pub wilderness: Handle<Image>,
    pub clearing: Handle<Image>,
    pub woodland: [Handle<Image>; 4],
    pub apron: Handle<Image>,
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
    pub props: [Handle<Image>; 8],
    pub buildings: [InteractiveArt; Site::ALL.len()],
    pub jeep: InteractiveArt,
    pub gate: Handle<Image>,
    pub expedition_scout: Handle<Image>,
    pub expedition_covers: [Handle<Image>; Route::ALL.len()],
    pub tower: Handle<Image>,
    pub searchlight: Handle<Image>,
    pub beam: Handle<Image>,
    pub mine: Handle<Image>,
    pub pit: Handle<Image>,
    pub fire_pot: Handle<Image>,
    pub trap_fire: Handle<Image>,
    pub guns: [Handle<Image>; 8],
    pub gun_icons: [Handle<Image>; 8],
    pub research_illustrations: [Handle<Image>; Research::ALL.len()],
    pub bullet: Handle<Image>,
    pub burst: Handle<Image>,
    pub shell: Handle<Image>,
    pub mortar_round: Handle<Image>,
    pub flashes: Handle<Image>,
    pub flame: Handle<Image>,
    pub explosions: [Handle<Image>; 3],
    pub units: [UnitArt; Kind::ALL.len()],
    pub guard: Handle<Image>,
    pub enemy_portraits: Handle<Image>,
    pub disturbed_ground: Handle<Image>,
    pub gunshots: [Handle<AudioSource>; Gun::ALL.len()],
    pub explosion: Handle<AudioSource>,
    pub defeat: Handle<AudioSource>,
    pub expedition_jeep: Handle<AudioSource>,
    pub expedition_foot: Handle<AudioSource>,
    tracked: Vec<(UntypedHandle, String)>,
}

impl Art {
    pub fn load(server: &AssetServer) -> Self {
        let mut tracked = Vec::new();
        let mut audio = |path: &str| {
            let handle = server.load::<AudioSource>(path.to_owned());
            tracked.push((handle.clone().untyped(), path.to_owned()));
            handle
        };
        let gunshots = Gun::ALL.map(|gun| {
            audio(match gun {
                Gun::MachineGun => "audio/shot-machine-gun.ogg",
                Gun::Cannon => "audio/shot-cannon.ogg",
                Gun::Rotary => "audio/shot-rotary.ogg",
                Gun::Flamethrower => "audio/shot-flamethrower.ogg",
                Gun::Mortar => "audio/shot-mortar.ogg",
                Gun::Artillery => "audio/shot-artillery.ogg",
                Gun::Missile => "audio/shot-missile.ogg",
                Gun::Flak => "audio/shot-flak.ogg",
            })
        });
        let explosion = audio("audio/explosion.ogg");
        let defeat = audio("audio/defeat.ogg");
        let expedition_jeep = audio("audio/expedition-jeep.ogg");
        let expedition_foot = audio("audio/expedition-foot.ogg");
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
        fn interactive(
            name: &str,
            load: &mut impl FnMut(String) -> Handle<Image>,
        ) -> InteractiveArt {
            InteractiveArt {
                idle: load(format!("art/fort/{name}.png")),
                lit: load(format!("art/fort/{name}-lit.png")),
            }
        }
        let guns = Gun::ALL.map(|gun| img(format!("weapons/{}.png", gun.spec().image)));
        let gun_icons = Gun::ALL.map(|gun| match gun {
            Gun::Rotary | Gun::Artillery | Gun::Missile | Gun::Flak => {
                img(format!("weapons/picker/{}.png", gun.spec().image))
            }
            _ => guns[gun as usize].clone(),
        });
        Self {
            terrain: image!("art/battlefield.png"),
            wilderness: image!("art/wilderness.jpg"),
            clearing: image!("art/woodland/clearing.png"),
            woodland: [
                image!("art/woodland/spruce.png"),
                image!("art/woodland/pine.png"),
                image!("art/woodland/boulder.png"),
                image!("art/woodland/brush.png"),
            ],
            apron: image!("art/apron.png"),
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
                image!("art/sandbags.png"),
                image!("art/crates.png"),
                image!("art/generator.png"),
                image!("art/cistern.png"),
                image!("art/radio.png"),
                image!("art/supply-stack.png"),
                image!("art/medic.png"),
                image!("art/workbench.png"),
            ],
            buildings: Site::ALL.map(|site| interactive(site.asset(), &mut img)),
            jeep: interactive("jeep", &mut img),
            gate: image!("art/fort/gate.png"),
            expedition_scout: image!("art/fort/expedition-scout.png"),
            expedition_covers: Route::ALL.map(|route| match route {
                Route::Scout => image!("art/expeditions/road-scouts.jpg"),
                Route::Convoy => image!("art/expeditions/salvage-convoy.jpg"),
                Route::Recon => image!("art/expeditions/deep-recon.jpg"),
            }),
            tower: image!("art/tower.png"),
            searchlight: image!("art/searchlight.png"),
            beam: image!("art/beam.png"),
            mine: image!("art/mine.png"),
            pit: image!("art/pit.png"),
            fire_pot: image!("art/fire-pot.png"),
            trap_fire: image!("art/trap-fire.png"),
            guns,
            gun_icons,
            research_illustrations: Research::ALL.map(|research| img(research.spec().image.into())),
            bullet: image!("weapons/bullet.png"),
            burst: image!("weapons/triple-bullet.png"),
            shell: image!("weapons/shell.png"),
            mortar_round: image!("art/mortar-round.png"),
            flashes: image!("weapons/flashes.png"),
            flame: image!("weapons/flame.png"),
            explosions: [
                image!("weapons/explosion1.png"),
                image!("weapons/explosion2.png"),
                image!("weapons/explosion3.png"),
            ],
            guard: image!("art/guard.png"),
            units: Kind::ALL.map(|kind| {
                let name = kind.spec().image;
                UnitArt {
                    movement: img(format!("enemies/{name}.png")),
                    actions: img(format!("enemies/{name}-actions.png")),
                    emergence: Kind::GROUND_SPAWNS
                        .contains(&kind)
                        .then(|| img(format!("enemies/{name}-emergence.png"))),
                }
            }),
            enemy_portraits: image!("enemies/portraits.png"),
            disturbed_ground: image!("art/disturbed-ground.png"),
            gunshots,
            explosion,
            defeat,
            expedition_jeep,
            expedition_foot,
            tracked,
        }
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

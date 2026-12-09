use bevy::{
    asset::{LoadState, RenderAssetUsages},
    color::ColorToPacked,
    image::ImageSampler,
    prelude::*,
    render::render_resource::{TextureDimension, TextureFormat},
};
use bevy_kira_audio::AudioSource;

use crate::{
    battle::{Construction, Gun, Kind, Research, TrapKind, WallEquipment},
    expeditions::Route,
    fort::Site,
    hive::Evolution,
};

pub const LOADING_COVERS: &[&str] = &[
    "art/hive/loading-hive-raid.jpg",
    "art/hive/loading-hive-breach.jpg",
    "art/hive/loading-hive-depths.jpg",
];

pub(crate) const BROOD_PORTRAIT_COLUMNS: usize = 4;

#[derive(Resource)]
pub struct Covers {
    pub menu: Handle<Image>,
    pub menu_wordmark: Handle<Image>,
    pub sides: [Handle<Image>; 2],
    pub chambers: Handle<Image>,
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
            sides: ["outpost-splash", "hive-splash"]
                .map(|name| server.load(format!("art/hive/{name}.jpg"))),
            chambers: server.load("art/hive/hive-chambers.jpg"),
            menu_music: server.load("audio/menu-music.ogg"),
            night_music: server.load("audio/night-music.ogg"),
            menu_click: server.load("audio/menu-click.ogg"),
        }
    }
}

pub(crate) fn brood_portraits(atlas: &Image) -> Option<Image> {
    let size = atlas.texture_descriptor.size;
    let linear: [f32; 256] =
        std::array::from_fn(|value| LinearRgba::from(Srgba::gray(value as f32 / 255.)).red);
    // Egui blends premultiplied colors. Filter in linear light so transparent edges stay smooth.
    let pixels = atlas
        .data
        .as_deref()?
        .chunks_exact(4)
        .flat_map(|pixel| {
            let alpha = f32::from(pixel[3]) / 255.;
            [
                linear[usize::from(pixel[0])] * alpha,
                linear[usize::from(pixel[1])] * alpha,
                linear[usize::from(pixel[2])] * alpha,
                alpha,
            ]
        })
        .collect();
    let base = image::Rgba32FImage::from_raw(size.width, size.height, pixels)?;

    // Keep at least 16 texels per cell to limit bleed between portraits.
    let mip_count = (size.width / (BROOD_PORTRAIT_COLUMNS as u32 * 16))
        .max(1)
        .ilog2()
        + 1;
    let mut data = Vec::new();
    let mut append_mip = |mip: &image::Rgba32FImage| {
        data.extend(mip.pixels().flat_map(|pixel| {
            let [r, g, b, a] = pixel.0;
            Srgba::from(LinearRgba::new(r, g, b, a)).to_u8_array()
        }));
    };
    append_mip(&base);
    for level in 1..mip_count {
        let mip = image::imageops::resize(
            &base,
            size.width >> level,
            size.height >> level,
            image::imageops::FilterType::Lanczos3,
        );
        append_mip(&mip);
    }

    let mut portraits = Image::new_uninit(
        size,
        TextureDimension::D2,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    portraits.data = Some(data);
    portraits.texture_descriptor.mip_level_count = mip_count;
    portraits.sampler = ImageSampler::linear();
    Some(portraits)
}

#[derive(Default)]
pub struct UnitArt {
    pub movement: Handle<Image>,
    pub actions: Handle<Image>,
    pub frame_size: u32,
    pub emergence: Option<Handle<Image>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BroodMotion {
    Walk,
    Run,
    Fly,
    Swim,
    Emerge,
    Die,
    Attack,
    Leap,
}

impl BroodMotion {
    const FILES: [&str; 8] = ["walk", "run", "fly", "swim", "emerge", "die", "attack", "leap"];

    pub(crate) const fn frames(self) -> usize {
        match self {
            Self::Emerge => 24,
            _ => 12,
        }
    }
}

pub struct InteractiveArt {
    pub idle: Handle<Image>,
    pub lit: Handle<Image>,
}

#[derive(Clone, Copy)]
pub(crate) enum EngineeringArt {
    Tools,
    Wood,
    Metal,
    Stone,
    Generator,
    Tower,
    Searchlight,
    Mine,
    Stakes,
    Pit,
    Fire,
    Shock,
    RepairWall,
    ReinforceWall,
    MetalWall,
    StoneWall,
    OuterFence,
    WaterMoat,
    MetalBarrier,
}

impl EngineeringArt {
    pub(crate) const COUNT: usize = Self::MetalBarrier as usize + 1;
    pub(crate) const ALL: [Self; Self::COUNT] = [
        Self::Tools,
        Self::Wood,
        Self::Metal,
        Self::Stone,
        Self::Generator,
        Self::Tower,
        Self::Searchlight,
        Self::Mine,
        Self::Stakes,
        Self::Pit,
        Self::Fire,
        Self::Shock,
        Self::RepairWall,
        Self::ReinforceWall,
        Self::MetalWall,
        Self::StoneWall,
        Self::OuterFence,
        Self::WaterMoat,
        Self::MetalBarrier,
    ];

    pub(crate) fn image(self, art: &Art) -> &Handle<Image> {
        match self {
            Self::Tools => &art.props[6],
            Self::Wood => &art.wall,
            Self::Stakes => &art.stakes,
            Self::MetalBarrier => &art.metal_barrier,
            Self::Metal => &art.metal,
            Self::Stone => &art.stone,
            Self::Generator => &art.props[2],
            Self::Tower => &art.tower,
            Self::Searchlight => &art.searchlight,
            Self::Mine => &art.mine,
            Self::Pit => &art.pit,
            Self::Fire => &art.fire_pot,
            Self::Shock => &art.shock_trap,
            Self::RepairWall => &art.perimeter_cards[0],
            Self::ReinforceWall => &art.perimeter_cards[1],
            Self::MetalWall => &art.perimeter_cards[2],
            Self::StoneWall => &art.perimeter_cards[3],
            Self::OuterFence => &art.perimeter_cards[4],
            Self::WaterMoat => &art.perimeter_cards[5],
        }
    }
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
    perimeter_cards: [Handle<Image>; 6],
    pub post: Handle<Image>,
    pub stone_post: Handle<Image>,
    pub metal_post: Handle<Image>,
    pub stone_corner: Handle<Image>,
    pub metal_corner: Handle<Image>,
    pub corner_lamp: Handle<Image>,
    pub mount: Handle<Image>,
    pub glow: Handle<Image>,
    pub shadow: Handle<Image>,
    pub water_ripple: Handle<Image>,
    pub dirt: Handle<Image>,
    pub moat: Handle<Image>,
    pub moat_bridge: Handle<Image>,
    pub stain: Handle<Image>,
    pub props: [Handle<Image>; 7],
    pub buildings: [InteractiveArt; Site::ALL.len()],
    pub broadcast_antenna: Handle<Image>,
    pub jeep: InteractiveArt,
    pub gate: Handle<Image>,
    pub expedition_scout: Handle<Image>,
    pub expedition_covers: [Handle<Image>; Route::ALL.len()],
    pub tower: Handle<Image>,
    pub searchlight: Handle<Image>,
    pub searchlight_overhead: Handle<Image>,
    pub beam: Handle<Image>,
    pub mine: Handle<Image>,
    pub stakes: Handle<Image>,
    pub metal_barrier: Handle<Image>,
    pub pit: Handle<Image>,
    pub fire_pot: Handle<Image>,
    pub shock_trap: Handle<Image>,
    pub trap_fire: Handle<Image>,
    pub guns: [Handle<Image>; 8],
    pub research_illustrations: [Option<Handle<Image>>; Research::ALL.len()],
    pub(crate) evolution_illustrations: Option<[Handle<Image>; Evolution::ALL.len()]>,
    pub bullet: Handle<Image>,
    pub burst: Handle<Image>,
    pub shell: Handle<Image>,
    pub mortar_round: Handle<Image>,
    pub salvo_rocket: Handle<Image>,
    pub flashes: Handle<Image>,
    pub explosions: [Handle<Image>; 2],
    pub shock_burst: Handle<Image>,
    pub units: [UnitArt; Kind::ALL.len()],
    /// One cel per enemy kind, in atlas order.
    pub corpses: Handle<Image>,
    pub guard: Handle<Image>,
    pub shelter_roles: Handle<Image>,
    pub bazooka_guard: Handle<Image>,
    pub rifle_marine: Handle<Image>,
    pub bazooka_marine: Handle<Image>,
    pub enemy_portraits: Handle<Image>,
    pub brood: Handle<Image>,
    pub(crate) brood_motions: [Handle<Image>; BroodMotion::FILES.len()],
    pub disturbed_ground: Handle<Image>,
    pub gunshots: [Handle<AudioSource>; Gun::ALL.len()],
    pub explosion: Handle<AudioSource>,
    pub defeat: Handle<AudioSource>,
    pub dusk_cue: Handle<AudioSource>,
    pub dawn_cue: Handle<AudioSource>,
    pub expedition_jeep: Handle<AudioSource>,
    pub expedition_foot: Handle<AudioSource>,
    pub expedition_return: Handle<AudioSource>,
    pub resupply_ammo: Handle<AudioSource>,
    pub resupply_fuel: Handle<AudioSource>,
    pub construction: ConstructionSounds,
    tracked: Vec<(UntypedHandle, String)>,
}

pub(crate) struct ConstructionSounds {
    weapon: Handle<AudioSource>,
    weapon_upgrade: Handle<AudioSource>,
    wall: Handle<AudioSource>,
    fence: Handle<AudioSource>,
    fence_wiring: Handle<AudioSource>,
    moat: Handle<AudioSource>,
    watchtower: Handle<AudioSource>,
    searchlight: Handle<AudioSource>,
    mine: Handle<AudioSource>,
    pit: Handle<AudioSource>,
    fire_trap: Handle<AudioSource>,
    stakes: Handle<AudioSource>,
    shock_trap: Handle<AudioSource>,
    metal_barrier: Handle<AudioSource>,
}

impl ConstructionSounds {
    fn load(mut audio: impl FnMut(&str) -> Handle<AudioSource>) -> Self {
        Self {
            weapon: audio("audio/build-weapon.ogg"),
            weapon_upgrade: audio("audio/upgrade-weapon.ogg"),
            wall: audio("audio/build-wall.ogg"),
            fence: audio("audio/build-fence.ogg"),
            fence_wiring: audio("audio/build-fence-wiring.ogg"),
            moat: audio("audio/build-moat.ogg"),
            watchtower: audio("audio/build-watchtower.ogg"),
            searchlight: audio("audio/build-searchlight.ogg"),
            mine: audio("audio/build-mine.ogg"),
            pit: audio("audio/build-pit.ogg"),
            fire_trap: audio("audio/build-fire-trap.ogg"),
            stakes: audio("audio/build-stakes.ogg"),
            shock_trap: audio("audio/build-shock-trap.ogg"),
            metal_barrier: audio("audio/build-metal-barrier.ogg"),
        }
    }

    pub(crate) fn source(&self, construction: Construction) -> &Handle<AudioSource> {
        match construction {
            Construction::Weapon => &self.weapon,
            Construction::WeaponUpgrade => &self.weapon_upgrade,
            Construction::Wall => &self.wall,
            Construction::Fence => &self.fence,
            Construction::FenceWiring => &self.fence_wiring,
            Construction::Moat => &self.moat,
            Construction::WallEquipment(WallEquipment::Watchtower) => &self.watchtower,
            Construction::WallEquipment(WallEquipment::Searchlight) => &self.searchlight,
            Construction::Trap(TrapKind::Mine) => &self.mine,
            Construction::Trap(TrapKind::Pit) => &self.pit,
            Construction::Trap(TrapKind::Fire) => &self.fire_trap,
            Construction::Trap(TrapKind::Stakes) => &self.stakes,
            Construction::Trap(TrapKind::Shock) => &self.shock_trap,
            Construction::Trap(TrapKind::MetalBarrier) => &self.metal_barrier,
        }
    }
}

impl Art {
    pub fn load(server: &AssetServer, legacy: bool) -> Self {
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
                Gun::Turret => "audio/shot-rotary.ogg",
                Gun::Flamethrower => "audio/shot-flamethrower.ogg",
                Gun::Mortar => "audio/shot-mortar.ogg",
                Gun::Artillery => "audio/shot-artillery.ogg",
                Gun::Missile => "audio/shot-missile.ogg",
                Gun::HeavyMachineGun => "audio/shot-flak.ogg",
            })
        });
        let explosion = audio("audio/explosion.ogg");
        let defeat = audio("audio/defeat.ogg");
        let dusk_cue = audio("audio/dusk-cue.ogg");
        let dawn_cue = audio("audio/dawn-cue.ogg");
        let expedition_jeep = audio("audio/expedition-jeep.ogg");
        let expedition_foot = audio("audio/expedition-foot.ogg");
        let expedition_return = audio("audio/expedition-return.ogg");
        let resupply_ammo = audio("audio/resupply-ammo.ogg");
        let resupply_fuel = audio("audio/resupply-fuel.ogg");
        let construction = ConstructionSounds::load(audio);
        let mut img = |path: String| {
            #[cfg(target_arch = "wasm32")]
            let handle = {
                // The browser only needs GPU copies of the large battlefield textures and sprite sheets.
                let render_only = matches!(
                    path.as_str(),
                    "art/battlefield.png" | "art/wilderness.jpg" | "art/woodland/clearing.png"
                ) || path.starts_with("weapons/explosion")
                    || (path.starts_with("enemies/") && path != "enemies/portraits.png")
                    || (path.starts_with("art/hive/brood-") && path != "art/hive/brood-portraits.png");
                server
                    .load_builder()
                    .with_settings(move |settings: &mut bevy::image::ImageLoaderSettings| {
                        if render_only {
                            settings.asset_usage = bevy::asset::RenderAssetUsages::RENDER_WORLD;
                        }
                    })
                    .load::<Image>(path.clone())
            };
            #[cfg(not(target_arch = "wasm32"))]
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
        let research_illustrations = Research::ALL.map(|research| {
            research
                .available_in_workshop()
                .then(|| img(research.spec().image.into()))
        });
        let evolution_illustrations = (!legacy).then(|| {
            Evolution::ALL.map(|project| img(format!("art/hive/evolution/{}.jpg", project.spec().image)))
        });
        let broadcast_antenna = research_illustrations[Research::BroadcastAntenna as usize]
            .clone()
            .expect("Broadcast antenna has a research illustration");
        let metal_barrier = research_illustrations[Research::MetalBarriers as usize]
            .clone()
            .expect("Metal barriers have a research illustration");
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
            perimeter_cards: [
                image!("art/engineering/repair-wall.jpg"),
                image!("art/engineering/reinforce-wall.jpg"),
                image!("art/engineering/metal-wall.jpg"),
                image!("art/engineering/stone-wall.jpg"),
                image!("art/engineering/fence.jpg"),
                image!("art/engineering/moat.jpg"),
            ],
            post: image!("art/post.png"),
            stone_post: image!("art/stone-post.png"),
            metal_post: image!("art/metal-post.png"),
            stone_corner: image!("art/stone-corner.png"),
            metal_corner: image!("art/metal-corner.png"),
            corner_lamp: image!("art/corner-lamp.png"),
            mount: image!("art/mount.png"),
            glow: image!("art/glow.png"),
            shadow: image!("art/shadow.png"),
            water_ripple: image!("art/water-ripple.png"),
            dirt: image!("art/dirt.png"),
            moat: image!("art/moat.png"),
            moat_bridge: image!("art/moat-bridge.png"),
            stain: image!("art/stain.png"),
            props: [
                image!("art/sandbags.png"),
                image!("art/crates.png"),
                image!("art/generator.png"),
                image!("art/cistern.png"),
                image!("art/radio.png"),
                image!("art/supply-stack.png"),
                image!("art/workbench.png"),
            ],
            buildings: Site::ALL.map(|site| interactive(site.asset(), &mut img)),
            broadcast_antenna,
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
            searchlight_overhead: image!("art/searchlight-overhead.png"),
            beam: image!("art/beam.png"),
            mine: image!("art/mine.png"),
            stakes: image!("art/wooden-stakes.png"),
            metal_barrier,
            pit: image!("art/pit.png"),
            fire_pot: image!("art/fire-pot.png"),
            shock_trap: image!("art/shock-trap.png"),
            trap_fire: image!("art/trap-fire.png"),
            guns,
            research_illustrations,
            evolution_illustrations,
            bullet: image!("weapons/bullet.png"),
            burst: image!("weapons/triple-bullet.png"),
            shell: image!("weapons/shell.png"),
            mortar_round: image!("art/mortar-round.png"),
            salvo_rocket: image!("weapons/salvo-rocket.png"),
            flashes: image!("weapons/flashes.png"),
            explosions: [
                image!("weapons/explosion1.png"),
                image!("weapons/explosion2.png"),
            ],
            shock_burst: image!("weapons/explosion3.png"),
            guard: image!("art/soldier-patrol.png"),
            shelter_roles: image!("art/shelter-roles.jpg"),
            bazooka_guard: image!("art/guard-bazooka.png"),
            rifle_marine: image!("art/marine-rifle.png"),
            bazooka_marine: image!("art/marine-bazooka.png"),
            units: std::array::from_fn(|index| {
                if !legacy {
                    return UnitArt::default();
                }
                let kind = Kind::ALL[index];
                let name = kind.spec().image;
                let active = if kind == Kind::Bear {
                    "bear-infected"
                } else {
                    name
                };
                let movement = if kind == Kind::Screamer {
                    "screamer-run"
                } else {
                    active
                };
                UnitArt {
                    movement: img(format!("enemies/{movement}.png")),
                    actions: img(format!("enemies/{active}-actions.png")),
                    frame_size: if index < Kind::Bonecrusher as usize {
                        256
                    } else {
                        160
                    },
                    emergence: Kind::GROUND_SPAWNS
                        .contains(&kind)
                        .then(|| img(format!("enemies/{name}-emergence.png"))),
                }
            }),
            corpses: if legacy {
                image!("enemies/corpses.png")
            } else {
                default()
            },
            enemy_portraits: if legacy {
                image!("enemies/portraits.png")
            } else {
                default()
            },
            brood: image!("art/hive/brood-portraits.png"),
            brood_motions: BroodMotion::FILES.map(|motion| img(format!("art/hive/brood-{motion}.png"))),
            disturbed_ground: image!("art/disturbed-ground.png"),
            gunshots,
            explosion,
            defeat,
            dusk_cue,
            dawn_cue,
            expedition_jeep,
            expedition_foot,
            expedition_return,
            resupply_ammo,
            resupply_fuel,
            construction,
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

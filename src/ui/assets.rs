use bevy::{
    asset::{LoadState, RenderAssetUsages},
    color::ColorToPacked,
    image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use bevy_kira_audio::AudioSource;

use crate::{
    combat::{Construction, EnemyMovement, FenceTier, Gun, Kind, Material, TrapKind},
    hive::{
        Evolution, ScavengeRoute, Side, WorkerRole,
        animation::{BroodMotion, ColonySheet},
    },
    outposts::{expeditions::Route, fort::Site, research::Research},
    utils::paths::image_path,
};

pub(super) const LOADING_COVERS: [[&str; 6]; Side::ALL.len()] = [
    [
        "art/hive/loading-hive-treeline.jpg",
        "art/hive/loading-outpost-moat.jpg",
        "art/hive/loading-outpost-watchtower.jpg",
        "art/hive/loading-hive-breach.jpg",
        "art/hive/loading-outpost-salvage-road.jpg",
        "art/hive/loading-outpost-radio-relay.jpg",
    ],
    [
        "art/hive/loading-hive-nursery.jpg",
        "art/hive/loading-hive-gathering.jpg",
        "art/hive/loading-hive-ravine.jpg",
        "art/hive/loading-hive-raid.jpg",
        "art/hive/loading-hive-palisade-assault.jpg",
        "art/hive/loading-hive-molting-roots.jpg",
    ],
];

pub(crate) const BROOD_PORTRAIT_COLUMNS: usize = 4;

// Ground brood in the order rendered by scripts/assets/colony_brood.rs.
pub(crate) const COLONY_BROOD_KINDS: [Kind; 14] = [
    Kind::WoodAnt,
    Kind::SandSpider,
    Kind::DustMite,
    Kind::NeedleThrips,
    Kind::MossWeevil,
    Kind::StagBeetle,
    Kind::VenomTick,
    Kind::SpringCricket,
    Kind::RootGrub,
    Kind::RedScorpion,
    Kind::BroodSpider,
    Kind::RhinoBeetle,
    Kind::Bombardier,
    Kind::CrownTarantula,
];

pub(crate) const HIVE_COLONY_ART: [&str; 4] = [
    "hive-colony-starter",
    "hive-colony",
    "hive-colony-expanded",
    // The mature colony shares the expanded backdrop and adds more roaming brood and workers.
    "hive-colony-expanded",
];
const WOODLAND_DETAIL: &str = "art/woodland/woodland-detail.png";
const WOODLAND_GROUND: &str = "art/woodland/woodland-ground.png";
const WOODLAND_GROVES: &str = "art/woodland/woodland-groves.png";

#[derive(Resource)]
pub struct Covers {
    pub menu: Handle<Image>,
    pub menu_wordmark: Handle<Image>,
    pub sides: [Handle<Image>; 2],
    pub chambers: [Handle<Image>; HIVE_COLONY_ART.len()],
    pub hive_cave_sides: Handle<Image>,
    pub hive_culture_chamber: Handle<Image>,
    pub hive_queen: Handle<Image>,
    pub hive_egg: Handle<Image>,
    pub hive_worker: Handle<Image>,
    pub hive_brood: Handle<Image>,
    pub hive_heavy: Handle<Image>,
    pub result_art: [Handle<Image>; Side::ALL.len()],
    pub result_wordmarks: [Handle<Image>; Side::ALL.len()],
    pub menu_music: Handle<AudioSource>,
    pub night_music: Handle<AudioSource>,
    pub menu_click: Handle<AudioSource>,
    pub save_success: Handle<AudioSource>,
    #[cfg(not(target_arch = "wasm32"))]
    pub connection_warning: Handle<AudioSource>,
    pub side_hover: [Handle<AudioSource>; 2],
}

impl FromWorld for Covers {
    fn from_world(world: &mut World) -> Self {
        let server = world.resource::<AssetServer>();
        let brood_sheet = |sheet: ColonySheet| {
            server
                .load_builder()
                .with_settings(|settings: &mut bevy::image::ImageLoaderSettings| {
                    settings.asset_usage = RenderAssetUsages::MAIN_WORLD;
                })
                .load(image_path(format!("art/hive/{}", sheet.name)))
        };
        Self {
            menu: server.load(image_path("art/menu.jpg")),
            menu_wordmark: server.load(image_path("art/menu-wordmark.png")),
            sides: ["outpost-splash", "hive-splash"]
                .map(|name| server.load(image_path(format!("art/hive/{name}.jpg")))),
            chambers: HIVE_COLONY_ART
                .map(|name| server.load(image_path(format!("art/hive/{name}.jpg")))),
            hive_cave_sides: server.load(image_path("art/hive/colony-cave-sides.jpg")),
            hive_culture_chamber: server
                .load(image_path("art/hive/colony-culture-chamber-floor.jpg")),
            hive_queen: server.load(image_path("art/hive/colony-queen.png")),
            hive_egg: server.load(image_path("art/hive/colony-egg.png")),
            hive_worker: server.load(image_path("art/hive/colony-wood-ant-walk.png")),
            hive_brood: brood_sheet(ColonySheet::REGULAR),
            hive_heavy: brood_sheet(ColonySheet::HEAVY),
            result_art: ["art/outpost-defeat.jpg", "art/hive-victory.jpg"]
                .map(|path| server.load(image_path(path))),
            result_wordmarks: ["art/defeat-wordmark.png", "art/victory-wordmark.png"]
                .map(|path| server.load(image_path(path))),
            menu_music: server.load("audio/menu-music.ogg"),
            night_music: server.load("audio/night-music.ogg"),
            menu_click: server.load("audio/menu-click.ogg"),
            save_success: server.load("audio/save-success.ogg"),
            #[cfg(not(target_arch = "wasm32"))]
            connection_warning: server.load("audio/dusk-cue.ogg"),
            side_hover: ["outpost-hover", "hive-hover"]
                .map(|name| server.load(format!("audio/{name}.ogg"))),
        }
    }
}

impl Covers {
    fn colony_images(&self) -> impl Iterator<Item = &Handle<Image>> {
        self.chambers.iter().chain([
            &self.hive_cave_sides,
            &self.hive_culture_chamber,
            &self.hive_queen,
            &self.hive_egg,
            &self.hive_worker,
            &self.hive_brood,
            &self.hive_heavy,
        ])
    }
}

pub(crate) fn brood_portraits(atlas: &Image) -> Option<Image> {
    // Keep at least 16 texels per cell to limit bleed between portraits.
    let mip_count = (atlas.width() / (BROOD_PORTRAIT_COLUMNS as u32 * 16))
        .max(1)
        .ilog2()
        + 1;
    mipmapped_egui_image(atlas, mip_count, 0.)
}

pub(super) fn scavenger_cover(source: &Image) -> Option<Image> {
    let mip_count = source.width().max(source.height()).ilog2() + 1;
    mipmapped_egui_image(source, mip_count, 0.5)
}

fn mipmapped_egui_image(source: &Image, mip_count: u32, mip_sharpening: f32) -> Option<Image> {
    let size = source.texture_descriptor.size;
    let linear: [f32; 256] =
        std::array::from_fn(|value| LinearRgba::from(Srgba::gray(value as f32 / 255.)).red);
    // Egui blends premultiplied colors. Filter in linear light so transparent edges stay smooth.
    let (rgba, _) = source.data.as_deref()?.as_chunks::<4>();
    let pixels = rgba
        .iter()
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

    let mut data = Vec::new();
    let mut append_mip = |mip: &image::Rgba32FImage| {
        data.extend(mip.pixels().flat_map(|pixel| {
            let [r, g, b, a] = pixel.0;
            Srgba::from(LinearRgba::new(r, g, b, a)).to_u8_array()
        }));
    };
    append_mip(&base);
    for level in 1..mip_count {
        let mut mip = image::imageops::resize(
            &base,
            (size.width >> level).max(1),
            (size.height >> level).max(1),
            image::imageops::FilterType::Lanczos3,
        );
        if mip_sharpening > 0. {
            // Offset the softening from blending between mip levels.
            let blurred = image::imageops::blur(&mip, 0.75);
            for (pixel, blurred) in mip.pixels_mut().zip(blurred.pixels()) {
                for (channel, blurred) in pixel.0[..3].iter_mut().zip(blurred.0) {
                    *channel += mip_sharpening * (*channel - blurred);
                }
            }
        }
        append_mip(&mip);
    }

    let mut texture = Image::new_uninit(
        size,
        TextureDimension::D2,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    texture.data = Some(data);
    texture.texture_descriptor.mip_level_count = mip_count;
    texture.sampler = ImageSampler::linear();
    Some(texture)
}

// Egui's renderer expects premultiplied alpha.
pub(crate) fn hive_sprite(source: &Image) -> Option<Image> {
    let pixels = premultiply_sprite(source.data.as_deref()?);
    Some(egui_sprite(source.texture_descriptor.size, pixels))
}

fn premultiply_sprite(data: &[u8]) -> Vec<u8> {
    let linear: [f32; 256] =
        std::array::from_fn(|value| LinearRgba::from(Srgba::gray(value as f32 / 255.)).red);
    let (pixels, _) = data.as_chunks::<4>();
    pixels
        .iter()
        .flat_map(|pixel| {
            // Most colony atlas pixels are either transparent padding or fully opaque.
            match pixel[3] {
                0 => return [0; 4],
                255 => return *pixel,
                _ => {}
            }
            let alpha = f32::from(pixel[3]) / 255.;
            let [r, g, b] =
                [pixel[0], pixel[1], pixel[2]].map(|channel| linear[usize::from(channel)] * alpha);
            Srgba::from(LinearRgba::new(r, g, b, alpha)).to_u8_array()
        })
        .collect()
}

fn egui_sprite(size: Extent3d, pixels: Vec<u8>) -> Image {
    let mut sprite = Image::new(
        size,
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    sprite.sampler = ImageSampler::linear();
    sprite
}

pub struct InteractiveArt {
    pub idle: Handle<Image>,
    pub lit: Handle<Image>,
}

#[derive(Clone, Copy)]
pub(crate) enum EngineeringArt {
    Wood,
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
    TallFence,
    ReinforcedFence,
    WaterMoat,
    MetalBarrier,
    Gate,
    StoneBarrier,
    SonicSpeaker,
}

impl From<TrapKind> for EngineeringArt {
    fn from(kind: TrapKind) -> Self {
        match kind {
            TrapKind::Mine => Self::Mine,
            TrapKind::Stakes => Self::Stakes,
            TrapKind::MetalBarrier => Self::MetalBarrier,
            TrapKind::StoneBarrier => Self::StoneBarrier,
            TrapKind::Pit => Self::Pit,
            TrapKind::Fire => Self::Fire,
            TrapKind::Shock => Self::Shock,
        }
    }
}

impl From<FenceTier> for EngineeringArt {
    fn from(tier: FenceTier) -> Self {
        match tier {
            FenceTier::Simple => Self::OuterFence,
            FenceTier::Tall => Self::TallFence,
            FenceTier::Reinforced => Self::ReinforcedFence,
        }
    }
}

impl EngineeringArt {
    pub(crate) const COUNT: usize = Self::SonicSpeaker as usize + 1;
    pub(crate) const ALL: [Self; Self::COUNT] = [
        Self::Wood,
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
        Self::TallFence,
        Self::ReinforcedFence,
        Self::WaterMoat,
        Self::MetalBarrier,
        Self::Gate,
        Self::StoneBarrier,
        Self::SonicSpeaker,
    ];

    pub(crate) fn image(self, art: &Art) -> &Handle<Image> {
        match self {
            Self::Wood => &art.wall,
            Self::Stakes => &art.stakes,
            Self::MetalBarrier => &art.metal_barrier,
            Self::StoneBarrier => &art.stone_barrier,
            Self::Generator => &art.props[2],
            Self::Tower => &art.tower,
            Self::Searchlight => &art.searchlight,
            Self::SonicSpeaker => &art.sonic_speaker,
            Self::Mine => &art.mine,
            Self::Pit => &art.pit,
            Self::Fire => &art.fire_pot,
            Self::Shock => &art.shock_trap,
            Self::RepairWall => &art.perimeter_cards[0],
            Self::ReinforceWall => &art.perimeter_cards[1],
            Self::MetalWall => &art.perimeter_cards[2],
            Self::StoneWall => &art.perimeter_cards[3],
            Self::OuterFence => &art.perimeter_cards[4],
            Self::TallFence => &art.perimeter_cards[5],
            Self::ReinforcedFence => &art.perimeter_cards[6],
            Self::WaterMoat => &art.perimeter_cards[7],
            Self::Gate => &art.gate,
        }
    }
}

#[derive(Resource)]
pub struct Art {
    pub woodland_ground: Handle<Image>,
    pub woodland_groves: Handle<Image>,
    pub landmark_terrain: Handle<Image>,
    pub woodland_detail: Handle<Image>,
    pub clearing_gravel: Handle<Image>,
    pub woodland: [Handle<Image>; 2],
    pub apron: Handle<Image>,
    pub wall: Handle<Image>,
    pub stone: Handle<Image>,
    pub metal: Handle<Image>,
    pub fence: Handle<Image>,
    perimeter_cards: [Handle<Image>; 8],
    pub post: Handle<Image>,
    pub stone_post: Handle<Image>,
    pub metal_post: Handle<Image>,
    pub stone_corner: Handle<Image>,
    pub metal_corner: Handle<Image>,
    pub corner_lamp: Handle<Image>,
    pub mount: Handle<Image>,
    pub mount_add: Handle<Image>,
    pub glow: Handle<Image>,
    pub shadow: Handle<Image>,
    pub water_ripple: Handle<Image>,
    pub dirt: Handle<Image>,
    pub moat: Handle<Image>,
    pub moat_bridge: Handle<Image>,
    pub props: [Handle<Image>; 7],
    pub buildings: [InteractiveArt; Site::ALL.len()],
    pub broadcast_antenna: Handle<Image>,
    pub jeep: InteractiveArt,
    pub gate: Handle<Image>,
    pub expedition_scout: Handle<Image>,
    pub expedition_covers: [Handle<Image>; Route::ALL.len()],
    pub tower: Handle<Image>,
    pub metal_tower: Handle<Image>,
    pub stone_tower: Handle<Image>,
    pub searchlight: Handle<Image>,
    pub searchlight_overhead: Handle<Image>,
    pub sonic_speaker: Handle<Image>,
    pub sonic_speaker_overhead: Handle<Image>,
    pub sonic_wave: Handle<Image>,
    pub beam: Handle<Image>,
    pub mine: Handle<Image>,
    pub stakes: Handle<Image>,
    pub metal_barrier: Handle<Image>,
    stone_barrier: Handle<Image>,
    pub pit: Handle<Image>,
    pub fire_pot: Handle<Image>,
    pub shock_trap: Handle<Image>,
    pub trap_fire: Handle<Image>,
    pub guns: [Handle<Image>; 8],
    pub(super) mounted_guns: [Option<MountedGunArt>; Gun::ALL.len()],
    pub research_illustrations: [Option<Handle<Image>>; Research::ALL.len()],
    pub(crate) evolution_illustrations: Option<[Handle<Image>; Evolution::ALL.len()]>,
    pub(crate) hive_worker_portraits: Option<[Handle<Image>; WorkerRole::ALL.len()]>,
    pub(crate) scavenger_illustrations: Option<[Handle<Image>; ScavengeRoute::ALL.len()]>,
    pub bullet: Handle<Image>,
    pub burst: Handle<Image>,
    pub shell: Handle<Image>,
    pub mortar_round: Handle<Image>,
    pub salvo_rocket: Handle<Image>,
    pub flashes: Handle<Image>,
    pub explosions: [Handle<Image>; 2],
    pub shock_burst: Handle<Image>,
    pub guard: Handle<Image>,
    pub knife_infantry: Handle<Image>,
    pub shelter_roles: Handle<Image>,
    pub infantry_portraits: Handle<Image>,
    pub knife_portraits: Handle<Image>,
    pub bazooka_guard: Handle<Image>,
    pub rifle_marine: Handle<Image>,
    pub bazooka_marine: Handle<Image>,
    /// One cel per enemy kind, in atlas order.
    pub brood: Handle<Image>,
    pub(crate) brood_motions: [Handle<Image>; BroodMotion::ALL.len()],
    pub(crate) bastion_plates: Handle<Image>,
    pub disturbed_ground: Handle<Image>,
    pub emergence_clods: Handle<Image>,
    pub gunshots: [Handle<AudioSource>; Gun::ALL.len()],
    pub explosion: Handle<AudioSource>,
    pub(crate) brood_sounds: BroodSounds,
    pub result_cues: [Handle<AudioSource>; Side::ALL.len()],
    pub dusk_cue: Handle<AudioSource>,
    pub dawn_cue: Handle<AudioSource>,
    pub door_open: Handle<AudioSource>,
    pub door_close: Handle<AudioSource>,
    pub mission_dispatch: [Handle<AudioSource>; Side::ALL.len()],
    pub expedition_jeep: Handle<AudioSource>,
    pub expedition_foot: Handle<AudioSource>,
    pub expedition_return: Handle<AudioSource>,
    pub resupply_ammo: Handle<AudioSource>,
    pub resupply_fuel: Handle<AudioSource>,
    pub sale: Handle<AudioSource>,
    pub construction: ConstructionSounds,
    tracked: Vec<(UntypedHandle, String)>,
}

pub(super) struct MountedGunArt {
    pub top: Handle<Image>,
    pub base: Handle<Image>,
}

pub(crate) struct BroodSounds {
    pub emerge: Handle<AudioSource>,
    movement: [Handle<AudioSource>; 3],
    wall: [Handle<AudioSource>; 3],
    acid: Handle<AudioSource>,
}

impl BroodSounds {
    fn load(mut audio: impl FnMut(&str) -> Handle<AudioSource>) -> Self {
        Self {
            emerge: audio("audio/brood-emerge.ogg"),
            movement: ["scuttle", "wings", "splash"]
                .map(|name| audio(&format!("audio/brood-{name}.ogg"))),
            wall: ["wood", "stone", "metal"]
                .map(|name| audio(&format!("audio/brood-hit-{name}.ogg"))),
            acid: audio("audio/brood-hit-acid.ogg"),
        }
    }

    pub(crate) fn movement(&self, movement: EnemyMovement) -> &Handle<AudioSource> {
        &self.movement[movement as usize]
    }

    pub(crate) fn wall_impact(&self, material: Material, acid: bool) -> &Handle<AudioSource> {
        if acid {
            &self.acid
        } else {
            &self.wall[material as usize]
        }
    }
}

pub(crate) struct ConstructionSounds {
    weapon: Handle<AudioSource>,
    weapon_upgrade: Handle<AudioSource>,
    wall: Handle<AudioSource>,
    fence: Handle<AudioSource>,
    fence_wiring: Handle<AudioSource>,
    moat: Handle<AudioSource>,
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
            Construction::Weapon | Construction::WallEquipment(_) => &self.weapon,
            Construction::WeaponUpgrade => &self.weapon_upgrade,
            Construction::Wall => &self.wall,
            Construction::Fence => &self.fence,
            Construction::FenceWiring => &self.fence_wiring,
            Construction::Moat => &self.moat,
            Construction::Trap(TrapKind::Mine) => &self.mine,
            Construction::Trap(TrapKind::Pit) => &self.pit,
            Construction::Trap(TrapKind::Fire) => &self.fire_trap,
            Construction::Trap(TrapKind::Stakes) => &self.stakes,
            Construction::Trap(TrapKind::Shock) => &self.shock_trap,
            Construction::Trap(TrapKind::MetalBarrier) => &self.metal_barrier,
            Construction::Trap(TrapKind::StoneBarrier) => &self.wall,
        }
    }
}

impl Art {
    pub fn load(server: &AssetServer, hive_ui: bool) -> Self {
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
        let brood_sounds = BroodSounds::load(&mut audio);
        let result_cues = ["audio/defeat.ogg", "audio/victory.ogg"].map(&mut audio);
        let dusk_cue = audio("audio/dusk-cue.ogg");
        let dawn_cue = audio("audio/dawn-cue.ogg");
        let door_open = audio("audio/door-open.ogg");
        let door_close = audio("audio/door-close.ogg");
        let mission_dispatch = [
            "audio/expedition-dispatch.ogg",
            "audio/scavenger-dispatch.ogg",
        ]
        .map(&mut audio);
        let expedition_jeep = audio("audio/expedition-jeep.ogg");
        let expedition_foot = audio("audio/expedition-foot.ogg");
        let expedition_return = audio("audio/expedition-return.ogg");
        let resupply_ammo = audio("audio/resupply-ammo.ogg");
        let resupply_fuel = audio("audio/resupply-fuel.ogg");
        let sale = audio("audio/sale.ogg");
        let construction = ConstructionSounds::load(audio);
        let mut img = |path: String| {
            let handle = {
                let tiled = matches!(
                    path.as_str(),
                    WOODLAND_DETAIL | WOODLAND_GROUND | WOODLAND_GROVES
                );
                let render_only = path == "art/disturbed-ground.png"
                    || (path.starts_with("art/hive/brood-")
                        && path != "art/hive/brood-portraits.png");
                let scavenger = path.starts_with("art/hive/scavenging/");
                #[cfg(target_arch = "wasm32")]
                let render_only = render_only
                    || tiled
                    || matches!(
                        path.as_str(),
                        "art/battlefield.png" | "art/woodland/clearing.png"
                    )
                    || path.starts_with("weapons/explosion");
                server
                    .load_builder()
                    .with_settings(move |settings: &mut bevy::image::ImageLoaderSettings| {
                        if render_only {
                            settings.asset_usage = bevy::asset::RenderAssetUsages::RENDER_WORLD;
                        } else if scavenger {
                            settings.asset_usage = RenderAssetUsages::MAIN_WORLD;
                        }
                        if tiled {
                            settings.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                                address_mode_u: ImageAddressMode::Repeat,
                                address_mode_v: ImageAddressMode::Repeat,
                                ..ImageSamplerDescriptor::linear()
                            });
                        }
                    })
                    .load::<Image>(image_path(&path))
            };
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
        let mounted_guns = Gun::ALL.map(|gun| match gun {
            Gun::MachineGun | Gun::Flamethrower | Gun::Mortar => {
                let name = gun.spec().image;
                Some(MountedGunArt {
                    top: img(format!("weapons/{name}-top.png")),
                    base: img(format!("weapons/{name}-feet.png")),
                })
            }
            Gun::Artillery | Gun::HeavyMachineGun | Gun::Missile => Some(MountedGunArt {
                top: guns[gun as usize].clone(),
                base: img(format!("weapons/{}-base.png", gun.spec().image)),
            }),
            _ => None,
        });
        let research_illustrations = Research::ALL.map(|research| {
            research
                .available_in_workshop()
                .then(|| img(research.spec().image.into()))
        });
        let evolution_path =
            |project: Evolution| format!("art/hive/evolution/{}.jpg", project.spec().image);
        let evolution_illustrations =
            hive_ui.then(|| Evolution::ALL.map(|project| img(evolution_path(project))));
        let hive_worker_portraits = hive_ui.then(|| {
            [
                "art/hive/workers/forage-biomass.jpg".into(),
                "art/hive/workers/forage-resin.jpg".into(),
                evolution_path(Evolution::NurseryExpansion),
                evolution_path(Evolution::EggStudies),
                "art/hive/workers/forage-essence.jpg".into(),
            ]
            .map(&mut img)
        });
        let scavenger_illustrations = hive_ui.then(|| {
            ScavengeRoute::ALL.map(|route| {
                let path = match route {
                    ScavengeRoute::RootHollows => "art/hive/scavenging/nearby.jpg",
                    ScavengeRoute::FallenPalisade => "art/hive/scavenging/distant.jpg",
                    ScavengeRoute::DeepRavine => "art/hive/scavenging/remote.jpg",
                };
                img(path.into())
            })
        });
        let broadcast_antenna = research_illustrations[Research::BroadcastAntenna as usize]
            .clone()
            .expect("Broadcast antenna has a research illustration");
        let metal_barrier = research_illustrations[Research::MetalBarriers as usize]
            .clone()
            .expect("Metal barriers have a research illustration");
        Self {
            woodland_ground: img(WOODLAND_GROUND.to_owned()),
            woodland_groves: img(WOODLAND_GROVES.to_owned()),
            landmark_terrain: image!("art/woodland/clearing.png"),
            woodland_detail: img(WOODLAND_DETAIL.to_owned()),
            clearing_gravel: image!("art/battlefield.png"),
            woodland: [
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
                image!("art/engineering/tall-fence.jpg"),
                image!("art/engineering/reinforced-fence.jpg"),
                image!("art/engineering/moat.jpg"),
            ],
            post: image!("art/post.png"),
            stone_post: image!("art/stone-post.png"),
            metal_post: image!("art/metal-post.png"),
            stone_corner: image!("art/stone-corner.png"),
            metal_corner: image!("art/metal-corner.png"),
            corner_lamp: image!("art/corner-lamp.png"),
            mount: image!("art/mount.png"),
            mount_add: image!("art/mount-add.png"),
            glow: image!("art/glow.png"),
            shadow: image!("art/shadow.png"),
            water_ripple: image!("art/water-ripple.png"),
            dirt: image!("art/dirt.png"),
            moat: image!("art/moat.png"),
            moat_bridge: image!("art/moat-bridge.png"),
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
            metal_tower: image!("art/tower-metal.png"),
            stone_tower: image!("art/tower-stone.png"),
            searchlight: image!("art/searchlight.png"),
            searchlight_overhead: image!("art/searchlight-overhead.png"),
            sonic_speaker: image!("art/sonic-speaker.png"),
            sonic_speaker_overhead: image!("art/sonic-speaker-overhead.png"),
            sonic_wave: image!("art/sonic-wave.png"),
            beam: image!("art/beam.png"),
            mine: image!("art/mine.png"),
            stakes: image!("art/wooden-stakes-planted.png"),
            metal_barrier,
            stone_barrier: image!("art/stone-barrier.png"),
            pit: image!("art/pit.png"),
            fire_pot: image!("art/fire-pot.png"),
            shock_trap: image!("art/shock-trap.png"),
            trap_fire: image!("art/trap-fire.png"),
            guns,
            mounted_guns,
            research_illustrations,
            evolution_illustrations,
            hive_worker_portraits,
            scavenger_illustrations,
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
            knife_infantry: image!("art/infantry-knife.png"),
            shelter_roles: image!("art/shelter-roles.jpg"),
            infantry_portraits: image!("art/infantry-portraits.jpg"),
            knife_portraits: image!("art/knife-portraits.jpg"),
            bazooka_guard: image!("art/guard-bazooka.png"),
            rifle_marine: image!("art/marine-rifle.png"),
            bazooka_marine: image!("art/marine-bazooka.png"),
            brood: image!("art/hive/brood-portraits.png"),
            brood_motions: BroodMotion::ALL
                .map(|motion| img(format!("art/hive/brood-{}.png", motion.name()))),
            bastion_plates: image!("art/hive/bastion-plates.png"),
            disturbed_ground: image!("art/disturbed-ground.png"),
            emergence_clods: image!("art/emergence-clods.png"),
            gunshots,
            explosion,
            brood_sounds,
            result_cues,
            dusk_cue,
            dawn_cue,
            door_open,
            door_close,
            mission_dispatch,
            expedition_jeep,
            expedition_foot,
            expedition_return,
            resupply_ammo,
            resupply_fuel,
            sale,
            construction,
            tracked,
        }
    }

    pub(super) fn track_colony(&mut self, covers: &Covers) {
        self.tracked.extend(covers.colony_images().map(|handle| {
            let path = handle.path().expect("colony image has an asset path");
            (handle.clone().untyped(), path.to_string())
        }));
    }

    pub(super) fn progress(&self, server: &AssetServer) -> (usize, usize, Option<String>) {
        let mut loaded = 0;
        for (asset, path) in &self.tracked {
            match server.load_state(asset.id()) {
                LoadState::Loaded => loaded += 1,
                LoadState::Failed(error) => {
                    return (loaded, self.tracked.len(), Some(format!("{path}: {error}")));
                }
                _ => {}
            }
        }
        (loaded, self.tracked.len(), None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Screen, combat::Battle, ui::interface};
    use bevy::{asset::AssetPlugin, ecs::system::RunSystemOnce, state::app::StatesPlugin};
    use bevy_egui::EguiUserTextures;

    #[test]
    fn battlefield_loading_enters_play_on_the_first_ready_frame() {
        for cached in [false, true] {
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, AssetPlugin::default(), StatesPlugin))
                .init_asset::<Image>()
                .init_asset::<AudioSource>()
                .init_resource::<Covers>()
                .init_resource::<EguiUserTextures>()
                .init_resource::<interface::Interface>()
                .init_state::<Screen>()
                .add_plugins(interface::loading)
                .insert_resource(Battle::siege(Side::Outpost));

            // Control when the last asset becomes available without advancing the clock.
            let world = app.world_mut();
            world.run_schedule(StateTransition);
            let first = world.resource::<AssetServer>().add(Image::default());
            world.run_schedule(PreUpdate);
            let last = world.resource::<AssetServer>().add(Image::default());
            if cached {
                world.run_schedule(PreUpdate);
            }
            app.add_systems(
                StateTransition,
                (move |mut art: ResMut<Art>| {
                    assert!(art.scavenger_illustrations.is_none());
                    assert!(art.evolution_illustrations.is_none());
                    assert!(art.hive_worker_portraits.is_none());
                    art.tracked = vec![
                        (first.clone().untyped(), "first".into()),
                        (last.clone().untyped(), "last".into()),
                    ];
                })
                .after(interface::load_field)
                .before(interface::update_loading),
            );

            let world = app.world_mut();
            world
                .resource_mut::<NextState<Screen>>()
                .set(Screen::Loading);
            world.run_schedule(StateTransition);
            if !cached {
                assert_eq!(*world.resource::<State<Screen>>().get(), Screen::Loading);
                assert_eq!(
                    world.resource::<interface::Interface>().loading_progress,
                    0.5
                );
                world.run_schedule(PreUpdate);
                world.run_schedule(StateTransition);
            }
            assert_eq!(*world.resource::<State<Screen>>().get(), Screen::Playing);
            assert!(!world.resource::<interface::Interface>().gameplay_blocked());
        }
    }

    #[test]
    fn hive_loading_waits_for_the_colony_textures_to_be_registered() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<AudioSource>()
            .init_resource::<Covers>()
            .init_resource::<EguiUserTextures>()
            .init_resource::<interface::Interface>()
            .init_resource::<NextState<Screen>>()
            .insert_resource(Battle::siege(Side::Hive));
        let world = app.world_mut();
        world.run_system_once(interface::load_field).unwrap();

        let covers = world.resource::<Covers>();
        let art = world.resource::<Art>();
        assert!(art.scavenger_illustrations.is_some());
        assert!(art.evolution_illustrations.is_some());
        assert!(art.hive_worker_portraits.is_some());
        let worker = covers.hive_worker.id();
        let colony_images: Vec<_> = covers.colony_images().map(Handle::id).collect();
        for id in &colony_images {
            assert!(
                art.tracked
                    .iter()
                    .any(|(handle, _)| handle.id() == id.untyped())
            );
        }

        // Simulate asset loading finishing while the worker still needs texture preparation.
        let loaded = world.resource::<AssetServer>().add(Image::default());
        world.resource_mut::<Art>().tracked = vec![(loaded.untyped(), "battlefield".into())];
        world.run_schedule(PreUpdate);
        let sprite = Image::new_fill(
            Extent3d {
                width: 2,
                height: 2,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            &[255; 4],
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        );
        for id in colony_images.into_iter().filter(|id| *id != worker) {
            world
                .resource_mut::<Assets<Image>>()
                .insert(id, sprite.clone())
                .unwrap();
        }
        world
            .run_system_once(interface::prepare_hive_colony)
            .unwrap();
        world.run_system_once(interface::update_loading).unwrap();
        assert!(matches!(
            world.resource::<NextState<Screen>>(),
            NextState::Unchanged
        ));
        let ui = world.resource::<interface::Interface>();
        assert!(ui.hive_queen.is_some());
        assert!(ui.hive_brood.is_some());
        assert!(ui.hive_heavy.is_some());
        assert!(ui.hive_worker.is_none());
        assert!(ui.loading_progress < 1.);

        world
            .resource_mut::<Assets<Image>>()
            .insert(worker, sprite)
            .unwrap();
        world
            .run_system_once(interface::prepare_hive_colony)
            .unwrap();
        world.run_system_once(interface::update_loading).unwrap();
        assert!(matches!(
            world.resource::<NextState<Screen>>(),
            NextState::Pending(Screen::Playing)
        ));
        assert!(
            world
                .resource::<interface::Interface>()
                .hive_worker
                .is_some()
        );
    }
}

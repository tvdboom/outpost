use std::{collections::BTreeMap, ops::RangeInclusive, sync::LazyLock};

use bevy::{
    math::{
        FloatOrd,
        bounding::{Aabb2d, RayCast2d},
    },
    prelude::*,
};
use serde::{Deserialize, Serialize};

use crate::{
    expeditions::{Expeditions, Route},
    fort::{GATE_POS, JEEP_SIZE},
};

mod fence;
mod guard;
pub(crate) mod orders;
pub(crate) mod scenery;
mod searchlight;
mod wall;
mod workforce;
pub(crate) use fence::FENCE_PANEL_WIDTH;
pub use fence::FencePanel;
pub(crate) use guard::{Guard, GuardWeapon};
use searchlight::strongest_beam;
pub(crate) use searchlight::{Searchlight, SearchlightPower};
pub(crate) use wall::WALL_DEPTH;
pub use wall::{
    WALL_COLLAPSE_TIME, WALL_RECOIL_TIME, WALL_SIDES, WALL_TILE_WIDTH, WallSection, WallTile,
};
pub(crate) use workforce::Job;
use workforce::{Work, Workforce};

#[cfg(test)]
mod tests;

pub const FIELD: f32 = 1120.0;
pub const LAND_HALF: f32 = 3840.;
pub(crate) const FORT_SCALE: f32 = 1.15625;
pub const FORT: f32 = 224. * FORT_SCALE;
// The distance between opposite fort wall centerlines represents 50 meters.
const WORLD_UNITS_PER_METER: f32 = (2. * FORT) / 50.;

pub(crate) fn world_to_meters(world_units: f32) -> f32 {
    world_units / WORLD_UNITS_PER_METER
}

pub const WALL_MOUNTS_PER_SIDE: usize = 3;
pub const WALL_MOUNT_COUNT: usize = WALL_SIDES.len() * WALL_MOUNTS_PER_SIDE;
const CAMP_POSITIONS: [(Vec2, Vec2); 3] = [
    (Vec2::new(-16. * FORT_SCALE, 150. * FORT_SCALE), Vec2::Y),
    (Vec2::new(-99. * FORT_SCALE, 24. * FORT_SCALE), Vec2::NEG_X),
    (
        Vec2::new(171. * FORT_SCALE, -153. * FORT_SCALE),
        Vec2::NEG_Y,
    ),
];
pub(crate) const CAMP_MOUNT_COUNT: usize = WALL_MOUNT_COUNT + CAMP_POSITIONS.len();
const FIELD_OFFSETS: [f32; 2] = [-140., 140.];
pub(crate) const FIELD_MOUNTS_PER_SIDE: usize = FIELD_OFFSETS.len();
pub const MOUNT_COUNT: usize = CAMP_MOUNT_COUNT + WALL_SIDES.len() * FIELD_MOUNTS_PER_SIDE;
const FIELD_EMPLACEMENT_RADIUS: f32 = 26.;
pub(crate) const MAX_GUN_LEVEL: u8 = 5;
const MISSILE_SALVO_SIZES: [u8; MAX_GUN_LEVEL as usize] = [3, 4, 6, 8, 10];
const FLAME_POWER_SAVE_CODES: [u8; 6] = [0, 1, 2, 4, 5, 6];
const FLAME_FUEL_MULTIPLIERS: [u32; FLAME_POWER_SAVE_CODES.len()] = [0, 1, 2, 4, 6, 8];
pub(crate) const MAX_FLAME_POWER: u8 = (FLAME_FUEL_MULTIPLIERS.len() - 1) as u8;
const MOUNT_TURN_SPEED: f32 = 8.;
const MOUNT_RECOIL_RECOVERY: f32 = 5.4;
const MUZZLE_FLASH_LIFE: f32 = 0.13;
pub const FENCE: f32 = 319. * FORT_SCALE;
pub(crate) const FENCE_FUEL_PER_SECOND: u32 = 1;
const FENCE_SHOCK_DAMAGE: f32 = 37.;
pub const MOAT_INNER: f32 = 425. * FORT_SCALE;
pub const MOAT_OUTER: f32 = 477. * FORT_SCALE;
const STAKES_HEALTH: f32 = 125.;
const METAL_BARRIER_HEALTH: f32 = 230.;
const WATCHTOWER_HEALTH: f32 = 55.;
pub(crate) const FIRE_TRAP_RADIUS: f32 = 65.;
pub const HOME: Vec2 = Vec2::new(0.0, 4.0);
pub const EMERGE_TIME: f32 = 2.10;
pub(crate) const EMERGENCE_GROUND_OFFSET: f32 = 0.23;
const FIRST_EMERGENCE: f32 = 7.2;
pub(crate) const NIGHT_DURATION: f64 = 40.;
const FINALE_START: f64 = 0.60;
const FINALE_END: f64 = 0.90;
const DIFFICULTY_RAMP_RATE: f64 = 4.;
const EMERGENCE_GROUND_FADE: f32 = 1.4;
pub const HIT_TIME: f32 = 0.22;
pub const ATTACK_IMPACT: f32 = 0.48;
pub(crate) const SPIT_RELEASE: f32 = 0.32;
pub const BLOATER_RUPTURE_TIME: f32 = 0.48;
pub(crate) const DROWNING_LIFETIME: f32 = 1.65;

pub(crate) fn moat_clearance(moat: bool, pos: Vec2) -> Option<f32> {
    let edge = pos.abs().max_element();
    (moat && (MOAT_INNER..=MOAT_OUTER).contains(&edge))
        .then(|| (edge - MOAT_INNER).min(MOAT_OUTER - edge))
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Material {
    #[default]
    Wood,
    Stone,
    Metal,
}

impl Material {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Wood => "Wood",
            Self::Stone => "Stone",
            Self::Metal => "Metal",
        }
    }

    pub(crate) fn protection(self) -> f32 {
        match self {
            Self::Wood => 1.,
            Self::Metal => 0.85,
            Self::Stone => 0.69,
        }
    }

    pub const fn upgrade(self) -> Option<(Self, u32, f32)> {
        match self {
            Self::Wood => Some((Self::Metal, 85, 400.)),
            Self::Metal => Some((Self::Stone, 130, 570.)),
            Self::Stone => None,
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
pub struct Perimeter {
    health: f32,
    #[serde(default)]
    panels: Vec<f32>,
    pub built: bool,
    pub electric: bool,
    #[serde(default, rename = "power_on")]
    night_power: bool,
    #[serde(default)]
    fuel_used: f64,
    #[serde(default)]
    pub tier: FenceTier,
}

impl Perimeter {
    pub fn max_health(&self) -> f32 {
        self.tier.health()
    }

    pub fn has_standing_panels(&self) -> bool {
        self.built && self.health > 0.
    }

    pub(crate) fn panel_height(&self) -> f32 {
        match self.tier {
            FenceTier::Simple => 14.,
            FenceTier::Tall => 23.,
            FenceTier::Reinforced => 30.,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FenceTier {
    #[default]
    Simple,
    Tall,
    Reinforced,
}

impl FenceTier {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Simple => "Simple fence",
            Self::Tall => "Tall fence",
            Self::Reinforced => "Reinforced fence",
        }
    }

    const fn health(self) -> f32 {
        match self {
            Self::Simple => 265.,
            Self::Tall => 460.,
            Self::Reinforced => 720.,
        }
    }

    pub const fn upgrade(self) -> Option<(Self, u32)> {
        match self {
            Self::Simple => Some((Self::Tall, 48)),
            Self::Tall => Some((Self::Reinforced, 75)),
            Self::Reinforced => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum WallEquipment {
    Watchtower,
    Searchlight,
}

impl WallEquipment {
    pub(crate) const ALL: [Self; 2] = [Self::Watchtower, Self::Searchlight];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Watchtower => "Guard tower",
            Self::Searchlight => "Searchlight",
        }
    }

    pub const fn cost(self) -> u32 {
        match self {
            Self::Watchtower => 55,
            Self::Searchlight => 44,
        }
    }

    fn legacy_tile(self) -> WallTile {
        let offset = match self {
            Self::Watchtower => -WALL_TILE_WIDTH,
            Self::Searchlight => WALL_TILE_WIDTH,
        };
        WallTile::at(Vec2::Y, Vec2::new(offset, FORT))
    }

    pub fn tiles() -> impl Iterator<Item = WallTile> {
        WallTile::all().filter(|tile| {
            let center = tile.center();
            let between_weapons = center.dot(tile.tangent()).abs() == WALL_TILE_WIDTH;
            let beside_corner = center == GATE_POS + Vec2::X * (2. * WALL_TILE_WIDTH);
            // The south wall uses an end section to keep the expedition gate clear.
            (between_weapons && center != GATE_POS) || beside_corner
        })
    }

    pub fn position(self, tile: WallTile) -> Vec2 {
        let offset = match self {
            Self::Watchtower => 17.,
            Self::Searchlight => 9.,
        };
        tile.center() + tile.outward() * offset
    }
}

pub(crate) enum EngineeringBlocker {
    Daylight,
    Research(Research),
    Resources,
    AtLimit,
    NoWallSlot,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrapKind {
    Mine,
    Pit,
    Fire,
    Stakes,
    Shock,
    MetalBarrier,
}

impl TrapKind {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Mine => "Land mine",
            Self::Pit => "Pit",
            Self::Fire => "Fire trap",
            Self::Stakes => "Wooden stakes",
            Self::MetalBarrier => "Metal barrier",
            Self::Shock => "Shock trap",
        }
    }

    pub const fn cost(self) -> [u32; 3] {
        match self {
            Self::Mine => [12, 4, 0],
            Self::Pit => [17, 0, 0],
            Self::Fire => [19, 0, 9],
            Self::Stakes => [13, 0, 0],
            Self::MetalBarrier => [28, 0, 0],
            Self::Shock => [24, 0, 6],
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::Mine => "Detonates once and damages nearby enemies.",
            Self::Pit => "Injures and slows enemies. Five uses.",
            Self::Fire => "Ignites enemies that enter the burn area.",
            Self::Stakes => "Blocks most enemies until they break the stakes.",
            Self::MetalBarrier => "Stops enemies and lasts longer than wooden stakes.",
            Self::Shock => "Damages and slows a group of enemies. Two uses.",
        }
    }

    fn footprint(self) -> f32 {
        match self {
            Self::Mine => 18.,
            Self::Pit => 37.,
            Self::Fire => 24.,
            Self::Stakes | Self::MetalBarrier => 34.,
            Self::Shock => 28.,
        }
    }

    const fn charges(self) -> u8 {
        match self {
            Self::Pit => 5,
            Self::Stakes | Self::MetalBarrier => 4,
            Self::Shock => 2,
            Self::Fire | Self::Mine => 1,
        }
    }

    fn barrier_max_health(self) -> Option<f32> {
        match self {
            Self::Stakes => Some(STAKES_HEALTH),
            Self::MetalBarrier => Some(METAL_BARRIER_HEALTH),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub(crate) enum EnemySize {
    Tiny,
    Small,
    Medium,
    Large,
}

impl EnemySize {
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Tiny => "Tiny",
            Self::Small => "Small",
            Self::Medium => "Medium",
            Self::Large => "Large",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum MineTrigger {
    Never,
    AtLeast(EnemySize),
}

impl Default for MineTrigger {
    fn default() -> Self {
        Self::AtLeast(EnemySize::Small)
    }
}

impl MineTrigger {
    pub(crate) const ALL: [Self; 4] = [
        Self::Never,
        Self::AtLeast(EnemySize::Small),
        Self::AtLeast(EnemySize::Medium),
        Self::AtLeast(EnemySize::Large),
    ];

    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Never => "Never",
            Self::AtLeast(size) => size.name(),
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct Trap {
    pub id: u64,
    pub pos: Vec2,
    pub kind: TrapKind,
    pub charges: u8,
    cooldown: f32,
    #[serde(
        default,
        rename = "stake_health",
        skip_serializing_if = "Option::is_none"
    )]
    barrier_health: Option<f32>,
}

impl Trap {
    fn barrier_health(&self) -> f32 {
        self.kind.barrier_max_health().map_or(0., |max| {
            self.barrier_health
                .unwrap_or(f32::from(self.charges) * max / f32::from(self.kind.charges()))
        })
    }

    pub(crate) fn condition(&self) -> f32 {
        self.kind
            .barrier_max_health()
            .map_or(1., |max| self.barrier_health() / max)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Barrier {
    Fence,
    Wall,
    // Both field barriers use this variant to preserve existing saves.
    Stakes(u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    Day,
    Night,
    Lost,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(crate) struct Watchtower {
    pub tile: WallTile,
    damage: f32,
}

impl Watchtower {
    pub(crate) const SIZE: Vec2 = Vec2::new(51., 71.);
    pub(crate) const SELL_VALUE: u32 = WallEquipment::Watchtower.cost() / 2;

    fn new(tile: WallTile) -> Self {
        Self { tile, damage: 0. }
    }

    #[cfg(test)]
    pub(crate) fn integrity(self) -> f32 {
        1. - self.damage / WATCHTOWER_HEALTH
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct SightArea {
    pub radius: f32,
    positive_extension: Vec2,
    negative_extension: Vec2,
}

impl SightArea {
    pub(crate) fn extension_at(self, point: Vec2) -> Vec2 {
        Vec2::select(
            point.cmpge(Vec2::ZERO),
            self.positive_extension,
            self.negative_extension,
        )
    }

    pub(crate) fn normalized(self, point: Vec2) -> Vec2 {
        point / (Vec2::splat(self.radius) + self.extension_at(point))
    }

    pub(crate) fn max_extension(self) -> f32 {
        self.positive_extension
            .max(self.negative_extension)
            .max_element()
    }

    pub(crate) fn farthest(self) -> f32 {
        self.radius + self.max_extension()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Target {
    #[serde(alias = "Nearest", alias = "Weakest")]
    Closest,
    #[serde(alias = "Armored")]
    Strongest,
    #[serde(alias = "Cluster")]
    Density,
    HeaviestArmor,
}

impl Target {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Closest => "Closest",
            Self::Strongest => "Strongest",
            Self::Density => "Density",
            Self::HeaviestArmor => "Armored",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Rate {
    Hold,
    Economy,
    Normal,
    Rapid,
}

impl Rate {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Hold => "Hold fire",
            Self::Economy => "Economy",
            Self::Normal => "Normal",
            Self::Rapid => "Rapid",
        }
    }

    fn interval(self) -> f32 {
        match self {
            Self::Hold | Self::Normal => 1.0,
            Self::Economy => 1.75,
            Self::Rapid => 0.65,
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum CannonRange {
    Close,
    #[default]
    Standard,
    Extended,
}

impl CannonRange {
    pub(crate) const ALL: [Self; 3] = [Self::Close, Self::Standard, Self::Extended];

    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Close => "Close",
            Self::Standard => "Standard",
            Self::Extended => "Extended",
        }
    }

    const fn range_multiplier(self) -> f32 {
        match self {
            Self::Close => 0.8,
            Self::Standard => 1.,
            Self::Extended => 1.55,
        }
    }

    pub(crate) const fn miss_chance(self) -> f32 {
        match self {
            Self::Close => 0.05,
            Self::Standard => 0.15,
            Self::Extended => 0.45,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Gun {
    MachineGun,
    Cannon,
    #[serde(alias = "Flak")]
    HeavyMachineGun,
    Flamethrower,
    Artillery,
    Mortar,
    #[serde(alias = "Rotary")]
    Turret,
    Missile,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DamageKind {
    Bullet,
    Piercing,
    Fire,
    Explosive,
    Fragmentation,
}

impl DamageKind {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Bullet => "Bullets",
            Self::Piercing => "Armor-piercing rounds",
            Self::Fire => "Fire",
            Self::Explosive => "Explosives",
            Self::Fragmentation => "Fragmentation",
        }
    }

    pub(crate) const fn penetration(self) -> f32 {
        match self {
            Self::Bullet => 0.10,
            Self::Piercing => 0.93,
            Self::Fire => 0.45,
            Self::Explosive => 0.70,
            Self::Fragmentation => 0.55,
        }
    }
}

pub struct GunSpec {
    pub name: &'static str,
    pub image: &'static str,
    pub role: &'static str,
    pub build: u32,
    pub supply: u32,
    pub interval: f32,
    pub range: f32,
    pub damage: f32,
    pub(crate) penetration: f32,
    pub(crate) max_salvo_size: u8,
    pub splash: f32,
    pub speed: f32,
}

impl GunSpec {
    fn flame_fuel(&self, power: u8) -> u32 {
        self.supply * FLAME_FUEL_MULTIPLIERS[usize::from(power)]
    }

    pub(crate) fn flame_fuel_per_second(&self, power: u8) -> f32 {
        self.flame_fuel(power) as f32 / self.interval
    }
}

impl Gun {
    pub(crate) const fn can_hit_air(self) -> bool {
        !matches!(self, Self::MachineGun | Self::Cannon)
    }

    // Keep strength tiers and asset indices in the same order as the variants.
    pub const ALL: [Self; 8] = [
        Self::MachineGun,
        Self::Cannon,
        Self::HeavyMachineGun,
        Self::Flamethrower,
        Self::Artillery,
        Self::Mortar,
        Self::Turret,
        Self::Missile,
    ];

    pub const fn blueprint(self) -> Option<Research> {
        Some(match self {
            Self::MachineGun => return None,
            Self::Cannon => Research::CannonBlueprints,
            Self::Flamethrower => Research::FlamethrowerBlueprints,
            Self::Artillery => Research::ArtilleryBlueprints,
            Self::HeavyMachineGun => Research::HeavyMachineGunBlueprints,
            Self::Mortar => Research::MortarBlueprints,
            Self::Missile => Research::MissileBlueprints,
            Self::Turret => Research::TurretBlueprints,
        })
    }

    pub(crate) fn sell_value(self) -> u32 {
        self.spec().build / 2
    }

    pub(crate) const fn fires_salvos(self) -> bool {
        matches!(self, Self::Mortar | Self::Missile)
    }

    pub(crate) const fn max_firing_speed(self) -> Option<f32> {
        match self {
            Self::MachineGun => Some(5.),
            Self::Artillery => Some(3.),
            _ => None,
        }
    }

    pub const fn damage_kind(self) -> DamageKind {
        match self {
            Self::MachineGun | Self::HeavyMachineGun => DamageKind::Bullet,
            Self::Cannon => DamageKind::Fragmentation,
            Self::Flamethrower => DamageKind::Fire,
            Self::Artillery | Self::Turret => DamageKind::Piercing,
            Self::Mortar | Self::Missile => DamageKind::Explosive,
        }
    }

    pub(crate) const fn penetration(self) -> f32 {
        match self {
            Self::Flamethrower => 0.,
            Self::HeavyMachineGun => 0.38,
            Self::Artillery => 0.60,
            Self::Turret => 0.98,
            _ => self.damage_kind().penetration(),
        }
    }

    pub(crate) fn damage_multiplier(self, kind: Kind, boss: bool) -> f32 {
        self.damage_multiplier_with_penetration(kind, boss, self.penetration())
    }

    fn damage_multiplier_with_penetration(self, kind: Kind, boss: bool, penetration: f32) -> f32 {
        let multiplier =
            kind.damage_multiplier_with_penetration(self.damage_kind(), boss, penetration);
        if self == Self::Flamethrower {
            multiplier * (1. - kind.armor(boss))
        } else {
            multiplier
        }
    }

    pub(crate) const fn target_options(self) -> &'static [Target] {
        match self {
            Self::HeavyMachineGun => &[Target::Closest, Target::Strongest, Target::HeaviestArmor],
            Self::Turret => &[Target::Closest, Target::Strongest, Target::Density],
            _ => &[],
        }
    }

    const fn default_target(self) -> Target {
        match self {
            Self::Artillery | Self::Missile | Self::Turret => Target::Strongest,
            Self::Flamethrower | Self::Mortar => Target::Density,
            _ => Target::Closest,
        }
    }

    pub(crate) fn spec_at_level(self, level: u8) -> GunSpec {
        let mut spec = self.spec();
        let upgrades = f32::from(level.saturating_sub(1));
        let damage_multiplier = 1. + upgrades * 0.34;
        match self {
            Self::MachineGun => {
                spec.damage += upgrades * 4.;
                spec.range += upgrades * 45.;
            }
            Self::Artillery => {
                spec.penetration = (spec.penetration + upgrades * 0.10).min(1.);
                spec.range += upgrades * 140.;
            }
            Self::HeavyMachineGun => {
                spec.damage *= damage_multiplier;
                spec.interval /= 1. + upgrades * 0.15;
            }
            Self::Flamethrower => {
                spec.damage *= damage_multiplier;
                spec.splash += upgrades * 6.;
            }
            Self::Missile => {
                spec.interval /= 1. + upgrades * 0.12;
                spec.range += upgrades * 24.;
                spec.max_salvo_size =
                    MISSILE_SALVO_SIZES[usize::from(level.clamp(1, MAX_GUN_LEVEL) - 1)];
            }
            _ => {
                spec.damage *= damage_multiplier;
                spec.range += upgrades * 24.;
            }
        }
        spec
    }

    pub const fn spec(self) -> GunSpec {
        let (name, image, role, build, supply, interval, range, damage, splash, speed) = match self
        {
            Self::MachineGun => (
                "Machine gun",
                "machine-gun",
                "Fast single-target fire against light enemies",
                30,
                1,
                0.27,
                120.,
                8.,
                0.,
                1550.,
            ),
            Self::Cannon => (
                "Cannon",
                "canon",
                "Short-range shells with a small blast",
                42,
                2,
                0.68,
                320.,
                53.,
                42.,
                1200.,
            ),
            Self::HeavyMachineGun => (
                "Anti-air",
                "aaa",
                "High damage against flyers. Mixed mode can engage ground targets at reduced damage and range.",
                56,
                2,
                0.29,
                345.,
                31.,
                0.,
                1650.,
            ),
            Self::Flamethrower => (
                "Flamethrower",
                "flamethrower",
                "Area fire against unarmored enemies",
                62,
                3,
                0.37,
                152.,
                55.,
                64.,
                760.,
            ),
            Self::Artillery => (
                "Artillery",
                "artillery",
                "Heavy armor-piercing shot against one target",
                64,
                3,
                0.95,
                810.,
                155.,
                0.,
                2200.,
            ),
            Self::Mortar => (
                "Mortar",
                "mortar",
                "Long-range shell salvos against dense hordes",
                78,
                3,
                1.58,
                940.,
                145.,
                104.,
                520.,
            ),
            Self::Turret => (
                "Turret",
                "turret",
                "Heavy armor-piercing rounds that pass through enemies they kill",
                95,
                7,
                1.40,
                690.,
                320.,
                0.,
                1850.,
            ),
            Self::Missile => (
                "Missile launcher",
                "missile-launcher",
                "Long-range explosive rockets aimed at separate enemies",
                110,
                4,
                1.60,
                1060.,
                200.,
                114.,
                720.,
            ),
        };
        GunSpec {
            name,
            image,
            role,
            build,
            supply,
            interval,
            range,
            damage,
            penetration: self.penetration(),
            max_salvo_size: match self {
                Self::Mortar => 5,
                Self::Missile => MISSILE_SALVO_SIZES[0],
                _ => 0,
            },
            splash,
            speed,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Walker,
    Runner,
    Hound,
    Husk,
    Crawler,
    Feral,
    Bear,
    Ogre,
    Burrower,
    Warden,
    Spitter,
    Bloater,
    Screamer,
    Ravager,
    Mauler,
    Tinderwalker,
    RiotHusk,
    Blisterback,
    Shardling,
    Ironback,
    Bonecrusher,
    DreadHound,
    ScrapKnight,
    Razorback,
    SiegeWarden,
    GraveTitan,
    DreadBear,
    WoodAnt,
    SandSpider,
    StagBeetle,
    FireWasp,
    VenomTick,
    RootGrub,
    SpringCricket,
    RedScorpion,
    RhinoBeetle,
    BroodSpider,
    PulseCicada,
    DiveDragonfly,
    SlateCentipede,
    Bombardier,
    LanternMoth,
    CrownTarantula,
    DustMite,
    NeedleThrips,
    MossWeevil,
}

pub struct EnemySpec {
    pub name: &'static str,
    pub image: &'static str,
    pub health: f32,
    pub damage: f32,
    pub speed: f32,
    pub size: f32,
    pub interval: f32,
}

impl Kind {
    pub(crate) const GROUND_SPAWNS: [Self; 3] = [Self::Burrower, Self::Walker, Self::Husk];
    const FINALE_SPAWNS: [Self; 16] = [
        Self::Feral,
        Self::Ravager,
        Self::Bloater,
        Self::RiotHusk,
        Self::Warden,
        Self::Mauler,
        Self::Bear,
        Self::Ironback,
        Self::Ogre,
        Self::Bonecrusher,
        Self::DreadHound,
        Self::ScrapKnight,
        Self::Razorback,
        Self::SiegeWarden,
        Self::GraveTitan,
        Self::DreadBear,
    ];
    const MAX_LEVEL: u32 = 12;
    pub const ALL: [Self; 27] = [
        Self::Walker,
        Self::Runner,
        Self::Hound,
        Self::Husk,
        Self::Crawler,
        Self::Feral,
        Self::Bear,
        Self::Ogre,
        Self::Burrower,
        Self::Warden,
        Self::Spitter,
        Self::Bloater,
        Self::Screamer,
        Self::Ravager,
        Self::Mauler,
        Self::Tinderwalker,
        Self::RiotHusk,
        Self::Blisterback,
        Self::Shardling,
        Self::Ironback,
        Self::Bonecrusher,
        Self::DreadHound,
        Self::ScrapKnight,
        Self::Razorback,
        Self::SiegeWarden,
        Self::GraveTitan,
        Self::DreadBear,
    ];

    fn size(self, boss: bool) -> f32 {
        self.spec().size * if boss { 1.16 } else { 1. }
    }

    pub(crate) fn size_class(self, boss: bool) -> EnemySize {
        let size = self.size(boss);
        if size < 48. {
            EnemySize::Tiny
        } else if size < 90. {
            EnemySize::Small
        } else if size < 120. {
            EnemySize::Medium
        } else {
            EnemySize::Large
        }
    }

    pub(crate) const fn difficulty_level(self) -> u32 {
        if let Some(brood) = self.brood() {
            return brood.tier;
        }
        match self {
            Self::Walker | Self::Runner => 1,
            Self::Hound | Self::Husk | Self::Crawler | Self::Burrower => 2,
            Self::Feral | Self::Spitter | Self::Ravager | Self::Tinderwalker | Self::Shardling => 3,
            Self::Bloater | Self::Screamer | Self::RiotHusk => 4,
            Self::Warden | Self::Mauler | Self::Blisterback => 5,
            Self::Bear | Self::Ironback => 6,
            Self::Ogre => 7,
            Self::Bonecrusher | Self::DreadHound => 8,
            Self::ScrapKnight => 9,
            Self::Razorback => 10,
            Self::SiegeWarden => 11,
            Self::GraveTitan | Self::DreadBear => 12,
            _ => unreachable!(),
        }
    }

    pub(crate) fn armor(self, boss: bool) -> f32 {
        let armor = self.brood().map_or_else(
            || match self {
                Self::DreadHound => 0.12,
                Self::Blisterback => 0.15,
                Self::Bear => 0.18,
                Self::Bonecrusher => 0.24,
                Self::Razorback => 0.30,
                Self::Ogre => 0.35,
                Self::DreadBear => 0.42,
                Self::Warden => 0.48,
                Self::ScrapKnight => 0.58,
                Self::RiotHusk => 0.60,
                Self::GraveTitan => 0.63,
                Self::SiegeWarden => 0.68,
                Self::Ironback => 0.72,
                _ => 0.,
            },
            |brood| brood.armor,
        );
        armor + if boss { 0.15 } else { 0. }
    }

    pub const fn weakness(self) -> Option<(DamageKind, f32)> {
        match self {
            Self::Tinderwalker => Some((DamageKind::Fire, 1.85)),
            Self::Bloater => Some((DamageKind::Fire, 1.40)),
            Self::RiotHusk => Some((DamageKind::Piercing, 1.35)),
            Self::Warden => Some((DamageKind::Piercing, 1.20)),
            Self::Blisterback => Some((DamageKind::Explosive, 1.60)),
            Self::Ironback => Some((DamageKind::Explosive, 1.45)),
            Self::Shardling => Some((DamageKind::Fragmentation, 1.75)),
            Self::Husk => Some((DamageKind::Fragmentation, 1.25)),
            _ => None,
        }
    }

    pub(crate) fn damage_multiplier(self, damage: DamageKind, boss: bool) -> f32 {
        self.damage_multiplier_with_penetration(damage, boss, damage.penetration())
    }

    fn damage_multiplier_with_penetration(
        self,
        damage: DamageKind,
        boss: bool,
        penetration: f32,
    ) -> f32 {
        let armor = 1. - self.armor(boss) * (1. - penetration);
        let affinity = match self.weakness() {
            Some((weakness, multiplier)) if weakness == damage => multiplier,
            _ => 1.,
        };
        armor * affinity
    }

    pub const fn stride_length(self) -> f32 {
        match self {
            Self::DustMite => 20.,
            Self::NeedleThrips => 25.,
            Self::MossWeevil => 42.,
            Self::Crawler => 36.,
            Self::Runner | Self::Feral | Self::Shardling => 83.,
            Self::Hound | Self::Ravager => 100.,
            Self::Bear => 86.,
            Self::Ironback => 54.,
            Self::Ogre | Self::Mauler => 73.,
            Self::Bonecrusher => 84.,
            Self::DreadHound => 120.,
            Self::ScrapKnight => 63.,
            Self::Razorback => 113.,
            Self::SiegeWarden => 77.,
            Self::DreadBear => 96.,
            _ => 57.,
        }
    }

    pub(crate) const fn uses_moving_hit_pose(self) -> bool {
        !matches!(self, Self::Husk | Self::GraveTitan)
    }

    pub const fn spec(self) -> EnemySpec {
        if let Some(brood) = self.brood() {
            return EnemySpec {
                name: brood.name,
                image: "",
                health: brood.health * 1.15,
                damage: brood.damage * 1.10,
                speed: brood.speed,
                size: brood.size,
                interval: brood.interval,
            };
        }
        let (name, image, health, damage, speed, size, interval) = match self {
            Self::Walker => ("Walker", "walker", 49., 7., 75., 80., 1.18),
            Self::Runner => ("Runner", "runner", 37., 6., 147., 72., 0.9),
            Self::Hound => ("Zombie hound", "hound", 45., 6., 174., 81., 0.76),
            Self::Husk => ("Skeletal husk", "husk", 72., 9., 86., 75., 1.10),
            Self::Crawler => ("Crawler", "crawler", 61., 10., 49., 66., 1.24),
            Self::Feral => ("Possessed feral", "feral", 94., 13., 162., 88., 0.70),
            Self::Bear => ("Zombie bear", "bear", 290., 31., 91., 133., 1.3),
            Self::Ogre => ("Ogre", "ogre", 375., 41., 54., 145., 1.58),
            Self::Burrower => ("Burrower", "burrower", 90., 14., 85., 83., 1.0),
            Self::Warden => ("Armored warden", "warden", 226., 23., 67., 98., 1.31),
            Self::Spitter => ("Spitter", "spitter", 78., 10., 78., 82., 1.46),
            Self::Bloater => ("Bloater", "bloater", 181., 17., 57., 110., 1.38),
            Self::Screamer => ("Screamer", "screamer", 86., 10., 105., 82., 1.17),
            Self::Ravager => ("Infected boar", "ravager", 123., 22., 158., 109., 1.08),
            Self::Mauler => ("Mauler", "mauler", 161., 24., 116., 101., 1.05),
            Self::Tinderwalker => ("Tinderwalker", "tinderwalker", 87., 9., 111., 81., 1.08),
            Self::RiotHusk => ("Riot husk", "riot-husk", 120., 17., 69., 96., 1.22),
            Self::Blisterback => ("Blisterback", "blisterback", 158., 19., 71., 110., 1.32),
            Self::Shardling => ("Shardling", "shardling", 72., 12., 183., 74., 0.75),
            Self::Ironback => ("Ironback", "ironback", 285., 34., 78., 137., 1.48),
            Self::Bonecrusher => ("Bonecrusher", "bonecrusher", 310., 39., 112., 120., 0.98),
            Self::DreadHound => ("Dread hound", "dread-hound", 158., 17., 196., 102., 0.66),
            Self::ScrapKnight => ("Scrap knight", "scrap-knight", 330., 32., 79., 117., 1.17),
            Self::Razorback => ("Razorback", "razorback", 335., 42., 162., 132., 1.04),
            Self::SiegeWarden => ("Siege warden", "siege-warden", 485., 51., 61., 135., 1.37),
            Self::GraveTitan => ("Grave titan", "grave-titan", 675., 77., 52., 171., 1.62),
            Self::DreadBear => ("Dread bear", "dread-bear", 540., 57., 110., 153., 1.08),
            _ => unreachable!(),
        };
        EnemySpec {
            name,
            image,
            health,
            damage,
            speed,
            size,
            interval,
        }
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Mount {
    pub pos: Vec2,
    pub outward: Vec2,
    pub aim: Vec2,
    pub gun: Option<Gun>,
    pub target: Target,
    pub rate: Rate,
    #[serde(default)]
    pub(crate) air_only: bool,
    #[serde(
        default,
        alias = "machine_gun_firing_speed",
        skip_serializing_if = "Option::is_none"
    )]
    firing_speed: Option<f32>,
    #[serde(
        default,
        alias = "missile_salvo",
        skip_serializing_if = "Option::is_none"
    )]
    pub(crate) salvo_size: Option<u8>,
    #[serde(default)]
    pub(crate) cannon_range: CannonRange,
    #[serde(default, rename = "level", skip_serializing)]
    legacy_level: u8,
    #[serde(default, alias = "heavy")]
    high_flame: bool,
    // Older saves stored this setting as the original fuel multiplier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    flame_power: Option<u8>,
    pub cooldown: f32,
    pub recoil: f32,
}

impl Mount {
    fn new(pos: Vec2, outward: Vec2, gun: Option<Gun>) -> Self {
        Self {
            pos,
            outward,
            aim: outward,
            gun,
            target: gun.map_or(Target::Closest, Gun::default_target),
            rate: Rate::Normal,
            air_only: false,
            firing_speed: None,
            salvo_size: match gun {
                Some(Gun::Mortar) => Some(2),
                Some(Gun::Missile) => Some(3),
                _ => None,
            },
            cannon_range: CannonRange::Standard,
            legacy_level: 0,
            high_flame: false,
            flame_power: None,
            cooldown: 0.,
            recoil: 0.,
        }
    }

    pub fn in_camp(self) -> bool {
        self.pos.abs().max_element() < FORT
    }

    pub(crate) fn in_field(self) -> bool {
        self.pos.abs().max_element() > FORT + 1.
    }

    pub fn wall_tile(self) -> Option<WallTile> {
        (!self.in_camp() && !self.in_field()).then(|| WallTile::at(self.outward, self.pos))
    }

    pub fn accepts(self, gun: Gun) -> bool {
        if self.in_field() {
            matches!(
                gun,
                Gun::MachineGun | Gun::HeavyMachineGun | Gun::Flamethrower
            )
        } else {
            match gun {
                Gun::Artillery | Gun::Turret => true,
                Gun::Mortar | Gun::Missile => self.in_camp(),
                _ => !self.in_camp(),
            }
        }
    }

    pub(crate) fn visible_in(self, battle: &Battle) -> bool {
        (battle.phase == Phase::Day || self.gun.is_some())
            && (!self.in_field() || battle.researched(Research::FieldEmplacements))
    }

    pub(crate) fn shots_per_salvo(self, spec: &GunSpec) -> u8 {
        // Launchers in older saves fired once unless their fire rate was set to Hold.
        self.salvo_size
            .unwrap_or(u8::from(self.rate != Rate::Hold))
            .min(spec.max_salvo_size)
    }

    pub(crate) fn target_priority(self, gun: Gun) -> Target {
        match gun {
            Gun::MachineGun if self.rate == Rate::Normal => self.target,
            Gun::HeavyMachineGun | Gun::Turret => self.target,
            _ => gun.default_target(),
        }
    }

    pub(crate) fn firing_speed(self, spec: &GunSpec, limit: f32) -> f32 {
        let speed = self
            .firing_speed
            .filter(|speed| speed.is_finite())
            .unwrap_or_else(|| {
                if self.rate == Rate::Hold {
                    0.
                } else {
                    (spec.interval * self.rate.interval()).recip()
                }
            });
        self.clamp_firing_speed(speed, limit)
    }

    pub(crate) fn set_firing_speed(&mut self, spec: &GunSpec, limit: f32, shots_per_second: f32) {
        let speed = self.clamp_firing_speed(shots_per_second, limit);
        self.cooldown = if speed > 0. {
            self.cooldown * self.firing_speed(spec, limit) / speed
        } else {
            0.
        };
        self.firing_speed = Some(speed);
    }

    fn clamp_firing_speed(self, speed: f32, limit: f32) -> f32 {
        let speed = match self.gun {
            Some(Gun::MachineGun) => speed.round(),
            // Keep artillery active when loading a positive rate below one shot per second.
            Some(Gun::Artillery) if speed > 0. => speed.round().max(1.),
            _ => speed,
        };
        speed.clamp(0., limit)
    }

    pub(crate) fn flame_power(self) -> u8 {
        let code = self.flame_power.unwrap_or(match self.rate {
            Rate::Hold => 0,
            _ if self.high_flame => 4,
            _ => 1,
        });
        (FLAME_POWER_SAVE_CODES.partition_point(|&saved| saved <= code) - 1) as u8
    }

    pub(crate) fn set_flame_power(&mut self, power: u8) {
        if self.flame_power() == 0 {
            self.cooldown = 0.;
        }
        self.flame_power = Some(FLAME_POWER_SAVE_CODES[usize::from(power.min(MAX_FLAME_POWER))]);
    }

    pub(crate) fn flame_range_multiplier(self) -> f32 {
        match self.flame_power() {
            0 => 0.,
            power => (f32::from(power) + 1.) * 0.5,
        }
    }

    pub(crate) fn shot_interval(self, gun: Gun, spec: &GunSpec) -> Option<f32> {
        if let Some(limit) = gun.max_firing_speed() {
            let speed = self.firing_speed(spec, limit);
            return (speed > 0.).then(|| speed.recip());
        }
        match gun {
            Gun::Flamethrower => (self.flame_power() > 0).then_some(spec.interval),
            _ if !gun.fires_salvos() && self.rate == Rate::Hold => None,
            _ => Some(spec.interval),
        }
    }

    pub(crate) fn shot_supply(self, spec: &GunSpec) -> u32 {
        if self.gun == Some(Gun::Flamethrower) {
            spec.flame_fuel(self.flame_power())
        } else {
            spec.supply
        }
    }

    pub(crate) fn weapon_range(self, spec: &GunSpec, bonus_range: f32) -> f32 {
        let range = spec.range + bonus_range;
        match self.gun {
            Some(Gun::Cannon) => range * self.cannon_range.range_multiplier(),
            Some(Gun::Flamethrower) => range * self.flame_range_multiplier(),
            _ => range,
        }
    }

    fn direct_fire_bounds(self) -> Aabb2d {
        // Camp guns can fire over their nearby wall, but the yard behind them blocks direct fire.
        let edge = if self.in_camp() {
            self.pos.dot(self.outward)
        } else if self.in_field() {
            FORT + WALL_DEPTH * 0.5
        } else {
            FORT
        };
        // Permit shots that graze the boundary without entering the yard.
        Aabb2d::new(Vec2::ZERO, Vec2::splat(edge - 0.01))
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub enum EnemyState {
    Emerging(f32),
    Advance,
    Attack {
        time: f32,
        landed: bool,
        barrier: Barrier,
    },
    Breach {
        tile: WallTile,
        crossing: bool,
    },
    Assault {
        tile: WallTile,
        attack: Option<f32>,
    },
    Dead(f32),
    Leap(EnemyLeap),
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct EnemyLeap {
    start: Vec2,
    landing: Vec2,
    pub(crate) progress: f32,
}

impl EnemyLeap {
    const DURATION: f32 = 0.96;
    pub(crate) const TAKEOFF: f32 = 0.18;
    pub(crate) const LANDING: f32 = 0.82;

    pub(crate) fn air_progress(self) -> f32 {
        ((self.progress - Self::TAKEOFF) / (Self::LANDING - Self::TAKEOFF)).clamp(0., 1.)
    }

    pub(crate) fn height(self) -> f32 {
        let flight = self.air_progress();
        4. * flight * (1. - flight)
    }
}

#[derive(Clone, Copy, Default, Serialize, Deserialize)]
pub(crate) enum DeathOrigin {
    #[default]
    Moving,
    Hit(f32),
    Attack(f32),
    Leap(EnemyLeap),
}

#[derive(Serialize, Deserialize)]
pub struct Enemy {
    pub id: u64,
    pub pos: Vec2,
    pub facing: Vec2,
    pub life: f32,
    pub max_life: f32,
    pub kind: Kind,
    #[serde(default)]
    pub(crate) mutation: u8,
    #[serde(default, skip_serializing_if = "crate::hive::Adaptations::is_default")]
    pub(crate) adaptations: crate::hive::Adaptations,
    #[serde(default)]
    pub(crate) haste: bool,
    #[serde(default)]
    pub(crate) shielded: bool,
    #[serde(default)]
    pub(crate) split_released: bool,
    pub boss: bool,
    pub stride: f32,
    pub approach: Vec2,
    #[serde(skip)]
    pub(crate) detour: Option<Vec2>,
    pub damage_flash: f32,
    pub slow: f32,
    pub burn: f32,
    #[serde(default)]
    pub(crate) fence_contact_time: f64,
    pub state: EnemyState,
    #[serde(default)]
    pub(crate) death_origin: DeathOrigin,
}

impl Enemy {
    pub(crate) fn available(&self) -> bool {
        matches!(
            self.state,
            EnemyState::Advance
                | EnemyState::Attack { .. }
                | EnemyState::Breach { .. }
                | EnemyState::Assault { .. }
                | EnemyState::Leap(_)
        )
    }

    fn breach(&self) -> Option<WallTile> {
        match self.state {
            EnemyState::Breach { tile, .. } | EnemyState::Assault { tile, .. } => Some(tile),
            _ => None,
        }
    }

    pub fn size(&self) -> f32 {
        self.kind.size(self.boss)
    }

    pub(crate) fn corpse_lifetime(&self) -> f32 {
        2.5 + self.size() * 0.035
    }

    pub(crate) fn inspectable(&self) -> bool {
        self.life > 0. && !matches!(self.state, EnemyState::Dead(_))
    }

    pub(crate) fn strike_damage(&self, power: f32) -> f32 {
        self.kind.spec().damage
            * power
            * crate::hive::mutation_power(self.mutation)
            * self.adaptations.damage()
            * if self.boss { 1.55 } else { 1. }
    }

    fn releases_spit(&self, time: f32, dt: f32) -> bool {
        let release = self.kind.spec().interval * SPIT_RELEASE;
        self.kind.spits() && time < release && time + dt >= release
    }

    fn spit_effect(&self, target: Vec2) -> (FxKind, Vec2, Vec2, f32, f32) {
        let travel = target - self.pos;
        let distance = travel.length();
        let mouth = (self.size() * 0.22).min(distance * 0.5);
        (
            FxKind::Spit,
            target,
            travel.normalize_or(self.facing),
            self.kind.spec().interval * (ATTACK_IMPACT - SPIT_RELEASE),
            distance - mouth,
        )
    }

    fn stand_off(&self) -> f32 {
        if self.kind.spits() {
            return 122.;
        }
        self.contact_reach()
    }

    fn contact_reach(&self) -> f32 {
        let contact = match self.kind {
            Kind::Bear
            | Kind::Ravager
            | Kind::Hound
            | Kind::Ironback
            | Kind::DreadHound
            | Kind::Razorback
            | Kind::DreadBear => 0.40,
            _ => 0.34,
        };
        12. + self.size() * contact
    }

    fn breach_offset(&self, tile: WallTile) -> Vec2 {
        let room = WALL_TILE_WIDTH * 0.36 - self.size() * 0.10 * FORT_SCALE;
        tile.tangent() * room.max(0.) * ((self.id % 3) as f32 - 1.)
    }

    fn movement_speed(&self, moat: bool) -> f32 {
        let slow = if self.slow > 0. { 0.43 } else { 1. };
        let water = if !self.kind.flies() && moat_clearance(moat, self.pos).is_some() {
            0.52
        } else {
            1.
        };
        self.kind.spec().speed
            * self.adaptations.speed()
            * slow
            * water
            * if self.haste { 1.28 } else { 1. }
    }

    pub fn inside_breach(&self) -> bool {
        matches!(self.state, EnemyState::Breach { tile, crossing: true }
            if self.pos.distance_squared(tile.exit() + self.breach_offset(tile)) < 0.0001)
    }

    fn can_leap(&self) -> bool {
        (self.boss && self.kind == Kind::GraveTitan)
            || self.kind.ability() == crate::hive::Trait::Leap
    }

    fn barrier_clearance(&self) -> f32 {
        23. + self.size() * 0.15
    }

    fn barrier_contact(&self, trap: &Trap, step: Vec2) -> Option<f32> {
        if trap.barrier_health() <= 0. {
            return None;
        }
        let offset = trap.pos - self.pos;
        let length = step.length_squared();
        let closest = if length > 0. {
            (offset.dot(step) / length).clamp(0., 1.)
        } else {
            0.
        };
        ((offset - step * closest).length_squared() <= self.barrier_clearance().powi(2))
            .then_some(closest)
    }

    fn try_leap(
        &mut self,
        landing: Vec2,
        moat: bool,
        hidden_scenery: u64,
        fence: &Perimeter,
        traps: &[Trap],
    ) -> bool {
        let step = landing - self.pos;
        let landing_edge = landing.abs().max_element();
        if landing_edge <= FORT + 8.
            || landing_edge >= self.pos.abs().max_element()
            || moat_clearance(moat, landing).is_some()
            || fence.blocks_entry(self.pos, step)
            || scenery::overlaps(hidden_scenery, landing, self.size() * 0.21)
            || traps.iter().any(|trap| {
                (trap.barrier_health() > 0.
                    && landing.distance_squared(trap.pos) <= self.barrier_clearance().powi(2))
                    || (trap.kind == TrapKind::MetalBarrier
                        && self.barrier_contact(trap, step).is_some())
            })
        {
            return false;
        }
        self.facing = step.normalize();
        self.detour = None;
        self.state = EnemyState::Leap(EnemyLeap {
            start: self.pos,
            landing,
            progress: 0.,
        });
        true
    }

    fn walk(&mut self, step: Vec2, dt: f32, traps: &[Trap]) {
        let blocking = traps
            .iter()
            .filter_map(|trap| {
                self.barrier_contact(trap, step)
                    .map(|closest| (trap, closest))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((trap, _)) = blocking {
            let facing = (trap.pos - self.pos).normalize_or_zero();
            if facing != Vec2::ZERO {
                self.facing = facing;
            }
            self.state = EnemyState::Attack {
                time: 0.,
                landed: false,
                barrier: Barrier::Stakes(trap.id),
            };
            return;
        }
        let distance = step.length();
        if distance > 0. {
            let direction = step / distance;
            let turn = self.facing.angle_to(direction).clamp(-12. * dt, 12. * dt);
            self.facing = self.facing.rotate(Vec2::from_angle(turn));
            self.pos += step;
            let stride_length = match self.kind {
                // Match the planted foot travel baked into the cels at either size.
                Kind::Husk => self.size() * (148. / 256.),
                Kind::RiotHusk => self.size() * (152. / 256.),
                // A planted foot travels 34 pixels over 54% of the walk cycle.
                Kind::GraveTitan => self.size() * (34. / 0.54 / 160.),
                _ => self.kind.stride_length(),
            };
            self.stride = (self.stride + distance / stride_length).fract();
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct Shot {
    pub id: u64,
    pub gun: Gun,
    pub start: Vec2,
    pub end: Vec2,
    pub elapsed: f32,
    pub duration: f32,
    pub damage: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    penetration: Option<f32>,
    pub splash: f32,
    pub target: u64,
    pub arc: f32,
}

impl Shot {
    const HEIGHT_DIRECTION: Vec2 = Vec2::new(0.31, 0.42);

    fn position(&self, t: f32) -> (Vec2, f32) {
        (self.start.lerp(self.end, t), self.arc * 4.0 * t * (1.0 - t))
    }

    fn screen_tangent(displacement: Vec2, arc: f32, t: f32) -> Vec2 {
        displacement + Self::HEIGHT_DIRECTION * arc * (4. - 8. * t)
    }

    pub fn screen_flight(&self, fraction_behind: f32) -> (Vec2, f32) {
        let t = (self.elapsed / self.duration - fraction_behind).clamp(0., 1.);
        let (ground, height) = self.position(t);
        let displacement = self.end - self.start;
        let tangent = Self::screen_tangent(displacement, self.arc, t);
        let direction = if tangent == Vec2::ZERO {
            displacement
        } else {
            tangent
        };
        (
            ground + Self::HEIGHT_DIRECTION * height,
            direction.to_angle(),
        )
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub enum FxKind {
    Muzzle(Gun),
    FlameImpact { start: Vec2, travel: f32 },
    RifleTrace(Vec2),
    Blast(Gun),
    Hit,
    Dirt,
    MineBlast,
    Shock,
    TrapFire,
    Spit,
    Rupture,
    WallImpact { collapse: bool },
    DisturbedGround,
}

#[derive(Serialize, Deserialize)]
pub struct Fx {
    pub id: u64,
    pub kind: FxKind,
    pub pos: Vec2,
    pub facing: Vec2,
    pub age: f32,
    pub life: f32,
    pub size: f32,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub enum Sound {
    Fire(Gun),
    Blast,
    Resupply(Resupply),
    Construction(Construction),
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub enum Construction {
    Weapon,
    WeaponUpgrade,
    Wall,
    Fence,
    FenceWiring,
    Moat,
    WallEquipment(WallEquipment),
    Trap(TrapKind),
}

#[derive(Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum Resupply {
    Ammo,
    Fuel,
}

impl Resupply {
    pub(crate) const ALL: [Self; 2] = [Self::Ammo, Self::Fuel];
    pub(crate) const AMOUNT: u32 = 100;

    pub(crate) fn cost(self) -> u32 {
        match self {
            Self::Ammo => 75,
            Self::Fuel => 90,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Research {
    Rangefinders,
    FuelRecovery,
    SalvageSorting,
    SurveyOptics,
    ClosedLoopStills,
    ReclamationBench,
    CommunityOutreach,
    RadioNetwork,
    Bazookas,
    PrecisionBallistics,
    HardenedCores,
    ExplosiveOrdnance,
    BlastEngineering,
    AreaDenial,
    SustainedBarrage,
    AmmunitionWorks,
    CartridgePress,
    IndustrialSalvage,
    #[serde(alias = "FieldLogistics", alias = "FleetDispatch")]
    Jeep,
    RouteMapping,
    SearchlightDesign,
    EfficientBallasts,
    CannonBlueprints,
    FlamethrowerBlueprints,
    HeavyMachineGunBlueprints,
    MortarBlueprints,
    ArtilleryBlueprints,
    MissileBlueprints,
    TurretBlueprints,
    MunitionsWorkshop,
    AmmunitionAssembly,
    FuelBlending,
    FuelRefinery,
    SalvageDepot,
    MaterialsReprocessing,
    WorkshopMethods,
    LabEquipment,
    ResearchLab,
    FieldRecovery,
    ElectronicsRecovery,
    ExtraBunks,
    Barracks,
    ShelterAnnex,
    CampExpansion,
    FieldEmplacements,
    BroadcastAntenna,
    MetalBarriers,
    TrapCapacity,
    Marines,
    // Preserve the variant name used by older saves.
    MachineGunBlueprints,
}

impl Research {
    pub const ALL: [Self; 49] = [
        Self::Rangefinders,
        Self::FuelRecovery,
        Self::SalvageSorting,
        Self::SurveyOptics,
        Self::ClosedLoopStills,
        Self::ReclamationBench,
        Self::CommunityOutreach,
        Self::RadioNetwork,
        Self::Bazookas,
        Self::PrecisionBallistics,
        Self::HardenedCores,
        Self::ExplosiveOrdnance,
        Self::BlastEngineering,
        Self::AreaDenial,
        Self::SustainedBarrage,
        Self::AmmunitionWorks,
        Self::CartridgePress,
        Self::IndustrialSalvage,
        Self::Jeep,
        Self::RouteMapping,
        Self::SearchlightDesign,
        Self::EfficientBallasts,
        Self::CannonBlueprints,
        Self::FlamethrowerBlueprints,
        Self::HeavyMachineGunBlueprints,
        Self::MortarBlueprints,
        Self::ArtilleryBlueprints,
        Self::MissileBlueprints,
        Self::TurretBlueprints,
        Self::MunitionsWorkshop,
        Self::AmmunitionAssembly,
        Self::FuelBlending,
        Self::FuelRefinery,
        Self::SalvageDepot,
        Self::MaterialsReprocessing,
        Self::WorkshopMethods,
        Self::LabEquipment,
        Self::ResearchLab,
        Self::FieldRecovery,
        Self::ElectronicsRecovery,
        Self::ExtraBunks,
        Self::Barracks,
        Self::ShelterAnnex,
        Self::CampExpansion,
        Self::FieldEmplacements,
        Self::BroadcastAntenna,
        Self::MetalBarriers,
        Self::TrapCapacity,
        Self::Marines,
    ];

    pub(crate) const fn available_in_workshop(self) -> bool {
        // Keep retired projects readable in saves, including their earned production bonuses.
        !matches!(
            self,
            Self::MachineGunBlueprints
                | Self::CartridgePress
                | Self::MunitionsWorkshop
                | Self::AmmunitionAssembly
                | Self::ClosedLoopStills
                | Self::FuelBlending
                | Self::FuelRefinery
                | Self::ReclamationBench
                | Self::IndustrialSalvage
                | Self::SalvageDepot
                | Self::MaterialsReprocessing
                | Self::LabEquipment
                | Self::ResearchLab
                | Self::ElectronicsRecovery
                | Self::ExtraBunks
                | Self::Barracks
                | Self::ShelterAnnex
                | Self::CampExpansion
        )
    }

    pub const fn prerequisite(self) -> Option<Self> {
        match self {
            Self::Rangefinders
            | Self::Jeep
            | Self::CommunityOutreach
            | Self::SearchlightDesign
            | Self::MachineGunBlueprints
            | Self::CannonBlueprints
            | Self::WorkshopMethods
            | Self::ExtraBunks
            | Self::HeavyMachineGunBlueprints => None,
            Self::AmmunitionWorks | Self::FuelRecovery | Self::SalvageSorting => {
                Some(Self::WorkshopMethods)
            }
            Self::RouteMapping => Some(Self::Jeep),
            Self::FieldRecovery => Some(Self::RouteMapping),
            Self::Bazookas => Some(Self::ExplosiveOrdnance),
            Self::Marines => Some(Self::Bazookas),
            Self::SurveyOptics => Some(Self::Rangefinders),
            Self::ClosedLoopStills => Some(Self::FuelRecovery),
            Self::ReclamationBench => Some(Self::SalvageSorting),
            Self::RadioNetwork => Some(Self::CommunityOutreach),
            Self::BroadcastAntenna => Some(Self::RadioNetwork),
            Self::PrecisionBallistics => Some(Self::Rangefinders),
            Self::HardenedCores => Some(Self::PrecisionBallistics),
            Self::ExplosiveOrdnance => Some(Self::CannonBlueprints),
            Self::BlastEngineering => Some(Self::ExplosiveOrdnance),
            Self::AreaDenial => Some(Self::Rangefinders),
            Self::SustainedBarrage => Some(Self::AreaDenial),
            Self::CartridgePress => Some(Self::AmmunitionWorks),
            Self::IndustrialSalvage => Some(Self::ReclamationBench),
            Self::EfficientBallasts => Some(Self::SearchlightDesign),
            Self::FlamethrowerBlueprints => Some(Self::AreaDenial),
            Self::MortarBlueprints => Some(Self::BlastEngineering),
            Self::ArtilleryBlueprints => Some(Self::HardenedCores),
            Self::MissileBlueprints => Some(Self::MortarBlueprints),
            Self::TurretBlueprints => Some(Self::ArtilleryBlueprints),
            Self::MunitionsWorkshop => Some(Self::CartridgePress),
            Self::AmmunitionAssembly => Some(Self::MunitionsWorkshop),
            Self::FuelBlending => Some(Self::ClosedLoopStills),
            Self::FuelRefinery => Some(Self::FuelBlending),
            Self::SalvageDepot => Some(Self::IndustrialSalvage),
            Self::MaterialsReprocessing => Some(Self::SalvageDepot),
            Self::LabEquipment => Some(Self::WorkshopMethods),
            Self::ResearchLab => Some(Self::LabEquipment),
            Self::ElectronicsRecovery => Some(Self::FieldRecovery),
            Self::Barracks => Some(Self::ExtraBunks),
            Self::ShelterAnnex => Some(Self::Barracks),
            Self::CampExpansion => Some(Self::ShelterAnnex),
            Self::FieldEmplacements => Some(Self::FlamethrowerBlueprints),
            Self::TrapCapacity | Self::MetalBarriers => Some(Self::SalvageSorting),
        }
    }

    pub fn spec(self) -> ResearchSpec {
        fn range_effect(weapon: f32, sight: f32) -> String {
            format!(
                "Weapon range +{:.1} m\nSight range +{:.1} m",
                world_to_meters(weapon),
                world_to_meters(sight),
            )
        }

        static RANGEFINDERS_EFFECT: LazyLock<String> =
            LazyLock::new(|| range_effect(RANGEFINDERS_WEAPON_RANGE, RANGEFINDERS_SIGHT_RANGE));
        static SURVEY_OPTICS_EFFECT: LazyLock<String> =
            LazyLock::new(|| range_effect(SURVEY_OPTICS_WEAPON_RANGE, SURVEY_OPTICS_SIGHT_RANGE));

        let (name, effect, points, scrap, image) = match self {
            Self::Rangefinders => (
                "Rangefinders",
                RANGEFINDERS_EFFECT.as_str(),
                6,
                48,
                "art/research/rangefinders.jpg",
            ),
            Self::FuelRecovery => (
                "Fuel recovery",
                "+10 fuel per Scout",
                4,
                33,
                "art/research/fuel-recovery.jpg",
            ),
            Self::SalvageSorting => (
                "Salvage sorting",
                "+11 scrap per Engineer",
                5,
                39,
                "art/research/salvage-sorting.jpg",
            ),
            Self::SurveyOptics => (
                "Survey optics",
                SURVEY_OPTICS_EFFECT.as_str(),
                9,
                74,
                "art/research/survey-optics.jpg",
            ),
            Self::ClosedLoopStills => (
                "Closed-loop stills",
                "+12 fuel per Scout",
                7,
                59,
                "art/research/closed-loop-stills.jpg",
            ),
            Self::ReclamationBench => (
                "Reclamation bench",
                "+14 scrap per Engineer",
                8,
                68,
                "art/research/reclamation-bench.jpg",
            ),
            Self::CommunityOutreach => (
                "Community outreach",
                "+2 survivors",
                12,
                72,
                "art/research/community-outreach.jpg",
            ),
            Self::RadioNetwork => (
                "Radio network",
                "+3 survivors/day",
                22,
                115,
                "art/research/radio-network.jpg",
            ),
            Self::BroadcastAntenna => (
                "Broadcast antenna",
                "Builds a fuel-powered recruitment mast",
                36,
                170,
                "art/research/broadcast-antenna.png",
            ),
            Self::Bazookas => (
                "Bazookas",
                "1 bazooka per 4 soldiers",
                12,
                105,
                "art/research/bazookas.jpg",
            ),
            Self::Marines => (
                "Marines",
                "Upgrades all soldiers\n+50% health and damage",
                18,
                145,
                "art/research/marines.jpg",
            ),
            Self::PrecisionBallistics => (
                "Precision ballistics",
                "Bullets and armor-piercing rounds deal +15% damage",
                9,
                64,
                "art/research/precision-ballistics.jpg",
            ),
            Self::HardenedCores => (
                "Hardened cores",
                "Raises bullet and armor-piercing damage bonus to 30%",
                15,
                112,
                "art/research/hardened-cores.jpg",
            ),
            Self::ExplosiveOrdnance => (
                "Explosive ordnance",
                "Explosive weapons and mines deal +15% damage",
                10,
                70,
                "art/research/explosive-ordnance.jpg",
            ),
            Self::BlastEngineering => (
                "Blast engineering",
                "Explosive shell blast radius +20%",
                17,
                122,
                "art/research/blast-engineering.jpg",
            ),
            Self::AreaDenial => (
                "Area denial",
                "Flame and cannon damage +15%",
                10,
                68,
                "art/research/area-denial.jpg",
            ),
            Self::SustainedBarrage => (
                "Sustained barrage",
                "Flame and cannon fire 20% more often",
                17,
                115,
                "art/research/sustained-barrage.jpg",
            ),
            Self::AmmunitionWorks => (
                "Ammunition works",
                "+29 ammo per Armorer",
                5,
                45,
                "art/research/ammunition-works.jpg",
            ),
            Self::CartridgePress => (
                "Cartridge press",
                "+35 ammo per Armorer",
                10,
                73,
                "art/research/cartridge-press.jpg",
            ),
            Self::IndustrialSalvage => (
                "Industrial salvage",
                "+16 scrap per Engineer",
                15,
                96,
                "art/research/industrial-salvage.jpg",
            ),
            Self::Jeep => (
                "Jeep",
                "Expeditions take 1 day less (minimum 1 day)",
                3,
                24,
                "art/research/field-logistics.jpg",
            ),
            Self::RouteMapping => (
                "Route mapping",
                "Expeditions use 25% less fuel",
                14,
                95,
                "art/research/route-mapping.jpg",
            ),
            Self::SearchlightDesign => (
                "Searchlight design",
                "Unlocks wall-mounted searchlights",
                6,
                40,
                "art/research/searchlight-design.jpg",
            ),
            Self::EfficientBallasts => (
                "Efficient ballasts",
                "Lights run 6 sec per fuel instead of 4",
                12,
                86,
                "art/research/efficient-ballasts.jpg",
            ),
            Self::MachineGunBlueprints => {
                ("Machine gun", "Unlocks machine gun construction", 0, 14, "")
            }
            Self::CannonBlueprints => (
                "Cannon",
                "Unlocks cannon construction",
                3,
                22,
                "art/research/cannon.jpg",
            ),
            Self::FlamethrowerBlueprints => (
                "Flamethrower",
                "Unlocks flamethrower construction",
                7,
                38,
                "art/research/flamethrower.jpg",
            ),
            Self::HeavyMachineGunBlueprints => (
                "Anti-air",
                "Unlocks anti-air construction",
                6,
                34,
                "art/research/heavy-machine-gun.jpg",
            ),
            Self::MortarBlueprints => (
                "Mortar",
                "Unlocks mortar construction",
                8,
                42,
                "art/research/mortar.jpg",
            ),
            Self::ArtilleryBlueprints => (
                "Artillery",
                "Unlocks artillery construction",
                10,
                52,
                "art/research/artillery.jpg",
            ),
            Self::MissileBlueprints => (
                "Missile launcher",
                "Unlocks missile launcher construction",
                16,
                80,
                "art/research/missile-launcher.jpg",
            ),
            Self::TurretBlueprints => (
                "Turret",
                "Unlocks turret construction",
                18,
                88,
                "art/research/turret.jpg",
            ),
            Self::MunitionsWorkshop => (
                "Munitions workshop",
                "+47 ammo per Armorer",
                16,
                104,
                "art/research/munitions-workshop.jpg",
            ),
            Self::AmmunitionAssembly => (
                "Ammunition assembly",
                "+59 ammo per Armorer",
                25,
                169,
                "art/research/ammunition-assembly.jpg",
            ),
            Self::FuelBlending => (
                "Fuel blending",
                "+16 fuel per Scout",
                12,
                92,
                "art/research/fuel-blending.jpg",
            ),
            Self::FuelRefinery => (
                "Fuel refinery",
                "+20 fuel per Scout",
                22,
                151,
                "art/research/fuel-refinery.jpg",
            ),
            Self::SalvageDepot => (
                "Salvage depot",
                "+21 scrap per Engineer",
                19,
                120,
                "art/research/salvage-depot.jpg",
            ),
            Self::MaterialsReprocessing => (
                "Materials reprocessing",
                "+26 scrap per Engineer",
                26,
                175,
                "art/research/materials-reprocessing.jpg",
            ),
            Self::WorkshopMethods => (
                "Workshop methods",
                "+3 research points per Researcher",
                5,
                39,
                "art/research/workshop-methods.jpg",
            ),
            Self::LabEquipment => (
                "Lab equipment",
                "+4 research points per Researcher",
                13,
                83,
                "art/research/lab-equipment.jpg",
            ),
            Self::ResearchLab => (
                "Research lab",
                "+5 research points per Researcher",
                24,
                145,
                "art/research/research-lab.jpg",
            ),
            Self::FieldRecovery => (
                "Field recovery",
                "+1 tech from each returning expedition",
                7,
                48,
                "art/research/field-recovery.jpg",
            ),
            Self::ElectronicsRecovery => (
                "Electronics recovery",
                "+2 tech from each returning expedition",
                16,
                97,
                "art/research/electronics-recovery.jpg",
            ),
            Self::ExtraBunks => (
                "Extra bunks",
                "Camp capacity increases to 48 survivors",
                6,
                50,
                "art/research/extra-bunks.jpg",
            ),
            Self::Barracks => (
                "Barracks",
                "Camp capacity increases to 72 survivors",
                12,
                85,
                "art/research/barracks.jpg",
            ),
            Self::ShelterAnnex => (
                "Shelter annex",
                "Camp capacity increases to 104 survivors",
                21,
                136,
                "art/research/shelter-annex.jpg",
            ),
            Self::CampExpansion => (
                "Camp expansion",
                "Camp capacity increases to 144 survivors",
                32,
                205,
                "art/research/camp-expansion.jpg",
            ),
            Self::FieldEmplacements => (
                "Field emplacements",
                "Unlocks construction at field mounts",
                5,
                40,
                "art/research/field-emplacements.jpg",
            ),
            Self::MetalBarriers => (
                "Metal barriers",
                "Replaces all wooden stakes with metal barriers",
                8,
                45,
                "art/research/metal-barriers.png",
            ),
            Self::TrapCapacity => (
                "Trap capacity",
                "Raises the trap limit from 24 to 36",
                8,
                45,
                "art/research/trap-capacity.jpg",
            ),
        };
        ResearchSpec {
            name,
            effect,
            points,
            scrap,
            image,
        }
    }
}

const RANGEFINDERS_WEAPON_RANGE: f32 = 50.;
const RANGEFINDERS_SIGHT_RANGE: f32 = 140.;
const SURVEY_OPTICS_WEAPON_RANGE: f32 = 35.;
const SURVEY_OPTICS_SIGHT_RANGE: f32 = 100.;

pub struct ResearchSpec {
    pub name: &'static str,
    pub effect: &'static str,
    pub points: u32,
    pub scrap: u32,
    pub image: &'static str,
}

pub(crate) enum ResearchBlocker {
    Complete,
    Retired,
    Daylight,
    Prerequisite(Research),
    Resources { scrap: u32, points: u32 },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum BroadcastPower {
    #[default]
    Off,
    Low,
    Medium,
    High,
}

impl BroadcastPower {
    pub(crate) const ALL: [Self; 4] = [Self::Off, Self::Low, Self::Medium, Self::High];

    pub(crate) fn spec(self) -> (&'static str, u32, RangeInclusive<u32>) {
        match self {
            Self::Off => ("Off", 0, 0..=0),
            Self::Low => ("Low", 30, 1..=3),
            Self::Medium => ("Medium", 70, 2..=5),
            Self::High => ("High", 140, 4..=6),
        }
    }

    pub(crate) fn fuel(self) -> u32 {
        self.spec().1
    }
}

#[derive(Resource, Serialize, Deserialize)]
pub struct Battle {
    pub practice: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) hive: Option<crate::hive::Hive>,
    #[serde(default)]
    pub(crate) local_side: crate::hive::Side,
    #[serde(skip)]
    pub(crate) lan: bool,
    #[serde(skip)]
    pub(crate) lan_guest: bool,
    #[serde(skip)]
    pub(crate) pending_actions: Vec<orders::PlayerOrder>,
    pub phase: Phase,
    pub night: u32,
    #[serde(default)]
    queued_night_skips: u32,
    pub time: f64,
    pub duration: f64,
    pub wall: f32,
    pub wall_max: f32,
    #[serde(default)]
    wall_sections: Vec<WallSection>,
    pub wall_level: u32,
    pub material: Material,
    pub fence: Perimeter,
    #[serde(default)]
    pub moat: bool,
    pub traps: Vec<Trap>,
    #[serde(default)]
    pub(crate) mine_trigger: MineTrigger,
    #[serde(default)]
    pub(crate) hidden_scenery: u64,
    #[serde(skip)]
    navigation: Option<scenery::Navigation>,
    #[serde(default, skip_serializing)]
    tower: bool,
    #[serde(default, skip_serializing)]
    tower_damage: f32,
    #[serde(default, skip_serializing)]
    tower_tile: Option<WallTile>,
    #[serde(default, rename = "watchtowers", skip_serializing)]
    legacy_watchtowers: [Option<Watchtower>; WALL_SIDES.len()],
    #[serde(default, rename = "wall_watchtowers")]
    watchtowers: [Option<Watchtower>; WallTile::COUNT],
    #[serde(default, skip_serializing)]
    searchlight: bool,
    #[serde(default, skip_serializing)]
    light_tile: Option<WallTile>,
    #[serde(default, skip_serializing)]
    beam: bool,
    #[serde(default, skip_serializing)]
    beam_aim: Vec2,
    #[serde(default, skip_serializing)]
    beam_fuel: f32,
    #[serde(default, rename = "searchlights", skip_serializing)]
    legacy_searchlights: [Option<Searchlight>; WALL_SIDES.len()],
    #[serde(default, rename = "wall_searchlights")]
    searchlights: [Option<Searchlight>; WallTile::COUNT],
    pub population: u32,
    pub arrivals: u32,
    #[serde(default, skip_serializing)]
    work: Work,
    #[serde(default)]
    workforce: Option<Workforce>,
    pub last_production: [u32; 3],
    #[serde(default)]
    pub research_points: u32,
    #[serde(default)]
    pub last_research: u32,
    #[serde(default)]
    pub(crate) guards: Vec<Guard>,
    #[serde(default)]
    guard_defense: guard::GuardDefense,
    #[serde(skip)]
    pub(crate) guard_jeep: Option<(bool, Option<bevy::math::bounding::Aabb2d>)>,
    pub expeditions: Expeditions,
    // Keep the original three-entry tuple readable in existing saves.
    #[serde(default)]
    research: [bool; 3],
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    research_upgrades: Vec<Research>,
    #[serde(default)]
    broadcast_power: BroadcastPower,
    pub ammo: u32,
    pub fuel: u32,
    pub scrap: u32,
    pub kills: u32,
    pub night_kills: u32,
    pub mounts: Vec<Mount>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    gun_levels: BTreeMap<Gun, u8>,
    pub enemies: Vec<Enemy>,
    pub shots: Vec<Shot>,
    pub effects: Vec<Fx>,
    #[serde(skip)]
    pub sounds: Vec<Sound>,
    pub light: f32,
    pub total_time: f32,
    next_spawn: f32,
    #[serde(rename = "next_burrow")]
    next_emergence: f32,
    boss_sent: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    finale_time: Option<f64>,
    next_id: u64,
    random: u64,
}

impl Battle {
    pub(crate) fn siege(side: crate::hive::Side) -> Self {
        let mut battle = Self::new(false);
        battle.enable_siege(side);
        battle
    }

    pub(crate) fn enable_siege(&mut self, side: crate::hive::Side) {
        self.practice = false;
        self.local_side = side;
        if self.hive.is_none() {
            self.hive = Some(Default::default());
            for enemy in &mut self.enemies {
                enemy.kind = match enemy.kind {
                    Kind::Burrower | Kind::Crawler => Kind::RootGrub,
                    Kind::Hound | Kind::Feral | Kind::Runner => Kind::SandSpider,
                    Kind::Spitter => Kind::VenomTick,
                    Kind::GraveTitan => Kind::SpringCricket,
                    Kind::Ironback | Kind::Warden | Kind::RiotHusk | Kind::ScrapKnight => {
                        Kind::RhinoBeetle
                    }
                    Kind::DreadBear | Kind::Ogre | Kind::SiegeWarden => Kind::CrownTarantula,
                    Kind::Bloater | Kind::Blisterback => Kind::BroodSpider,
                    Kind::Walker | Kind::Husk => Kind::WoodAnt,
                    _ => Kind::RedScorpion,
                };
            }
        }
    }

    pub(crate) fn winner(&self) -> Option<crate::hive::Side> {
        self.hive.as_ref().and_then(|hive| {
            hive.winner
                .or((self.phase == Phase::Lost).then_some(crate::hive::Side::Hive))
        })
    }

    fn solo_opponent(&self) -> Option<crate::hive::Side> {
        (self.hive.is_some() && !self.lan).then(|| self.local_side.other())
    }

    fn prepare_defender(&mut self) {
        self.restore_wall_sections(WallTile::all());
        self.ammo = 1_000;
        self.fuel = 200;

        for mount in self
            .mounts
            .iter_mut()
            .take(WALL_MOUNT_COUNT)
            .skip(1)
            .step_by(WALL_MOUNTS_PER_SIDE)
        {
            if mount.gun.is_none() {
                *mount = Mount::new(mount.pos, mount.outward, Some(Gun::MachineGun));
            }
        }

        let reinforcements = [
            (2, 0, Gun::HeavyMachineGun),
            (3, WALL_MOUNTS_PER_SIDE, Gun::Cannon),
            (4, 2 * WALL_MOUNTS_PER_SIDE, Gun::HeavyMachineGun),
            (5, 3 * WALL_MOUNTS_PER_SIDE, Gun::Cannon),
            (6, WALL_MOUNT_COUNT, Gun::Mortar),
            (7, 2, Gun::Turret),
        ];
        self.set_defender_gun_level(Gun::MachineGun, 1);
        for (first_night, slot, gun) in reinforcements {
            if self.night < first_night {
                break;
            }
            if let Some(mount) = self.mounts.get_mut(slot)
                && mount.gun != Some(gun)
            {
                *mount = Mount::new(mount.pos, mount.outward, Some(gun));
            }
            self.set_defender_gun_level(gun, first_night);
        }
        if self.night >= 3 && !self.fence.built {
            self.fence.built = true;
            self.fence.restore_panels();
        }
    }

    fn set_defender_gun_level(&mut self, gun: Gun, first_night: u32) {
        let level =
            (1 + self.night.saturating_sub(first_night) / 2).min(u32::from(MAX_GUN_LEVEL)) as u8;
        let current = self.gun_levels.entry(gun).or_insert(level);
        *current = (*current).max(level);
    }

    pub fn new(practice: bool) -> Self {
        let mounts: Vec<_> = WALL_SIDES
            .into_iter()
            .flat_map(|outward| {
                let tangent = Vec2::new(outward.y, -outward.x);
                [-135., 0., 135.].into_iter().map(move |offset| {
                    let gun = (offset == 0.).then_some(Gun::MachineGun);
                    Mount::new(outward * FORT + tangent * offset * FORT_SCALE, outward, gun)
                })
            })
            .chain(CAMP_POSITIONS.map(|(pos, outward)| Mount::new(pos, outward, None)))
            .chain(field_mounts())
            .collect();
        Self {
            practice,
            phase: Phase::Day,
            hive: None,
            local_side: crate::hive::Side::Outpost,
            lan: false,
            lan_guest: false,
            pending_actions: Vec::new(),
            night: 1,
            queued_night_skips: 0,
            time: 0.,
            duration: 0.,
            wall: 640.,
            wall_max: 640.,
            wall_sections: wall::initial_sections(),
            wall_level: 1,
            material: Material::Wood,
            fence: Perimeter::default(),
            moat: false,
            traps: Vec::new(),
            mine_trigger: MineTrigger::default(),
            hidden_scenery: 0,
            navigation: None,
            tower: false,
            tower_damage: 0.,
            searchlight: false,
            tower_tile: None,
            legacy_watchtowers: [None; WALL_SIDES.len()],
            watchtowers: [None; WallTile::COUNT],
            light_tile: None,
            beam: false,
            beam_aim: Vec2::Y,
            beam_fuel: 0.,
            legacy_searchlights: [None; WALL_SIDES.len()],
            searchlights: [None; WallTile::COUNT],
            population: 16,
            arrivals: 0,
            work: Work::Balanced,
            workforce: Some(Workforce::STARTING),
            last_production: [0; 3],
            research_points: 0,
            last_research: 0,
            guards: Vec::new(),
            guard_defense: guard::GuardDefense::default(),
            guard_jeep: None,
            expeditions: Expeditions::default(),
            research: [false; 3],
            research_upgrades: Vec::new(),
            broadcast_power: BroadcastPower::Off,
            ammo: 330,
            fuel: 80,
            scrap: if practice { 155 } else { 103 },
            kills: 0,
            night_kills: 0,
            mounts,
            gun_levels: BTreeMap::new(),
            enemies: Vec::new(),
            shots: Vec::new(),
            effects: Vec::new(),
            sounds: Vec::new(),
            light: 1.,
            total_time: 0.,
            next_spawn: 0.,
            next_emergence: 0.,
            boss_sent: false,
            finale_time: None,
            next_id: 1,
            random: 0x7d1f_d713,
        }
    }

    fn id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub(crate) fn rand(&mut self) -> f32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 7;
        self.random ^= self.random << 17;
        (self.random >> 40) as f32 / 16_777_216.0
    }

    pub(crate) fn expedition_return_day(&self, route: Route) -> u32 {
        let seed = self.random.wrapping_add(u64::from(self.night));
        let mut travel_rng = fastrand::Rng::with_seed(seed);
        self.night
            .saturating_add(travel_rng.u32(self.expedition_days(route)))
    }

    pub fn start_night(&mut self) {
        use crate::hive::Side;

        if self.phase != Phase::Day || self.winner().is_some() {
            return;
        }
        let opponent = self.solo_opponent();
        if opponent == Some(Side::Outpost) {
            self.prepare_defender();
        }
        if let Some(hive) = &mut self.hive {
            if opponent == Some(Side::Hive) {
                hive.begin_automated_night(self.night, &mut fastrand::Rng::new());
            } else {
                hive.begin_night();
            }
        }
        self.restore_legacy_workforce();
        self.deploy_guards();
        self.phase = Phase::Night;
        self.duration = NIGHT_DURATION;
        self.time = 0.;
        self.next_spawn = 0.15;
        self.next_emergence = FIRST_EMERGENCE;
        self.night_kills = 0;
        self.boss_sent = false;
        self.finale_time = None;
    }

    pub(crate) fn restore_legacy_jeep(&mut self) {
        let had_jeep = std::mem::take(&mut self.expeditions.legacy_jeeps) > 0;
        if had_jeep || self.researched(Research::Jeep) {
            self.research_upgrades
                .retain(|&research| research != Research::Jeep);
            self.research_upgrades.push(Research::Jeep);
        }
    }

    pub fn researched(&self, research: Research) -> bool {
        research == Research::MachineGunBlueprints
            || self
                .research
                .get(research as usize)
                .map_or_else(|| self.research_upgrades.contains(&research), |&done| done)
    }

    pub(crate) fn gun_unlocked(&self, gun: Gun) -> bool {
        gun.blueprint()
            .is_none_or(|project| self.researched(project))
    }

    pub(crate) fn gun_upgrade_unlocked(&self, gun: Gun) -> bool {
        self.gun_unlocked(gun) || self.mounts.iter().any(|mount| mount.gun == Some(gun))
    }

    pub(crate) fn gun_level(&self, gun: Gun) -> u8 {
        self.gun_levels
            .get(&gun)
            .copied()
            .unwrap_or(1)
            .clamp(1, MAX_GUN_LEVEL)
    }

    pub(crate) fn gun_spec(&self, gun: Gun) -> GunSpec {
        let mut spec = gun.spec_at_level(self.gun_level(gun));
        if matches!(gun, Gun::Cannon | Gun::Flamethrower)
            && self.researched(Research::SustainedBarrage)
        {
            spec.interval /= 1.2;
        }
        spec
    }

    pub(crate) fn gun_upgrade_cost(&self, gun: Gun) -> Option<u32> {
        let level = self.gun_level(gun);
        (level < MAX_GUN_LEVEL).then(|| gun.spec().build * u32::from(level))
    }

    pub(crate) fn weapon_damage_bonus(&self, kind: DamageKind) -> f32 {
        match kind {
            DamageKind::Bullet | DamageKind::Piercing
                if self.researched(Research::HardenedCores) =>
            {
                1.30
            }
            DamageKind::Bullet | DamageKind::Piercing
                if self.researched(Research::PrecisionBallistics) =>
            {
                1.15
            }
            DamageKind::Explosive if self.researched(Research::ExplosiveOrdnance) => 1.15,
            DamageKind::Fire | DamageKind::Fragmentation
                if self.researched(Research::AreaDenial) =>
            {
                1.15
            }
            _ => 1.,
        }
    }

    pub(crate) fn weapon_splash_bonus(&self, kind: DamageKind) -> f32 {
        if kind == DamageKind::Explosive && self.researched(Research::BlastEngineering) {
            1.2
        } else {
            1.
        }
    }

    pub(crate) fn sight_area(&self) -> SightArea {
        let mut radius = 750.;
        if self.researched(Research::SurveyOptics) {
            radius += RANGEFINDERS_SIGHT_RANGE + SURVEY_OPTICS_SIGHT_RANGE;
        } else if self.researched(Research::Rangefinders) {
            radius += RANGEFINDERS_SIGHT_RANGE;
        }
        let mut sight = SightArea {
            radius,
            positive_extension: Vec2::ZERO,
            negative_extension: Vec2::ZERO,
        };
        let (tower_sight, _) = self.watchtower_bonuses();
        for tower in self.active_watchtowers() {
            let extension = tower.tile.outward() * tower_sight;
            sight.positive_extension = sight.positive_extension.max(extension);
            sight.negative_extension = sight.negative_extension.max(-extension);
        }
        if self.phase == Phase::Day {
            sight.radius = sight.farthest();
            sight.positive_extension = Vec2::ZERO;
            sight.negative_extension = Vec2::ZERO;
        }
        sight
    }

    pub fn sight_range(&self) -> f32 {
        self.sight_area().farthest()
    }

    pub fn can_see(&self, pos: Vec2) -> bool {
        self.can_see_with_sight(pos, self.sight_area())
    }

    fn can_see_with_sight(&self, pos: Vec2, sight: SightArea) -> bool {
        sight.normalized(pos).length_squared() < 1. || self.searchlight_clarity(pos).is_some()
    }

    pub(crate) fn research_blocker(&self, research: Research) -> Option<ResearchBlocker> {
        if self.researched(research) {
            return Some(ResearchBlocker::Complete);
        }
        if !research.available_in_workshop() {
            return Some(ResearchBlocker::Retired);
        }
        if self.phase != Phase::Day {
            return Some(ResearchBlocker::Daylight);
        }
        if let Some(required) = research.prerequisite()
            && !self.researched(required)
        {
            return Some(ResearchBlocker::Prerequisite(required));
        }
        let spec = research.spec();
        let scrap = spec.scrap.saturating_sub(self.scrap);
        let points = spec.points.saturating_sub(self.research_points);
        (scrap > 0 || points > 0).then_some(ResearchBlocker::Resources { scrap, points })
    }

    pub fn can_research(&self, research: Research) -> bool {
        self.research_blocker(research).is_none()
    }

    pub fn complete_research(&mut self, research: Research) {
        self.restore_legacy_workforce();
        if self.can_research(research) {
            let spec = research.spec();
            self.research_points -= spec.points;
            self.scrap -= spec.scrap;
            self.mark_researched(research);
        }
    }

    fn mark_researched(&mut self, research: Research) {
        if let Some(done) = self.research.get_mut(research as usize) {
            *done = true;
        } else {
            self.research_upgrades.push(research);
        }
        if research == Research::MetalBarriers {
            self.replace_wooden_stakes();
        }
    }

    pub(crate) fn hostiles(&self) -> usize {
        self.enemies
            .iter()
            .filter(|e| {
                !matches!(e.state, EnemyState::Dead(_))
                    || (e.kind == Kind::BroodSpider && !e.split_released)
            })
            .count()
    }

    pub fn restore_legacy_mounts(&mut self) {
        // Older saves stored all weapons on the wall. Move any that require a camp mount.
        self.mounts
            .extend(CAMP_POSITIONS.map(|(pos, outward)| Mount::new(pos, outward, None)));
        for slot in 0..WALL_MOUNT_COUNT {
            let wall = self.mounts[slot];
            if let Some(gun) = wall.gun.filter(|&gun| !wall.accepts(gun)) {
                self.recover_camp_weapon(wall, gun);
                self.mounts[slot] = Mount::new(wall.pos, wall.outward, None);
            }
        }
    }

    pub(crate) fn restore_field_emplacements(&mut self) {
        // The original field emplacements held launchers.
        for slot in CAMP_MOUNT_COUNT..self.mounts.len() {
            let mount = self.mounts[slot];
            if let Some(gun) = mount.gun {
                self.recover_camp_weapon(mount, gun);
            }
        }
        self.mounts.truncate(CAMP_MOUNT_COUNT);
        self.mounts.extend(field_mounts());
    }

    pub(crate) fn restore_legacy_gun_levels(&mut self) {
        for mount in &self.mounts {
            if let Some(gun) = mount.gun
                && mount.legacy_level > 1
            {
                let level = self.gun_levels.entry(gun).or_insert(1);
                *level = (*level).max(mount.legacy_level.min(MAX_GUN_LEVEL));
            }
        }
    }

    fn recover_camp_weapon(&mut self, mount: Mount, gun: Gun) {
        if let Some(camp) = self.mounts[WALL_MOUNT_COUNT..CAMP_MOUNT_COUNT]
            .iter_mut()
            .find(|camp| camp.gun.is_none() && camp.accepts(gun))
        {
            *camp = Mount {
                pos: camp.pos,
                outward: camp.outward,
                ..mount
            };
        } else {
            const LEGACY_GUN_UPGRADE_COST_PER_LEVEL: u32 = 25;
            let upgrades = (1..u32::from(mount.legacy_level))
                .map(|level| level * LEGACY_GUN_UPGRADE_COST_PER_LEVEL)
                .sum::<u32>();
            self.scrap = self.scrap.saturating_add(gun.spec().build + upgrades);
        }
    }

    pub fn can_install(&self, slot: usize, gun: Gun) -> bool {
        let Some(mount) = self.mounts.get(slot) else {
            return false;
        };
        self.phase == Phase::Day
            && mount.gun != Some(gun)
            && mount.accepts(gun)
            && self.gun_unlocked(gun)
            && self.scrap >= gun.spec().build
            && self.mount_supported(mount)
            && (!mount.in_field()
                || (self.researched(Research::FieldEmplacements)
                    && self.traps.iter().all(|trap| {
                        mount.pos.distance(trap.pos)
                            >= FIELD_EMPLACEMENT_RADIUS + trap.kind.footprint()
                    })))
    }

    pub fn install(&mut self, slot: usize, gun: Gun) -> bool {
        if !self.can_install(slot, gun) {
            return false;
        }
        self.scrap -= gun.spec().build;
        let mount = &mut self.mounts[slot];
        *mount = Mount::new(mount.pos, mount.outward, Some(gun));
        self.sounds.push(Sound::Construction(Construction::Weapon));
        true
    }

    pub(crate) fn sell_gun(&mut self, slot: usize) {
        if self.phase == Phase::Day
            && let Some(mount) = self.mounts.get_mut(slot)
            && let Some(gun) = mount.gun
        {
            *mount = Mount::new(mount.pos, mount.outward, None);
            self.scrap = self.scrap.saturating_add(gun.sell_value());
        }
    }

    pub(crate) fn upgrade_gun(&mut self, gun: Gun) {
        if self.phase == Phase::Day
            && self.gun_upgrade_unlocked(gun)
            && let Some(cost) = self.gun_upgrade_cost(gun)
            && self.scrap >= cost
        {
            let level = self.gun_level(gun);
            self.gun_levels.insert(gun, level + 1);
            self.scrap -= cost;
            self.sounds
                .push(Sound::Construction(Construction::WeaponUpgrade));
        }
    }

    pub(crate) const WALL_REINFORCE_HEALTH: f32 = 165.;

    pub fn reinforce(&mut self) {
        let cost = self.wall_level * 32;
        if self.phase == Phase::Day && self.scrap >= cost {
            self.scrap -= cost;
            self.wall_level += 1;
            self.strengthen_sections(Self::WALL_REINFORCE_HEALTH);
            self.sounds.push(Sound::Construction(Construction::Wall));
        }
    }

    pub fn upgrade_material(&mut self) {
        let Some((material, cost, health)) = self.material.upgrade() else {
            return;
        };
        if self.phase != Phase::Day || self.scrap < cost {
            return;
        }
        self.scrap -= cost;
        self.material = material;
        self.strengthen_sections(health);
        self.sounds.push(Sound::Construction(Construction::Wall));
    }

    pub fn build_fence(&mut self) {
        if self.phase == Phase::Day && !self.fence.built && self.scrap >= 39 {
            self.scrap -= 39;
            self.fence.built = true;
            self.fence.restore_panels();
            self.sounds.push(Sound::Construction(Construction::Fence));
        }
    }

    pub fn upgrade_fence(&mut self) {
        if self.phase == Phase::Day
            && self.fence.built
            && let Some((tier, cost)) = self.fence.tier.upgrade()
            && self.scrap >= cost
        {
            self.scrap -= cost;
            self.fence.tier = tier;
            self.fence.restore_panels();
            self.sounds.push(Sound::Construction(Construction::Fence));
        }
    }

    pub fn electrify(&mut self) {
        if self.phase == Phase::Day
            && self.fence.has_standing_panels()
            && !self.fence.electric
            && self.scrap >= 49
        {
            self.scrap -= 49;
            self.fence.electric = true;
            self.sounds
                .push(Sound::Construction(Construction::FenceWiring));
        }
    }

    pub(crate) fn fence_power_enabled(&self) -> bool {
        self.fence.night_power
    }

    pub(crate) fn fence_powered(&self) -> bool {
        self.phase == Phase::Night
            && self.fence_power_enabled()
            && self.fence.electric
            && self.fence.has_standing_panels()
            && self.fuel > 0
    }

    pub(crate) fn toggle_fence_power(&mut self) {
        if self.phase != Phase::Lost && self.fence.built && self.fence.electric {
            self.fence.night_power = !self.fence.night_power;
        }
    }

    pub const MOAT_COST: u32 = 65;

    pub fn dig_moat(&mut self) {
        if self.phase == Phase::Day && !self.moat && self.scrap >= Self::MOAT_COST {
            self.scrap -= Self::MOAT_COST;
            self.moat = true;
            self.hidden_scenery = scenery::clear_moat(self.hidden_scenery);
            self.sounds.push(Sound::Construction(Construction::Moat));
        }
    }

    pub(crate) fn watchtowers(&self) -> impl Iterator<Item = Watchtower> + use<> {
        self.watchtowers.into_iter().flatten()
    }

    pub(crate) fn watchtower(&self, tile: WallTile) -> Option<Watchtower> {
        self.watchtowers.get(tile.index()).copied().flatten()
    }

    pub(crate) fn active_watchtowers(&self) -> impl Iterator<Item = Watchtower> + '_ {
        self.watchtowers()
            .filter(|tower| self.wall_section(tower.tile).integrity > 0.)
    }

    pub(crate) fn watchtower_position(&self, tile: WallTile) -> Vec2 {
        if self.searchlights[tile.index()].is_some() {
            // Leave room for both structures when a tower shares a searchlight slot.
            tile.center() - tile.outward() * 34.
        } else {
            WallEquipment::Watchtower.position(tile)
        }
    }

    pub(crate) fn sell_watchtower(&mut self, tile: WallTile) -> bool {
        if self.phase != Phase::Day
            || self.wall_section(tile).integrity <= 0.
            || self.watchtowers[tile.index()].take().is_none()
        {
            return false;
        }
        self.scrap = self.scrap.saturating_add(Watchtower::SELL_VALUE);
        true
    }

    pub(crate) fn wall_build_position(&self, tile: WallTile) -> Vec2 {
        if self.searchlight(tile).is_some() {
            self.watchtower_position(tile)
        } else {
            tile.center()
        }
    }

    fn watchtower_bonuses(&self) -> (f32, f32) {
        match self.material {
            Material::Wood => (125., 92.),
            Material::Metal => (175., 117.),
            Material::Stone => (225., 142.),
        }
    }

    pub(crate) fn restore_legacy_watchtower(&mut self) {
        for tower in std::mem::take(&mut self.legacy_watchtowers)
            .into_iter()
            .flatten()
        {
            if let Some(slot) = self.watchtowers.get_mut(tower.tile.index()) {
                slot.get_or_insert(tower);
            }
        }
        if !std::mem::take(&mut self.tower) || self.watchtowers().next().is_some() {
            return;
        }
        let tile = self
            .tower_tile
            .take()
            .filter(|tile| WallEquipment::tiles().any(|slot| slot == *tile))
            .unwrap_or_else(|| WallEquipment::Watchtower.legacy_tile());
        self.watchtowers[tile.index()] = Some(Watchtower {
            tile,
            damage: self.tower_damage,
        });
    }

    fn hit_watchtower(&mut self, tile: WallTile, damage: f32) {
        let tower = self.watchtowers[tile.index()].as_mut().unwrap();
        tower.damage = (tower.damage + damage * self.material.protection()).min(WATCHTOWER_HEALTH);
        let destroyed = tower.damage == WATCHTOWER_HEALTH;
        if destroyed {
            self.watchtowers[tile.index()] = None;
            self.remove_watchtower_casualties(tile);
        }
        let pos = self.watchtower_position(tile);
        let (life, size) = if destroyed { (0.8, 84.) } else { (0.4, 38.) };
        self.effect(FxKind::Dirt, pos, tile.outward(), life, size);
    }

    pub(crate) fn wall_equipment_blocker(
        &self,
        equipment: WallEquipment,
        tile: WallTile,
    ) -> Option<EngineeringBlocker> {
        use EngineeringBlocker::{Daylight, NoWallSlot, Resources};

        if self.phase != Phase::Day {
            return Some(Daylight);
        }
        if equipment == WallEquipment::Searchlight && !self.researched(Research::SearchlightDesign)
        {
            return Some(EngineeringBlocker::Research(Research::SearchlightDesign));
        }
        if !self.wall_equipment_slot_open(equipment, tile) {
            return Some(NoWallSlot);
        }
        (self.scrap < equipment.cost()).then_some(Resources)
    }

    pub(crate) fn wall_equipment_slot_open(
        &self,
        equipment: WallEquipment,
        tile: WallTile,
    ) -> bool {
        if !WallEquipment::tiles().any(|slot| tile == slot)
            || self.wall_section(tile).integrity <= 0.
            || self.watchtowers[tile.index()].is_some()
        {
            return false;
        }
        if self.searchlights[tile.index()].is_none() {
            return true;
        }
        // A side with two searchlights can still take one watchtower.
        equipment == WallEquipment::Watchtower
            && WallEquipment::tiles()
                .filter(|slot| slot.side() == tile.side())
                .all(|slot| {
                    self.searchlights[slot.index()].is_some()
                        && self.watchtowers[slot.index()].is_none()
                })
    }

    pub fn can_place_wall_equipment(&self, equipment: WallEquipment, tile: WallTile) -> bool {
        self.wall_equipment_blocker(equipment, tile).is_none()
    }

    pub fn place_wall_equipment(&mut self, equipment: WallEquipment, tile: WallTile) -> bool {
        if !self.can_place_wall_equipment(equipment, tile) {
            return false;
        }
        self.scrap -= equipment.cost();
        match equipment {
            WallEquipment::Watchtower => {
                self.watchtowers[tile.index()] = Some(Watchtower::new(tile));
            }
            WallEquipment::Searchlight => {
                self.searchlights[tile.index()] = Some(Searchlight::new(tile));
            }
        }
        self.sounds
            .push(Sound::Construction(Construction::WallEquipment(equipment)));
        true
    }

    pub(crate) fn trap_limit(&self) -> usize {
        if self.researched(Research::TrapCapacity) {
            36
        } else {
            24
        }
    }

    pub(crate) fn trap_choices(&self) -> [TrapKind; 5] {
        [
            TrapKind::Mine,
            self.trap_for_construction(TrapKind::Stakes),
            TrapKind::Pit,
            TrapKind::Fire,
            TrapKind::Shock,
        ]
    }

    pub(crate) fn trap_for_construction(&self, kind: TrapKind) -> TrapKind {
        if kind == TrapKind::Stakes && self.researched(Research::MetalBarriers) {
            TrapKind::MetalBarrier
        } else {
            kind
        }
    }

    pub(crate) fn trap_build_count(&self, kind: TrapKind) -> Result<usize, EngineeringBlocker> {
        if self.phase != Phase::Day {
            return Err(EngineeringBlocker::Daylight);
        }
        let kind = self.trap_for_construction(kind);
        if kind == TrapKind::MetalBarrier && !self.researched(Research::MetalBarriers) {
            return Err(EngineeringBlocker::Research(Research::MetalBarriers));
        }
        let slots = self.trap_limit().saturating_sub(self.traps.len());
        if slots == 0 {
            return Err(EngineeringBlocker::AtLimit);
        }
        let count = [self.scrap, self.ammo, self.fuel]
            .into_iter()
            .zip(kind.cost())
            .filter_map(|(balance, cost)| balance.checked_div(cost))
            .fold(slots, |count, affordable| count.min(affordable as usize));
        if count == 0 {
            return Err(EngineeringBlocker::Resources);
        }
        Ok(count)
    }

    pub(crate) fn trap_build_blocker(&self, kind: TrapKind) -> Option<EngineeringBlocker> {
        self.trap_build_count(kind).err()
    }

    pub fn can_build_trap(&self, kind: TrapKind) -> bool {
        self.trap_build_blocker(kind).is_none()
    }

    pub fn can_place_trap(&self, kind: TrapKind, pos: Vec2) -> bool {
        let radius = self.trap_for_construction(kind).footprint();
        let edge = pos.abs().max_element();
        self.can_build_trap(kind)
            && edge > FORT + radius + 12.
            && edge + radius <= FIELD - 35.
            && pos.length() + radius <= self.sight_range()
            && !(self.fence.built && (edge - FENCE).abs() < radius + 10.)
            && !(self.moat
                && (MOAT_INNER - radius - 4. ..=MOAT_OUTER + radius + 4.).contains(&edge))
            && !self.trap_overlaps_gate_approach(pos, radius)
            && !scenery::overlaps(self.hidden_scenery, pos, radius)
            && self.mounts[CAMP_MOUNT_COUNT..]
                .iter()
                .all(|mount| pos.distance(mount.pos) >= FIELD_EMPLACEMENT_RADIUS + radius)
            && self.traps.iter().all(|other| {
                let spacing = (radius + other.kind.footprint() + 6.).max(48.);
                other.pos.distance_squared(pos) >= spacing * spacing
            })
    }

    fn trap_overlaps_gate_approach(&self, pos: Vec2, radius: f32) -> bool {
        let outer_edge = if self.moat {
            MOAT_OUTER
        } else if self.fence.built {
            FENCE
        } else {
            FORT
        };
        // The gates and bridge share a centerline. Leave room for a Jeep past the last crossing.
        let half_width = WALL_TILE_WIDTH * 0.5;
        let min = Vec2::new(GATE_POS.x - half_width, -outer_edge - JEEP_SIZE.y);
        let max = Vec2::new(GATE_POS.x + half_width, GATE_POS.y);
        pos.distance_squared(pos.clamp(min, max)) < radius * radius
    }

    pub(crate) fn resize_legacy_fort(&mut self) {
        // Perimeter positions expand with the fort, tapering to the original spawn boundary.
        let resize = |pos: Vec2| {
            let old_moat = MOAT_OUTER / FORT_SCALE;
            let edge = pos.abs().max_element();
            let blend = ((FIELD - edge) / (FIELD - old_moat)).clamp(0., 1.);
            pos * 1.0_f32.lerp(FORT_SCALE, blend)
        };
        for mount in &mut self.mounts {
            mount.pos *= FORT_SCALE;
        }
        for section in &mut self.wall_sections {
            section.scar *= FORT_SCALE;
        }
        for guard in &mut self.guards {
            guard.pos = resize(guard.pos);
        }
        for enemy in &mut self.enemies {
            enemy.pos = resize(enemy.pos);
        }
        for trap in &mut self.traps {
            trap.pos = resize(trap.pos);
        }
        for shot in &mut self.shots {
            shot.start = resize(shot.start);
            shot.end = resize(shot.end);
        }
        for effect in &mut self.effects {
            effect.pos = resize(effect.pos);
            match &mut effect.kind {
                FxKind::RifleTrace(end) => *end = resize(*end),
                FxKind::FlameImpact { start, .. } => *start = resize(*start),
                _ => {}
            }
        }
        if self.moat {
            self.hidden_scenery = scenery::clear_moat(self.hidden_scenery);
        }
    }

    pub(crate) fn keep_saved_traps_clear(&mut self) {
        for trap in &self.traps {
            self.hidden_scenery = scenery::hide_at(self.hidden_scenery, trap.pos, 24.);
        }
    }

    pub fn place_trap(&mut self, kind: TrapKind, pos: Vec2) -> bool {
        let kind = self.trap_for_construction(kind);
        if !self.can_place_trap(kind, pos) {
            return false;
        }
        let [scrap, ammo, fuel] = kind.cost();
        self.scrap -= scrap;
        self.ammo -= ammo;
        self.fuel -= fuel;
        let id = self.id();
        self.traps.push(Trap {
            id,
            pos,
            kind,
            charges: kind.charges(),
            cooldown: 0.,
            barrier_health: kind.barrier_max_health(),
        });
        self.sounds
            .push(Sound::Construction(Construction::Trap(kind)));
        true
    }

    pub(crate) fn replace_wooden_stakes(&mut self) {
        if !self.researched(Research::MetalBarriers) {
            return;
        }
        for trap in self
            .traps
            .iter_mut()
            .filter(|trap| trap.kind == TrapKind::Stakes)
        {
            let condition = trap.condition();
            trap.kind = TrapKind::MetalBarrier;
            trap.barrier_health = Some(METAL_BARRIER_HEALTH * condition);
        }
    }

    pub(crate) fn can_resupply(&self, supply: Resupply) -> bool {
        let stock = match supply {
            Resupply::Ammo => self.ammo,
            Resupply::Fuel => self.fuel,
        };
        self.phase == Phase::Night
            && self.scrap >= supply.cost()
            && stock <= u32::MAX - Resupply::AMOUNT
    }

    pub(crate) fn resupply(&mut self, supply: Resupply) -> bool {
        if !self.can_resupply(supply) {
            return false;
        }
        self.scrap -= supply.cost();
        match supply {
            Resupply::Ammo => self.ammo += Resupply::AMOUNT,
            Resupply::Fuel => self.fuel += Resupply::AMOUNT,
        }
        self.sounds.push(Sound::Resupply(supply));
        true
    }

    pub fn apply_cheat(&mut self, unlock_research: bool) {
        match self.phase {
            Phase::Day => self.night = self.night.saturating_add(1),
            Phase::Night => self.queued_night_skips = self.queued_night_skips.saturating_add(1),
            Phase::Lost => return,
        }
        self.ammo = self.ammo.saturating_add(10_000);
        self.fuel = self.fuel.saturating_add(10_000);
        self.scrap = self.scrap.saturating_add(10_000);
        self.research_points = self.research_points.saturating_add(10_000);
        self.population = self.population.saturating_add(10);
        if unlock_research {
            for research in Research::ALL {
                if research.available_in_workshop() && !self.researched(research) {
                    self.mark_researched(research);
                }
            }
        }
        if self.phase == Phase::Night {
            self.sync_guard_roster();
        }
    }

    fn next_day(&self) -> u32 {
        self.night
            .saturating_add(1)
            .saturating_add(self.queued_night_skips)
    }

    pub(crate) fn next_dawn_arrivals_range(&self) -> RangeInclusive<u32> {
        let (base_min, base_max) = self.base_dawn_arrivals_range().into_inner();
        let (_, _, recruits) = self.forecast_broadcast().spec();
        let (recruits_min, recruits_max) = recruits.into_inner();
        (base_min + recruits_min)..=(base_max + recruits_max)
    }

    pub(crate) fn has_broadcast_antenna(&self) -> bool {
        self.researched(Research::BroadcastAntenna)
    }

    pub(crate) fn broadcast_power(&self) -> BroadcastPower {
        if self.has_broadcast_antenna() {
            self.broadcast_power
        } else {
            BroadcastPower::Off
        }
    }

    pub(crate) fn set_broadcast_power(&mut self, power: BroadcastPower) {
        if self.phase == Phase::Day && self.has_broadcast_antenna() {
            self.broadcast_power = power;
        }
    }

    pub(crate) fn forecast_broadcast(&self) -> BroadcastPower {
        self.funded_broadcast(self.fuel.saturating_add(self.production().supplies[1]))
    }

    fn funded_broadcast(&self, fuel: u32) -> BroadcastPower {
        let power = self.broadcast_power();
        if fuel >= power.fuel() {
            power
        } else {
            BroadcastPower::Off
        }
    }

    fn base_dawn_arrivals_range(&self) -> RangeInclusive<u32> {
        let expected = 2
            + self.next_day().div_ceil(2).min(6)
            + u32::from(self.researched(Research::CommunityOutreach)) * 2
            + u32::from(self.researched(Research::RadioNetwork)) * 3;
        (expected - 1)..=(expected + 1)
    }

    pub fn tick(&mut self, step: f64) {
        use crate::hive::Side;

        if self.phase == Phase::Lost || self.winner().is_some() {
            return;
        }
        let dt = step as f32;
        self.tick_wall(dt);
        for fx in &mut self.effects {
            fx.age += dt;
        }
        self.effects.retain(|fx| fx.age < fx.life);
        self.total_time += dt;
        if self.phase == Phase::Night {
            self.time += step;
            // Substeps can accumulate a rounding error smaller than a nanosecond.
            if self.duration - self.time < 1e-9 {
                self.time = self.duration;
            }
            if self.hive.is_some() {
                self.spawn_hive_wave();
            } else {
                self.spawn_wave();
            }
            self.tick_searchlights(dt);
            self.tick_guards(dt);
        }
        self.move_enemies(dt);
        self.tick_fence(step);
        if self.phase != Phase::Night {
            self.extinguish_searchlights();
            return;
        }
        self.defenses(dt);
        self.fire(dt);
        self.projectiles(dt);
        let hive_finished = self
            .hive
            .as_ref()
            .is_none_or(|hive| hive.spawned == hive.wave.len());
        if self.time >= self.duration && hive_finished && self.hostiles() == 0 {
            let opponent = self.solo_opponent();
            if let Some(hive) = &mut self.hive {
                if self.night >= crate::hive::Hive::NIGHTS {
                    hive.winner = Some(Side::Outpost);
                    return;
                }
                if opponent == Some(Side::Hive) {
                    hive.end_wave();
                } else {
                    hive.dawn();
                }
            }
            let next_day = self.next_day();
            self.arrivals = if opponent == Some(Side::Outpost) {
                2
            } else {
                let income = self.production();
                self.last_production = income.supplies;
                self.last_research = income.research;
                self.ammo = self.ammo.saturating_add(income.supplies[0]);
                self.fuel = self.fuel.saturating_add(income.supplies[1]);
                let (_, fuel_cost, recruits) = self.funded_broadcast(self.fuel).spec();
                self.fuel -= fuel_cost;
                self.scrap = self.scrap.saturating_add(income.supplies[2]);
                self.research_points = self.research_points.saturating_add(income.research);
                // Keep arrivals independent of the random rolls for returning expeditions.
                let mut arrivals_rng = fastrand::Rng::with_seed(self.random ^ u64::from(next_day));
                arrivals_rng.u32(self.base_dawn_arrivals_range()) + arrivals_rng.u32(recruits)
            };
            self.guards.clear();
            self.guard_defense = guard::GuardDefense::default();
            self.phase = Phase::Day;
            self.shots.clear();
            self.extinguish_searchlights();
            self.night = next_day;
            self.queued_night_skips = 0;
            self.population = self.population.saturating_add(self.arrivals);
            if opponent != Some(Side::Outpost) {
                self.resolve_expeditions();
            }
        }
    }

    fn spawn_hive_wave(&mut self) {
        let hive = self.hive.as_mut().unwrap();
        let Some(hatch) = hive.wave.get(hive.spawned).copied() else {
            return;
        };
        if self.time < hive.next_hatch {
            return;
        }
        hive.spawned += 1;
        let interval = (self.duration - 4.) / hive.wave.len() as f64;
        hive.next_hatch = crate::hive::Hive::FIRST_HATCH + hive.spawned as f64 * interval;
        let bearing = hatch
            .approach
            .bearing()
            .rotate(Vec2::from_angle((self.rand() - 0.5) * 0.48));
        if hatch.kind.hatch_count() > 1 {
            self.spawn_hive_group(hatch.kind, bearing);
        } else if hatch.kind.ability() == crate::hive::Trait::Burrow {
            let before = self.enemies.len();
            self.spawn_emerging(hatch.kind, bearing);
            if self.enemies.len() == before {
                self.spawn_from(hatch.kind, false, bearing);
            }
        } else {
            self.spawn_from(hatch.kind, hatch.kind == Kind::CrownTarantula, bearing);
        }
    }

    fn spawn_wave(&mut self) {
        if self.time >= self.duration {
            return;
        }
        let progress = self.time / self.duration;
        if self.time >= f64::from(self.next_emergence) {
            let interval = (21. - self.night as f32 * 2.).max(7.);
            let emergence = ((self.next_emergence - FIRST_EMERGENCE) / interval).round() as usize;
            let roster = Kind::GROUND_SPAWNS;
            let kind = roster[(self.night.saturating_sub(1) as usize + emergence) % roster.len()];
            let bearing = Vec2::from_angle(self.spawn_angle());
            self.spawn_emerging(kind, bearing);
            self.next_emergence += interval;
        }
        self.spawn_finale(progress);
        if self.time < f64::from(self.next_spawn) {
            return;
        }
        let escalation = self.night.saturating_sub(1);
        let surge =
            ((DIFFICULTY_RAMP_RATE * progress).exp_m1() / DIFFICULTY_RAMP_RATE.exp_m1()) as f32;
        let progress = progress as f32;
        let fastest = 0.43 - escalation.saturating_sub(10).min(10) as f32 * 0.007;
        let interval = (1.09 - escalation as f32 * 0.052 - 0.32 * progress).max(fastest);
        self.next_spawn += interval;
        let mut pack = 1 + escalation.min(20) / 2;
        if self.night >= 2 && progress >= 0.62 {
            pack += 1 + escalation.min(20) / 4;
        }
        let pack_angle = (self.night >= 4).then(|| self.spawn_angle());
        for i in 0..pack {
            let kind = self.wave_kind(surge);
            if let Some(angle) = pack_angle.filter(|_| i < pack.div_ceil(2)) {
                let bearing = Vec2::from_angle(angle + (self.rand() - 0.5) * 0.32);
                self.spawn_from(kind, false, bearing);
            } else {
                self.spawn(kind, false);
            }
        }
    }

    fn wave_kind(&mut self, surge: f32) -> Kind {
        let weights = Kind::ALL.map(|kind| {
            let level = kind.difficulty_level();
            // Common types stay abundant, while higher levels gain weight late in the night.
            let weight = (0.83 + 0.11 * surge).powi(level as i32 - 1);
            match (kind, level.saturating_sub(self.night)) {
                (Kind::Burrower, _) => 0.,
                (_, 0) => weight,
                (_, 1) => weight * (0.04 + 0.52 * surge),
                _ => 0.,
            }
        });
        let mut roll = self.rand() * weights.iter().sum::<f32>();
        for (kind, weight) in Kind::ALL.into_iter().zip(weights) {
            if weight > 0. && roll <= weight {
                return kind;
            }
            roll -= weight;
        }
        Kind::Walker
    }

    fn spawn_finale(&mut self, progress: f64) {
        if self.boss_sent || progress < FINALE_START {
            return;
        }
        let time = match self.finale_time {
            Some(time) => time,
            None => {
                let chance = 0.68 + 0.05 * f64::from(self.night.saturating_sub(1).min(5));
                let roll = f64::from(self.rand());
                if roll >= chance {
                    self.boss_sent = true;
                    return;
                }
                // Invert the exponential curve so later arrival times are more likely.
                let peak =
                    (roll / chance * DIFFICULTY_RAMP_RATE.exp_m1()).ln_1p() / DIFFICULTY_RAMP_RATE;
                let time = self.duration * (FINALE_START + (FINALE_END - FINALE_START) * peak);
                self.finale_time = Some(time);
                time
            }
        };
        if self.time < time {
            return;
        }
        self.boss_sent = true;
        let top_level = self.night.saturating_add(2).min(Kind::MAX_LEVEL);
        let mut roster: Vec<_> = Kind::FINALE_SPAWNS
            .into_iter()
            .filter(|kind| (top_level - 1..=top_level).contains(&kind.difficulty_level()))
            .collect();
        let pair_chance = 0.28 + 0.08 * self.night.saturating_sub(2).min(4) as f32;
        let pair = self.night > 1 && self.rand() < pair_chance;
        let angle = self.spawn_angle();
        for index in 0..1 + usize::from(pair) {
            let kind = roster.swap_remove((self.rand() * roster.len() as f32) as usize);
            let bearing = Vec2::from_angle(angle + std::f32::consts::PI * index as f32);
            self.spawn_from(kind, true, bearing);
        }
    }

    fn spawn(&mut self, kind: Kind, boss: bool) {
        let bearing = Vec2::from_angle(self.spawn_angle());
        self.spawn_from(kind, boss, bearing);
    }

    fn spawn_angle(&mut self) -> f32 {
        self.rand() * std::f32::consts::TAU
    }

    fn spawn_from(&mut self, kind: Kind, boss: bool, bearing: Vec2) {
        let edge = FIELD - self.rand() * 24.;
        let pos = bearing * (edge / bearing.abs().max_element());
        self.spawn_enemy(kind, boss, pos, EnemyState::Advance);
    }

    fn spawn_hive_group(&mut self, kind: Kind, bearing: Vec2) {
        let count = kind.hatch_count();
        let columns = count.min(4);
        let ranks = count.div_ceil(columns);
        let spacing = kind.spec().size * 0.8;
        let origin = bearing * ((FIELD - 24.) / bearing.abs().max_element());
        for member in 0..count {
            let rank = member / columns;
            let width = (count - rank * columns).min(columns);
            let lateral = ((member % columns) as f32 - (width - 1) as f32 * 0.5) * spacing;
            let depth = (ranks - 1 - rank) as f32 * spacing + lateral.abs() * 0.3;
            let pos = origin + bearing.perp() * lateral - bearing * depth;
            self.spawn_enemy(kind, false, pos, EnemyState::Advance);
        }
    }

    fn spawn_emerging(&mut self, kind: Kind, bearing: Vec2) {
        let (edge, spread) = if self.moat {
            (MOAT_OUTER + 28., 32.)
        } else {
            (FENCE + 99., 82.)
        };
        let edge = edge + self.rand() * spread;
        let clearance = kind.spec().size * 0.21;
        // Test the requested bearing first, then sample the rest of the dry ring.
        let alternate = Vec2::from_angle(2.4);
        let mut bearing = bearing;
        for _ in 0..24 {
            let pos = bearing * (edge / bearing.abs().max_element());
            if !scenery::overlaps(self.hidden_scenery, pos, clearance)
                && self.traps.iter().all(|trap| {
                    trap.barrier_health() <= 0.
                        || trap.pos.distance_squared(pos) > (23. + kind.spec().size * 0.15).powi(2)
                })
            {
                self.spawn_enemy(kind, false, pos, EnemyState::Emerging(0.));
                return;
            }
            bearing = bearing.rotate(alternate);
        }
    }

    fn spawn_enemy(&mut self, kind: Kind, boss: bool, pos: Vec2, state: EnemyState) {
        let id = self.id();
        let hive = self.hive.as_ref().filter(|_| kind.brood().is_some());
        let mutation = hive.map_or(1, |hive| hive.mutation_level(kind));
        let adaptations = hive.map_or_else(Default::default, |hive| hive.adaptations());
        let health = self.enemy_max_health(kind, boss)
            * crate::hive::mutation_power(mutation)
            * adaptations.health();
        let stride = if matches!(state, EnemyState::Emerging(_)) {
            0.
        } else {
            self.rand()
        };
        self.enemies.push(Enemy {
            id,
            pos,
            facing: -pos.normalize_or(Vec2::Y),
            approach: WallTile::at_position(pos).outward(),
            detour: None,
            life: health,
            max_life: health,
            kind,
            mutation,
            adaptations,
            haste: false,
            shielded: false,
            split_released: false,
            boss,
            stride,
            damage_flash: 0.,
            slow: 0.,
            burn: 0.,
            fence_contact_time: 0.,
            death_origin: DeathOrigin::default(),
            state,
        });
    }

    pub(crate) fn enemy_max_health(&self, kind: Kind, boss: bool) -> f32 {
        let escalation = self.night - 1;
        let health_scale =
            1. + 0.16 * escalation.min(4) as f32 + 0.05 * escalation.saturating_sub(4) as f32;
        kind.spec().health * health_scale * if boss { 1.42 } else { 1. }
    }

    pub(crate) fn enemy_attack_power(&self) -> f32 {
        let escalation = self.night - 1;
        1. + 0.13 * escalation.min(4) as f32 + 0.045 * escalation.saturating_sub(4) as f32
    }

    fn move_enemies(&mut self, dt: f32) {
        use crate::hive::Trait;
        if self
            .navigation
            .as_ref()
            .is_some_and(|nav| nav.hidden != self.hidden_scenery)
        {
            self.navigation = None;
            for enemy in &mut self.enemies {
                enemy.detour = None;
            }
        }
        let mut wall_hits = Vec::new();
        let mut tower_positions = [None; WallTile::COUNT];
        for tower in self.active_watchtowers() {
            tower_positions[tower.tile.index()] = Some(self.watchtower_position(tower.tile));
        }
        let mut fence_hits = Vec::new();
        let fence_standing = self.fence.has_standing_panels();
        let breaches: Vec<_> = WallTile::all()
            .filter(|&tile| self.wall_section(tile).open())
            .collect();
        let yard = self
            .enemies
            .iter()
            .any(|enemy| matches!(enemy.state, EnemyState::Assault { .. }))
            .then(|| self.guard_yard());
        let power = self.enemy_attack_power();
        let mut effects = Vec::new();
        let mut splits = Vec::new();
        let flying = self.enemies.iter().any(|enemy| enemy.kind.flies());
        let rally = self
            .hive
            .as_ref()
            .is_some_and(|hive| hive.rally_until > self.time);
        let auras: Vec<_> = self
            .enemies
            .iter()
            .filter_map(|enemy| {
                let ability = enemy.kind.ability();
                (enemy.available() && matches!(ability, Trait::Guard | Trait::Rally | Trait::Queen))
                    .then_some((enemy.id, enemy.pos, ability))
            })
            .collect();
        for enemy in &mut self.enemies {
            enemy.haste = rally;
            enemy.shielded = false;
            for &(id, center, ability) in &auras {
                if id != enemy.id && enemy.pos.distance_squared(center) <= 165_f32.powi(2) {
                    enemy.haste |= matches!(ability, Trait::Rally | Trait::Queen);
                    enemy.shielded |= matches!(ability, Trait::Guard | Trait::Queen);
                }
            }
            enemy.damage_flash = (enemy.damage_flash - dt).max(0.0);
            enemy.slow = (enemy.slow - dt).max(0.);
            if enemy.burn > 0. && enemy.available() {
                let burn_time = dt.min(enemy.burn);
                enemy.burn = (enemy.burn - dt).max(0.);
                let damage =
                    19. * burn_time * enemy.kind.damage_multiplier(DamageKind::Fire, enemy.boss);
                if hit_enemy(enemy, damage) {
                    self.kills += 1;
                    self.night_kills += 1;
                    continue;
                }
            }
            if enemy.kind.flies() && enemy.available() {
                if enemy.fly_to_garrison(&mut self.guards, dt, power) {
                    self.phase = Phase::Lost;
                }
                continue;
            }
            let spec = enemy.kind.spec();
            let radial = enemy.pos.abs().max_element();
            let outside_fence = fence_standing && radial >= FENCE;
            let fence_panel = outside_fence
                .then(|| FencePanel::toward_center(enemy.pos))
                .filter(|&panel| self.fence.panel_integrity(panel) > 0.);
            if self.phase == Phase::Night
                && !outside_fence
                && matches!(
                    enemy.state,
                    EnemyState::Advance
                        | EnemyState::Attack {
                            barrier: Barrier::Wall,
                            ..
                        }
                )
                && let Some(tile) = WallTile::nearest_breach(&breaches, enemy.pos)
            {
                enemy.detour = None;
                enemy.state = EnemyState::Breach {
                    tile,
                    crossing: false,
                };
            }
            let speed = enemy.movement_speed(self.moat)
                * strongest_beam(&self.searchlights, enemy.pos)
                    .map_or(1., |clarity| clarity.speed_multiplier());
            match enemy.state {
                EnemyState::Emerging(time) => {
                    if time + dt >= EMERGE_TIME {
                        enemy.state = EnemyState::Advance;
                        let size = enemy.size();
                        effects.push((
                            FxKind::DisturbedGround,
                            enemy.pos - enemy.facing * size * EMERGENCE_GROUND_OFFSET,
                            enemy.facing,
                            EMERGENCE_GROUND_FADE,
                            size,
                        ));
                    } else {
                        enemy.state = EnemyState::Emerging(time + dt);
                    }
                }
                EnemyState::Leap(mut leap) => {
                    let previous = leap.progress;
                    leap.progress = (previous + dt / EnemyLeap::DURATION).min(1.);
                    enemy.pos = leap.start.lerp(leap.landing, leap.air_progress());
                    if previous < EnemyLeap::LANDING && leap.progress >= EnemyLeap::LANDING {
                        effects.push((FxKind::Dirt, enemy.pos, enemy.facing, 0.46, 94.));
                    }
                    if leap.progress >= 1. {
                        enemy.stride = 0.;
                        enemy.state = EnemyState::Advance;
                    } else {
                        enemy.state = EnemyState::Leap(leap);
                    }
                }
                EnemyState::Advance => {
                    if self.moat
                        && enemy.can_leap()
                        && (MOAT_OUTER..=MOAT_OUTER + 24.).contains(&radial)
                        && enemy.try_leap(
                            enemy.pos * ((MOAT_INNER - 18.) / radial),
                            self.moat,
                            self.hidden_scenery,
                            &self.fence,
                            &self.traps,
                        )
                    {
                        continue;
                    }
                    let edge = if fence_panel.is_some() { FENCE } else { FORT };
                    let contact = if outside_fence && fence_panel.is_none() {
                        FENCE - 1.
                    } else {
                        edge + enemy.stand_off()
                    };
                    if radial <= contact + 0.1 {
                        let tile = WallTile::at_position(enemy.pos);
                        enemy.approach = tile.outward();
                        let limit = Vec2::splat(edge);
                        let surface = if fence_panel.is_some() {
                            FencePanel::contact(enemy.pos)
                        } else {
                            enemy.pos.clamp(-limit, limit)
                        };
                        enemy.facing = (surface - enemy.pos)
                            .try_normalize()
                            .unwrap_or(-enemy.approach);
                        if fence_panel.is_some() || self.wall_sections[tile.index()].integrity > 0.
                        {
                            enemy.state = EnemyState::Attack {
                                time: 0.,
                                landed: false,
                                barrier: if fence_panel.is_some() {
                                    Barrier::Fence
                                } else {
                                    Barrier::Wall
                                },
                            };
                        }
                    } else {
                        let speed = speed.min((radial - edge - 0.1) / dt);
                        let target = enemy.pos * (contact / radial);
                        let clearance = enemy.size() * 0.21;
                        let step = scenery::Navigation::advance_step(
                            &mut self.navigation,
                            self.hidden_scenery,
                            &mut enemy.detour,
                            enemy.pos,
                            target,
                            speed * dt,
                            clearance,
                        );
                        if outside_fence && self.fence.blocks_entry(enemy.pos, step) {
                            enemy.detour = None;
                        } else {
                            enemy.walk(step, dt, &self.traps);
                        }
                    }
                }
                EnemyState::Breach { tile, crossing } => {
                    let target = if crossing {
                        tile.exit()
                    } else {
                        tile.approach()
                    } + enemy.breach_offset(tile);
                    let step = scenery::walk_step(
                        self.hidden_scenery,
                        enemy.pos,
                        target,
                        speed * dt,
                        enemy.size() * 0.21,
                    );
                    enemy.walk(step, dt, &self.traps);
                    if enemy.pos.distance_squared(target) < 0.0001
                        && matches!(enemy.state, EnemyState::Breach { .. })
                    {
                        if crossing {
                            if self.guards.is_empty() {
                                self.phase = Phase::Lost;
                                break;
                            }
                            enemy.state = EnemyState::Assault { tile, attack: None };
                        } else {
                            enemy.state = EnemyState::Breach {
                                tile,
                                crossing: true,
                            };
                        }
                    }
                }
                EnemyState::Assault { .. } => {
                    if let Some(yard) = &yard
                        && let Some(target) =
                            enemy.fight_soldiers(&mut self.guards, yard, dt, speed, power)
                    {
                        effects.push(enemy.spit_effect(target));
                    }
                }
                EnemyState::Attack {
                    mut time,
                    mut landed,
                    barrier,
                } => {
                    if enemy.can_leap()
                        && time == 0.
                        && let Barrier::Stakes(id) = barrier
                        && let Some(trap) = self.traps.iter().find(|trap| {
                            trap.id == id
                                && trap.kind == TrapKind::Stakes
                                && trap.barrier_health() > 0.
                        })
                    {
                        let direction = (trap.pos - enemy.pos).normalize_or(enemy.facing);
                        let landing = trap.pos + direction * (enemy.barrier_clearance() + 4.);
                        if enemy.try_leap(
                            landing,
                            self.moat,
                            self.hidden_scenery,
                            &self.fence,
                            &self.traps,
                        ) {
                            continue;
                        }
                    }
                    let tile = WallTile::at(enemy.approach, enemy.pos);
                    let field_barrier = match barrier {
                        Barrier::Stakes(id) => self
                            .traps
                            .iter_mut()
                            .find(|trap| trap.id == id && trap.barrier_health() > 0.),
                        _ => None,
                    };
                    if (matches!(barrier, Barrier::Stakes(_)) && field_barrier.is_none())
                        || (barrier == Barrier::Fence && fence_panel.is_none())
                        || (barrier == Barrier::Wall
                            && self.wall_sections[tile.index()].integrity == 0.)
                    {
                        enemy.state = EnemyState::Advance;
                        continue;
                    }
                    let strike = spec.interval * ATTACK_IMPACT;
                    if enemy.kind.spits() {
                        let target = match barrier {
                            Barrier::Fence => FencePanel::contact(enemy.pos),
                            Barrier::Wall => tower_positions[tile.index()].unwrap_or_else(|| {
                                let limit = Vec2::splat(FORT);
                                enemy.pos.clamp(-limit, limit)
                            }),
                            Barrier::Stakes(_) => field_barrier.as_ref().unwrap().pos,
                        };
                        enemy.facing = (target - enemy.pos).normalize_or(enemy.facing);
                        if enemy.releases_spit(time, dt) {
                            effects.push(enemy.spit_effect(target));
                        }
                    }
                    time += dt;
                    if time >= strike && !landed {
                        let hit = enemy.strike_damage(power);
                        match barrier {
                            Barrier::Fence => fence_hits.push((fence_panel.unwrap(), hit)),
                            Barrier::Wall => wall_hits.push((tile, enemy.pos, hit)),
                            Barrier::Stakes(_) => {
                                if let Some(trap) = field_barrier {
                                    let remaining = (trap.barrier_health() - hit).max(0.);
                                    trap.barrier_health = Some(remaining);
                                    if remaining == 0. {
                                        effects.push((FxKind::Dirt, trap.pos, Vec2::Y, 0.6, 62.));
                                        enemy.state = EnemyState::Advance;
                                        continue;
                                    }
                                }
                            }
                        }
                        landed = true;
                    }
                    if time >= spec.interval {
                        time -= spec.interval;
                        landed = false;
                    }
                    enemy.state = EnemyState::Attack {
                        time,
                        landed,
                        barrier,
                    };
                }
                EnemyState::Dead(time) => {
                    if enemy.kind == Kind::BroodSpider && !enemy.split_released {
                        enemy.split_released = true;
                        splits.push(enemy.pos);
                    }
                    if enemy.kind == Kind::Bloater
                        && time < BLOATER_RUPTURE_TIME
                        && time + dt >= BLOATER_RUPTURE_TIME
                    {
                        if let Some(panel) = fence_panel
                            && radial <= FENCE + 106.
                        {
                            fence_hits.push((panel, 16. * power));
                        } else if radial <= FORT + 106. {
                            let tile = WallTile::at_position(enemy.pos);
                            wall_hits.push((tile, enemy.pos, 16. * power));
                        }
                        effects.push((FxKind::Rupture, enemy.pos, enemy.facing, 0.85, 145.));
                    }
                    enemy.state = EnemyState::Dead(time + dt);
                }
            }
        }
        if yard.is_some() || flying {
            let before = self.guards.len();
            self.guards.retain(Guard::alive);
            self.record_guard_casualties(before);
        }
        for (kind, pos, facing, life, size) in effects {
            self.effect(kind, pos, facing, life, size);
        }
        for pos in splits {
            for offset in [Vec2::new(-16., 0.), Vec2::new(0., 12.), Vec2::new(16., 0.)] {
                let center = pos + offset;
                let state = if center.abs().max_element() < FORT {
                    EnemyState::Assault {
                        tile: WallTile::at_position(center),
                        attack: None,
                    }
                } else {
                    EnemyState::Advance
                };
                self.spawn_enemy(Kind::WoodAnt, false, center, state);
            }
        }
        // Strikes aimed at a tower in this step are spent on it, including the killing blow.
        let mut tower_damage = [0.; WallTile::COUNT];
        for (tile, pos, damage) in wall_hits {
            if tower_positions[tile.index()].is_some() {
                tower_damage[tile.index()] += damage;
            } else {
                self.hit_wall(tile, pos, damage);
            }
        }
        for (tile, damage) in WallTile::all().zip(tower_damage) {
            if damage > 0. {
                self.hit_watchtower(tile, damage);
            }
        }
        for (panel, damage) in fence_hits {
            if self.fence.hit_panel(panel, damage) {
                self.effect(FxKind::Dirt, panel.center(), panel.outward(), 0.55, 55.);
            }
        }
        self.traps
            .retain(|trap| trap.kind.barrier_max_health().is_none() || trap.barrier_health() > 0.);
        self.enemies.retain(|enemy| {
            let EnemyState::Dead(time) = enemy.state else {
                return true;
            };
            let lifetime = if moat_clearance(self.moat, enemy.pos).is_some() {
                DROWNING_LIFETIME
            } else {
                enemy.corpse_lifetime()
            };
            time < lifetime
        });
    }

    fn tick_fence(&mut self, elapsed: f64) {
        if elapsed <= 0. {
            return;
        }
        let powered = self.fence_powered();
        if powered {
            // Fuel is a whole-unit resource. Carry any partial unit between updates and toggles.
            self.fence.fuel_used += elapsed * f64::from(FENCE_FUEL_PER_SECOND);
            let spent = ((self.fence.fuel_used + 1e-9) as u32).min(self.fuel);
            self.fuel -= spent;
            self.fence.fuel_used = (self.fence.fuel_used - f64::from(spent)).max(0.);
            if self.fuel == 0 {
                self.fence.fuel_used = 0.;
            }
        }

        let mut sparks = Vec::new();
        for enemy in &mut self.enemies {
            let radial = enemy.pos.abs().max_element();
            let touching = powered
                && matches!(
                    enemy.state,
                    EnemyState::Attack {
                        barrier: Barrier::Fence,
                        ..
                    }
                )
                && (FENCE..=FENCE + enemy.contact_reach() + 0.1).contains(&radial)
                && self
                    .fence
                    .panel_integrity(FencePanel::toward_center(enemy.pos))
                    > 0.;
            if !touching {
                enemy.fence_contact_time = 0.;
                continue;
            }
            enemy.fence_contact_time += elapsed;
            let seconds = (enemy.fence_contact_time + 1e-9).floor();
            if seconds < 1. {
                continue;
            }
            enemy.fence_contact_time = (enemy.fence_contact_time - seconds).max(0.);
            sparks.push(enemy.pos);
            if hit_enemy(enemy, FENCE_SHOCK_DAMAGE * seconds as f32) {
                self.kills += 1;
                self.night_kills += 1;
            }
        }
        for pos in sparks {
            self.effect(FxKind::Shock, pos, Vec2::Y, 0.28, 58.);
        }
    }

    fn defenses(&mut self, dt: f32) {
        let mine_bonus = self.weapon_damage_bonus(DamageKind::Explosive);
        let mut i = 0;
        while i < self.traps.len() {
            let trap = &mut self.traps[i];
            if trap.kind.barrier_max_health().is_some() {
                i += 1;
                continue;
            }
            trap.cooldown = (trap.cooldown - dt).max(0.);
            let (pos, kind) = (trap.pos, trap.kind);
            let minimum_size = if kind == TrapKind::Mine {
                let MineTrigger::AtLeast(size) = self.mine_trigger else {
                    i += 1;
                    continue;
                };
                Some(size)
            } else {
                None
            };
            let triggered = self.enemies.iter().position(|enemy| {
                enemy.available()
                    && !enemy.kind.flies()
                    && enemy.pos.distance_squared(pos) < 35. * 35.
                    && minimum_size.is_none_or(|size| enemy.kind.size_class(enemy.boss) >= size)
            });
            let (Some(target), true) = (triggered, trap.cooldown == 0.) else {
                i += 1;
                continue;
            };
            trap.charges -= 1;
            trap.cooldown = 1.45;
            if trap.charges == 0 {
                self.traps.swap_remove(i);
            } else {
                i += 1;
            }
            match kind {
                TrapKind::Mine => {
                    for enemy in &mut self.enemies {
                        let distance = enemy.pos.distance(pos);
                        if enemy.available()
                            && !enemy.kind.flies()
                            && distance <= 105.
                            && hit_enemy(
                                enemy,
                                (150. - distance * 0.7)
                                    * mine_bonus
                                    * enemy
                                        .kind
                                        .damage_multiplier(DamageKind::Explosive, enemy.boss),
                            )
                        {
                            self.kills += 1;
                            self.night_kills += 1;
                        }
                    }
                    self.effect(FxKind::MineBlast, pos, Vec2::Y, 0.68, 175.);
                    self.sounds.push(Sound::Blast);
                }
                TrapKind::Stakes | TrapKind::MetalBarrier => {
                    unreachable!("Field barriers take damage during enemy attacks")
                }
                TrapKind::Pit => {
                    let enemy = &mut self.enemies[target];
                    enemy.slow = enemy.slow.max(4.5);
                    if hit_enemy(enemy, 28.) {
                        self.kills += 1;
                        self.night_kills += 1;
                    }
                    self.effect(FxKind::Dirt, pos, Vec2::Y, 0.6, 48.);
                }
                TrapKind::Fire => {
                    self.effect(FxKind::TrapFire, pos, Vec2::Y, 3.8, 138.);
                }
                TrapKind::Shock => {
                    for enemy in &mut self.enemies {
                        if enemy.available()
                            && !enemy.kind.flies()
                            && enemy.pos.distance_squared(pos) < 70. * 70.
                        {
                            enemy.slow = enemy.slow.max(2.4);
                            if hit_enemy(enemy, 36.) {
                                self.kills += 1;
                                self.night_kills += 1;
                            }
                        }
                    }
                    self.effect(FxKind::Shock, pos, Vec2::Y, 0.36, 140.);
                }
            }
        }
        for fire in self
            .effects
            .iter()
            .filter(|fx| matches!(fx.kind, FxKind::TrapFire))
        {
            for enemy in &mut self.enemies {
                if enemy.available()
                    && !enemy.kind.flies()
                    && enemy.pos.distance_squared(fire.pos) < FIRE_TRAP_RADIUS.powi(2)
                {
                    enemy.burn = 2.8;
                }
            }
        }
    }

    pub(crate) fn weapon_range_bonus(&self) -> f32 {
        let tower = if self.active_watchtowers().next().is_some() {
            self.watchtower_bonuses().1
        } else {
            0.
        };
        let research = if self.researched(Research::SurveyOptics) {
            RANGEFINDERS_WEAPON_RANGE + SURVEY_OPTICS_WEAPON_RANGE
        } else if self.researched(Research::Rangefinders) {
            RANGEFINDERS_WEAPON_RANGE
        } else {
            0.
        };
        tower + research
    }

    fn fire(&mut self, dt: f32) {
        let bonus_range = self.weapon_range_bonus();
        for i in 0..self.mounts.len() {
            let mut mount = self.mounts[i];
            if mount.cooldown > 0. {
                mount.cooldown -= dt;
            }
            mount.recoil = (mount.recoil - dt * MOUNT_RECOIL_RECOVERY).max(0.);
            if let Some(gun) = mount.gun
                && self.mount_supported(&mount)
            {
                self.fire_mount(&mut mount, gun, bonus_range, dt);
            }
            mount.cooldown = mount.cooldown.max(0.);
            self.mounts[i] = mount;
        }
    }

    fn fire_mount(&mut self, mount: &mut Mount, gun: Gun, bonus_range: f32, dt: f32) {
        let spec = self.gun_spec(gun);
        let Some(interval) = mount.shot_interval(gun, &spec) else {
            return;
        };
        let price = mount.shot_supply(&spec);
        let stock = if gun == Gun::Flamethrower {
            self.fuel
        } else {
            self.ammo
        };
        let ready = mount.cooldown <= 0. && stock >= price;
        let salvo = gun.fires_salvos();
        let needs_full_alignment = salvo || gun == Gun::Turret;
        let limit = if salvo {
            if !ready {
                return;
            }
            u32::from(mount.shots_per_salvo(&spec)).min(stock / price)
        } else {
            1
        };
        let flashing = mount.recoil > 1. - MUZZLE_FLASH_LIFE * MOUNT_RECOIL_RECOVERY;
        if limit == 0 || (needs_full_alignment && flashing) {
            return;
        }

        let splash = spec.splash * self.weapon_splash_bonus(gun.damage_kind());
        let range = mount.weapon_range(&spec, bonus_range);
        let fort = (!salvo).then(|| mount.direct_fire_bounds());
        let candidates = target_candidates(
            self,
            *mount,
            mount.target_priority(gun),
            range,
            splash,
            fort,
        );
        let mut ranked = Vec::new();
        let primary = if limit > 1 {
            ranked.extend(candidates);
            ranked.sort_by_key(|&(_, priority)| priority);
            ranked.first().copied()
        } else {
            candidates.min_by_key(|&(_, priority)| priority)
        };
        let Some((primary, _)) = primary else {
            return;
        };
        let target = &self.enemies[primary];
        let fort = if target.kind.flies() { None } else { fort };
        let (mut lead, duration, arc) = self.shot_trajectory(mount.pos, gun, spec.speed, target);
        if fort_entry(fort, mount.pos, lead).is_some() {
            lead = target.pos;
        }
        let displacement = lead - mount.pos;
        let launch = if salvo {
            Shot::screen_tangent(displacement, arc, 0.)
        } else {
            displacement
        };
        let Some(aim) = launch.try_normalize() else {
            return;
        };
        let turn = mount.aim.angle_to(aim);
        let max_turn = dt * MOUNT_TURN_SPEED;
        let aligned = if turn.abs() <= max_turn {
            mount.aim = aim;
            true
        } else {
            mount.aim = mount
                .aim
                .rotate(Vec2::from_angle(turn.clamp(-max_turn, max_turn)));
            !needs_full_alignment && mount.aim.dot(aim) > 0.97
        };
        if !ready || !aligned {
            return;
        }

        let launch_length = launch.length();
        let muzzle_distance = match gun {
            Gun::Mortar | Gun::Missile => 20_f32.min(launch_length * 0.5),
            Gun::Artillery => 27_f32.min(launch_length * 0.5),
            Gun::Turret => 33_f32.min(launch_length * 0.5),
            // Match the recoiling barrel tip and keep the jet facing forward at point-blank range.
            Gun::Flamethrower => 25_f32.min(displacement.length() * 0.8),
            _ => 33.,
        };
        let muzzle_direction = if gun == Gun::Flamethrower {
            mount.aim
        } else {
            aim
        };
        let start = mount.pos + muzzle_direction * muzzle_distance;
        if fort_entry(fort, mount.pos, start).is_some() {
            return;
        }
        let range_squared = displacement.length_squared();
        let targets =
            std::iter::once(primary).chain(ranked.into_iter().skip(1).map(|(index, _)| index));
        let mut fired = 0;
        for index in targets {
            let id = self.enemies[index].id;
            let (end, duration, arc) = if gun == Gun::Turret {
                let end = mount.pos + aim * range;
                let reach = fort_entry(fort, start, end).unwrap_or_else(|| start.distance(end));
                (start + aim * reach, reach / spec.speed, 0.)
            } else if index == primary {
                let end = if gun == Gun::Cannon && self.rand() < mount.cannon_range.miss_chance() {
                    let side = if self.rand() < 0.5 { -1. } else { 1. };
                    let miss = aim.perp() * side * (splash.max(36.) + 52.);
                    // Keep the scatter distance when the first miss would cross the fort.
                    if fort_entry(fort, start, lead + miss).is_some() {
                        lead - miss
                    } else {
                        lead + miss
                    }
                } else {
                    lead
                };
                if fort_entry(fort, start, end).is_some() {
                    return;
                }
                (end, duration, arc)
            } else {
                let (lead, duration, target_arc) =
                    self.shot_trajectory(mount.pos, gun, spec.speed, &self.enemies[index]);
                let projection = (lead - mount.pos).dot(displacement);
                if projection <= 0. {
                    continue;
                }
                // Scale the reach and arc together so each round leaves the same muzzle at the same angle.
                let scale = (projection / range_squared).min(target_arc / arc);
                let end = mount.pos + displacement * scale;
                if end.distance_squared(lead) >= splash * splash
                    || launch_length * scale <= muzzle_distance
                {
                    continue;
                }
                (end, duration, arc * scale)
            };
            let shot_id = self.id();
            let air_damage = match gun {
                Gun::HeavyMachineGun if self.enemies[index].kind.flies() => 1.8,
                Gun::HeavyMachineGun => 0.55,
                _ => 1.,
            };
            self.shots.push(Shot {
                id: shot_id,
                gun,
                start,
                end,
                elapsed: 0.,
                duration,
                damage: spec.damage * self.weapon_damage_bonus(gun.damage_kind()) * air_damage,
                penetration: Some(spec.penetration),
                splash,
                target: id,
                arc,
            });
            fired += 1;
            if fired == limit {
                break;
            }
        }
        if gun != Gun::Flamethrower {
            self.effect(FxKind::Muzzle(gun), start, aim, MUZZLE_FLASH_LIFE, 52.);
        }

        if gun == Gun::Flamethrower {
            self.fuel -= fired * price;
        } else {
            self.ammo -= fired * price;
        }
        // Carry the elapsed part of this tick into the next shot for weapons with per-second controls.
        let carry = if gun.max_firing_speed().is_some() || gun == Gun::Flamethrower {
            mount.cooldown
        } else {
            0.
        };
        mount.cooldown = carry + interval;
        mount.recoil = 1.;
        self.sounds.push(Sound::Fire(gun));
    }

    fn shot_trajectory(
        &self,
        origin: Vec2,
        gun: Gun,
        speed: f32,
        target: &Enemy,
    ) -> (Vec2, f32, f32) {
        let pos = target.pos;
        let range = origin.distance(pos);
        let (duration, arc) = match gun {
            Gun::Mortar => (
                (0.43 + range / 1020.).clamp(0.56, 1.42),
                (range * 0.36).clamp(94., 235.),
            ),
            Gun::Missile => (
                (0.18 + range / speed).clamp(0.36, 1.42),
                (range * 0.27).clamp(70., 190.),
            ),
            _ => ((range / speed).clamp(0.06, 1.3), 0.),
        };
        let target_speed = if matches!(target.state, EnemyState::Advance) {
            target.movement_speed(self.moat)
                * self
                    .searchlight_clarity(pos)
                    .map_or(1., |light| light.speed_multiplier())
        } else {
            0.
        };
        let lead = (target_speed * duration).min((pos.abs().max_element() - FORT - 24.).max(0.));
        (pos + target.facing * lead, duration, arc)
    }

    fn projectiles(&mut self, dt: f32) {
        let mut impacts = Vec::new();
        let mut i = 0;
        while i < self.shots.len() {
            let finished = if self.shots[i].gun == Gun::Turret {
                self.advance_turret_shot(i, dt)
            } else {
                let shot = &mut self.shots[i];
                shot.elapsed += dt;
                shot.elapsed >= shot.duration
            };
            if finished {
                let shot = self.shots.swap_remove(i);
                if shot.gun != Gun::Turret {
                    impacts.push(shot);
                }
            } else {
                i += 1;
            }
        }
        for shot in impacts {
            let penetration = shot.penetration.unwrap_or_else(|| {
                if shot.gun == Gun::Artillery {
                    0.84 // Artillery rounds fired before penetration was stored with each shot.
                } else {
                    shot.gun.penetration()
                }
            });
            for enemy in &mut self.enemies {
                if !enemy.available() || (enemy.kind.flies() && !shot.gun.can_hit_air()) {
                    continue;
                }
                let distance = enemy.pos.distance(shot.end);
                let direct = enemy.id == shot.target && distance <= 36.;
                let in_splash = shot.splash > 0. && distance <= shot.splash;
                if !direct && !in_splash {
                    continue;
                }
                let falloff = if shot.splash > 0. {
                    (1. - 0.48 * distance / shot.splash).clamp(0.48, 1.)
                } else {
                    1.
                };
                let damage = shot.damage
                    * falloff
                    * shot.gun.damage_multiplier_with_penetration(
                        enemy.kind,
                        enemy.boss,
                        penetration,
                    );
                if hit_enemy(enemy, damage) {
                    self.kills += 1;
                    self.night_kills += 1;
                }
            }
            if shot.gun == Gun::Flamethrower {
                self.effects.push(Fx {
                    id: shot.id,
                    kind: FxKind::FlameImpact {
                        start: shot.start,
                        travel: shot.duration,
                    },
                    pos: shot.end,
                    facing: (shot.end - shot.start).normalize_or(Vec2::Y),
                    age: shot.elapsed - shot.duration,
                    life: 0.24,
                    size: shot.splash,
                });
                continue;
            }
            let big = shot.splash > 0.;
            if big {
                self.sounds.push(Sound::Blast);
            }
            self.effect(
                if big {
                    FxKind::Blast(shot.gun)
                } else {
                    FxKind::Hit
                },
                shot.end,
                Vec2::Y,
                if big { 0.64 } else { 0.18 },
                if big { shot.splash * 2. } else { 29. },
            );
        }
    }

    fn advance_turret_shot(&mut self, index: usize, dt: f32) -> bool {
        let shot = &mut self.shots[index];
        let path = shot.end - shot.start;
        let length = path.length();
        let direction = path.normalize_or(Vec2::Y);
        let from = (shot.elapsed / shot.duration).clamp(0., 1.) * length;
        shot.elapsed += dt;
        let to = (shot.elapsed / shot.duration).min(1.) * length;
        let finished = shot.elapsed >= shot.duration;
        let start = shot.start;
        let damage = shot.damage;
        let penetration = shot
            .penetration
            .unwrap_or_else(|| Gun::Turret.penetration());

        // Sweep along the part of the firing line the round crossed this tick.
        let mut contacts: Vec<_> = self
            .enemies
            .iter()
            .enumerate()
            .filter(|(_, enemy)| enemy.available())
            .filter_map(|(index, enemy)| {
                let offset = enemy.pos - start;
                let half_chord = (enemy.size() * 0.28).powi(2) - offset.perp_dot(direction).powi(2);
                if half_chord < 0. {
                    return None;
                }
                let half_chord = half_chord.sqrt();
                let along = offset.dot(direction);
                let entry = (along - half_chord).max(from);
                (entry <= to && along + half_chord >= from).then_some((FloatOrd(entry), index))
            })
            .collect();
        contacts.sort_unstable();
        for (FloatOrd(entry), index) in contacts {
            let enemy = &mut self.enemies[index];
            let damage = damage
                * Gun::Turret.damage_multiplier_with_penetration(
                    enemy.kind,
                    enemy.boss,
                    penetration,
                );
            let killed = hit_enemy(enemy, damage);
            self.effect(FxKind::Hit, start + direction * entry, Vec2::Y, 0.18, 29.);
            if !killed {
                return true;
            }
            self.kills += 1;
            self.night_kills += 1;
        }
        finished
    }

    fn effect(&mut self, kind: FxKind, pos: Vec2, facing: Vec2, life: f32, size: f32) {
        let id = self.id();
        self.effects.push(Fx {
            id,
            kind,
            pos,
            facing,
            age: 0.,
            life,
            size,
        });
    }
}

fn hit_enemy(enemy: &mut Enemy, damage: f32) -> bool {
    let damage = if enemy.shielded {
        damage * 0.72
    } else {
        damage
    };
    enemy.life = (enemy.life - damage).max(0.);
    if enemy.life > 0. {
        if damage >= 3. && enemy.damage_flash == 0. {
            enemy.damage_flash = HIT_TIME;
        }
        return false;
    }
    enemy.death_origin = match enemy.state {
        EnemyState::Attack { time, .. }
        | EnemyState::Assault {
            attack: Some(time), ..
        } => DeathOrigin::Attack(time),
        EnemyState::Leap(leap) => DeathOrigin::Leap(leap),
        _ if enemy.damage_flash > 0. && enemy.kind.uses_moving_hit_pose() => {
            DeathOrigin::Hit(enemy.damage_flash)
        }
        _ => DeathOrigin::Moving,
    };
    enemy.state = EnemyState::Dead(0.);
    true
}

fn field_mounts() -> impl Iterator<Item = Mount> {
    WALL_SIDES.into_iter().flat_map(|outward| {
        let tangent = Vec2::new(outward.y, -outward.x);
        FIELD_OFFSETS
            .into_iter()
            .map(move |offset| Mount::new(outward * 414. + tangent * offset, outward, None))
    })
}

fn fort_entry(bounds: Option<Aabb2d>, from: Vec2, to: Vec2) -> Option<f32> {
    let bounds = bounds?;
    let (direction, length) = Dir2::new_and_length(to - from).ok()?;
    RayCast2d::new(from, direction, length).aabb_intersection_at(&bounds)
}

fn target_candidates(
    battle: &Battle,
    mount: Mount,
    priority: Target,
    range: f32,
    splash: f32,
    fort: Option<Aabb2d>,
) -> impl Iterator<Item = (usize, (FloatOrd, FloatOrd))> + use<'_> {
    let enemies = &battle.enemies;
    let sight = battle.sight_area();
    let cluster_radius_squared = if splash > 0. { splash } else { 70. }.powi(2);
    enemies
        .iter()
        .enumerate()
        .filter_map(move |(index, enemy)| {
            let offset = enemy.pos - mount.pos;
            let distance = offset.length_squared();
            let airborne = enemy.kind.flies();
            let anti_air = mount.gun == Some(Gun::HeavyMachineGun);
            let range = if anti_air && !airborne {
                range * 0.65
            } else {
                range
            };
            if !enemy.available()
                || (airborne && mount.gun.is_some_and(|gun| !gun.can_hit_air()))
                || (!airborne && anti_air && mount.air_only)
                || distance > range.powi(2)
                || (!airborne && fort_entry(fort, mount.pos, enemy.pos).is_some())
                || !battle.can_see_with_sight(enemy.pos, sight)
            {
                return None;
            }
            let score = match priority {
                Target::Closest => 0.,
                Target::Strongest => -enemy.max_life,
                Target::HeaviestArmor => -enemy.kind.armor(enemy.boss),
                Target::Density => {
                    -(enemies
                        .iter()
                        .filter(|other| {
                            other.available()
                                && other.pos.distance_squared(enemy.pos) < cluster_radius_squared
                                && battle.can_see_with_sight(other.pos, sight)
                        })
                        .count() as f32)
                }
            };
            Some((index, (FloatOrd(score), FloatOrd(distance))))
        })
}

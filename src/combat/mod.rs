use std::{collections::BTreeMap, ops::RangeInclusive};

use bevy::{
    math::{
        FloatOrd,
        bounding::{Aabb2d, RayCast2d},
    },
    prelude::*,
};
use serde::{Deserialize, Serialize};

use brood_abilities::{BroodAbilityState, Etch, EtchedBarrier};

use crate::{
    hive::{Adaptations, Trait, animation::FLIGHT_LIFTOFF, mutation_power},
    outposts::{
        expeditions::{Expeditions, Route},
        fort::{CAMP_PROPS, GATE_POS, JEEP_SIZE},
        research::{
            RANGEFINDERS_SIGHT_RANGE, Research, ResearchBlocker, SURVEY_OPTICS_SIGHT_RANGE,
        },
    },
};

mod brood_abilities;
mod cultures;
mod enemy_navigation;
mod fence;
mod field_barriers;
mod guard;
pub(crate) mod orders;
mod report;
pub(crate) mod scenery;
mod searchlight;
mod speaker;
mod wall;
mod weapons;
mod workforce;
pub(crate) use cultures::{BloomStage, CulturePreview};
pub(crate) use fence::FENCE_PANEL_WIDTH;
pub use fence::FencePanel;
use field_barriers::SEGMENTS_PER_SLOT;
pub(crate) use field_barriers::{BarrierLine, BarrierLineStatus, BarrierSale, BarrierSegment};
pub(crate) use guard::{Guard, GuardWeapon, KnifeStrike, WebAttack};
use report::NightHistory;
pub(crate) use report::{NightReport, WeaponSource};
use searchlight::strongest_beam;
pub(crate) use searchlight::{Searchlight, SearchlightPower};
pub(crate) use speaker::{Confusion, SonicSpeaker};
pub(crate) use wall::WALL_DEPTH;
pub use wall::{
    WALL_COLLAPSE_TIME, WALL_RECOIL_TIME, WALL_SIDES, WALL_TILE_WIDTH, WallSection, WallTile,
};
pub(crate) use weapons::{
    AntiAirMode, Cadence, CannonRange, FiringSetting, MAX_FLAME_POWER, MAX_GUN_LEVEL,
    MISSILE_LAUNCHER_SPRITE, MORTAR_SPRITE, MOUNT_RECOIL_DISTANCE, MOUNT_WEAPON_SCALE,
};
pub use weapons::{DamageKind, Gun, GunSpec, Mount, Rate, Target};
use workforce::Work;
pub(crate) use workforce::{Job, Workforce};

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

pub(crate) const fn meters_to_world(meters: f32) -> f32 {
    meters * WORLD_UNITS_PER_METER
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
const MORTAR_SALVO_HALF_ANGLE: f32 = std::f32::consts::FRAC_PI_6;
const MOUNT_TURN_SPEED: f32 = 8.;
const CANNON_TURN_SPEED: f32 = 0.9;
const DAY_SCAN_HALF_ANGLE: f32 = 0.63;
const DAY_SCAN_TURN_SPEED: f32 = 0.45;
const MOUNT_RECOIL_RECOVERY: f32 = 5.4;
const MUZZLE_FLASH_LIFE: f32 = 0.13;
pub const FENCE: f32 = 319. * FORT_SCALE;
pub(crate) const FENCE_FUEL_PER_SECOND: u32 = 2;
pub(crate) const FENCE_SHOCK_DAMAGE: f32 = 37.;
pub const MOAT_INNER: f32 = 425. * FORT_SCALE;
pub const MOAT_OUTER: f32 = 477. * FORT_SCALE;
pub(crate) const MOAT_BRIDGE_CENTER: Vec2 = Vec2::new(GATE_POS.x, -(MOAT_INNER + MOAT_OUTER) * 0.5);
pub(crate) const MOAT_BRIDGE_SIZE: Vec2 = Vec2::new(58., MOAT_OUTER - MOAT_INNER + 27.);
const STAKES_HEALTH: f32 = 125.;
const METAL_BARRIER_HEALTH: f32 = 230.;
const STONE_BARRIER_HEALTH: f32 = 325.;
const FIELD_BARRIER_DAMAGE_MULTIPLIER: f32 = 2. / 3.;
const WATCHTOWER_HEALTH: f32 = 55.;
pub(crate) const MINE_DAMAGE: f32 = 2400.;
pub(crate) const MINE_BLAST_RADIUS: f32 = 105.;
pub(crate) const PIT_DAMAGE: f32 = 28.;
pub(crate) const PIT_SLOW_DURATION: f32 = 4.5;
pub(crate) const FIRE_TRAP_RADIUS: f32 = 65.;
pub(crate) const FIRE_TRAP_DAMAGE_PER_SECOND: f32 = 19.;
pub(crate) const FIRE_TRAP_DURATION: f32 = 6.;
pub(crate) const SHOCK_TRAP_DAMAGE: f32 = 36.;
pub(crate) const SHOCK_TRAP_RADIUS: f32 = 70.;
pub(crate) const SHOCK_TRAP_SLOW_DURATION: f32 = 2.4;
pub const HOME: Vec2 = Vec2::new(0.0, 4.0);
pub const EMERGE_TIME: f32 = 2.10;
const BASE_SIGHT_RADIUS: f32 = 750.;
const OPEN_HATCH_RADIUS: f32 = BASE_SIGHT_RADIUS - 25.;
const CLOSE_HATCH_RADIUS: f32 = OPEN_HATCH_RADIUS - 90.;
const FLYING_SPAWN_OFFSET: f32 = 96.;
const FIRST_EMERGENCE: f32 = 7.2;
pub(crate) const NIGHT_DURATION: f64 = 40.;
pub(crate) const MAX_STEP: f64 = 0.05;
const FINALE_START: f64 = 0.60;
const FINALE_END: f64 = 0.90;
const DIFFICULTY_RAMP_RATE: f64 = 4.;
const EMERGENCE_GROUND_SETTLE: f32 = 1.4;
const MAX_EMERGENCE_MARKS: usize = 128;
const HATCHMOTHER_RELEASE: f32 = 0.32;
const HATCHMOTHER_YOUNG: u32 = 6;
const BROOD_AURA_RADIUS: f32 = 165.;
const QUEEN_AURA_RADIUS: f32 = 235.;
pub const HIT_TIME: f32 = 0.22;
pub(crate) use crate::hive::animation::{ATTACK_IMPACT, SPIT_RELEASE};
pub(crate) const DROWNING_LIFETIME: f32 = 1.65;
pub(crate) const DAWN_CORPSE_FADE_TIME: f32 = 1.15;

pub(crate) fn moat_clearance(moat: bool, pos: Vec2) -> Option<f32> {
    let edge = pos.abs().max_element();
    (moat && (MOAT_INNER..=MOAT_OUTER).contains(&edge))
        .then(|| (edge - MOAT_INNER).min(MOAT_OUTER - edge))
}

fn ground_exit_clear(hidden_scenery: u64, traps: &[Trap], pos: Vec2, size: f32) -> bool {
    !scenery::overlaps(hidden_scenery, pos, size * 0.21)
        && traps
            .iter()
            .flat_map(Trap::barrier_footprints)
            .all(|(center, radius)| pos.distance_squared(center) > (radius + size * 0.15).powi(2))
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum DefensePower {
    Off,
    Low,
    #[default]
    Standard,
    High,
}

impl DefensePower {
    pub(crate) const ALL: [Self; 4] = [Self::Off, Self::Low, Self::Standard, Self::High];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Low => "Low",
            Self::Standard => "Standard",
            Self::High => "High",
        }
    }

    pub(crate) fn range_multiplier(self) -> f32 {
        match self {
            Self::Off => 0.,
            Self::Low => 0.75,
            Self::Standard => 1.,
            Self::High => 1.25,
        }
    }

    pub(crate) fn fuel_multiplier(self) -> f32 {
        match self {
            Self::Off => 0.,
            Self::Low => 0.5,
            Self::Standard => 1.,
            Self::High => 2.,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum WallEquipment {
    Watchtower,
    Searchlight,
    SonicSpeaker,
}

impl WallEquipment {
    pub(crate) const ALL: [Self; 3] = [Self::SonicSpeaker, Self::Searchlight, Self::Watchtower];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Watchtower => "Guard tower",
            Self::Searchlight => "Searchlight",
            Self::SonicSpeaker => "Sonic speaker",
        }
    }

    pub const fn cost(self) -> u32 {
        match self {
            Self::Watchtower => 55,
            Self::Searchlight => 44,
            Self::SonicSpeaker => 32,
        }
    }

    fn legacy_tile(self) -> WallTile {
        let offset = match self {
            Self::Watchtower => -WALL_TILE_WIDTH,
            Self::Searchlight | Self::SonicSpeaker => WALL_TILE_WIDTH,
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
            Self::SonicSpeaker => 18.,
        };
        tile.center() + tile.outward() * offset
    }
}

pub(crate) enum EngineeringBlocker {
    Daylight,
    Research(Research),
    Resources,
    TowerCrew(u32),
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
    StoneBarrier,
}

impl TrapKind {
    pub(crate) const WITH_TRIGGER_OPTIONS: [Self; 3] = [Self::Mine, Self::Fire, Self::Shock];
    pub(crate) const BARRIERS: [Self; 3] = [Self::Stakes, Self::MetalBarrier, Self::StoneBarrier];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Mine => "Land mine",
            Self::Pit => "Pit",
            Self::Fire => "Fire trap",
            Self::Stakes => "Wooden stakes",
            Self::MetalBarrier => "Metal barrier",
            Self::StoneBarrier => "Stone barrier",
            Self::Shock => "Shock trap",
        }
    }

    pub const fn cost(self) -> [u32; 3] {
        match self {
            Self::Mine => [46, 8, 0],
            Self::Pit => [38, 0, 0],
            Self::Fire => [52, 0, 2 * self.charges() as u32],
            Self::Stakes => [20, 0, 0],
            Self::MetalBarrier => [30, 0, 0],
            Self::StoneBarrier => [38, 0, 0],
            Self::Shock => [54, 0, self.charges() as u32],
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::Mine => "A passing ground enemy sets off a blast that deals heavy damage nearby.",
            Self::Pit => {
                "Damages and slows on contact. Each tiny enemy uses 1 point, small 2 and medium 3. Large and huge enemies walk over the pit."
            }
            Self::Fire => {
                "Ignites the ground for six seconds, setting enemies that pass through on fire."
            }
            Self::Stakes => "Simple wooden barricade with 125 health per segment.",
            Self::MetalBarrier => "Sturdy steel barricade with 230 health per segment.",
            Self::StoneBarrier => "Heavy stone barricade with 325 health per segment.",
            Self::Shock => {
                "Releases a burst of electricity that damages and slows nearby ground enemies."
            }
        }
    }

    pub(crate) const fn sell_value(self) -> u32 {
        self.cost()[0] / 2
    }

    pub(crate) const fn is_barrier(self) -> bool {
        self.barrier_max_health().is_some()
    }

    pub(crate) const fn barrier_segment_cost(self) -> u32 {
        match self {
            Self::Stakes => 8,
            Self::MetalBarrier => 12,
            Self::StoneBarrier => 16,
            _ => 0,
        }
    }

    pub(crate) fn footprint(self) -> f32 {
        match self {
            Self::Mine => 18.,
            Self::Pit => 37.,
            Self::Fire => 24.,
            Self::Stakes | Self::MetalBarrier | Self::StoneBarrier => 34.,
            Self::Shock => 28.,
        }
    }

    pub(crate) const fn charges(self) -> u8 {
        match self {
            Self::Mine => 1,
            Self::Pit => 30,
            Self::Fire => 12,
            Self::Shock => 20,
            Self::Stakes | Self::MetalBarrier | Self::StoneBarrier => 4,
        }
    }

    pub(crate) fn capacity_label(self) -> String {
        let unit = match self {
            Self::Pit => "points",
            Self::Mine => "use",
            _ => "uses",
        };
        format!("{} {unit}", self.charges())
    }

    pub(crate) const fn rearm_time(self) -> f32 {
        match self {
            Self::Fire => 9.,
            Self::Shock => 4.,
            Self::Mine | Self::Pit | Self::Stakes | Self::MetalBarrier | Self::StoneBarrier => 0.,
        }
    }

    pub(crate) const fn barrier_max_health(self) -> Option<f32> {
        match self {
            Self::Stakes => Some(STAKES_HEALTH),
            Self::MetalBarrier => Some(METAL_BARRIER_HEALTH),
            Self::StoneBarrier => Some(STONE_BARRIER_HEALTH),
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
    Huge,
}

impl EnemySize {
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Tiny => "Tiny",
            Self::Small => "Small",
            Self::Medium => "Medium",
            Self::Large => "Large",
            Self::Huge => "Huge",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum TrapTrigger {
    Never,
    AtLeast(EnemySize),
}

impl Default for TrapTrigger {
    fn default() -> Self {
        Self::AtLeast(EnemySize::Small)
    }
}

impl TrapTrigger {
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
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pit_victims: Vec<u64>,
    #[serde(
        default,
        rename = "stake_health",
        skip_serializing_if = "Option::is_none"
    )]
    barrier_health: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) barrier_angle: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    barrier_span: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    barrier_slot: Option<u64>,
}

impl Trap {
    fn catch_in_pit(&mut self, enemy: &Enemy) -> bool {
        let cost = match enemy.kind.size_class(enemy.boss) {
            EnemySize::Tiny => 1,
            EnemySize::Small => 2,
            EnemySize::Medium => 3,
            EnemySize::Large | EnemySize::Huge => return false,
        };
        if self.charges < cost || self.pit_victims.contains(&enemy.id) {
            return false;
        }
        self.charges -= cost;
        self.pit_victims.push(enemy.id);
        true
    }

    pub(crate) fn barrier_health(&self) -> f32 {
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

    pub(crate) fn restore_legacy_stone_barrier_health(&mut self) {
        if self.kind == TrapKind::StoneBarrier
            && let Some(health) = &mut self.barrier_health
        {
            *health = (*health / 175.) * STONE_BARRIER_HEALTH;
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Barrier {
    Fence,
    Wall,
    // Field barriers use this variant to preserve existing saves.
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    WoodAnt,
    SandSpider,
    StagBeetle,
    #[serde(alias = "SpindleWasp")]
    FireWasp,
    VenomTick,
    #[serde(alias = "TunnelWeaver")]
    RootGrub,
    SpringCricket,
    RedScorpion,
    RhinoBeetle,
    BroodSpider,
    PulseCicada,
    #[serde(alias = "Glasswing")]
    DiveDragonfly,
    SlateCentipede,
    #[serde(alias = "EtcherBeetle")]
    Bombardier,
    #[serde(alias = "WaxHauler", alias = "DuskMoth")]
    LanternMoth,
    CrownTarantula,
    DustMite,
    NeedleThrips,
    MossWeevil,
    Flintwing,
}

pub struct EnemySpec {
    pub name: &'static str,
    pub speed: f32,
    pub size: f32,
    pub interval: f32,
}

impl Kind {
    const GROUND_SPAWNS: [Self; 3] = [Self::RootGrub, Self::WoodAnt, Self::SandSpider];
    pub(crate) const MAX_LEVEL: u32 = 10;

    fn emergence_edge(self, edge: f32) -> f32 {
        if self.flies() {
            edge + FLYING_SPAWN_OFFSET
        } else {
            edge
        }
    }

    fn size(self, boss: bool) -> f32 {
        self.stats(boss).size
    }

    pub(crate) fn size_class(self, boss: bool) -> EnemySize {
        let size = self.size(boss);
        if size < 24. {
            EnemySize::Tiny
        } else if size < 45. {
            EnemySize::Small
        } else if size < 60. {
            EnemySize::Medium
        } else if size < 100. {
            EnemySize::Large
        } else {
            EnemySize::Huge
        }
    }

    pub(crate) const fn difficulty_level(self) -> u32 {
        self.brood().tier
    }

    pub(crate) fn starting_health(self, boss: bool, mutation: u8, adaptations: Adaptations) -> f32 {
        self.stats(boss).health * mutation_power(mutation) * adaptations.health(self)
    }

    pub(crate) fn armor(self, boss: bool) -> f32 {
        self.stats(boss).armor
    }

    pub(crate) fn damage_multiplier(self, damage: DamageKind, boss: bool) -> f32 {
        self.damage_multiplier_with_penetration(boss, damage.penetration())
    }

    pub(super) fn damage_multiplier_with_penetration(self, boss: bool, penetration: f32) -> f32 {
        1. - self.armor(boss) * (1. - penetration)
    }

    pub const fn stride_length(self) -> f32 {
        match self {
            Self::DustMite => 20.,
            Self::NeedleThrips => 25.,
            Self::RootGrub => 32.,
            Self::SandSpider | Self::VenomTick => 40.,
            Self::MossWeevil => 42.,
            _ => 57.,
        }
    }

    pub const fn spec(self) -> EnemySpec {
        let brood = self.brood();
        EnemySpec {
            name: brood.name,
            speed: brood.speed,
            size: brood.stats.size,
            interval: brood.interval,
        }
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
    Burrowing(EnemyBurrow),
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct EnemyBurrow {
    pub(crate) landing: Vec2,
    pub(crate) progress: f32,
}

impl EnemyBurrow {
    const DURATION: f32 = 1.16;
    pub(crate) const DIVE_END: f32 = 0.66;
    pub(crate) const EXIT_PREVIEW: f32 = 0.24;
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
    #[serde(default)]
    pub(crate) spawn_night: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) solo_damage: Option<f32>,
    pub pos: Vec2,
    pub facing: Vec2,
    pub life: f32,
    pub max_life: f32,
    pub kind: Kind,
    #[serde(default)]
    pub(crate) mutation: u8,
    #[serde(default, skip_serializing_if = "crate::hive::Adaptations::is_default")]
    pub(crate) adaptations: crate::hive::Adaptations,
    #[serde(default, skip_serializing_if = "crate::hive::AssaultBonus::is_default")]
    pub(crate) assault_bonus: crate::hive::AssaultBonus,
    #[serde(default, skip_serializing_if = "BroodAbilityState::is_default")]
    pub(crate) ability_state: BroodAbilityState,
    #[serde(default)]
    pub(crate) haste: bool,
    #[serde(default)]
    pub(crate) shielded: bool,
    #[serde(default)]
    pub(crate) empowered: bool,
    #[serde(default)]
    pub(crate) split_released: bool,
    pub boss: bool,
    pub stride: f32,
    pub approach: Vec2,
    #[serde(skip)]
    pub(crate) detour: Option<Vec2>,
    #[serde(skip)]
    pub(crate) barrier_detour: Option<Vec2>,
    pub damage_flash: f32,
    pub slow: f32,
    pub burn: f32,
    #[serde(default)]
    pub(crate) fence_contact_time: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) confusion: Option<Confusion>,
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
        ) || matches!(self.state, EnemyState::Burrowing(burrow) if burrow.progress < 0.24)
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

    pub(crate) fn oversteps_barriers(&self) -> bool {
        self.kind.size_class(self.boss) >= EnemySize::Large && !self.kind.flies()
    }

    pub(crate) fn aura_radius(&self) -> Option<f32> {
        match self.kind.ability() {
            Trait::Queen => Some(QUEEN_AURA_RADIUS),
            Trait::Rally => Some(BROOD_AURA_RADIUS),
            _ => self.boss.then_some(BROOD_AURA_RADIUS),
        }
    }

    pub(crate) fn emergence_pos(&self) -> Vec2 {
        self.pos - self.facing * self.size() * 0.23
    }

    pub(crate) fn burrow_entry(&self) -> Vec2 {
        if self.kind == Kind::SlateCentipede {
            self.pos + self.facing * self.size() * 0.25
        } else {
            self.emergence_pos()
        }
    }

    fn movement_sound(&self, moat: bool) -> Sound {
        let movement = if self.kind.flies() {
            EnemyMovement::Flying
        } else if moat_clearance(moat, self.pos).is_some() {
            EnemyMovement::Wading
        } else {
            EnemyMovement::Walking
        };
        Sound::BroodMove {
            pos: self.pos,
            size: self.size(),
            movement,
        }
    }

    pub(crate) fn corpse_lifetime(&self) -> f32 {
        2.5 + self.size() * 0.07
    }

    pub(crate) fn death_water_clearance(&self, moat: bool) -> Option<f32> {
        moat_clearance(moat, self.pos).filter(|_| {
            !Rect::from_center_size(MOAT_BRIDGE_CENTER, MOAT_BRIDGE_SIZE).contains(self.pos)
        })
    }

    pub(crate) fn inspectable(&self) -> bool {
        self.life > 0. && self.available()
    }

    pub(crate) fn strike_damage(&self) -> f32 {
        self.solo_damage
            .unwrap_or_else(|| self.kind.stats(self.boss).damage)
            * mutation_power(self.mutation)
            * self.adaptations.damage(self.kind)
            * self.assault_bonus.damage()
            * if self.empowered { 1.25 } else { 1. }
            * if self.ability_state.pact_left > 0. {
                1.5
            } else {
                1.
            }
    }

    fn damage_after_shield(&self, damage: f32) -> f32 {
        damage * self.assault_bonus.damage_taken() * if self.shielded { 0.72 } else { 1. }
    }

    fn releases_spit(&self, time: f32, dt: f32) -> bool {
        let release = self.kind.spec().interval * SPIT_RELEASE;
        self.kind.spits() && time < release && time + dt >= release
    }

    fn spit_effect(&self, target: Vec2, coating_barrier: bool) -> (FxKind, Vec2, Vec2, f32, f32) {
        let travel = target - self.pos;
        let distance = travel.length();
        let (kind, origin) = if coating_barrier && self.kind.has_special_ability(Trait::Etch) {
            (FxKind::EtchingSpit, 0.22)
        } else if self.kind.has_special_ability(Trait::Needles) {
            (FxKind::NeedleVolley, 0.44)
        } else if self.kind.ability() == Trait::Mortar {
            (FxKind::AcidLob, 0.22)
        } else {
            (FxKind::Spit, 0.44)
        };
        let launch = (self.size() * origin).min(distance * 0.5);
        (
            kind,
            target,
            travel.normalize_or(self.facing),
            self.kind.spec().interval * (ATTACK_IMPACT - SPIT_RELEASE),
            distance - launch,
        )
    }

    fn stand_off(&self) -> f32 {
        match self.kind.ability() {
            _ if self.kind.has_special_ability(Trait::Needles) => 228.,
            Trait::Mortar => 168.,
            Trait::Venom => 122.,
            _ => self.contact_reach(),
        }
    }

    fn contact_reach(&self) -> f32 {
        12. + self.size() * 0.34
    }

    fn breach_offset(&self, tile: WallTile) -> Vec2 {
        let room = WALL_TILE_WIDTH * 0.36 - self.size() * 0.10 * FORT_SCALE;
        tile.tangent() * room.max(0.) * ((self.id % 3) as f32 - 1.)
    }

    fn avoids_camp_props(&self) -> bool {
        self.kind.size_class(self.boss) < EnemySize::Large
    }

    fn breach_exit(&self, tile: WallTile) -> Vec2 {
        let offset = self.breach_offset(tile);
        let exit = tile.exit() + offset;
        if !self.avoids_camp_props() {
            return exit;
        }

        // If a prop sits behind the breach, start yard navigation just before it.
        let start = tile.center() + offset;
        let direction = Dir2::new_unchecked(-tile.outward());
        let ray = RayCast2d::new(start, direction, start.distance(exit));
        CAMP_PROPS
            .iter()
            .filter_map(|prop| ray.aabb_intersection_at(&prop.footprint()))
            .reduce(f32::min)
            .map_or(exit, |entry| start + *direction * (entry - 1.).max(0.))
    }

    fn movement_speed(&self, moat: bool) -> f32 {
        let slow = if self.slow > 0. { 0.43 } else { 1. };
        let water = if !self.kind.flies() && moat_clearance(moat, self.pos).is_some() {
            0.52
        } else {
            1.
        };
        // Swarm members keep their own pace across ticks and save loads.
        let pace = if self.kind.hatch_count() > 1 {
            0.88 + 0.24 * fastrand::Rng::with_seed(self.id).f32()
        } else {
            1.
        };
        self.kind.spec().speed
            * self.adaptations.speed(self.kind)
            * self.assault_bonus.speed()
            * slow
            * water
            * pace
            * if self.haste { 1.28 } else { 1. }
            * if self.ability_state.rush_left > 0. {
                1.4
            } else {
                1.
            }
    }

    fn advance_target(&self, contact: f32, radial: f32, time: f32) -> Vec2 {
        let target = self.pos * (contact / radial);
        if self.kind.hatch_count() <= 1 {
            return target;
        }

        let mut rng = fastrand::Rng::with_seed(!self.id);
        let phase = rng.f32() * std::f32::consts::TAU;
        let rate = 2.6 + 1.4 * rng.f32();
        // Fan out into separate lanes, then approach each part of the defense directly.
        let room = (radial - contact - 24.).clamp(0., 480.);
        let lane = (self.id % 3) as f32 - 1.;
        let drift = room * (lane * 0.25 + (time * rate + phase).sin() * 0.11);
        target + WallTile::at_position(self.pos).tangent() * drift
    }

    #[cfg(test)]
    fn inside_breach(&self) -> bool {
        matches!(self.state, EnemyState::Breach { tile, crossing: true }
            if self.pos.distance_squared(self.breach_exit(tile)) < 0.0001)
    }

    fn can_leap(&self) -> bool {
        self.kind.ability() == Trait::Leap
    }

    fn barrier_clearance(&self) -> f32 {
        23. + self.size() * 0.15
    }

    fn barrier_contact(&self, trap: &Trap, step: Vec2) -> Option<f32> {
        if self.oversteps_barriers() {
            return None;
        }
        let clearance = self.size() * 0.15;
        trap.barrier_footprints()
            .filter_map(|(center, radius)| {
                enemy_navigation::circle_contact(self.pos, step, center, radius + clearance)
            })
            .min_by(f32::total_cmp)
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
        if landing_edge <= FORT
            || landing_edge >= self.pos.abs().max_element()
            || moat_clearance(moat, landing).is_some()
            || fence.blocks_entry(self.pos, step)
            || scenery::overlaps(hidden_scenery, landing, self.size() * 0.21)
            || traps.iter().any(|trap| {
                trap.barrier_footprints().any(|(center, radius)| {
                    landing.distance_squared(center) <= (radius + self.size() * 0.15).powi(2)
                }) || (matches!(trap.kind, TrapKind::MetalBarrier | TrapKind::StoneBarrier)
                    && self.barrier_contact(trap, step).is_some())
            })
        {
            return false;
        }
        self.facing = step.normalize();
        self.detour = None;
        self.barrier_detour = None;
        self.state = EnemyState::Leap(EnemyLeap {
            start: self.pos,
            landing,
            progress: 0.,
        });
        true
    }

    fn try_burrow(&mut self, edges: [f32; 2], hidden_scenery: u64, traps: &[Trap]) -> bool {
        let tile = WallTile::at_position(self.pos);
        let radial = self.pos.abs().max_element();
        let landing = edges
            .into_iter()
            .flat_map(|edge| {
                let center = self.pos * (edge / radial);
                let tangent = tile.tangent();
                [0., -26., 26., -54., 54.].into_iter().map(move |shift| {
                    let lateral = (center.dot(tangent) + shift).clamp(-edge + 4., edge - 4.);
                    tile.outward() * edge + tangent * lateral
                })
            })
            .find(|&pos| ground_exit_clear(hidden_scenery, traps, pos, self.size()));
        let Some(landing) = landing else {
            return false;
        };
        self.facing = (landing - self.pos).normalize();
        self.detour = None;
        self.barrier_detour = None;
        self.state = EnemyState::Burrowing(EnemyBurrow {
            landing,
            progress: 0.,
        });
        true
    }

    fn blocking_barrier<'a>(&self, step: Vec2, traps: &'a [Trap]) -> Option<&'a Trap> {
        traps
            .iter()
            .filter_map(|trap| {
                self.barrier_contact(trap, step)
                    .map(|closest| (trap, closest))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(trap, _)| trap)
    }

    fn walk(&mut self, step: Vec2, dt: f32, traps: &[Trap]) {
        if let Some(trap) = self.blocking_barrier(step, traps) {
            self.detour = None;
            self.barrier_detour = None;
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
        self.move_step(step, dt);
    }

    fn move_step(&mut self, step: Vec2, dt: f32) {
        let distance = step.length();
        if distance > 0. {
            let direction = step / distance;
            let turn = self.facing.angle_to(direction).clamp(-12. * dt, 12. * dt);
            self.facing = self.facing.rotate(Vec2::from_angle(turn));
            self.pos += step;
            let stride_length = self.kind.stride_length();
            self.stride = (self.stride + distance / stride_length).fract();
        }
    }

    fn detour_step(
        &mut self,
        navigation: &mut enemy_navigation::NavigationCache,
        traps: &[Trap],
        hidden: u64,
        target: Vec2,
        step: Vec2,
        budget: f32,
    ) -> Vec2 {
        if self.oversteps_barriers()
            || (self.barrier_detour.is_none()
                && self
                    .blocking_barrier(step, traps)
                    .is_none_or(|trap| trap.barrier_angle.is_none()))
        {
            return step;
        }
        if let Some(around) = navigation.around_barriers(self, traps, hidden, target, budget) {
            self.detour = None;
            around
        } else {
            self.barrier_detour = None;
            step
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct Shot {
    pub id: u64,
    pub gun: Gun,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    guard_weapon: Option<GuardWeapon>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    guard_marine: bool,
    pub start: Vec2,
    pub end: Vec2,
    pub elapsed: f32,
    // Pending launches from saves made before salvos fired simultaneously.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    launch_ammo: Option<u32>,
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

    fn impact_damage(&self, enemy: &Enemy, position: Vec2, penetration: f32) -> Option<f32> {
        let distance = position.distance(self.end);
        let direct = enemy.id == self.target && distance <= 36.;
        let in_splash = self.splash > 0. && distance <= self.splash;
        if !direct && !in_splash {
            return None;
        }
        let falloff = if self.splash > 0. {
            (1. - 0.48 * distance / self.splash).clamp(0.48, 1.)
        } else {
            1.
        };
        Some(self.damage_after_armor(enemy, penetration) * falloff)
    }

    fn damage_after_armor(&self, enemy: &Enemy, penetration: f32) -> f32 {
        let multiplier = if self.guard_weapon.is_some() {
            enemy
                .kind
                .damage_multiplier_with_penetration(enemy.boss, penetration)
        } else {
            self.gun
                .damage_multiplier_with_penetration(enemy.kind, enemy.boss, penetration)
        };
        self.damage * multiplier
    }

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
    WallImpact { collapse: bool },
    DisturbedGround,
    AcidLob,
    EtchingSpit,
    NeedleVolley,
    Corrosion,
    ScaleCloud,
    ShellImpact,
    TunnelPassage { entry: Vec2 },
    NeedleSuppression,
    SporeCloud,
    CulturePulse(crate::hive::Culture),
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

impl Fx {
    // Keep the flight duration tied to ATTACK_IMPACT. The same effect then
    // breaks into droplets at the target, without scheduling another hit.
    pub(crate) const SPLASH_TIME: f32 = 0.21;

    fn active(&self) -> bool {
        match self.kind {
            FxKind::DisturbedGround => true,
            FxKind::Spit | FxKind::AcidLob | FxKind::EtchingSpit => {
                self.age < self.life + Self::SPLASH_TIME
            }
            _ => self.age < self.life,
        }
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(crate) enum EnemyMovement {
    Walking,
    Flying,
    Wading,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(crate) enum Sound {
    Fire {
        gun: Gun,
        pos: Vec2,
    },
    Blast {
        pos: Vec2,
    },
    BroodEmerge {
        pos: Vec2,
        size: f32,
    },
    BroodMove {
        pos: Vec2,
        size: f32,
        movement: EnemyMovement,
    },
    WallImpact {
        pos: Vec2,
        material: Material,
        acid: bool,
    },
    Resupply(Resupply),
    Construction(Construction),
    #[serde(skip)]
    Door {
        opening: bool,
    },
    Sale,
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
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) lan: bool,
    #[serde(skip)]
    pub(crate) lan_guest: bool,
    #[serde(skip)]
    pub(crate) lan_offline: bool,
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
    mine_trigger: TrapTrigger,
    #[serde(default)]
    fire_trap_trigger: TrapTrigger,
    #[serde(default)]
    shock_trap_trigger: TrapTrigger,
    #[serde(default)]
    pub(crate) hidden_scenery: u64,
    #[serde(skip)]
    navigation: enemy_navigation::NavigationCache,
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
    #[serde(default)]
    speakers: [Option<SonicSpeaker>; WallTile::COUNT],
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
    #[serde(default, skip_serializing_if = "NightHistory::is_empty")]
    night_history: NightHistory,
    pub mounts: Vec<Mount>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    gun_levels: BTreeMap<Gun, u8>,
    pub enemies: Vec<Enemy>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) dawn_corpse_age: Option<f32>,
    pub shots: Vec<Shot>,
    pub effects: Vec<Fx>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    etches: Vec<Etch>,
    #[serde(skip)]
    pub(crate) sounds: Vec<Sound>,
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
    pub(crate) fn restore_consolidated_brood(&mut self, version: u32) {
        if let Some(hive) = &mut self.hive {
            hive.restore_consolidated_unlocks(version);
        }
        self.night_history.merge_brood_tallies();
    }

    pub(crate) fn siege(side: crate::hive::Side) -> Self {
        let mut battle = Self::new(false);
        battle.enable_siege(side);
        battle
    }

    pub(crate) fn enable_siege(&mut self, side: crate::hive::Side) {
        self.practice = false;
        self.local_side = side;
        self.hive
            .get_or_insert_with(crate::hive::Hive::starting_colony);
    }

    pub(crate) fn winner(&self) -> Option<crate::hive::Side> {
        (self.hive.is_some() && self.phase == Phase::Lost).then_some(crate::hive::Side::Hive)
    }

    pub(crate) fn solo_opponent(&self) -> Option<crate::hive::Side> {
        (self.hive.is_some() && !self.lan).then(|| self.local_side.other())
    }

    pub(crate) fn hive_needs_brood(&self) -> bool {
        self.solo_opponent() != Some(crate::hive::Side::Hive)
            && self.hive.as_ref().is_some_and(|hive| hive.army_size() == 0)
    }

    // The defender sees the same completed nights as the Hive. A tie gives
    // no clear warning, and a second post requires more than one night's use.
    pub(crate) fn defender_focus(&self) -> Option<(crate::hive::Approach, usize)> {
        use crate::hive::{Approach, DIRECTION_STEP, Side};

        if self.solo_opponent() != Some(Side::Outpost) || self.night < 2 {
            return None;
        }
        let hive = self.hive.as_ref()?;
        let mut sides = Approach::ALL.map(|side| (side, hive.memory.direction_bonus(side)));
        sides.sort_by_key(|&(_, bonus)| std::cmp::Reverse(bonus));
        let (side, bonus) = sides[0];
        let posts = 1 + usize::from(self.night >= 3 && bonus > DIRECTION_STEP);
        (bonus > sides[1].1).then_some((side, posts))
    }

    fn prepare_defender(&mut self) {
        if self.night >= 3 {
            for job in [
                Job::Expeditions,
                Job::Research,
                Job::Engineering,
                Job::Armory,
            ] {
                self.assign(job, 0);
            }
        }
        self.restore_wall_sections(WallTile::all());
        // Shipments shrink on Nights 8–10. Unspent ammunition stays in reserve.
        const DEFENDER_AMMO_RESERVE: u32 = 2_000;
        const DEFENDER_AMMO_DELIVERY: u32 = 1_250;
        let delivery = DEFENDER_AMMO_DELIVERY - 350 * self.night.saturating_sub(7).min(3);
        self.ammo = match self.night {
            1 => 450,
            2 => DEFENDER_AMMO_RESERVE,
            _ => self
                .ammo
                .saturating_add(delivery)
                .min(DEFENDER_AMMO_RESERVE),
        };
        self.fuel = 200;
        self.gun_levels.insert(Gun::MachineGun, MAX_GUN_LEVEL);

        for slot in (1..self.mounts.len().min(WALL_MOUNT_COUNT)).step_by(WALL_MOUNTS_PER_SIDE) {
            if self.mounts[slot].gun.is_none() {
                self.fit_weapon(slot, Gun::MachineGun);
            }
        }

        // Redistribute the existing nightly reinforcements. Keep the center
        // of every wall staffed and leave the camp post in place.
        let focus = self.defender_focus();
        let mut slots: Vec<_> = [0, 2]
            .into_iter()
            .flat_map(|offset| (offset..WALL_MOUNT_COUNT).step_by(WALL_MOUNTS_PER_SIDE))
            .collect();
        if let Some((side, posts)) = focus {
            slots.sort_by_key(|&slot| {
                if slot / WALL_MOUNTS_PER_SIDE != side as usize {
                    1
                } else if posts == 2 || slot % WALL_MOUNTS_PER_SIDE == 0 {
                    0
                } else {
                    2
                }
            });
        }
        let reinforcements = [
            (2, slots[0], Gun::HeavyMachineGun),
            (3, slots[1], Gun::HeavyMachineGun),
            (4, slots[2], Gun::HeavyMachineGun),
            (4, slots[3], Gun::HeavyMachineGun),
            (5, slots[4], Gun::Cannon),
            (5, slots[6], Gun::HeavyMachineGun),
            (5, WALL_MOUNT_COUNT + 1, Gun::Artillery),
            (6, WALL_MOUNT_COUNT, Gun::Mortar),
            (6, slots[7], Gun::HeavyMachineGun),
            (7, slots[5], Gun::Turret),
        ];
        for slot in slots {
            if !reinforcements
                .iter()
                .any(|&(night, site, _)| night <= self.night && site == slot)
                && let Some(mount) = self.mounts.get_mut(slot)
                && mount.gun.is_some()
            {
                *mount = Mount::new(mount.pos, mount.outward, None);
            }
        }
        for (first_night, slot, gun) in reinforcements {
            if self.night < first_night {
                break;
            }
            if self
                .mounts
                .get(slot)
                .is_some_and(|mount| mount.gun != Some(gun))
            {
                self.fit_weapon(slot, gun);
            }
            self.gun_levels.insert(gun, MAX_GUN_LEVEL);
        }
        for mount in &mut self.mounts {
            if mount.gun == Some(Gun::HeavyMachineGun) {
                mount.anti_air_mode = if focus.is_some() {
                    AntiAirMode::All
                } else {
                    AntiAirMode::Airborne
                };
            }
        }
        if self.night >= 3 && !self.fence.built {
            self.raise_fence();
        }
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
            lan_offline: false,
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
            mine_trigger: TrapTrigger::default(),
            fire_trap_trigger: TrapTrigger::default(),
            shock_trap_trigger: TrapTrigger::default(),
            hidden_scenery: 0,
            navigation: Default::default(),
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
            speakers: [None; WallTile::COUNT],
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
            night_history: NightHistory::default(),
            mounts,
            gun_levels: BTreeMap::new(),
            enemies: Vec::new(),
            dawn_corpse_age: None,
            shots: Vec::new(),
            effects: Vec::new(),
            etches: Vec::new(),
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

    #[cfg(all(feature = "playtest", not(target_arch = "wasm32")))]
    pub(crate) fn seed_hive_playtest(&mut self, seed: u64) {
        let mut rng = fastrand::Rng::with_seed(seed);
        self.random = rng.u64(1..);
        if let Some(hive) = &mut self.hive {
            hive.seed_assault_discoveries(rng.u64(..));
        }
    }

    pub(crate) fn expedition_return_day(&self, route: Route) -> u32 {
        self.mission_return_day(self.expedition_days(route))
    }

    pub(crate) fn mission_return_day(&self, days: RangeInclusive<u32>) -> u32 {
        let seed = self.random.wrapping_add(u64::from(self.night));
        let mut travel_rng = fastrand::Rng::with_seed(seed);
        self.night.saturating_add(travel_rng.u32(days))
    }

    pub fn start_night(&mut self) {
        self.start_night_with_rng(&mut fastrand::Rng::new());
    }

    pub(crate) fn start_night_with_rng(&mut self, wave_rng: &mut fastrand::Rng) {
        use crate::hive::Side;

        if self.phase != Phase::Day || self.hive_needs_brood() {
            return;
        }
        let opponent = self.solo_opponent();
        if opponent == Some(Side::Outpost) {
            self.prepare_defender();
        }
        if let Some(hive) = &mut self.hive {
            if opponent == Some(Side::Hive) {
                hive.begin_automated_night(self.night, wave_rng);
                let fence = self.fence.has_standing_panels();
                let powered_fence =
                    fence && self.fence.electric && self.fence.night_power && self.fuel > 0;
                hive.prepare_automated_cultures(self.night, fence, powered_fence, self.moat);
            } else {
                hive.begin_night();
            }
        }
        self.restore_workforce();
        self.deploy_guards();
        self.night_history.current = Some(NightReport::new(self));
        self.enemies
            .retain(|enemy| !matches!(enemy.state, EnemyState::Dead(_)));
        self.dawn_corpse_age = None;
        self.etches.clear();
        self.phase = Phase::Night;
        self.duration = NIGHT_DURATION;
        self.time = 0.;
        self.next_spawn = 0.15;
        self.next_emergence = FIRST_EMERGENCE;
        self.night_kills = 0;
        self.boss_sent = false;
        self.finale_time = None;
        if self.guards.is_empty() {
            self.phase = Phase::Lost;
            self.night_history.finish();
        }
    }

    pub(crate) fn night_reports(&self) -> &[NightReport] {
        &self.night_history.completed
    }

    #[cfg(all(feature = "playtest", not(target_arch = "wasm32")))]
    pub(crate) fn take_playtest_reports(&mut self) -> Vec<NightReport> {
        self.night_history.finish();
        std::mem::take(&mut self.night_history.completed)
    }

    pub(crate) fn restore_legacy_jeep(&mut self) {
        let had_jeep = std::mem::take(&mut self.expeditions.legacy_jeeps) > 0;
        if had_jeep || self.researched(Research::Jeep) {
            self.research_upgrades
                .retain(|&research| research != Research::Jeep);
            self.research_upgrades.push(Research::Jeep);
        }
    }

    pub(crate) fn discard_retired_combat_research(&mut self) {
        self.research_upgrades.retain(|&research| {
            !matches!(
                research,
                Research::RetiredSustainedBarrage | Research::RetiredSearchlightUpgrade
            )
        });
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
        gun.spec_at_level(self.gun_level(gun))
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
        let mut radius = BASE_SIGHT_RADIUS;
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
        self.restore_workforce();
        if self.can_research(research) {
            let spec = research.spec();
            self.research_points -= spec.points;
            self.scrap -= spec.scrap;
            self.mark_researched(research);
        }
    }

    pub(crate) fn mark_researched(&mut self, research: Research) {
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
                    || e.passenger_count() > 0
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

    fn recover_camp_weapon(&mut self, mut mount: Mount, gun: Gun) {
        if let Some(camp) = self.mounts[WALL_MOUNT_COUNT..CAMP_MOUNT_COUNT]
            .iter_mut()
            .find(|camp| camp.gun.is_none() && camp.accepts(gun))
        {
            mount.pos = camp.pos;
            mount.outward = camp.outward;
            *camp = mount;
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
        self.fit_weapon(slot, gun);
        self.sounds.push(Sound::Construction(Construction::Weapon));
        true
    }

    fn fit_weapon(&mut self, slot: usize, gun: Gun) {
        let settings = self
            .mounts
            .iter()
            .find(|mount| mount.gun == Some(gun))
            .copied();
        let mount = &mut self.mounts[slot];
        *mount = Mount::new(mount.pos, mount.outward, Some(gun));
        if let Some(source) = settings {
            mount.copy_firing_settings(source);
        }
    }

    pub(crate) fn restore_shared_firing_settings(&mut self) {
        for gun in Gun::ALL {
            let mut mounts = self
                .mounts
                .iter_mut()
                .filter(|mount| mount.gun == Some(gun));
            if let Some(first) = mounts.next().copied() {
                for mount in mounts {
                    mount.copy_firing_settings(first);
                }
            }
        }
    }

    pub(crate) fn sell_gun(&mut self, slot: usize) {
        if self.phase == Phase::Day
            && let Some(mount) = self.mounts.get_mut(slot)
            && let Some(gun) = mount.gun
        {
            *mount = Mount::new(mount.pos, mount.outward, None);
            self.refund_sale(gun.sell_value());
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

    pub(crate) const FENCE_BUILD_COST: u32 = 40;

    pub fn build_fence(&mut self) {
        if self.phase == Phase::Day && !self.fence.built && self.scrap >= Self::FENCE_BUILD_COST {
            self.scrap -= Self::FENCE_BUILD_COST;
            self.raise_fence();
            self.sounds.push(Sound::Construction(Construction::Fence));
        }
    }

    fn raise_fence(&mut self) {
        self.fence.built = true;
        self.fence.restore_panels();
        self.sell_displaced_traps(Self::trap_overlaps_fence);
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
            self.sell_displaced_traps(Self::trap_overlaps_moat);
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

    pub(crate) fn sell_watchtower(&mut self, tile: WallTile) -> bool {
        if self.phase != Phase::Day
            || self.wall_section(tile).integrity <= 0.
            || self.watchtowers[tile.index()].take().is_none()
        {
            return false;
        }
        self.refund_sale(Watchtower::SELL_VALUE);
        true
    }

    fn watchtower_bonuses(&self) -> (f32, f32) {
        match self.material {
            Material::Wood => (150., 92.),
            Material::Metal => (200., 117.),
            Material::Stone => (250., 142.),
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

    fn hit_watchtower(&mut self, tile: WallTile, damage: f32) -> u32 {
        let tower = self.watchtowers[tile.index()].as_mut().unwrap();
        tower.damage = (tower.damage + damage * self.material.protection()).min(WATCHTOWER_HEALTH);
        let destroyed = tower.damage == WATCHTOWER_HEALTH;
        let casualties = if destroyed {
            self.watchtowers[tile.index()] = None;
            self.remove_watchtower_casualties(tile)
        } else {
            0
        };
        let pos = WallEquipment::Watchtower.position(tile);
        let (life, size) = if destroyed { (0.8, 84.) } else { (0.4, 38.) };
        self.effect(FxKind::Dirt, pos, tile.outward(), life, size);
        casualties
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
        let project = match equipment {
            WallEquipment::Watchtower => Research::GuardTowers,
            WallEquipment::Searchlight => Research::SearchlightDesign,
            WallEquipment::SonicSpeaker => Research::SonicSpeakerDesign,
        };
        if !self.researched(project) {
            return Some(EngineeringBlocker::Research(project));
        }
        if !self.wall_equipment_slot_open(tile) {
            return Some(NoWallSlot);
        }
        if equipment == WallEquipment::Watchtower {
            let needed = (self.minimum_soldiers() + guard::TOWER_CAPACITY)
                .saturating_sub(self.assigned(Job::Soldiers));
            if needed > 0 {
                return Some(EngineeringBlocker::TowerCrew(needed));
            }
        }
        (self.scrap < equipment.cost()).then_some(Resources)
    }

    pub(crate) fn wall_equipment_slot_open(&self, tile: WallTile) -> bool {
        WallEquipment::tiles().any(|slot| tile == slot)
            && self.wall_section(tile).integrity > 0.
            && self.watchtower(tile).is_none()
            && self.searchlight(tile).is_none()
            && self.speaker(tile).is_none()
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
            WallEquipment::SonicSpeaker => {
                self.speakers[tile.index()] = Some(SonicSpeaker::new(tile));
            }
        }
        self.sounds
            .push(Sound::Construction(Construction::WallEquipment(equipment)));
        true
    }

    pub(crate) fn trap_limit(&self) -> usize {
        if self.researched(Research::ExpandedTrapCapacity) {
            70
        } else if self.researched(Research::TrapCapacity) {
            50
        } else {
            20
        }
    }

    pub(crate) fn trap_capacity_used(&self) -> usize {
        let mut slots = std::collections::HashSet::new();
        let mut older_segments = 0usize;
        let mut traps = 0;
        for trap in &self.traps {
            if let Some(slot) = trap.barrier_slot {
                slots.insert(slot);
            } else if trap.barrier_angle.is_some() {
                older_segments += 1;
            } else {
                traps += 1;
            }
        }
        traps + slots.len() + older_segments.div_ceil(SEGMENTS_PER_SLOT)
    }

    fn trap_capacity_remaining(&self) -> usize {
        self.trap_limit().saturating_sub(self.trap_capacity_used())
    }

    pub(crate) fn trap_trigger(&self, kind: TrapKind) -> Option<TrapTrigger> {
        match kind {
            TrapKind::Mine => Some(self.mine_trigger),
            TrapKind::Fire => Some(self.fire_trap_trigger),
            TrapKind::Shock => Some(self.shock_trap_trigger),
            _ => None,
        }
    }

    pub(crate) const FIELD_TRAPS: [TrapKind; 4] = [
        TrapKind::Mine,
        TrapKind::Pit,
        TrapKind::Fire,
        TrapKind::Shock,
    ];

    fn trap_research_blocker(&self, kind: TrapKind) -> Option<EngineeringBlocker> {
        let project = match kind {
            TrapKind::MetalBarrier => Research::MetalBarriers,
            TrapKind::StoneBarrier => Research::StoneBarriers,
            _ => return None,
        };
        (!self.researched(project)).then_some(EngineeringBlocker::Research(project))
    }

    pub(crate) fn barrier_build_blocker(&self, kind: TrapKind) -> Option<EngineeringBlocker> {
        if self.phase != Phase::Day {
            Some(EngineeringBlocker::Daylight)
        } else if let Some(blocker) = self.trap_research_blocker(kind) {
            Some(blocker)
        } else if self.trap_capacity_remaining() == 0 {
            Some(EngineeringBlocker::AtLimit)
        } else if self.scrap < kind.barrier_segment_cost() {
            Some(EngineeringBlocker::Resources)
        } else {
            None
        }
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
        if let Some(blocker) = self.trap_research_blocker(kind) {
            return Err(blocker);
        }
        let slots = self.trap_capacity_remaining();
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
        self.can_build_trap(kind)
            && self.trap_ground_clear(pos, radius)
            && !self.trap_overlaps_perimeter(pos, radius)
            && self.traps.iter().all(|other| {
                other.barrier_segment().map_or_else(
                    || other.pos.distance_squared(pos) >= Self::trap_spacing(radius, other).powi(2),
                    |segment| !segment.overlaps_trap(pos, radius),
                )
            })
    }

    fn trap_spacing(radius: f32, other: &Trap) -> f32 {
        (radius + other.kind.footprint() + 6.).max(48.)
    }

    fn trap_ground_clear(&self, pos: Vec2, radius: f32) -> bool {
        let edge = pos.abs().max_element();
        edge > FORT + radius + 12.
            && edge + radius <= FIELD - 35.
            && pos.length() + radius <= self.sight_range()
            && !Self::overlaps_approach(pos, radius, self.outer_crossing())
            && !scenery::overlaps(self.hidden_scenery, pos, radius)
            && self.mounts[CAMP_MOUNT_COUNT..]
                .iter()
                .all(|mount| pos.distance(mount.pos) >= FIELD_EMPLACEMENT_RADIUS + radius)
    }

    fn trap_overlaps_perimeter(&self, pos: Vec2, radius: f32) -> bool {
        (self.fence.built && Self::trap_overlaps_fence(pos, radius))
            || (self.moat && Self::trap_overlaps_moat(pos, radius))
    }

    fn trap_overlaps_fence(pos: Vec2, radius: f32) -> bool {
        (pos.abs().max_element() - FENCE).abs() < radius + 10.
    }

    fn trap_overlaps_moat(pos: Vec2, radius: f32) -> bool {
        let edge = pos.abs().max_element();
        (MOAT_INNER - radius - 4. ..=MOAT_OUTER + radius + 4.).contains(&edge)
    }

    fn outer_crossing(&self) -> f32 {
        if self.moat {
            MOAT_OUTER
        } else if self.fence.built {
            FENCE
        } else {
            FORT
        }
    }

    fn overlaps_approach(pos: Vec2, radius: f32, outer_edge: f32) -> bool {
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

    pub(crate) fn restore_single_use_mines(&mut self) {
        for trap in self
            .traps
            .iter_mut()
            .filter(|trap| trap.kind == TrapKind::Mine)
        {
            trap.charges = trap.kind.charges();
            trap.cooldown = 0.;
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
        self.push_trap(kind, pos, None);
        self.sounds
            .push(Sound::Construction(Construction::Trap(kind)));
        true
    }

    fn push_trap(&mut self, kind: TrapKind, pos: Vec2, barrier_angle: Option<f32>) -> &mut Trap {
        if kind.is_barrier() {
            self.navigation.barriers = None;
        }
        let id = self.id();
        self.traps.push(Trap {
            id,
            pos,
            kind,
            charges: kind.charges(),
            cooldown: 0.,
            pit_victims: Vec::new(),
            barrier_health: kind.barrier_max_health(),
            barrier_angle,
            barrier_span: None,
            barrier_slot: None,
        });
        self.traps.last_mut().unwrap()
    }

    pub(crate) fn trap(&self, id: u64) -> Option<&Trap> {
        self.traps.iter().find(|trap| trap.id == id)
    }

    pub(crate) fn sell_trap(&mut self, id: u64) -> bool {
        self.phase == Phase::Day && self.sell_traps(|trap| trap.id == id)
    }

    fn sell_displaced_traps(&mut self, overlaps: impl Fn(Vec2, f32) -> bool) {
        let outer_edge = self.outer_crossing();
        let gate = |pos, radius| Self::overlaps_approach(pos, radius, outer_edge);
        self.sell_traps(|trap| match trap.barrier_segment() {
            Some(segment) => {
                segment.overlaps_perimeter(&overlaps)
                    || segment
                        .placement_footprint()
                        .any(|(pos, radius)| gate(pos, radius))
            }
            None => {
                overlaps(trap.pos, trap.kind.footprint()) || gate(trap.pos, trap.kind.footprint())
            }
        });
    }

    fn sell_traps(&mut self, selected: impl Fn(&Trap) -> bool) -> bool {
        let mut scrap = 0;
        for trap in self.traps.extract_if(.., |trap| selected(trap)) {
            if trap.kind.is_barrier() {
                self.navigation.barriers = None;
            }
            scrap += trap.sell_value();
        }
        if scrap == 0 {
            return false;
        }
        self.refund_sale(scrap);
        true
    }

    fn refund_sale(&mut self, amount: u32) {
        self.scrap = self.scrap.saturating_add(amount);
        self.sounds.push(Sound::Sale);
    }

    pub(crate) fn replace_wooden_stakes(&mut self) {
        if !self.researched(Research::MetalBarriers) {
            return;
        }
        for trap in self
            .traps
            .iter_mut()
            .filter(|trap| trap.kind == TrapKind::Stakes && trap.barrier_angle.is_none())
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

    pub fn apply_cheat(&mut self, shift: bool) {
        self.issue(orders::PlayerOrder::Cheat(shift));
    }

    fn apply_side_cheat(&mut self, side: crate::hive::Side, shift: bool) {
        use crate::hive::Side;

        let advance_day = side == Side::Outpost || shift;
        match self.phase {
            Phase::Day if advance_day => self.night = self.night.saturating_add(1),
            Phase::Night if advance_day => {
                self.queued_night_skips = self.queued_night_skips.saturating_add(1);
            }
            Phase::Lost => return,
            _ => {}
        }
        if side == Side::Hive {
            if let Some(hive) = &mut self.hive {
                hive.apply_cheat(shift);
                if shift {
                    hive.grant_brood(10);
                }
            }
            return;
        }
        self.ammo = self.ammo.saturating_add(10_000);
        self.fuel = self.fuel.saturating_add(10_000);
        self.scrap = self.scrap.saturating_add(10_000);
        self.research_points = self.research_points.saturating_add(10_000);
        let extra_survivors = if shift { 2 } else { 10 };
        self.population = self.population.saturating_add(extra_survivors);
        if shift {
            for research in Research::ALL {
                if research.available_in_workshop() && !self.researched(research) {
                    self.mark_researched(research);
                }
            }
            self.gun_levels
                .extend(Gun::ALL.map(|gun| (gun, MAX_GUN_LEVEL)));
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
            + u32::from(self.researched(Research::RadioNetwork)) * 2;
        (expected - 1)..=(expected + 1)
    }

    pub fn tick(&mut self, step: f64) {
        use crate::hive::Side;

        if self.phase == Phase::Lost {
            return;
        }
        let dt = step as f32;
        self.tick_wall(dt);
        for fx in &mut self.effects {
            fx.age += dt;
        }
        self.effects.retain(Fx::active);
        self.total_time += dt;
        if self.phase == Phase::Night {
            self.time += step;
            // Substeps can accumulate a rounding error smaller than a nanosecond.
            if self.duration - self.time < 1e-9 {
                self.time = self.duration;
            }
            if self.hive.is_some() {
                self.automated_echo();
                self.spawn_hive_wave();
            } else {
                self.spawn_wave();
            }
            self.tick_searchlights(dt);
            self.tick_speakers(dt);
            self.tick_guards(dt);
        } else {
            if !self.enemies.is_empty() {
                *self.dawn_corpse_age.get_or_insert(0.) += dt;
            }
            self.tick_day_patrol(dt);
            self.scan_horizon(dt);
        }
        self.move_enemies(dt);
        self.tick_fence(step);
        if self.phase == Phase::Lost {
            self.night_history.finish();
        }
        if self.phase != Phase::Night {
            self.extinguish_searchlights();
            self.stop_speakers();
            return;
        }
        self.defenses(dt);
        self.fire(dt);
        self.projectiles(dt);
        self.release_webbed_guards();
        self.tick_automated_cultures(step);
        let opponent = self.solo_opponent();
        let player_hive = self.hive.is_some() && opponent != Some(Side::Hive);
        let hive_finished = self
            .hive
            .as_ref()
            .is_none_or(|hive| hive.spawned == hive.wave.len());
        if (player_hive || self.time >= self.duration)
            && hive_finished
            && self.hostiles() == 0
            && self.last_culture_chance().is_none()
        {
            self.time = self.duration;
            self.night_history.finish();
            let next_day = self.next_day();
            if let Some(hive) = &mut self.hive {
                if opponent == Some(Side::Hive) {
                    hive.end_wave();
                } else {
                    hive.dawn();
                    let mut rng =
                        fastrand::Rng::with_seed(self.random.rotate_left(32) ^ u64::from(next_day));
                    hive.resolve_scavenging(next_day, || rng.f32());
                }
            }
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
            self.phase = Phase::Day;
            self.dawn_corpse_age = Some(0.);
            self.begin_day_patrol();
            self.shots.clear();
            self.effects.retain(|fx| {
                !matches!(
                    fx.kind,
                    FxKind::DisturbedGround | FxKind::SporeCloud | FxKind::CulturePulse(_)
                )
            });
            self.extinguish_searchlights();
            self.stop_speakers();
            self.night = next_day;
            self.queued_night_skips = 0;
            self.population = self.population.saturating_add(self.arrivals);
            if opponent != Some(Side::Outpost) {
                self.resolve_expeditions();
            }
            self.restore_workforce();
        }
    }

    fn spawn_hive_wave(&mut self) {
        if !self.hive.as_ref().unwrap().assault_schedule.is_empty() {
            self.spawn_planned_hatches();
            return;
        }
        self.spawn_legacy_hatch();
        while self.hive.as_ref().is_some_and(|hive| {
            hive.legacy_wave_released
                && hive.spawned < hive.wave.len()
                && self.time >= hive.next_hatch
        }) {
            self.spawn_legacy_hatch();
        }
    }

    fn spawn_legacy_hatch(&mut self) {
        use crate::hive::{Hive, Side};

        let automated = self.solo_opponent() == Some(Side::Hive);
        let hive = self.hive.as_mut().unwrap();
        let Some(hatch) = hive.wave.get(hive.spawned).copied() else {
            return;
        };
        if self.time < hive.next_hatch {
            return;
        }
        let slot = hive.spawned;
        let echo = std::mem::take(&mut hive.cultures.echo);
        hive.spawned += 1;
        // A saved wave from before solo tiers were spaced out used the night as its tier.
        let solo_tier = hive
            .solo_wave_tier
            .unwrap_or_else(|| self.night.clamp(1, Kind::MAX_LEVEL - 2));
        // Bring a few solo attackers closer to the defenses between regular waves.
        let close_hatch = automated && slot.is_multiple_of(6);
        let intervals = if automated {
            // Place the last attacker near the end of the night.
            (hive.wave.len() - 1).max(1)
        } else {
            hive.wave.len()
        };
        let interval = (self.duration - 4.) / intervals as f64;
        if !hive.legacy_wave_released {
            hive.next_hatch = if automated {
                hive.next_hatch + interval
            } else {
                Hive::FIRST_HATCH + hive.spawned as f64 * interval
            };
        }
        let mut count = hive.hatch_size(hatch.kind);

        let kind = hatch.kind;
        let level = kind.difficulty_level();
        let boss = kind == Kind::CrownTarantula || (automated && level == solo_tier + 2);
        // Give the starting defenses time to engage the first night's boss head-on.
        let opening_boss = automated && self.night == 1 && boss;
        let side = hatch.approach.bearing();
        let spread = if opening_boss {
            0.32
        } else if automated {
            1.2
        } else {
            0.48
        };
        let bearing = side.rotate(Vec2::from_angle((self.rand() - 0.5) * spread));
        let later_wave = automated && self.night >= 4;
        if later_wave && count > 1 {
            let spread = count / 4;
            count = count - spread + (self.rand() * (2 * spread + 1) as f32) as usize;
        }
        let inner_hatch = later_wave && self.night >= 6 && count > 1 && slot % 3 == 2;
        if count > 1 {
            self.spawn_hive_group(kind, count, side, bearing, inner_hatch, !close_hatch);
            return;
        }
        for copy in 0..=u8::from(echo) {
            let angle = f32::from(copy) * 0.12;
            let bearing = bearing.rotate(Vec2::from_angle(angle));
            // Most ordinary hatches can use the entire clearing between closer attacks.
            if (!automated || (!close_hatch && !boss && kind != Kind::RhinoBeetle))
                && self.try_spawn_in_clearing(kind, boss, side, angle, 0.)
            {
                continue;
            }
            if (inner_hatch
                || (kind.burrows() && !opening_boss)
                || (close_hatch && !boss && kind != Kind::RhinoBeetle))
                && self.try_spawn_from_approach(kind, boss, side, bearing, inner_hatch)
            {
                continue;
            }
            if automated && kind == Kind::RhinoBeetle && copy == 0 {
                self.spawn_escorted_bastion(boss, bearing);
            } else {
                self.spawn_from(kind, boss, bearing);
            }
        }
    }

    fn spawn_planned_hatches(&mut self) {
        loop {
            let hive = self.hive.as_mut().unwrap();
            let slot = hive.spawned;
            if self.time < hive.next_hatch {
                return;
            }
            let Some((&hatch, &planned)) = hive.wave.get(slot).zip(hive.assault_schedule.get(slot))
            else {
                return;
            };
            let bonus = hive.planned_hatch_bonus(hatch, planned);
            let echo = std::mem::take(&mut hive.cultures.echo);
            let count = hive.hatch_size(hatch.kind);
            hive.spawned += 1;
            if let Some(next) = hive.assault_schedule.get(hive.spawned) {
                hive.next_hatch = next.time;
            }

            let first_enemy = self.enemies.len();
            let kind = hatch.kind;
            let boss = kind == Kind::CrownTarantula;
            let side = hatch.approach.bearing();
            for copy in 0..=u8::from(echo) {
                let angle = planned.angle + (self.rand() - 0.5) * 0.08 + f32::from(copy) * 0.07;
                if count > 1 {
                    self.spawn_hatch_pack(kind, count, side, angle, planned.depth);
                    continue;
                }
                let bearing = side.rotate(Vec2::from_angle(angle));
                if self.try_spawn_in_clearing(kind, boss, side, angle, planned.depth) {
                    continue;
                }
                if !kind.burrows()
                    || !self.try_spawn_from_approach(kind, boss, side, bearing, false)
                {
                    let radius = self.hatch_radius(kind) - planned.depth;
                    self.spawn_from_radius(kind, boss, bearing, radius);
                }
            }
            for enemy in &mut self.enemies[first_enemy..] {
                enemy.assault_bonus = bonus;
                enemy.ability_state.group = Some((planned.phase, hatch.approach));
            }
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
            let inner_hatch = self.night >= 3 && emergence % 2 == 1;
            if !inner_hatch
                || !self.try_spawn_from_approach(
                    kind,
                    false,
                    WallTile::at_position(bearing).outward(),
                    bearing,
                    true,
                )
            {
                self.spawn_near(kind, bearing);
            }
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
        let arc = pack.div_ceil(2);
        for i in 0..pack {
            let kind = self.wave_kind(surge);
            if let Some(angle) = pack_angle.filter(|_| i < arc) {
                let offset = (i as f32 - (arc - 1) as f32 * 0.5) * 0.16;
                let bearing = Vec2::from_angle(angle + offset + (self.rand() - 0.5) * 0.10);
                self.spawn_from(kind, false, bearing);
            } else {
                self.spawn(kind, false);
            }
        }
    }

    fn wave_kind(&mut self, surge: f32) -> Kind {
        let weights = Kind::HIVE.map(|kind| {
            let level = kind.difficulty_level();
            // Common types stay abundant, while higher levels gain weight late in the night.
            let weight = (0.83 + 0.11 * surge).powi(level as i32 - 1);
            match (kind, level.saturating_sub(self.night)) {
                (Kind::RootGrub, _) => 0.,
                (_, 0) => weight,
                (_, 1) => weight * (0.04 + 0.52 * surge),
                _ => 0.,
            }
        });
        let mut roll = self.rand() * weights.iter().sum::<f32>();
        for (kind, weight) in Kind::HIVE.into_iter().zip(weights) {
            if weight > 0. && roll <= weight {
                return kind;
            }
            roll -= weight;
        }
        Kind::WoodAnt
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
        let mut roster: Vec<_> = Kind::HIVE
            .into_iter()
            .filter(|kind| {
                kind.hatch_count() == 1
                    && (top_level - 1..=top_level).contains(&kind.difficulty_level())
            })
            .collect();
        let pair_chance = 0.28 + 0.08 * self.night.saturating_sub(2).min(4) as f32;
        let pair = self.night > 1 && self.rand() < pair_chance;
        let angle = self.spawn_angle();
        let bearing = Vec2::from_angle(angle);
        let hatches: Vec<_> = (0..roster.len().min(1 + usize::from(pair)))
            .map(|_| {
                let kind = roster.swap_remove((self.rand() * roster.len() as f32) as usize);
                (kind, self.hatch_radius(kind))
            })
            .collect();
        if let &[(first, radius), (second, _)] = hatches.as_slice() {
            let size = first.size(true).max(second.size(true));
            let pair_pos = self
                .outer_hatch_sites(bearing, radius, size)
                .find(|&pos| self.hatch_is_clear(-pos, size));
            if let Some(pos) = pair_pos {
                self.spawn_enemy(first, true, pos, EnemyState::Emerging(0.));
                self.spawn_enemy(second, true, -pos, EnemyState::Emerging(0.));
                return;
            }
        }
        for ((kind, radius), direction) in hatches.into_iter().zip([bearing, -bearing]) {
            let pos = self
                .outer_hatch_sites(direction, radius, kind.size(true))
                .next();
            if let Some(pos) = pos {
                self.spawn_enemy(kind, true, pos, EnemyState::Emerging(0.));
            }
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
        let radius = self.hatch_radius(kind);
        self.spawn_from_radius(kind, boss, bearing, radius);
    }

    fn spawn_from_radius(&mut self, kind: Kind, boss: bool, bearing: Vec2, radius: f32) {
        let pos = self
            .outer_hatch_sites(bearing, radius, kind.size(boss))
            .next();
        if let Some(pos) = pos {
            self.spawn_enemy(kind, boss, pos, EnemyState::Emerging(0.));
        }
    }

    fn hatch_radius(&mut self, kind: Kind) -> f32 {
        kind.emergence_edge(OPEN_HATCH_RADIUS - 35. - self.rand() * 24.)
    }

    fn spawn_hive_group(
        &mut self,
        kind: Kind,
        count: usize,
        side: Vec2,
        bearing: Vec2,
        inner_hatch: bool,
        spread_group: bool,
    ) {
        let mut rng = fastrand::Rng::with_seed(self.random);
        let formation = rng.u8(..3);
        let arc = formation == 0;
        let clusters = if count >= 6 && formation == 2 {
            count.div_ceil(6).clamp(2, 3)
        } else {
            1
        };
        let heading = bearing.dot(side.perp()).atan2(bearing.dot(side));
        // Spread close hatches out to reduce losses to area fire at the defenses.
        let spacing = kind.spec().size
            * if inner_hatch {
                0.8 / crate::hive::BROOD_SIZE_SCALE
            } else {
                0.8
            };
        let inner = self.inner_hatch_edges();
        let perimeter = kind.emergence_edge(OPEN_HATCH_RADIUS - 45.);
        let radius = if inner_hatch { *inner.end() } else { perimeter };
        for cluster in 0..clusters {
            let members = count / clusters + usize::from(cluster < count % clusters);
            let columns = members.min(if arc { 8 } else { 4 });
            let ranks = members.div_ceil(columns);
            let anchor =
                heading.clamp(-0.25, 0.25) + (cluster as f32 - (clusters - 1) as f32 * 0.5) * 0.36;
            let angular_spacing = (spacing / radius * 1.35).min(0.60 / columns as f32);
            let rank_spacing = if inner_hatch {
                spacing.min((radius - inner.start()) / ranks as f32)
            } else {
                spacing
            };
            for member in 0..members {
                let rank = member / columns;
                let width = (members - rank * columns).min(columns);
                let lane = (member % columns) as f32 - (width - 1) as f32 * 0.5;
                let lane = lane + (rng.f32() - 0.5) * 0.35;
                let mut depth = (rank as f32 + rng.f32() * 0.55) * rank_spacing;
                if arc {
                    depth += lane * lane * rank_spacing * 0.12;
                }
                let angle = (anchor + lane * angular_spacing).clamp(-0.75, 0.75);
                let bearing = side.rotate(Vec2::from_angle(angle));
                let local = bearing / bearing.abs().max_element();
                let close = local * (radius - depth).max(*inner.start());
                let size = kind.size(false);
                if spread_group
                    && !inner_hatch
                    && self.try_spawn_in_clearing(kind, false, side, angle, depth)
                {
                    continue;
                }
                let pos = if inner_hatch && self.hatch_is_clear(close, size) {
                    Some(close)
                } else {
                    self.outer_hatch_sites(bearing, perimeter - depth, size)
                        .next()
                };
                if let Some(pos) = pos {
                    self.spawn_enemy(kind, false, pos, EnemyState::Emerging(0.));
                }
            }
        }
    }

    fn outer_hatch_sites(
        &self,
        bearing: Vec2,
        radius: f32,
        size: f32,
    ) -> impl Iterator<Item = Vec2> + '_ {
        let limit = OPEN_HATCH_RADIUS - size * 0.23;
        let bank = if self.moat { MOAT_OUTER } else { FENCE } + 22.;
        let angles = [
            0., -0.10, 0.10, -0.20, 0.20, -0.34, 0.34, -0.54, 0.54, -0.76, 0.76,
        ];
        // Try the requested bearing first. A blocked bank can push the hatch onto
        // a nearby shoulder of the same approach.
        angles
            .into_iter()
            .flat_map(move |angle| {
                let direction = bearing.rotate(Vec2::from_angle(angle));
                [radius.clamp(bank, limit), limit, limit - 32., limit - 64.]
                    .into_iter()
                    .map(move |distance| direction * distance)
            })
            .filter(move |&pos| pos.abs().max_element() >= bank && self.hatch_is_clear(pos, size))
    }

    fn hatch_is_clear(&self, pos: Vec2, size: f32) -> bool {
        let opening = pos + pos.normalize_or_zero() * size * 0.23;
        opening.length_squared() <= (OPEN_HATCH_RADIUS + 0.01).powi(2)
            && self.hatch_ground_is_clear(pos, opening, size)
    }

    fn hatch_ground_is_clear(&self, pos: Vec2, opening: Vec2, size: f32) -> bool {
        let dry = !self.moat
            || opening.abs().max_element() < MOAT_INNER
            || pos.abs().max_element() > MOAT_OUTER;
        dry && [pos, opening].into_iter().all(|point| {
            scenery::hatch_terrain_clear(point, size * 0.65 + 6.)
                && ground_exit_clear(self.hidden_scenery, &self.traps, point, size)
        })
    }

    fn try_spawn_in_clearing(
        &mut self,
        kind: Kind,
        boss: bool,
        side: Vec2,
        angle: f32,
        rank_depth: f32,
    ) -> bool {
        if let Some(pos) =
            self.clearing_hatch_site(kind, boss, side, angle, rank_depth, &[Vec2::ZERO])
        {
            self.spawn_enemy(kind, boss, pos, EnemyState::Emerging(0.));
            true
        } else {
            false
        }
    }

    fn spawn_hatch_pack(
        &mut self,
        kind: Kind,
        count: usize,
        side: Vec2,
        angle: f32,
        rank_depth: f32,
    ) {
        let size = kind.size(false);
        let rotation = self.spawn_angle();
        let mut offsets = vec![Vec2::ZERO];
        for member in 0..count - 1 {
            let direction = rotation
                + (member as f32 + (self.rand() - 0.5) * 0.2) * std::f32::consts::TAU
                    / (count - 1) as f32;
            offsets.push(Vec2::from_angle(direction) * size * (1.45 + self.rand() * 0.3));
        }
        // Find room for the entire hatch before placing any of its members.
        let center = self
            .clearing_hatch_site(kind, false, side, angle, rank_depth, &offsets)
            .or_else(|| {
                let bearing = side.rotate(Vec2::from_angle(angle));
                let radius = self.hatch_radius(kind) - rank_depth - size * 2.;
                self.outer_hatch_sites(bearing, radius, size)
                    .find(|&center| {
                        offsets.iter().all(|&offset| {
                            let pos = center + offset;
                            WallTile::at_position(pos).outward() == side
                                && self.hatch_is_clear(pos, size)
                        })
                    })
            });
        if let Some(center) = center {
            for offset in offsets {
                self.spawn_enemy(kind, false, center + offset, EnemyState::Emerging(0.));
            }
        }
    }

    fn clearing_hatch_site(
        &mut self,
        kind: Kind,
        boss: bool,
        side: Vec2,
        angle: f32,
        rank_depth: f32,
        offsets: &[Vec2],
    ) -> Option<Vec2> {
        let size = kind.size(boss);
        let pack_radius = offsets
            .iter()
            .map(|offset| offset.length())
            .fold(0., f32::max);
        let inner = *self.inner_hatch_edges().start() + size * 0.21;
        let mut best = None;
        let mut best_gap = f32::NEG_INFINITY;
        for attempt in 0..32 {
            // Sample by area across the whole sector. Formation lanes and ranks
            // bias the roll, with the last attempts free to use all of the sand.
            let bias = if attempt < 20 { 1. } else { 0. };
            let depth = (inner * inner + (FIELD * FIELD - inner * inner) * self.rand()).sqrt()
                - rank_depth * bias;
            let across = depth * (self.rand() * 2. - 1. + angle.tan() * 0.6 * bias);
            if depth < inner || across.abs() >= depth {
                continue;
            }
            let pos = side * depth + side.perp() * across;
            if !offsets.iter().all(|&offset| {
                let member = pos + offset;
                WallTile::at_position(member).outward() == side
                    && self.clearing_hatch_is_clear(member, size)
                    && (kind.flies()
                        || self.navigation.can_approach_fort(
                            member,
                            size * 0.21,
                            self.hidden_scenery,
                        ))
            }) {
                continue;
            }

            let opening = pos + pos.normalize_or_zero() * size * 0.23;
            // Prefer a fresh patch of sand over the current emergence holes and
            // the dirt marks left behind by earlier arrivals.
            let gap = self
                .enemies
                .iter()
                .filter(|enemy| matches!(enemy.state, EnemyState::Emerging(_)))
                .map(|enemy| (enemy.emergence_pos(), enemy.size()))
                .chain(
                    self.effects
                        .iter()
                        .filter(|fx| matches!(fx.kind, FxKind::DisturbedGround))
                        .map(|fx| (fx.pos, fx.size)),
                )
                .map(|(other, other_size)| opening.distance(other) - (size + other_size) * 0.23)
                .fold(f32::INFINITY, f32::min);
            if gap > best_gap {
                best = Some(pos);
                best_gap = gap;
            }
            if gap >= 86. + pack_radius {
                break;
            }
        }
        best
    }

    fn clearing_hatch_is_clear(&self, pos: Vec2, size: f32) -> bool {
        let opening = pos + pos.normalize_or_zero() * size * 0.23;
        let clearance = size * 0.21;
        pos.abs().max_element() >= *self.inner_hatch_edges().start()
            && scenery::clearing_distance(opening) <= FIELD
            && self.hatch_ground_is_clear(pos, opening, size)
            && [pos, opening].into_iter().all(|point| {
                self.traps
                    .iter()
                    .filter(|trap| !trap.kind.is_barrier())
                    .all(|trap| {
                        point.distance_squared(trap.pos)
                            > (trap.kind.footprint() + clearance).powi(2)
                    })
                    && self
                        .mounts
                        .iter()
                        .filter(|mount| mount.in_field() && mount.gun.is_some())
                        .all(|mount| {
                            point.distance_squared(mount.pos)
                                > (FIELD_EMPLACEMENT_RADIUS + clearance).powi(2)
                        })
            })
    }

    pub(crate) fn restore_hatch_sites(&mut self) {
        for index in 0..self.enemies.len() {
            let enemy = &self.enemies[index];
            if !matches!(enemy.state, EnemyState::Emerging(_))
                || self.hatch_is_clear(enemy.pos, enemy.size())
                || self.clearing_hatch_is_clear(enemy.pos, enemy.size())
            {
                continue;
            }
            let pos = self
                .outer_hatch_sites(
                    enemy.pos.normalize_or(Vec2::Y),
                    enemy.pos.length(),
                    enemy.size(),
                )
                .next();
            if let Some(pos) = pos {
                let enemy = &mut self.enemies[index];
                enemy.pos = pos;
                enemy.facing = -pos.normalize();
                enemy.approach = WallTile::at_position(pos).outward();
            }
        }
    }

    pub(crate) fn restore_legacy_brood_scale(&mut self) {
        for fx in &mut self.effects {
            if matches!(fx.kind, FxKind::DisturbedGround) {
                fx.size *= crate::hive::BROOD_SIZE_SCALE;
            }
        }
        for enemy in &mut self.enemies {
            let edge = match enemy.state {
                EnemyState::Attack {
                    barrier: Barrier::Wall,
                    ..
                } => FORT,
                EnemyState::Attack {
                    barrier: Barrier::Fence,
                    ..
                } => FENCE,
                _ => continue,
            };
            // Melee attackers saved at their old reach need to walk up to the structure again.
            if enemy.pos.abs().max_element() > edge + enemy.stand_off() + 0.1 {
                enemy.state = EnemyState::Advance;
            }
        }
    }

    fn inner_hatch_edges(&self) -> RangeInclusive<f32> {
        let inner = if self.fence.has_standing_panels() {
            FENCE + 24.
        } else {
            FORT + 62.
        };
        inner..=(inner + 68.).min(MOAT_INNER - 30.)
    }

    fn try_spawn_from_approach(
        &mut self,
        kind: Kind,
        boss: bool,
        side: Vec2,
        bearing: Vec2,
        inner_hatch: bool,
    ) -> bool {
        let alternatives = [-0.55, -0.35, -0.15, 0., 0.15, 0.35, 0.55]
            .map(|angle| side.rotate(Vec2::from_angle(angle)));
        let edges = if inner_hatch {
            self.inner_hatch_edges()
        } else {
            self.near_hatch_edges()
        };
        self.try_spawn_on_ring(
            kind,
            boss,
            std::iter::once(bearing).chain(alternatives),
            edges,
        )
    }

    fn near_hatch_edges(&self) -> RangeInclusive<f32> {
        if self.moat {
            (MOAT_OUTER + 28.)..=(MOAT_OUTER + 60.)
        } else {
            (FENCE + 99.)..=(FENCE + 181.)
        }
    }

    fn spawn_near(&mut self, kind: Kind, bearing: Vec2) -> bool {
        // Test the requested bearing first, then sample the rest of the dry ring.
        let alternate = Vec2::from_angle(2.4);
        let bearings =
            std::iter::successors(Some(bearing), |bearing| Some(bearing.rotate(alternate)))
                .take(24);
        self.try_spawn_on_ring(kind, false, bearings, self.near_hatch_edges())
    }

    fn try_spawn_on_ring(
        &mut self,
        kind: Kind,
        boss: bool,
        bearings: impl IntoIterator<Item = Vec2>,
        edges: RangeInclusive<f32>,
    ) -> bool {
        let edge = kind.emergence_edge(edges.start() + self.rand() * (edges.end() - edges.start()));
        let size = kind.size(boss);
        let limit = if kind.flies() {
            OPEN_HATCH_RADIUS - size * 0.23
        } else {
            CLOSE_HATCH_RADIUS
        };
        for bearing in bearings {
            let pos = (bearing * (edge / bearing.abs().max_element())).clamp_length_max(limit);
            if pos.abs().max_element() >= *edges.start() && self.hatch_is_clear(pos, size) {
                self.spawn_enemy(kind, boss, pos, EnemyState::Emerging(0.));
                return true;
            }
        }
        false
    }

    fn spawn_enemy(&mut self, kind: Kind, boss: bool, pos: Vec2, state: EnemyState) {
        use crate::hive::Side;

        self.night_history.enemy_spawned(kind);
        let id = self.id();
        let automated = self.solo_opponent() == Some(Side::Hive);
        let hive = self.hive.as_ref().filter(|_| !automated);
        let mutation = hive.map_or(1, |hive| hive.mutation_level(kind));
        let adaptations = hive.map_or_else(Default::default, |hive| hive.adaptations());
        let solo_stats = automated.then(|| kind.solo_stats(boss, self.night));
        let health = solo_stats.map_or_else(
            || kind.starting_health(boss, mutation, adaptations),
            |stats| stats.health,
        );
        let stride = if matches!(state, EnemyState::Emerging(_)) {
            0.
        } else {
            self.rand()
        };
        let enemy = Enemy {
            id,
            spawn_night: self.night,
            solo_damage: solo_stats.map(|stats| stats.damage),
            pos,
            facing: -pos.normalize_or(Vec2::Y),
            approach: WallTile::at_position(pos).outward(),
            detour: None,
            barrier_detour: None,
            life: health,
            max_life: health,
            kind,
            mutation,
            adaptations,
            assault_bonus: Default::default(),
            ability_state: Default::default(),
            haste: false,
            shielded: false,
            empowered: false,
            split_released: false,
            boss,
            stride,
            damage_flash: 0.,
            slow: 0.,
            burn: 0.,
            fence_contact_time: 0.,
            confusion: None,
            death_origin: DeathOrigin::default(),
            state,
        };
        if matches!(state, EnemyState::Emerging(_)) {
            self.sounds.push(Sound::BroodEmerge {
                pos: enemy.emergence_pos(),
                size: enemy.size(),
            });
        }
        self.enemies.push(enemy);
    }

    fn move_enemies(&mut self, dt: f32) {
        if self
            .navigation
            .ground
            .as_ref()
            .is_some_and(|nav| nav.hidden != self.hidden_scenery)
        {
            self.navigation.ground = None;
            for enemy in &mut self.enemies {
                enemy.detour = None;
            }
        }
        if self
            .navigation
            .barriers
            .as_ref()
            .is_some_and(|nav| nav.hidden != self.hidden_scenery)
        {
            self.navigation.barriers = None;
            for enemy in &mut self.enemies {
                enemy.barrier_detour = None;
            }
        }
        let detour_barriers = self.traps.iter().any(|trap| trap.barrier_angle.is_some())
            && self
                .hive
                .as_ref()
                .is_none_or(|hive| hive.barrier_tactic == crate::hive::BarrierTactic::Detour);
        let mut barrier_destroyed = false;
        let mut wall_hits = Vec::new();
        let mut tower_positions = [None; WallTile::COUNT];
        for tower in self.active_watchtowers() {
            let tile = tower.tile;
            tower_positions[tile.index()] = Some(WallEquipment::Watchtower.position(tile));
        }
        let mut fence_hits = Vec::new();
        let fence_standing = self.fence.has_standing_panels();
        let breaches: Vec<_> = WallTile::all()
            .filter(|&tile| self.wall_section(tile).open())
            .collect();
        let yards = [false, true].map(|avoid_camp_props| {
            self.enemies
                .iter()
                .any(|enemy| {
                    matches!(enemy.state, EnemyState::Assault { .. })
                        && !enemy.kind.flies()
                        && enemy.avoids_camp_props() == avoid_camp_props
                })
                .then(|| self.fort_yard(avoid_camp_props))
        });
        let mut effects = Vec::new();
        let mut splits = Vec::new();
        let mut passages = Vec::new();
        let clouds: Vec<_> = self
            .effects
            .iter()
            .filter(|fx| matches!(fx.kind, FxKind::SporeCloud))
            .map(|fx| (fx.pos, fx.size))
            .collect();
        let speakers: Vec<_> = self.speakers().filter(|speaker| speaker.active).collect();
        let escorts = self.escorts();
        let mut guarding = vec![false; self.enemies.len()];
        for escort in escorts.iter().flatten() {
            guarding[escort.leader] = true;
        }
        brood_abilities::expire_etches(&mut self.etches, self.total_time);
        let flying = self.enemies.iter().any(|enemy| enemy.kind.flies());
        let rally = self.solo_opponent() != Some(crate::hive::Side::Hive)
            && self
                .hive
                .as_ref()
                .is_some_and(|hive| hive.rally_until > self.time);
        let auras: Vec<_> = self
            .enemies
            .iter()
            .filter_map(|enemy| {
                let radius = enemy.aura_radius()?;
                enemy.available().then_some((
                    enemy.id,
                    enemy.pos,
                    enemy.kind.ability(),
                    enemy.boss,
                    radius,
                ))
            })
            .collect();
        for (index, enemy) in self.enemies.iter_mut().enumerate() {
            let escort = escorts[index];
            if let Some((_, age)) = &mut enemy.ability_state.hatch {
                *age += dt;
                if *age >= BroodAbilityState::HATCH_TIME {
                    enemy.ability_state.hatch = None;
                }
            }
            if enemy.kind == Kind::RhinoBeetle {
                enemy.update_shell(guarding[index], dt);
            }
            enemy.haste = rally;
            enemy.ability_state.pact_left = (enemy.ability_state.pact_left - dt).max(0.);
            enemy.ability_state.rush_left = (enemy.ability_state.rush_left - dt).max(0.);
            enemy.shielded = clouds
                .iter()
                .any(|&(center, radius)| enemy.pos.distance_squared(center) <= radius * radius);
            enemy.empowered = false;
            for &(id, center, ability, boss, radius) in &auras {
                if id != enemy.id && enemy.pos.distance_squared(center) <= radius * radius {
                    enemy.haste |= boss || matches!(ability, Trait::Rally | Trait::Queen);
                    enemy.shielded |= ability == Trait::Queen;
                    enemy.empowered |= ability == Trait::Queen;
                }
            }
            enemy.damage_flash = (enemy.damage_flash - dt).max(0.0);
            enemy.slow = (enemy.slow - dt).max(0.);
            if enemy.burn > 0. && enemy.available() {
                let burn_time = dt.min(enemy.burn);
                enemy.burn = (enemy.burn - dt).max(0.);
                let damage = FIRE_TRAP_DAMAGE_PER_SECOND
                    * burn_time
                    * enemy.kind.damage_multiplier(DamageKind::Fire, enemy.boss);
                if self
                    .night_history
                    .hit_enemy(enemy, damage, WeaponSource::Trap(TrapKind::Fire))
                {
                    self.kills += 1;
                    self.night_kills += 1;
                    continue;
                }
            }
            let previous_stride = enemy.stride;
            if enemy.update_confusion(&speakers, self.total_time, dt) {
                let speed = enemy.movement_speed(self.moat)
                    * strongest_beam(&self.searchlights, enemy.pos)
                        .map_or(1., |clarity| clarity.speed_multiplier());
                enemy.wander(speed, dt, self.hidden_scenery, &self.fence, &self.traps);
                if enemy.stride < previous_stride {
                    self.sounds.push(enemy.movement_sound(self.moat));
                }
                continue;
            }
            if enemy.kind.flies() && enemy.available() {
                if enemy.kind.has_special_ability(Trait::Dust) {
                    enemy.dim_searchlight(&mut self.searchlights, dt, &mut effects);
                }
                if !enemy.deploy_passenger(dt)
                    && enemy.fly_to_garrison(
                        &mut self.guards,
                        dt,
                        &mut self.night_history,
                        &mut effects,
                    )
                {
                    self.phase = Phase::Lost;
                }
                if enemy.stride < previous_stride {
                    self.sounds.push(enemy.movement_sound(self.moat));
                }
                continue;
            }
            let spec = enemy.kind.spec();
            let radial = enemy.pos.abs().max_element();
            let outside_fence = fence_standing && radial >= FENCE;
            let fence_panel = outside_fence
                .then(|| FencePanel::toward_center(enemy.pos))
                .filter(|&panel| self.fence.panel_integrity(panel) > 0.);
            let blocking_fence = fence_panel.filter(|_| !enemy.oversteps_barriers());
            if self.phase == Phase::Night
                && !outside_fence
                && !(enemy.kind.burrows() && self.moat && radial >= MOAT_INNER)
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
            let was_leaping = matches!(enemy.state, EnemyState::Leap(_));
            match enemy.state {
                EnemyState::Emerging(time) => {
                    let liftoff = EMERGE_TIME * FLIGHT_LIFTOFF;
                    if enemy.kind.flies() && time < liftoff && time + dt >= liftoff {
                        self.sounds.push(enemy.movement_sound(self.moat));
                    }
                    if time + dt >= EMERGE_TIME {
                        enemy.state = if radial < FORT && !enemy.kind.flies() {
                            EnemyState::Assault {
                                tile: WallTile::at_position(enemy.pos),
                                attack: None,
                            }
                        } else {
                            EnemyState::Advance
                        };
                        let size = enemy.size();
                        let opening = enemy.emergence_pos();
                        if moat_clearance(self.moat, opening).is_none() {
                            effects.push((
                                FxKind::DisturbedGround,
                                opening,
                                enemy.facing,
                                EMERGENCE_GROUND_SETTLE,
                                size,
                            ));
                        }
                    } else {
                        enemy.state = EnemyState::Emerging(time + dt);
                    }
                }
                EnemyState::Burrowing(mut burrow) => {
                    let previous = burrow.progress;
                    burrow.progress = (previous + dt / EnemyBurrow::DURATION).min(1.);
                    if previous < EnemyBurrow::DIVE_END && burrow.progress >= EnemyBurrow::DIVE_END
                    {
                        effects.push((
                            FxKind::DisturbedGround,
                            enemy.burrow_entry(),
                            enemy.facing,
                            EMERGENCE_GROUND_SETTLE,
                            enemy.size(),
                        ));
                    }
                    if burrow.progress >= 1. {
                        enemy.pos = burrow.landing;
                        enemy.facing = -enemy.pos.normalize();
                        enemy.approach = WallTile::at_position(enemy.pos).outward();
                        enemy.stride = 0.;
                        let time = if enemy.kind == Kind::SlateCentipede {
                            EMERGE_TIME * EnemyBurrow::EXIT_PREVIEW
                        } else {
                            0.
                        };
                        enemy.state = EnemyState::Emerging(time);
                        self.sounds.push(Sound::BroodEmerge {
                            pos: enemy.emergence_pos(),
                            size: enemy.size(),
                        });
                    } else {
                        enemy.state = EnemyState::Burrowing(burrow);
                    }
                }
                EnemyState::Leap(mut leap) => {
                    let previous = leap.progress;
                    leap.progress = (previous + dt / EnemyLeap::DURATION).min(1.);
                    enemy.pos = leap.start.lerp(leap.landing, leap.air_progress());
                    if previous < EnemyLeap::LANDING && leap.progress >= EnemyLeap::LANDING {
                        effects.push((FxKind::Dirt, enemy.pos, enemy.facing, 0.46, 94.));
                        self.sounds.push(enemy.movement_sound(self.moat));
                    }
                    if leap.progress >= 1. {
                        enemy.stride = 0.;
                        enemy.state = EnemyState::Advance;
                    } else {
                        enemy.state = EnemyState::Leap(leap);
                    }
                }
                EnemyState::Advance => {
                    if enemy.kind.burrows() {
                        let reach = enemy.stand_off();
                        let wall_exit = [FORT + reach + 16., FENCE - 25.];
                        let tunnels_under_fence = enemy.kind.ability() == Trait::Burrow;
                        let exits =
                            if self.moat && (MOAT_OUTER..=MOAT_OUTER + 30.).contains(&radial) {
                                let stop_at_fence = fence_standing
                                    && (!tunnels_under_fence
                                        || self.night <= 2
                                        || enemy.id.is_multiple_of(3));
                                Some(if stop_at_fence {
                                    [FENCE + reach + 12., MOAT_INNER - 30.]
                                } else {
                                    wall_exit
                                })
                            } else if tunnels_under_fence
                                && fence_panel.is_some()
                                && radial <= FENCE + reach.max(31.) + 4.
                            {
                                Some(wall_exit)
                            } else {
                                None
                            };
                        if let Some(edges) = exits
                            && enemy.try_burrow(edges, self.hidden_scenery, &self.traps)
                        {
                            if enemy.kind.has_special_ability(Trait::Passage)
                                && !enemy.ability_state.used
                                && let EnemyState::Burrowing(burrow) = enemy.state
                            {
                                passages.push((index, burrow));
                            }
                            self.sounds.push(Sound::BroodEmerge {
                                pos: enemy.burrow_entry(),
                                size: enemy.size(),
                            });
                            continue;
                        }
                    }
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
                    let edge = if blocking_fence.is_some() {
                        FENCE
                    } else {
                        FORT
                    };
                    let contact = if outside_fence && blocking_fence.is_none() {
                        FENCE - 1.
                    } else {
                        edge + enemy.stand_off()
                    };
                    if radial <= contact + 0.1 {
                        let tile = WallTile::at_position(enemy.pos);
                        enemy.approach = tile.outward();
                        let limit = Vec2::splat(edge);
                        let surface = if blocking_fence.is_some() {
                            FencePanel::contact(enemy.pos)
                        } else {
                            enemy.pos.clamp(-limit, limit)
                        };
                        enemy.facing = (surface - enemy.pos)
                            .try_normalize()
                            .unwrap_or(-enemy.approach);
                        if blocking_fence.is_some()
                            || self.wall_sections[tile.index()].integrity > 0.
                        {
                            enemy.state = EnemyState::Attack {
                                time: 0.,
                                landed: false,
                                barrier: if blocking_fence.is_some() {
                                    Barrier::Fence
                                } else {
                                    Barrier::Wall
                                },
                            };
                        }
                    } else {
                        let speed = speed.min((radial - edge - 0.1) / dt);
                        let (target, speed) = if let Some(escort) = escort {
                            let catch_up = (enemy.pos.distance(escort.target) - 16.).max(0.) * 2.;
                            let target = escort.target
                                * (contact / escort.target.abs().max_element()).max(1.);
                            (target, speed.min(escort.pace + catch_up))
                        } else {
                            (
                                enemy.advance_target(contact, radial, self.total_time),
                                speed,
                            )
                        };
                        let clearance = enemy.size() * 0.21;
                        let mut step = enemy_navigation::Navigation::advance_step(
                            &mut self.navigation.ground,
                            self.hidden_scenery,
                            &mut enemy.detour,
                            enemy.pos,
                            target,
                            speed * dt,
                            clearance,
                        );
                        if detour_barriers {
                            step = enemy.detour_step(
                                &mut self.navigation,
                                &self.traps,
                                self.hidden_scenery,
                                target,
                                step,
                                speed * dt,
                            );
                        }
                        if outside_fence
                            && !enemy.oversteps_barriers()
                            && self.fence.blocks_entry(enemy.pos, step)
                        {
                            enemy.detour = None;
                            enemy.barrier_detour = None;
                        } else {
                            enemy.walk(step, dt, &self.traps);
                        }
                    }
                }
                EnemyState::Breach { tile, crossing } => {
                    let target = if crossing {
                        enemy.breach_exit(tile)
                    } else {
                        tile.approach() + enemy.breach_offset(tile)
                    };
                    let mut step = scenery::walk_step(
                        self.hidden_scenery,
                        enemy.pos,
                        target,
                        speed * dt,
                        enemy.size() * 0.21,
                    );
                    if detour_barriers {
                        step = enemy.detour_step(
                            &mut self.navigation,
                            &self.traps,
                            self.hidden_scenery,
                            target,
                            step,
                            speed * dt,
                        );
                    }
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
                    if let Some(yard) = &yards[usize::from(enemy.avoids_camp_props())]
                        && let Some(target) = enemy.fight_soldiers(
                            &mut self.guards,
                            yard,
                            dt,
                            speed,
                            &mut self.night_history,
                        )
                    {
                        effects.push(enemy.spit_effect(target, false));
                    }
                }
                EnemyState::Attack {
                    mut time,
                    mut landed,
                    barrier,
                } => {
                    if enemy.oversteps_barriers()
                        && matches!(barrier, Barrier::Fence | Barrier::Stakes(_))
                    {
                        enemy.state = EnemyState::Advance;
                        continue;
                    }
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
                    let coating_barrier =
                        barrier != Barrier::Wall || tower_positions[tile.index()].is_none();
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
                            effects.push(enemy.spit_effect(target, coating_barrier));
                        }
                    }
                    time += dt;
                    if time >= strike && !landed {
                        let surface = match barrier {
                            Barrier::Fence => EtchedBarrier::Fence(fence_panel.unwrap()),
                            Barrier::Wall => EtchedBarrier::Wall(tile),
                            Barrier::Stakes(id) => EtchedBarrier::Field(id),
                        };
                        // An occupied watchtower takes the strike before the wall.
                        let (multiplier, etched) = if coating_barrier {
                            surface.coating(&mut self.etches, enemy, self.total_time)
                        } else {
                            (1., false)
                        };
                        if etched {
                            let target = match barrier {
                                Barrier::Fence => FencePanel::contact(enemy.pos),
                                Barrier::Wall => tile.contact(enemy.pos),
                                Barrier::Stakes(_) => field_barrier.as_ref().unwrap().pos,
                            };
                            effects.push((FxKind::Corrosion, target, enemy.facing, 4., 46.));
                        }
                        let hit = enemy.strike_damage() * multiplier;
                        match barrier {
                            Barrier::Fence => {
                                fence_hits.push((self.night, enemy.kind, fence_panel.unwrap(), hit))
                            }
                            Barrier::Wall => {
                                wall_hits.push((self.night, enemy.kind, tile, enemy.pos, hit))
                            }
                            Barrier::Stakes(_) => {
                                if let Some(trap) = field_barrier {
                                    let before = trap.barrier_health();
                                    let remaining =
                                        (before - hit * FIELD_BARRIER_DAMAGE_MULTIPLIER).max(0.);
                                    trap.barrier_health = Some(remaining);
                                    self.night_history.structure_damage(
                                        self.night,
                                        enemy.kind,
                                        before - remaining,
                                    );
                                    if remaining == 0. {
                                        barrier_destroyed = true;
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
                    if enemy.kind == Kind::BroodSpider
                        && !enemy.split_released
                        && time + dt >= HATCHMOTHER_RELEASE
                    {
                        enemy.split_released = true;
                        splits.push((
                            enemy.pos,
                            enemy.facing,
                            enemy.size(),
                            enemy.ability_state.group,
                        ));
                    }
                    enemy.state = EnemyState::Dead(time + dt);
                }
            }
            if !was_leaping && enemy.stride < previous_stride {
                self.sounds.push(enemy.movement_sound(self.moat));
            }
        }
        if yards.iter().any(Option::is_some) || flying {
            let before = self.guards.len();
            self.guards.retain(Guard::alive);
            self.record_guard_casualties(before);
        }
        self.release_webbed_guards();
        for (index, burrow) in passages {
            self.admit_tunnel_followers(index, burrow);
        }
        self.release_passengers();
        for (kind, pos, facing, life, size) in effects {
            self.effect(kind, pos, facing, life, size);
        }
        for (pos, facing, size, group) in splits {
            let inside_wall = pos.abs().max_element() < FORT;
            let center = pos - facing * size * 0.10;
            for child in 0..HATCHMOTHER_YOUNG {
                let angle = std::f32::consts::TAU * child as f32 / HATCHMOTHER_YOUNG as f32;
                let heading = facing.rotate(Vec2::from_angle(angle));
                let radius = if child.is_multiple_of(2) { 0.19 } else { 0.12 };
                let mut start = center + heading * size * radius;
                if (start.abs().max_element() < FORT) != inside_wall {
                    start = pos;
                }
                let state = if inside_wall {
                    EnemyState::Assault {
                        tile: WallTile::at_position(pos),
                        attack: None,
                    }
                } else {
                    EnemyState::Advance
                };
                self.spawn_enemy(Kind::DustMite, false, start, state);
                let gnawer = self.enemies.last_mut().unwrap();
                gnawer.facing = heading;
                gnawer.ability_state.group = group;
                gnawer.ability_state.hatch = Some((center, 0.));
            }
        }
        // Strikes aimed at a tower in this step are spent on it, including the killing blow.
        let mut tower_damage = [0.; WallTile::COUNT];
        let mut tower_destroyer = [None; WallTile::COUNT];
        let protection = self.material.protection();
        for (night, kind, tile, pos, damage) in wall_hits {
            let index = tile.index();
            let (pos, damage_taken) = if let Some(tower_pos) = tower_positions[index] {
                let tower = self.watchtowers[index].as_ref().unwrap();
                let before =
                    (tower.damage + tower_damage[index] * protection).min(WATCHTOWER_HEALTH);
                tower_damage[index] += damage;
                let after =
                    (tower.damage + tower_damage[index] * protection).min(WATCHTOWER_HEALTH);
                if before < WATCHTOWER_HEALTH && after == WATCHTOWER_HEALTH {
                    tower_destroyer[index] = Some((night, kind));
                }
                (tower_pos, after - before)
            } else {
                (tile.contact(pos), self.hit_wall(tile, pos, damage))
            };
            self.night_history
                .structure_damage(night, kind, damage_taken);
            if damage_taken > 0. {
                self.sounds.push(Sound::WallImpact {
                    pos,
                    material: self.material,
                    acid: kind.spits(),
                });
            }
        }
        for (tile, damage) in WallTile::all().zip(tower_damage) {
            if damage > 0. {
                let casualties = self.hit_watchtower(tile, damage);
                if let Some((night, kind)) = tower_destroyer[tile.index()] {
                    self.night_history.soldier_kills(night, kind, casualties);
                }
            }
        }
        for (night, kind, panel, damage) in fence_hits {
            let (collapsed, damage) = self.fence.hit_panel(panel, damage);
            self.night_history.structure_damage(night, kind, damage);
            if collapsed {
                self.effect(FxKind::Dirt, panel.center(), panel.outward(), 0.55, 55.);
            }
        }
        self.traps
            .retain(|trap| trap.kind.barrier_max_health().is_none() || trap.barrier_health() > 0.);
        if barrier_destroyed {
            self.navigation.barriers = None;
            for enemy in &mut self.enemies {
                enemy.barrier_detour = None;
            }
        }
        let fermenting = self.fermenting();
        self.enemies.retain(|enemy| {
            let EnemyState::Dead(time) = enemy.state else {
                return true;
            };
            if let Some(age) = self.dawn_corpse_age {
                return age < DAWN_CORPSE_FADE_TIME;
            }
            let lifetime = if enemy.death_water_clearance(self.moat).is_some() {
                DROWNING_LIFETIME
            } else {
                enemy.corpse_lifetime()
            };
            time < lifetime || (fermenting && enemy.remains_age().is_some())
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
            if self.night_history.hit_enemy(
                enemy,
                FENCE_SHOCK_DAMAGE * seconds as f32,
                WeaponSource::ElectricFence,
            ) {
                self.kills += 1;
                self.night_kills += 1;
            }
        }
        for pos in sparks {
            self.effect(FxKind::Shock, pos, Vec2::Y, 0.28, 58.);
        }
    }

    fn trigger_trap(&mut self, index: usize, dt: f32) -> bool {
        let kind = self.traps[index].kind;
        let trigger = self.trap_trigger(kind);
        let trap = &mut self.traps[index];
        let pos = trap.pos;
        let in_range = |enemy: &Enemy| {
            enemy.available() && !enemy.kind.flies() && enemy.pos.distance_squared(pos) < 35. * 35.
        };
        if kind == TrapKind::Pit {
            let capacity = trap.charges;
            for enemy in &mut self.enemies {
                if !in_range(enemy) || !trap.catch_in_pit(enemy) {
                    continue;
                }
                enemy.slow = enemy.slow.max(PIT_SLOW_DURATION);
                if self
                    .night_history
                    .hit_enemy(enemy, PIT_DAMAGE, WeaponSource::Trap(kind))
                {
                    self.kills += 1;
                    self.night_kills += 1;
                }
                if trap.charges == 0 {
                    break;
                }
            }
            return trap.charges < capacity;
        }

        trap.cooldown = (trap.cooldown - dt).max(0.);
        let Some(TrapTrigger::AtLeast(minimum)) = trigger else {
            return false;
        };
        if trap.cooldown > 0.
            || !self
                .enemies
                .iter()
                .any(|enemy| in_range(enemy) && enemy.kind.size_class(enemy.boss) >= minimum)
        {
            return false;
        }
        trap.charges -= 1;
        trap.cooldown = kind.rearm_time();
        true
    }

    fn defenses(&mut self, dt: f32) {
        let mine_bonus = self.weapon_damage_bonus(DamageKind::Explosive);
        let mut i = 0;
        while i < self.traps.len() {
            let kind = self.traps[i].kind;
            if kind.is_barrier() || !self.trigger_trap(i, dt) {
                i += 1;
                continue;
            }
            let pos = self.traps[i].pos;
            if self.traps[i].charges == 0 {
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
                            && distance <= MINE_BLAST_RADIUS
                            && self.night_history.hit_enemy(
                                enemy,
                                MINE_DAMAGE
                                    * (1. - 0.5 * distance / MINE_BLAST_RADIUS)
                                    * mine_bonus
                                    * enemy
                                        .kind
                                        .damage_multiplier(DamageKind::Explosive, enemy.boss),
                                WeaponSource::Trap(kind),
                            )
                        {
                            self.kills += 1;
                            self.night_kills += 1;
                        }
                    }
                    self.effect(FxKind::MineBlast, pos, Vec2::Y, 0.68, 175.);
                    self.sounds.push(Sound::Blast { pos });
                }
                TrapKind::Stakes | TrapKind::MetalBarrier | TrapKind::StoneBarrier => {
                    unreachable!("Field barriers take damage during enemy attacks")
                }
                TrapKind::Pit => {
                    self.effect(FxKind::Dirt, pos, Vec2::Y, 0.6, 48.);
                }
                TrapKind::Fire => {
                    self.effect(FxKind::TrapFire, pos, Vec2::Y, FIRE_TRAP_DURATION, 138.);
                }
                TrapKind::Shock => {
                    for enemy in &mut self.enemies {
                        if enemy.available()
                            && !enemy.kind.flies()
                            && enemy.pos.distance_squared(pos) < SHOCK_TRAP_RADIUS.powi(2)
                        {
                            enemy.slow = enemy.slow.max(SHOCK_TRAP_SLOW_DURATION);
                            if self.night_history.hit_enemy(
                                enemy,
                                SHOCK_TRAP_DAMAGE,
                                WeaponSource::Trap(kind),
                            ) {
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
        if self.active_watchtowers().next().is_some() {
            self.watchtower_bonuses().1
        } else {
            0.
        }
    }

    fn scan_horizon(&mut self, dt: f32) {
        for index in 0..self.mounts.len() {
            let mount = &self.mounts[index];
            if mount.gun.is_none() || !self.mount_supported(mount) {
                continue;
            }
            // Stagger the sweeps so neighboring weapons watch different parts of the horizon.
            let sweep_rate = 0.4 + (index % 5) as f32 * 0.035;
            let phase = self.total_time * sweep_rate + index as f32 * 2.4;
            let aim = mount
                .outward
                .rotate(Vec2::from_angle(DAY_SCAN_HALF_ANGLE * phase.sin()));
            self.mounts[index].turn_toward(aim, dt * DAY_SCAN_TURN_SPEED);
        }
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
        if gun == Gun::Flamethrower && self.flame_cone_active(mount.pos) {
            return;
        }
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
        let needs_full_alignment = salvo || matches!(gun, Gun::Cannon | Gun::Turret);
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
        let inside = target.pos.abs().max_element() < FORT;
        let obstruction =
            |battle: &Self, from, to| battle.direct_fire_obstruction(fort, inside, from, to);
        let (mut lead, duration, arc) = self.shot_trajectory(mount.pos, gun, spec.speed, target);
        if obstruction(self, mount.pos, lead).is_some() {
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
        let turn_speed = if gun == Gun::Cannon {
            CANNON_TURN_SPEED
        } else {
            MOUNT_TURN_SPEED
        };
        let aligned = mount.turn_toward(aim, dt * turn_speed)
            || (!needs_full_alignment && mount.aim.dot(aim) > 0.97);
        if !ready || !aligned {
            return;
        }

        let direct = if salvo {
            None
        } else {
            let launch_length = launch.length();
            let (muzzle_distance, muzzle_direction) = match gun {
                Gun::Artillery => (27_f32.min(launch_length * 0.5), aim),
                Gun::Turret => (33_f32.min(launch_length * 0.5), aim),
                // Match the recoiling barrel tip and keep the jet facing forward at point-blank range.
                Gun::Flamethrower => (25_f32.min(displacement.length() * 0.8), mount.aim),
                _ if inside => (33_f32.min(launch_length * 0.5), aim),
                _ => (33., aim),
            };
            let start = mount.pos + muzzle_direction * muzzle_distance;
            if obstruction(self, mount.pos, start).is_some() {
                return;
            }
            let trajectory = if gun == Gun::Turret {
                let end = mount.pos + aim * range;
                let reach = obstruction(self, start, end).unwrap_or_else(|| start.distance(end));
                (start + aim * reach, reach / spec.speed, 0.)
            } else {
                let end = if gun == Gun::Cannon && self.rand() < mount.cannon_range.miss_chance() {
                    let side = if self.rand() < 0.5 { -1. } else { 1. };
                    let miss = aim.perp() * side * (splash.max(36.) + 52.);
                    // Keep the scatter distance when the first miss would cross the fort.
                    if obstruction(self, start, lead + miss).is_some() {
                        lead - miss
                    } else {
                        lead + miss
                    }
                } else {
                    lead
                };
                if obstruction(self, start, end).is_some() {
                    return;
                }
                (end, duration, arc)
            };
            Some((start, trajectory))
        };

        let targets =
            std::iter::once(primary).chain(ranked.into_iter().skip(1).map(|(index, _)| index));
        let first_shot = self.shots.len();
        let damage = mount.weapon_damage(&spec) * self.weapon_damage_bonus(gun.damage_kind());
        let mut fired = 0;
        for index in targets {
            let enemy = &self.enemies[index];
            let id = enemy.id;
            if gun == Gun::Mortar && index != primary {
                let (end, _, _) = self.shot_trajectory(mount.pos, gun, spec.speed, enemy);
                if displacement.angle_to(end - mount.pos).abs() > MORTAR_SALVO_HALF_ANGLE {
                    continue;
                }
            }
            let rounds = if salvo {
                self.salvo_rounds_needed(
                    enemy,
                    &self.shots[first_shot..],
                    gun,
                    damage,
                    spec.penetration,
                )
            } else {
                1
            };
            let air_damage = match gun {
                Gun::HeavyMachineGun if enemy.kind.flies() => 1.8,
                Gun::HeavyMachineGun => 0.55,
                _ => 1.,
            };
            for _ in 0..rounds.min(limit - fired) {
                let (start, (end, duration, arc)) = direct.unwrap_or_else(|| {
                    let start = mount.salvo_tube(gun, fired as usize);
                    let trajectory =
                        self.shot_trajectory(start, gun, spec.speed, &self.enemies[index]);
                    (start, trajectory)
                });
                let shot_id = self.id();
                self.shots.push(Shot {
                    id: shot_id,
                    gun,
                    guard_weapon: None,
                    guard_marine: false,
                    start,
                    end,
                    elapsed: 0.,
                    launch_ammo: None,
                    duration,
                    damage: damage * air_damage,
                    penetration: Some(spec.penetration),
                    splash,
                    target: id,
                    arc,
                });
                if salvo {
                    let direction = Shot::screen_tangent(end - start, arc, 0.).normalize_or(aim);
                    self.effect(
                        FxKind::Muzzle(gun),
                        start,
                        direction,
                        MUZZLE_FLASH_LIFE,
                        18.,
                    );
                }
                fired += 1;
            }
            if fired == limit {
                break;
            }
        }
        let Some(first) = self.shots.get(first_shot) else {
            return;
        };
        let start = first.start;
        if !salvo && gun != Gun::Flamethrower {
            self.effect(FxKind::Muzzle(gun), start, aim, MUZZLE_FLASH_LIFE, 52.);
        }

        match gun {
            Gun::Flamethrower => self.fuel -= fired * price,
            _ => self.ammo -= fired * price,
        }
        // Carry the elapsed part of this tick into the next shot for weapons with per-second controls.
        let carry = if gun.max_firing_speed().is_some()
            || matches!(gun, Gun::Flamethrower | Gun::HeavyMachineGun)
        {
            mount.cooldown
        } else {
            0.
        };
        mount.cooldown = carry + interval;
        mount.recoil = 1.;
        self.sounds.push(Sound::Fire { gun, pos: start });
    }

    fn direct_fire_obstruction(
        &self,
        fort: Option<Aabb2d>,
        inside: bool,
        from: Vec2,
        to: Vec2,
    ) -> Option<f32> {
        if !inside {
            return fort_entry(fort, from, to);
        }
        // A shot into the yard can pass through an open wall section. Wall mounts
        // start on their supporting section and can turn to fire into the yard.
        fort?;
        let (direction, length) = Dir2::new_and_length(to - from).ok()?;
        let reach = self.wall_fire_reach(from, *direction, length, 0.01);
        (reach < length).then_some(reach)
    }

    fn salvo_rounds_needed(
        &self,
        enemy: &Enemy,
        planned: &[Shot],
        gun: Gun,
        damage: f32,
        penetration: f32,
    ) -> u32 {
        let cap = match enemy.kind.size_class(enemy.boss) {
            EnemySize::Large => 3,
            EnemySize::Huge => 5,
            _ => 1,
        };
        let mut incoming = planned.iter().filter_map(|shot| {
            let position = self.predicted_target_position(enemy, shot.duration);
            shot.impact_damage(enemy, position, penetration)
        });
        if cap == 1 {
            return u32::from(incoming.next().is_none());
        }
        let remaining_life = enemy.life - enemy.damage_after_shield(incoming.sum());
        let damage_per_round = enemy.damage_after_shield(
            damage * gun.damage_multiplier_with_penetration(enemy.kind, enemy.boss, penetration),
        );
        (remaining_life / damage_per_round)
            .ceil()
            .clamp(0., cap as f32) as u32
    }

    fn flame_cone_active(&self, mount_pos: Vec2) -> bool {
        // Mounts are spaced far enough apart to identify the source from the nozzle position,
        // including older saves that used a 33-unit muzzle offset before the fort was resized.
        const MAX_MUZZLE_OFFSET: f32 = 33. * FORT_SCALE + 0.01;
        let from_mount =
            |start: Vec2| start.distance_squared(mount_pos) <= MAX_MUZZLE_OFFSET.powi(2);
        self.shots
            .iter()
            .any(|shot| shot.gun == Gun::Flamethrower && from_mount(shot.start))
            || self.effects.iter().any(|fx| {
                matches!(fx.kind, FxKind::FlameImpact { start, .. } if from_mount(start))
                    && fx.age < fx.life
            })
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
        (
            self.predicted_target_position(target, duration),
            duration,
            arc,
        )
    }

    fn predicted_target_position(&self, target: &Enemy, duration: f32) -> Vec2 {
        let pos = target.pos;
        let target_speed = if matches!(target.state, EnemyState::Advance) {
            target.movement_speed(self.moat)
                * self
                    .searchlight_clarity(pos)
                    .map_or(1., |light| light.speed_multiplier())
        } else {
            0.
        };
        let lead = (target_speed * duration).min((pos.abs().max_element() - FORT - 24.).max(0.));
        pos + target.facing * lead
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
                if shot.elapsed >= 0.
                    && let Some(ammo) = shot.launch_ammo.take()
                {
                    if self.ammo < ammo {
                        self.shots.swap_remove(i);
                        continue;
                    }
                    self.ammo -= ammo;
                }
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
        if impacts.is_empty() {
            return;
        }
        let escorts = self.escorts();
        let mut hits = vec![None; self.enemies.len()];
        let mut intercepted = Vec::new();
        for shot in impacts {
            let source = shot
                .guard_weapon
                .map_or(WeaponSource::Mount(shot.gun), |weapon| {
                    WeaponSource::infantry(weapon, shot.guard_marine)
                });
            let penetration = shot.penetration.unwrap_or_else(|| {
                if shot.guard_weapon.is_some() {
                    DamageKind::Explosive.penetration()
                } else if shot.gun == Gun::Artillery {
                    0.84 // Artillery rounds fired before penetration was stored with each shot.
                } else {
                    shot.gun.penetration()
                }
            });
            hits.fill(None);
            intercepted.clear();
            for (index, enemy) in self.enemies.iter().enumerate() {
                if !enemy.available()
                    || (enemy.kind.flies()
                        && shot.guard_weapon.is_none()
                        && !shot.gun.can_hit_air())
                {
                    continue;
                }
                let Some(damage) = shot.impact_damage(enemy, enemy.pos, penetration) else {
                    continue;
                };
                if let Some(escort) = escorts[index]
                    && self.enemies[escort.leader].intercepts(enemy, &shot)
                {
                    intercepted.push(escort.leader);
                } else {
                    hits[index] = Some(damage);
                }
            }
            intercepted.sort_unstable();
            intercepted.dedup();
            for index in intercepted.iter().copied() {
                let bastion = &self.enemies[index];
                hits[index].get_or_insert_with(|| shot.damage_after_armor(bastion, penetration));
                let front = bastion.pos + bastion.facing * 19.;
                self.effect(FxKind::ShellImpact, front, bastion.facing, 0.3, 80.);
            }
            for (enemy, &damage) in self.enemies.iter_mut().zip(&hits) {
                if let Some(damage) = damage
                    && self.night_history.hit_enemy(enemy, damage, source)
                {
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
                self.sounds.push(Sound::Blast { pos: shot.end });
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
                let half_chord =
                    enemy.direct_hit_width(start).powi(2) - offset.perp_dot(direction).powi(2);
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
            let killed =
                self.night_history
                    .hit_enemy(enemy, damage, WeaponSource::Mount(Gun::Turret));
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
        // Keep terrain marks until dawn and in snapshots while bounding
        // the work and snapshot size in long battles.
        if matches!(kind, FxKind::DisturbedGround) {
            let mut marks = self.effects.iter().enumerate().filter_map(|(index, fx)| {
                matches!(fx.kind, FxKind::DisturbedGround).then_some(index)
            });
            if let Some(oldest) = marks.next()
                && marks.count() >= MAX_EMERGENCE_MARKS - 1
            {
                self.effects.remove(oldest);
            }
        }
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
    let damage = enemy.damage_after_shield(damage);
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
        _ if enemy.damage_flash > 0. => DeathOrigin::Hit(enemy.damage_flash),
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
    let anti_air = mount.gun == Some(Gun::HeavyMachineGun);
    let can_hit_air = mount.gun.is_none_or(Gun::can_hit_air);
    let can_target_yard = mount.gun.is_none_or(Gun::can_target_yard);
    let can_target = move |airborne: bool| {
        (!airborne || can_hit_air) && (!anti_air || mount.anti_air_mode.allows(airborne))
    };
    enemies
        .iter()
        .enumerate()
        .filter_map(move |(index, enemy)| {
            let offset = enemy.pos - mount.pos;
            let distance = offset.length_squared();
            let airborne = enemy.kind.flies();
            let inside = enemy.pos.abs().max_element() < FORT;
            let range = if anti_air && !airborne {
                range * 0.65
            } else {
                range
            };
            if !enemy.available()
                || !can_target(airborne)
                || (inside && !can_target_yard)
                || distance > range.powi(2)
                || (!airborne
                    && battle
                        .direct_fire_obstruction(fort, inside, mount.pos, enemy.pos)
                        .is_some())
                || !battle.can_see_with_sight(enemy.pos, sight)
            {
                return None;
            }
            let score = match priority {
                Target::Closest => 0.,
                Target::Weakest => enemy.life,
                Target::Strongest => -enemy.max_life,
                Target::HeaviestArmor => -enemy.kind.armor(enemy.boss),
                Target::Density => {
                    -(enemies
                        .iter()
                        .filter(|other| {
                            other.available()
                                && can_target(other.kind.flies())
                                && (can_target_yard || other.pos.abs().max_element() >= FORT)
                                && other.pos.distance_squared(enemy.pos) < cluster_radius_squared
                                && battle.can_see_with_sight(other.pos, sight)
                        })
                        .count() as f32)
                }
            };
            Some((index, (FloatOrd(score), FloatOrd(distance))))
        })
}

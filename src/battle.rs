use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::{expeditions::Expeditions, fort::GATE_POS};

mod guard;
pub(crate) mod scenery;
mod searchlight;
mod wall;
mod workforce;
pub(crate) use guard::{Guard, GuardInput};
use searchlight::strongest_beam;
pub(crate) use searchlight::{Clarity, Searchlight, SearchlightUpgrade};
pub use wall::{
    WALL_COLLAPSE_TIME, WALL_RECOIL_TIME, WALL_SIDES, WALL_TILE_WIDTH, WallSection, WallTile,
};
pub(crate) use workforce::Job;
use workforce::{Work, Workforce};

#[cfg(test)]
mod tests;

pub const FIELD: f32 = 1120.0;
pub const LAND_HALF: f32 = 3840.;
pub const APPROACH_WIDTH: f32 = 112.;
pub const FORT: f32 = 224.0;
pub const WALL_MOUNTS_PER_SIDE: usize = 3;
pub const WALL_MOUNT_COUNT: usize = WALL_SIDES.len() * WALL_MOUNTS_PER_SIDE;
const CAMP_POSITIONS: [(Vec2, Vec2); 3] = [
    (Vec2::new(-16., 150.), Vec2::Y),
    (Vec2::new(-99., 24.), Vec2::NEG_X),
    (Vec2::new(171., -153.), Vec2::NEG_Y),
];
pub const MOUNT_COUNT: usize = WALL_MOUNT_COUNT + CAMP_POSITIONS.len();
const GUN_UPGRADE_COST_PER_LEVEL: u32 = 25;
pub const FENCE: f32 = 319.0;
pub const MOAT_INNER: f32 = 425.;
pub const MOAT_OUTER: f32 = 477.;
pub(crate) const FIRE_TRAP_RADIUS: f32 = 65.;
pub const HOME: Vec2 = Vec2::new(0.0, 4.0);
pub const EMERGE_TIME: f32 = 2.10;
pub(crate) const EMERGENCE_GROUND_OFFSET: f32 = 0.23;
const FIRST_EMERGENCE: f32 = 7.2;
const EMERGENCE_GROUND_FADE: f32 = 1.4;
pub const HIT_TIME: f32 = 0.22;
pub const ATTACK_IMPACT: f32 = 0.48;
pub const BLOATER_RUPTURE_TIME: f32 = 0.48;
pub const CORPSE_LIFETIME: f32 = 3.2;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Material {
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

    fn protection(self) -> f32 {
        match self {
            Self::Wood => 1.,
            Self::Stone => 0.85,
            Self::Metal => 0.69,
        }
    }

    pub const fn upgrade(self) -> Option<(Self, u32, f32)> {
        match self {
            Self::Wood => Some((Self::Stone, 85, 400.)),
            Self::Stone => Some((Self::Metal, 130, 570.)),
            Self::Metal => None,
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
pub struct Perimeter {
    pub health: f32,
    pub built: bool,
    pub electric: bool,
    #[serde(default)]
    pub tier: FenceTier,
    charge: f32,
}

impl Perimeter {
    pub fn max_health(&self) -> f32 {
        self.tier.health()
    }

    pub fn intact(&self) -> bool {
        self.built && self.health > 0.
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WallEquipment {
    Watchtower,
    Searchlight,
}

impl WallEquipment {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Watchtower => "Watchtower",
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

    pub fn tile_at(point: Vec2) -> Option<WallTile> {
        Self::tiles().find(|tile| point.distance_squared(tile.center()) <= 31. * 31.)
    }

    pub fn position(self, tile: WallTile) -> Vec2 {
        let offset = match self {
            Self::Watchtower => 17.,
            Self::Searchlight => 9.,
        };
        tile.center() + tile.outward() * offset
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrapKind {
    Mine,
    Pit,
    Fire,
    Stakes,
    Shock,
}

impl TrapKind {
    pub const ALL: [Self; 5] = [Self::Mine, Self::Stakes, Self::Pit, Self::Fire, Self::Shock];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Mine => "Land mine",
            Self::Pit => "Pit",
            Self::Fire => "Fire trap",
            Self::Stakes => "Wooden stakes",
            Self::Shock => "Shock trap",
        }
    }

    pub const fn cost(self) -> [u32; 3] {
        match self {
            Self::Mine => [12, 4, 0],
            Self::Pit => [17, 0, 0],
            Self::Fire => [19, 0, 9],
            Self::Stakes => [13, 0, 0],
            Self::Shock => [24, 0, 6],
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::Mine => "Detonates once and damages nearby enemies.",
            Self::Pit => "Injures and slows enemies. Five uses.",
            Self::Fire => "Ignites enemies that enter the burn area.",
            Self::Stakes => "Damages enemies that step on the stakes. Four uses.",
            Self::Shock => "Damages and slows a group of enemies. Two uses.",
        }
    }

    const fn charges(self) -> u8 {
        match self {
            Self::Pit => 5,
            Self::Stakes => 4,
            Self::Shock => 2,
            Self::Fire | Self::Mine => 1,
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
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Barrier {
    Fence,
    Wall,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    Day,
    Night,
    Lost,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Target {
    Nearest,
    Strongest,
    Weakest,
    Cluster,
    Armored,
}

impl Target {
    pub const ALL: [Self; 5] = [
        Self::Nearest,
        Self::Strongest,
        Self::Weakest,
        Self::Cluster,
        Self::Armored,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Nearest => "Nearest",
            Self::Strongest => "Strongest",
            Self::Weakest => "Weakest",
            Self::Cluster => "Horde density",
            Self::Armored => "Most armored",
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
    pub const ALL: [Self; 4] = [Self::Hold, Self::Economy, Self::Normal, Self::Rapid];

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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Gun {
    MachineGun,
    Cannon,
    Rotary,
    Flamethrower,
    Mortar,
    Artillery,
    Missile,
    Flak,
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

    const fn penetration(self) -> f32 {
        match self {
            Self::Bullet => 0.10,
            Self::Piercing => 0.93,
            Self::Fire => 0.45,
            Self::Explosive => 0.70,
            Self::Fragmentation => 0.25,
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
    pub splash: f32,
    pub speed: f32,
}

impl Gun {
    pub const ALL: [Self; 8] = [
        Self::MachineGun,
        Self::Cannon,
        Self::Rotary,
        Self::Flamethrower,
        Self::Mortar,
        Self::Artillery,
        Self::Missile,
        Self::Flak,
    ];

    pub const fn indirect(self) -> bool {
        matches!(self, Self::Mortar | Self::Artillery | Self::Missile)
    }

    pub const fn damage_kind(self) -> DamageKind {
        match self {
            Self::MachineGun | Self::Rotary => DamageKind::Bullet,
            Self::Cannon => DamageKind::Piercing,
            Self::Flamethrower => DamageKind::Fire,
            Self::Mortar | Self::Artillery | Self::Missile => DamageKind::Explosive,
            Self::Flak => DamageKind::Fragmentation,
        }
    }

    const fn default_target(self) -> Target {
        match self {
            Self::Cannon => Target::Armored,
            Self::Flamethrower | Self::Mortar | Self::Artillery | Self::Missile | Self::Flak => {
                Target::Cluster
            }
            Self::MachineGun | Self::Rotary => Target::Nearest,
        }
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
                355.,
                16.,
                0.,
                1550.,
            ),
            Self::Cannon => (
                "Cannon",
                "canon",
                "Armor-piercing single-target fire",
                42,
                2,
                0.78,
                415.,
                53.,
                0.,
                1200.,
            ),
            Self::Rotary => (
                "Rotary turret",
                "turret",
                "Rapid fire with a small area of effect",
                55,
                2,
                0.19,
                385.,
                27.,
                30.,
                1650.,
            ),
            Self::Flamethrower => (
                "Flamethrower",
                "flamethrower",
                "Short-range area fire against flammable enemies",
                62,
                1,
                0.37,
                235.,
                39.,
                64.,
                760.,
            ),
            Self::Mortar => (
                "Mortar",
                "mortar",
                "Arcing explosive shells for dense hordes",
                64,
                3,
                1.58,
                720.,
                82.,
                104.,
                520.,
            ),
            Self::Artillery => (
                "Artillery",
                "artillery",
                "Long-range arcing shells that cut through armor",
                78,
                3,
                1.22,
                810.,
                104.,
                72.,
                1060.,
            ),
            Self::Missile => (
                "Missile launcher",
                "missile-launcher",
                "Arcing rockets with a wide blast radius",
                95,
                4,
                1.82,
                765.,
                132.,
                114.,
                720.,
            ),
            Self::Flak => (
                "Flak cannon",
                "aaa",
                "Fast area fragmentation against brittle enemies",
                71,
                3,
                0.62,
                475.,
                52.,
                69.,
                1375.,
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
}

pub struct EnemySpec {
    pub name: &'static str,
    pub image: &'static str,
    pub health: f32,
    pub damage: f32,
    pub speed: f32,
    pub size: f32,
    pub interval: f32,
    pub scrap: u32,
}

impl Kind {
    pub(crate) const GROUND_SPAWNS: [Self; 3] = [Self::Burrower, Self::Walker, Self::Husk];

    pub const ALL: [Self; 20] = [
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
    ];

    pub const fn armor(self) -> f32 {
        match self {
            Self::Blisterback => 0.15,
            Self::Warden => 0.48,
            Self::RiotHusk => 0.60,
            Self::Ironback => 0.72,
            _ => 0.,
        }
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

    pub(crate) fn damage_multiplier(self, damage: DamageKind) -> f32 {
        let armor = 1. - self.armor() * (1. - damage.penetration());
        let affinity = match self.weakness() {
            Some((weakness, multiplier)) if weakness == damage => multiplier,
            _ if damage == DamageKind::Fire => match self {
                Self::Blisterback => 0.48,
                Self::Ironback => 0.65,
                _ => 1.,
            },
            _ => 1.,
        };
        armor * affinity
    }

    pub const fn stride_length(self) -> f32 {
        match self {
            Self::Crawler => 36.,
            Self::Runner | Self::Feral | Self::Shardling => 83.,
            Self::Hound | Self::Ravager => 100.,
            Self::Bear | Self::Ironback => 54.,
            Self::Ogre | Self::Mauler => 73.,
            _ => 57.,
        }
    }

    pub const fn spec(self) -> EnemySpec {
        let (name, image, health, damage, speed, size, interval, scrap) = match self {
            Self::Walker => ("Walker", "walker", 49., 7., 75., 80., 1.18, 2),
            Self::Runner => ("Runner", "runner", 37., 6., 147., 72., 0.9, 2),
            Self::Hound => ("Zombie hound", "hound", 45., 6., 174., 81., 0.76, 2),
            Self::Husk => ("Skeletal husk", "husk", 72., 9., 86., 75., 1.10, 3),
            Self::Crawler => ("Crawler", "crawler", 61., 10., 49., 66., 1.24, 3),
            Self::Feral => ("Possessed feral", "feral", 94., 13., 162., 88., 0.70, 5),
            Self::Bear => ("Zombie bear", "bear", 290., 31., 91., 133., 1.3, 12),
            Self::Ogre => ("Ogre", "ogre", 375., 41., 54., 145., 1.58, 18),
            Self::Burrower => ("Burrower", "burrower", 90., 14., 85., 83., 1.0, 5),
            Self::Warden => ("Armored warden", "warden", 226., 23., 67., 98., 1.31, 10),
            Self::Spitter => ("Spitter", "spitter", 78., 10., 78., 82., 1.46, 5),
            Self::Bloater => ("Bloater", "bloater", 181., 17., 57., 110., 1.38, 8),
            Self::Screamer => ("Screamer", "screamer", 86., 10., 105., 82., 1.17, 7),
            Self::Ravager => ("Infected boar", "ravager", 123., 22., 158., 109., 1.08, 7),
            Self::Mauler => ("Mauler", "mauler", 161., 24., 116., 101., 1.05, 9),
            Self::Tinderwalker => ("Tinderwalker", "tinderwalker", 87., 9., 111., 81., 1.08, 4),
            Self::RiotHusk => ("Riot husk", "riot-husk", 120., 17., 69., 96., 1.22, 8),
            Self::Blisterback => ("Blisterback", "blisterback", 158., 19., 71., 110., 1.32, 8),
            Self::Shardling => ("Shardling", "shardling", 72., 12., 183., 74., 0.75, 5),
            Self::Ironback => ("Ironback", "ironback", 285., 34., 78., 137., 1.48, 15),
        };
        EnemySpec {
            name,
            image,
            health,
            damage,
            speed,
            size,
            interval,
            scrap,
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
    pub level: u8,
    pub heavy: bool,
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
            target: gun.map_or(Target::Nearest, Gun::default_target),
            rate: Rate::Normal,
            level: 1,
            heavy: false,
            cooldown: 0.,
            recoil: 0.,
        }
    }

    pub fn in_camp(self) -> bool {
        self.pos.abs().max_element() < FORT
    }

    pub fn wall_tile(self) -> Option<WallTile> {
        (!self.in_camp()).then(|| WallTile::at(self.outward, self.pos))
    }

    pub fn accepts(self, gun: Gun) -> bool {
        self.in_camp() == gun.indirect()
    }

    pub fn upgrade_cost(self) -> u32 {
        GUN_UPGRADE_COST_PER_LEVEL * u32::from(self.level)
    }

    pub(crate) fn shot_damage(self, spec: &GunSpec) -> f32 {
        spec.damage * (1. + (self.level - 1) as f32 * 0.34 + if self.heavy { 0.25 } else { 0. })
    }

    pub(crate) fn shot_interval(self, spec: &GunSpec) -> f32 {
        spec.interval * self.rate.interval()
    }

    pub(crate) fn shot_supply(self, spec: &GunSpec) -> u32 {
        spec.supply + u32::from(self.heavy)
    }

    pub(crate) fn weapon_range(self, spec: &GunSpec, bonus_range: f32) -> f32 {
        spec.range + (self.level - 1) as f32 * 24. + bonus_range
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
    Dead(f32),
}

#[derive(Clone, Copy, Default, Serialize, Deserialize)]
pub(crate) enum DeathOrigin {
    #[default]
    Moving,
    Hit(f32),
    Attack(f32),
}

#[derive(Serialize, Deserialize)]
pub struct Enemy {
    pub id: u64,
    pub pos: Vec2,
    pub facing: Vec2,
    pub life: f32,
    pub max_life: f32,
    pub kind: Kind,
    pub boss: bool,
    pub stride: f32,
    pub approach: Vec2,
    pub damage_flash: f32,
    pub slow: f32,
    pub burn: f32,
    pub state: EnemyState,
    #[serde(default)]
    pub(crate) death_origin: DeathOrigin,
}

impl Enemy {
    pub(crate) fn available(&self) -> bool {
        matches!(
            self.state,
            EnemyState::Advance | EnemyState::Attack { .. } | EnemyState::Breach { .. }
        )
    }

    pub fn size(&self) -> f32 {
        self.kind.spec().size * if self.boss { 1.16 } else { 1. }
    }

    pub(crate) fn inspectable(&self) -> bool {
        self.life > 0. && !matches!(self.state, EnemyState::Dead(_))
    }

    pub(crate) fn strike_damage(&self, power: f32) -> f32 {
        self.kind.spec().damage * power * if self.boss { 1.55 } else { 1. }
    }

    pub(crate) fn scrap_reward(&self) -> u32 {
        self.kind.spec().scrap * if self.boss { 2 } else { 1 }
    }

    fn stand_off(&self) -> f32 {
        let contact = match self.kind {
            Kind::Spitter => return 122.,
            Kind::Bear | Kind::Ravager | Kind::Hound | Kind::Ironback => 0.40,
            _ => 0.34,
        };
        12. + self.size() * contact
    }

    fn breach_offset(&self, tile: WallTile) -> Vec2 {
        let room = WALL_TILE_WIDTH * 0.36 - self.size() * 0.10;
        tile.tangent() * room.max(0.) * ((self.id % 3) as f32 - 1.)
    }

    fn movement_speed(&self, moat: bool) -> f32 {
        let slow = if self.slow > 0. { 0.43 } else { 1. };
        let water = if moat && (MOAT_INNER..=MOAT_OUTER).contains(&self.pos.abs().max_element()) {
            0.52
        } else {
            1.
        };
        self.kind.spec().speed * slow * water
    }

    pub fn inside_breach(&self) -> bool {
        matches!(self.state, EnemyState::Breach { tile, crossing: true }
            if self.pos.distance_squared(tile.exit() + self.breach_offset(tile)) < 0.0001)
    }

    fn walk_toward(&mut self, target: Vec2, speed: f32, dt: f32, hidden_scenery: u64) -> bool {
        let step = scenery::walk_step(
            hidden_scenery,
            self.pos,
            target,
            speed * dt,
            self.size() * 0.21,
        );
        let distance = step.length();
        if distance > 0. {
            let direction = step / distance;
            let turn = self.facing.angle_to(direction).clamp(-12. * dt, 12. * dt);
            self.facing = self.facing.rotate(Vec2::from_angle(turn));
            self.pos += step;
            self.stride = (self.stride + distance / self.kind.stride_length()).fract();
        }
        self.pos.distance_squared(target) < 0.0001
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
    // Older saves stored the lighting bonus in the projectile's damage.
    #[serde(default)]
    searchlight_bonus_at_impact: bool,
    pub splash: f32,
    pub target: u64,
    pub arc: f32,
}

impl Shot {
    fn position(&self, t: f32) -> (Vec2, f32) {
        (self.start.lerp(self.end, t), self.arc * 4.0 * t * (1.0 - t))
    }

    pub fn screen_flight(&self, fraction_behind: f32) -> (Vec2, f32) {
        const HEIGHT_DIRECTION: Vec2 = Vec2::new(0.31, 0.42);
        let t = (self.elapsed / self.duration - fraction_behind).clamp(0., 1.);
        let (ground, height) = self.position(t);
        let tangent = self.end - self.start + HEIGHT_DIRECTION * self.arc * (4. - 8. * t);
        (ground + HEIGHT_DIRECTION * height, tangent.to_angle())
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub enum FxKind {
    Muzzle(Gun),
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

#[derive(Clone, Copy)]
pub enum Sound {
    Fire(Gun),
    Blast,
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
}

impl Research {
    pub const ALL: [Self; 8] = [
        Self::Rangefinders,
        Self::FuelRecovery,
        Self::SalvageSorting,
        Self::SurveyOptics,
        Self::ClosedLoopStills,
        Self::ReclamationBench,
        Self::CommunityOutreach,
        Self::RadioNetwork,
    ];

    pub const fn prerequisite(self) -> Option<Self> {
        match self {
            Self::Rangefinders | Self::FuelRecovery | Self::SalvageSorting => None,
            Self::SurveyOptics => Some(Self::Rangefinders),
            Self::ClosedLoopStills => Some(Self::FuelRecovery),
            Self::ReclamationBench => Some(Self::SalvageSorting),
            Self::CommunityOutreach => Some(Self::SalvageSorting),
            Self::RadioNetwork => Some(Self::CommunityOutreach),
        }
    }

    pub fn spec(self) -> ResearchSpec {
        let (name, effect, points, scrap, image) = match self {
            Self::Rangefinders => (
                "Rangefinders",
                "Weapon range +50\nSight range +140",
                6,
                48,
                "art/research/rangefinders.jpg",
            ),
            Self::FuelRecovery => (
                "Fuel recovery",
                "+25% fuel at dawn",
                4,
                33,
                "art/research/fuel-recovery.jpg",
            ),
            Self::SalvageSorting => (
                "Salvage sorting",
                "+25% scrap at dawn",
                5,
                39,
                "art/research/salvage-sorting.jpg",
            ),
            Self::SurveyOptics => (
                "Survey optics",
                "Weapon range +35\nSight range +100",
                9,
                74,
                "art/research/survey-optics.jpg",
            ),
            Self::ClosedLoopStills => (
                "Closed-loop stills",
                "Fuel at dawn +50% total",
                7,
                59,
                "art/research/closed-loop-stills.jpg",
            ),
            Self::ReclamationBench => (
                "Reclamation bench",
                "Scrap at dawn +50% total",
                8,
                68,
                "art/research/reclamation-bench.jpg",
            ),
            Self::CommunityOutreach => (
                "Community outreach",
                "+2 survivors each dawn",
                12,
                72,
                "art/research/community-outreach.jpg",
            ),
            Self::RadioNetwork => (
                "Radio network",
                "+3 more survivors each dawn",
                22,
                115,
                "art/research/radio-network.jpg",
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

pub struct ResearchSpec {
    pub name: &'static str,
    pub effect: &'static str,
    pub points: u32,
    pub scrap: u32,
    pub image: &'static str,
}

#[derive(Resource, Serialize, Deserialize)]
pub struct Battle {
    pub name: String,
    pub practice: bool,
    pub phase: Phase,
    pub night: u32,
    #[serde(default)]
    queued_night_skips: u32,
    pub time: f32,
    pub duration: f32,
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
    pub(crate) hidden_scenery: u64,
    tower: bool,
    #[serde(default, skip_serializing)]
    searchlight: bool,
    #[serde(default)]
    tower_tile: Option<WallTile>,
    #[serde(default, skip_serializing)]
    light_tile: Option<WallTile>,
    #[serde(default, skip_serializing)]
    beam: bool,
    #[serde(default, skip_serializing)]
    beam_aim: Vec2,
    #[serde(default, skip_serializing)]
    beam_fuel: f32,
    #[serde(default)]
    searchlights: [Option<Searchlight>; WALL_SIDES.len()],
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
    #[serde(skip)]
    pub(crate) guard_input: Option<GuardInput>,
    pub expeditions: Expeditions,
    // Keep the original three-entry tuple readable in existing saves.
    #[serde(default)]
    research: [bool; 3],
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    research_upgrades: Vec<Research>,
    pub ammo: u32,
    pub fuel: u32,
    pub scrap: u32,
    pub kills: u32,
    pub night_kills: u32,
    pub mounts: Vec<Mount>,
    pub enemies: Vec<Enemy>,
    pub shots: Vec<Shot>,
    pub effects: Vec<Fx>,
    #[serde(skip)]
    pub sounds: Vec<Sound>,
    pub light: f32,
    pub boss_warning: f32,
    pub total_time: f32,
    spawn_count: u32,
    next_spawn: f32,
    #[serde(rename = "next_burrow")]
    next_emergence: f32,
    boss_sent: bool,
    next_id: u64,
    random: u64,
}

impl Battle {
    pub fn new(name: String, practice: bool) -> Self {
        let mounts = WALL_SIDES
            .into_iter()
            .flat_map(|outward| {
                let tangent = Vec2::new(outward.y, -outward.x);
                [-135., 0., 135.].into_iter().map(move |offset| {
                    let gun = (offset == 0.).then_some(if outward == Vec2::NEG_Y {
                        Gun::Cannon
                    } else {
                        Gun::MachineGun
                    });
                    Mount::new(outward * FORT + tangent * offset, outward, gun)
                })
            })
            .chain(
                CAMP_POSITIONS
                    .into_iter()
                    .enumerate()
                    .map(|(index, (pos, outward))| {
                        Mount::new(pos, outward, (index == 0).then_some(Gun::Mortar))
                    }),
            )
            .collect();
        Self {
            name,
            practice,
            phase: Phase::Day,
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
            hidden_scenery: 0,
            tower: false,
            searchlight: false,
            tower_tile: None,
            light_tile: None,
            beam: false,
            beam_aim: Vec2::Y,
            beam_fuel: 0.,
            searchlights: [None; WALL_SIDES.len()],
            population: 16,
            arrivals: 0,
            work: Work::Balanced,
            workforce: Some(Workforce::STARTING),
            last_production: [0; 3],
            research_points: 0,
            last_research: 0,
            guards: Vec::new(),
            guard_input: None,
            expeditions: Expeditions::default(),
            research: [false; 3],
            research_upgrades: Vec::new(),
            ammo: 330,
            fuel: 80,
            scrap: if practice { 155 } else { 103 },
            kills: 0,
            night_kills: 0,
            mounts,
            enemies: Vec::new(),
            shots: Vec::new(),
            effects: Vec::new(),
            sounds: Vec::new(),
            light: 1.,
            boss_warning: 0.,
            total_time: 0.,
            spawn_count: 0,
            next_spawn: 0.,
            next_emergence: 0.,
            boss_sent: false,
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

    pub fn start_night(&mut self) {
        if self.phase != Phase::Day {
            return;
        }
        self.restore_legacy_workforce();
        self.deploy_guards();
        self.phase = Phase::Night;
        self.duration =
            if self.practice { 28. } else { 45. } + ((self.night - 1) as f32 * 2.).min(12.);
        self.time = 0.;
        self.next_spawn = 0.15;
        self.next_emergence = FIRST_EMERGENCE;
        self.spawn_count = 0;
        self.night_kills = 0;
        self.boss_sent = false;
    }

    pub fn researched(&self, research: Research) -> bool {
        self.research
            .get(research as usize)
            .map_or_else(|| self.research_upgrades.contains(&research), |&done| done)
    }

    pub fn sight_range(&self) -> f32 {
        750. + if self.active_watchtower_tile().is_some() {
            125.
        } else {
            0.
        } + if self.researched(Research::SurveyOptics) {
            240.
        } else if self.researched(Research::Rangefinders) {
            140.
        } else {
            0.
        }
    }

    pub fn can_see(&self, pos: Vec2) -> bool {
        pos.length_squared() < self.sight_range().powi(2) || self.searchlight_clarity(pos).is_some()
    }

    pub fn can_research(&self, research: Research) -> bool {
        let spec = research.spec();
        self.phase == Phase::Day
            && !self.researched(research)
            && research
                .prerequisite()
                .is_none_or(|required| self.researched(required))
            && self.research_points >= spec.points
            && self.scrap >= spec.scrap
    }

    pub fn complete_research(&mut self, research: Research) {
        self.restore_legacy_workforce();
        if self.can_research(research) {
            let spec = research.spec();
            self.research_points -= spec.points;
            self.scrap -= spec.scrap;
            if let Some(done) = self.research.get_mut(research as usize) {
                *done = true;
            } else {
                self.research_upgrades.push(research);
            }
        }
    }

    pub fn hostiles(&self) -> usize {
        self.enemies
            .iter()
            .filter(|e| !matches!(e.state, EnemyState::Dead(_)))
            .count()
    }

    pub fn restore_legacy_mounts(&mut self) {
        // Older saves stored all weapons on the wall. Keep their settings when moving them.
        self.mounts
            .extend(CAMP_POSITIONS.map(|(pos, outward)| Mount::new(pos, outward, None)));
        let (wall_mounts, camp_mounts) = self.mounts.split_at_mut(WALL_MOUNT_COUNT);
        for wall in wall_mounts {
            let Some(gun) = wall.gun.filter(|gun| gun.indirect()) else {
                continue;
            };
            if let Some(camp) = camp_mounts.iter_mut().find(|mount| mount.gun.is_none()) {
                *camp = Mount {
                    pos: camp.pos,
                    outward: camp.outward,
                    ..*wall
                };
            } else {
                let upgrades = (1..u32::from(wall.level))
                    .map(|level| level * GUN_UPGRADE_COST_PER_LEVEL)
                    .sum::<u32>();
                self.scrap = self.scrap.saturating_add(gun.spec().build + upgrades);
            }
            *wall = Mount::new(wall.pos, wall.outward, None);
        }
    }

    pub fn can_install(&self, slot: usize, gun: Gun) -> bool {
        let Some(mount) = self.mounts.get(slot) else {
            return false;
        };
        self.phase == Phase::Day
            && mount.gun.is_none()
            && mount.accepts(gun)
            && self.scrap >= gun.spec().build
            && self.mount_supported(mount)
    }

    pub fn install(&mut self, slot: usize, gun: Gun) -> bool {
        if !self.can_install(slot, gun) {
            return false;
        }
        self.scrap -= gun.spec().build;
        let mount = &mut self.mounts[slot];
        mount.gun = Some(gun);
        mount.target = gun.default_target();
        true
    }

    pub fn upgrade_gun(&mut self, slot: usize) {
        let Some(mount) = self.mounts.get(slot) else {
            return;
        };
        let cost = mount.upgrade_cost();
        if self.phase == Phase::Day
            && mount.gun.is_some()
            && mount.level < 4
            && self.scrap >= cost
            && self.mount_supported(mount)
        {
            self.mounts[slot].level += 1;
            self.scrap -= cost;
        }
    }

    pub fn repair(&mut self) {
        if self.phase == Phase::Day && self.weakest_wall() < 1. && self.scrap >= 12 {
            self.scrap -= 12;
            self.repair_sections(155.);
        }
    }

    pub fn reinforce(&mut self) {
        let cost = self.wall_level * 32;
        if self.phase == Phase::Day && self.scrap >= cost {
            self.scrap -= cost;
            self.wall_level += 1;
            self.strengthen_sections(165.);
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
    }

    pub fn build_fence(&mut self) {
        if self.phase == Phase::Day && !self.fence.built && self.scrap >= 39 {
            self.scrap -= 39;
            self.fence.built = true;
            self.fence.health = self.fence.max_health();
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
            self.fence.health = self.fence.max_health();
        }
    }

    pub fn repair_fence(&mut self) {
        if self.phase == Phase::Day
            && self.fence.built
            && self.fence.health < self.fence.max_health()
            && self.scrap >= 15
        {
            self.scrap -= 15;
            self.fence.health = self.fence.max_health();
        }
    }

    pub fn electrify(&mut self) {
        if self.phase == Phase::Day
            && self.fence.intact()
            && !self.fence.electric
            && self.scrap >= 49
        {
            self.scrap -= 49;
            self.fence.electric = true;
        }
    }

    pub const MOAT_COST: u32 = 65;

    pub fn dig_moat(&mut self) {
        if self.phase == Phase::Day && !self.moat && self.scrap >= Self::MOAT_COST {
            self.scrap -= Self::MOAT_COST;
            self.moat = true;
            self.hidden_scenery = scenery::clear_moat(self.hidden_scenery);
        }
    }

    pub fn watchtower_tile(&self) -> Option<WallTile> {
        self.tower.then(|| {
            self.tower_tile
                .unwrap_or_else(|| WallEquipment::Watchtower.legacy_tile())
        })
    }

    pub fn active_watchtower_tile(&self) -> Option<WallTile> {
        self.watchtower_tile()
            .filter(|&tile| self.wall_section(tile).integrity > 0.)
    }

    pub fn can_place_wall_equipment(&self, equipment: WallEquipment, tile: WallTile) -> bool {
        self.phase == Phase::Day
            && self.scrap >= equipment.cost()
            && WallEquipment::tiles().any(|slot| tile == slot)
            && self.wall_section(tile).integrity > 0.
            && self.watchtower_tile() != Some(tile)
            && match equipment {
                WallEquipment::Watchtower => {
                    self.watchtower_tile().is_none()
                        && self.searchlights().all(|light| light.tile != tile)
                }
                WallEquipment::Searchlight => self.searchlights[tile.side()].is_none(),
            }
    }

    pub fn place_wall_equipment(&mut self, equipment: WallEquipment, tile: WallTile) -> bool {
        if !self.can_place_wall_equipment(equipment, tile) {
            return false;
        }
        self.scrap -= equipment.cost();
        match equipment {
            WallEquipment::Watchtower => {
                self.tower = true;
                self.tower_tile = Some(tile);
            }
            WallEquipment::Searchlight => {
                self.searchlights[tile.side()] = Some(Searchlight::new(tile));
            }
        }
        true
    }

    pub fn can_build_trap(&self, kind: TrapKind) -> bool {
        let [scrap, ammo, fuel] = kind.cost();
        self.phase == Phase::Day
            && self.scrap >= scrap
            && self.ammo >= ammo
            && self.fuel >= fuel
            && self.traps.len() < 24
    }

    pub fn can_place_trap(&self, kind: TrapKind, pos: Vec2) -> bool {
        self.can_build_trap(kind)
            && (FORT + 38. ..=FIELD - 35.).contains(&pos.abs().max_element())
            && !(self.moat && (MOAT_INNER..=MOAT_OUTER).contains(&pos.abs().max_element()))
            && !scenery::overlaps(self.hidden_scenery, pos, 24.)
            && self
                .traps
                .iter()
                .all(|trap| trap.pos.distance_squared(pos) > 48. * 48.)
    }

    pub(crate) fn keep_saved_traps_clear(&mut self) {
        for trap in &self.traps {
            self.hidden_scenery = scenery::hide_at(self.hidden_scenery, trap.pos, 24.);
        }
    }

    pub fn place_trap(&mut self, kind: TrapKind, pos: Vec2) -> bool {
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
        });
        true
    }

    pub fn resupply(&mut self, fuel: bool) {
        let cost = if fuel { 12 } else { 18 };
        if self.phase != Phase::Lost && self.scrap >= cost {
            self.scrap -= cost;
            if fuel {
                self.fuel += 40;
            } else {
                self.ammo += 110;
            }
        }
    }

    pub fn apply_cheat(&mut self) {
        match self.phase {
            Phase::Day => self.night = self.night.saturating_add(1),
            Phase::Night => self.queued_night_skips = self.queued_night_skips.saturating_add(1),
            Phase::Lost => return,
        }
        self.ammo = self.ammo.saturating_add(10_000);
        self.fuel = self.fuel.saturating_add(10_000);
        self.scrap = self.scrap.saturating_add(10_000);
        self.population = self.population.saturating_add(100);
    }

    pub fn tick(&mut self, dt: f32) {
        if self.phase == Phase::Lost {
            return;
        }
        self.tick_wall(dt);
        for fx in &mut self.effects {
            fx.age += dt;
        }
        self.effects.retain(|fx| fx.age < fx.life);
        self.total_time += dt;
        let wanted = if self.phase == Phase::Night { 0.0 } else { 1.0 };
        self.light += (wanted - self.light) * (1.0 - (-2.1 * dt).exp());
        self.boss_warning = (self.boss_warning - dt).max(0.);
        if self.phase == Phase::Night {
            self.time += dt;
            self.spawn_wave();
            self.tick_searchlights(dt);
            self.tick_guards(dt);
        }
        self.move_enemies(dt);
        if self.phase != Phase::Night {
            self.extinguish_searchlights();
            return;
        }
        self.defenses(dt);
        self.fire(dt);
        self.projectiles(dt);
        if self.time >= self.duration && self.hostiles() == 0 {
            let income = self.production();
            self.last_production = income.supplies;
            self.last_research = income.research;
            self.ammo = self.ammo.saturating_add(income.supplies[0]);
            self.fuel = self.fuel.saturating_add(income.supplies[1]);
            self.scrap = self.scrap.saturating_add(income.supplies[2]);
            self.research_points = self.research_points.saturating_add(income.research);
            self.guards.clear();
            self.guard_input = None;
            self.phase = Phase::Day;
            self.shots.clear();
            self.extinguish_searchlights();
            self.night = self
                .night
                .saturating_add(1)
                .saturating_add(std::mem::take(&mut self.queued_night_skips));
            self.arrivals = 2
                + self.night.div_ceil(2).min(6)
                + u32::from(self.researched(Research::CommunityOutreach)) * 2
                + u32::from(self.researched(Research::RadioNetwork)) * 3;
            self.population = self.population.saturating_add(self.arrivals);
            self.resolve_expeditions();
        }
    }

    fn spawn_wave(&mut self) {
        if self.time >= self.next_emergence && self.time < self.duration - 5.3 {
            let interval = (21. - self.night as f32 * 2.).max(7.);
            let emergence = ((self.next_emergence - FIRST_EMERGENCE) / interval).round() as usize;
            let roster = Kind::GROUND_SPAWNS;
            let kind = roster[(self.night.saturating_sub(1) as usize + emergence) % roster.len()];
            let side = if self.night == 1 && emergence == 0 {
                Vec2::X
            } else {
                self.spawn_side()
            };
            self.spawn_emerging(kind, side);
            self.next_emergence += interval;
        }
        if !self.boss_sent && self.time >= self.duration - 5.2 {
            self.boss_sent = true;
            self.boss_warning = 5.0;
            let roster = [
                Kind::Ogre,
                Kind::Bear,
                Kind::Warden,
                Kind::Ironback,
                Kind::Mauler,
            ];
            let first = self.night as usize - 1;
            let side = if first == 0 {
                0
            } else {
                (self.rand() * 4.) as usize
            };
            let count = (1 + first / 3).min(roster.len());
            for i in 0..count {
                self.spawn_from(
                    roster[(first + i) % roster.len()],
                    true,
                    WALL_SIDES[(side + i) % WALL_SIDES.len()],
                );
            }
        }
        if self.time < self.next_spawn || self.time > self.duration - 5.3 {
            return;
        }
        let escalation = self.night.saturating_sub(1);
        let progress = self.time / self.duration;
        let fastest = 0.43 - escalation.saturating_sub(10).min(10) as f32 * 0.007;
        let interval = (1.09 - escalation as f32 * 0.052 - 0.32 * progress).max(fastest);
        self.next_spawn += interval;
        let mut pack = 1 + escalation.min(20) / 2;
        if self.night >= 2 && progress >= 0.62 {
            pack += 1 + escalation.min(20) / 4;
        }
        let grouped_side = (self.night >= 4).then(|| WALL_SIDES[(self.rand() * 4.) as usize]);
        for i in 0..pack {
            self.spawn_count += 1;
            let index = self.spawn_count;
            let kind = match (self.night, index % 32) {
                (2.., 6) => Kind::Tinderwalker,
                (3.., 15) => Kind::RiotHusk,
                (3.., 21) => Kind::Shardling,
                (4.., 26) => Kind::Blisterback,
                (5.., 31) => Kind::Ironback,
                (4.., _) if index % 19 == 0 => Kind::Mauler,
                (3.., _) if index % 17 == 0 => Kind::Screamer,
                (3.., _) if index % 14 == 0 => Kind::Ravager,
                (2.., _) if index % 12 == 0 => Kind::Bloater,
                (2.., _) if index % 9 == 0 => Kind::Spitter,
                (3.., _) if index % 11 == 0 => Kind::Warden,
                (2.., _) if index % 13 == 0 => Kind::Bear,
                (2.., _) if index % 8 == 0 => Kind::Feral,
                _ if index % 7 == 0 => Kind::Crawler,
                _ if index % 5 == 0 => Kind::Hound,
                _ if index % 4 == 0 => Kind::Husk,
                _ if (index + i) % 3 == 0 => Kind::Runner,
                _ => Kind::Walker,
            };
            if let Some(side) = grouped_side.filter(|_| i < pack.div_ceil(2)) {
                self.spawn_from(kind, false, side);
            } else {
                self.spawn(kind, false);
            }
        }
    }

    fn spawn(&mut self, kind: Kind, boss: bool) {
        let side = if boss && self.night == 1 {
            Vec2::Y
        } else {
            self.spawn_side()
        };
        self.spawn_from(kind, boss, side);
    }

    fn spawn_side(&mut self) -> Vec2 {
        WALL_SIDES[(self.spawn_count as usize + (self.rand() * 4.) as usize) % WALL_SIDES.len()]
    }

    fn spawn_from(&mut self, kind: Kind, boss: bool, side: Vec2) {
        self.spawn_enemy(kind, boss, side, EnemyState::Advance);
    }

    fn spawn_emerging(&mut self, kind: Kind, side: Vec2) {
        self.spawn_enemy(kind, false, side, EnemyState::Emerging(0.));
    }

    fn spawn_enemy(&mut self, kind: Kind, boss: bool, side: Vec2, state: EnemyState) {
        let tangent = Vec2::new(side.y, -side.x);
        let emerging = matches!(state, EnemyState::Emerging(_));
        let moat_bank = emerging && self.moat;
        let lane = if moat_bank { 64. } else { APPROACH_WIDTH };
        let offset = (self.rand() * 2. - 1.) * lane;
        let pos = if emerging {
            let distance = if moat_bank {
                MOAT_OUTER + 28. + self.rand() * 32.
            } else {
                FENCE + 99. + self.rand() * 82.
            };
            side * distance + tangent * offset
        } else {
            side * (FIELD - self.rand() * 24.) + tangent * offset
        };
        let id = self.id();
        let escalation = self.night - 1;
        let health_scale =
            1. + 0.16 * escalation.min(4) as f32 + 0.05 * escalation.saturating_sub(4) as f32;
        let health = kind.spec().health * health_scale * if boss { 1.42 } else { 1. };
        let stride = if emerging { 0. } else { self.rand() };
        self.enemies.push(Enemy {
            id,
            pos,
            facing: -side,
            approach: side,
            life: health,
            max_life: health,
            kind,
            boss,
            stride,
            damage_flash: 0.,
            slow: 0.,
            burn: 0.,
            death_origin: DeathOrigin::default(),
            state,
        });
    }

    pub(crate) fn enemy_attack_power(&self) -> f32 {
        let escalation = self.night - 1;
        1. + 0.13 * escalation.min(4) as f32 + 0.045 * escalation.saturating_sub(4) as f32
    }

    fn move_enemies(&mut self, dt: f32) {
        let mut wall_hits = Vec::new();
        let mut fence_loss = 0.0;
        let fence_intact = self.fence.intact();
        let breaches: Vec<_> = WallTile::all()
            .filter(|&tile| self.wall_section(tile).open())
            .collect();
        let power = self.enemy_attack_power();
        let rally: Vec<Vec2> = self
            .enemies
            .iter()
            .filter(|enemy| enemy.kind == Kind::Screamer && enemy.available())
            .map(|enemy| enemy.pos)
            .collect();
        let mut effects = Vec::new();
        for enemy in &mut self.enemies {
            enemy.damage_flash = (enemy.damage_flash - dt).max(0.0);
            enemy.slow = (enemy.slow - dt).max(0.);
            if enemy.burn > 0. && enemy.available() {
                let burn_time = dt.min(enemy.burn);
                enemy.burn = (enemy.burn - dt).max(0.);
                let damage = 19. * burn_time * enemy.kind.damage_multiplier(DamageKind::Fire);
                if let Some(scrap) = hit_enemy(enemy, damage) {
                    self.kills += 1;
                    self.night_kills += 1;
                    self.scrap += scrap;
                    continue;
                }
            }
            let spec = enemy.kind.spec();
            let radial = enemy.pos.dot(enemy.approach);
            let outside_fence = fence_intact && enemy.pos.abs().max_element() > FENCE;
            if self.phase == Phase::Night
                && !outside_fence
                && matches!(enemy.state, EnemyState::Advance | EnemyState::Attack { .. })
                && let Some(tile) = WallTile::nearest_breach(&breaches, enemy.pos)
            {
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
                EnemyState::Advance => {
                    let contact = if outside_fence { FENCE } else { FORT } + enemy.stand_off();
                    let forward = radial - contact;
                    if forward <= 0.1 {
                        enemy.facing = -enemy.approach;
                        let tile = WallTile::at(enemy.approach, enemy.pos);
                        if outside_fence || self.wall_sections[tile.index()].integrity > 0. {
                            enemy.state = EnemyState::Attack {
                                time: 0.,
                                landed: false,
                                barrier: if outside_fence {
                                    Barrier::Fence
                                } else {
                                    Barrier::Wall
                                },
                            };
                        }
                    } else {
                        let rallied = enemy.kind != Kind::Screamer
                            && rally
                                .iter()
                                .any(|source| source.distance_squared(enemy.pos) < 154. * 154.);
                        let speed = speed * if rallied { 1.21 } else { 1. };
                        let target = enemy.pos - enemy.approach * forward;
                        enemy.walk_toward(target, speed, dt, self.hidden_scenery);
                    }
                }
                EnemyState::Breach { tile, crossing } => {
                    let target = if crossing {
                        tile.exit()
                    } else {
                        tile.approach()
                    } + enemy.breach_offset(tile);
                    if enemy.walk_toward(target, speed, dt, self.hidden_scenery) {
                        if crossing {
                            self.phase = Phase::Lost;
                            break;
                        }
                        enemy.state = EnemyState::Breach {
                            tile,
                            crossing: true,
                        };
                    }
                }
                EnemyState::Attack {
                    mut time,
                    mut landed,
                    barrier,
                } => {
                    let tile = WallTile::at(enemy.approach, enemy.pos);
                    if (barrier == Barrier::Fence && !fence_intact)
                        || (barrier == Barrier::Wall
                            && self.wall_sections[tile.index()].integrity == 0.)
                    {
                        enemy.state = EnemyState::Advance;
                        continue;
                    }
                    let strike = spec.interval * ATTACK_IMPACT;
                    let launch = spec.interval * 0.32;
                    if enemy.kind == Kind::Spitter && time < launch && time + dt >= launch {
                        let edge = if barrier == Barrier::Fence {
                            FENCE
                        } else {
                            FORT
                        };
                        let hit_at = enemy.pos - enemy.approach * (radial - edge);
                        effects.push((
                            FxKind::Spit,
                            hit_at,
                            enemy.facing,
                            strike - launch,
                            radial - edge,
                        ));
                    }
                    time += dt;
                    if time >= strike && !landed {
                        let hit = enemy.strike_damage(power);
                        match barrier {
                            Barrier::Fence => fence_loss += hit,
                            Barrier::Wall => wall_hits.push((tile, enemy.pos, hit)),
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
                    if enemy.kind == Kind::Bloater
                        && time < BLOATER_RUPTURE_TIME
                        && time + dt >= BLOATER_RUPTURE_TIME
                    {
                        if fence_intact && radial <= FENCE + 106. && radial > FENCE {
                            fence_loss += 16. * power;
                        } else if radial <= FORT + 106. {
                            let tile = WallTile::at(enemy.approach, enemy.pos);
                            wall_hits.push((tile, enemy.pos, 16. * power));
                        }
                        effects.push((FxKind::Rupture, enemy.pos, enemy.facing, 0.85, 145.));
                    }
                    enemy.state = EnemyState::Dead(time + dt);
                }
            }
        }
        for (kind, pos, facing, life, size) in effects {
            self.effect(kind, pos, facing, life, size);
        }
        for (tile, pos, damage) in wall_hits {
            self.hit_wall(tile, pos, damage);
        }
        self.fence.health = (self.fence.health - fence_loss).max(0.);
        self.enemies.retain(
            |enemy| !matches!(enemy.state, EnemyState::Dead(time) if time >= CORPSE_LIFETIME),
        );
    }

    fn defenses(&mut self, dt: f32) {
        self.fence.charge = (self.fence.charge - dt).max(0.);
        if self.fence.electric && self.fence.intact() && self.fence.charge == 0. && self.fuel >= 2 {
            let mut sparks = Vec::new();
            for enemy in &mut self.enemies {
                if matches!(
                    enemy.state,
                    EnemyState::Attack {
                        barrier: Barrier::Fence,
                        ..
                    }
                ) {
                    sparks.push(enemy.pos);
                    if let Some(scrap) = hit_enemy(enemy, 37.) {
                        self.kills += 1;
                        self.night_kills += 1;
                        self.scrap += scrap;
                    }
                }
            }
            if !sparks.is_empty() {
                self.fuel -= 2;
                self.fence.charge = 0.78;
                for pos in sparks {
                    self.effect(FxKind::Shock, pos, Vec2::Y, 0.28, 58.);
                }
            }
        }

        let mut i = 0;
        while i < self.traps.len() {
            let trap = &mut self.traps[i];
            trap.cooldown = (trap.cooldown - dt).max(0.);
            let (pos, kind) = (trap.pos, trap.kind);
            let triggered = self
                .enemies
                .iter()
                .position(|enemy| enemy.available() && enemy.pos.distance_squared(pos) < 35. * 35.);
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
                            && distance <= 105.
                            && let Some(scrap) = hit_enemy(
                                enemy,
                                (150. - distance * 0.7)
                                    * enemy.kind.damage_multiplier(DamageKind::Explosive),
                            )
                        {
                            self.kills += 1;
                            self.night_kills += 1;
                            self.scrap += scrap;
                        }
                    }
                    self.effect(FxKind::MineBlast, pos, Vec2::Y, 0.68, 175.);
                    self.sounds.push(Sound::Blast);
                }
                TrapKind::Pit | TrapKind::Stakes => {
                    let enemy = &mut self.enemies[target];
                    let damage = if kind == TrapKind::Pit {
                        enemy.slow = enemy.slow.max(4.5);
                        28.
                    } else {
                        59.
                    };
                    if let Some(scrap) = hit_enemy(enemy, damage) {
                        self.kills += 1;
                        self.night_kills += 1;
                        self.scrap += scrap;
                    }
                    self.effect(FxKind::Dirt, pos, Vec2::Y, 0.6, 48.);
                }
                TrapKind::Fire => {
                    self.effect(FxKind::TrapFire, pos, Vec2::Y, 3.8, 138.);
                }
                TrapKind::Shock => {
                    for enemy in &mut self.enemies {
                        if enemy.available() && enemy.pos.distance_squared(pos) < 70. * 70. {
                            enemy.slow = enemy.slow.max(2.4);
                            if let Some(scrap) = hit_enemy(enemy, 36.) {
                                self.kills += 1;
                                self.night_kills += 1;
                                self.scrap += scrap;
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
                    && enemy.pos.distance_squared(fire.pos) < FIRE_TRAP_RADIUS.powi(2)
                {
                    enemy.burn = 2.8;
                }
            }
        }
    }

    pub(crate) fn weapon_range_bonus(&self) -> f32 {
        let tower = if self.active_watchtower_tile().is_some() {
            92.
        } else {
            0.
        };
        let research = if self.researched(Research::SurveyOptics) {
            85.
        } else if self.researched(Research::Rangefinders) {
            50.
        } else {
            0.
        };
        tower + research
    }

    fn fire(&mut self, dt: f32) {
        let bonus_range = self.weapon_range_bonus();
        for i in 0..self.mounts.len() {
            let mut mount = self.mounts[i];
            mount.cooldown = (mount.cooldown - dt).max(0.);
            mount.recoil = (mount.recoil - dt * 5.4).max(0.);
            if let Some(gun) = mount.gun
                && self.mount_supported(&mount)
            {
                let spec = gun.spec();
                if mount.rate != Rate::Hold
                    && let Some(target) = choose_target(&self.enemies, &mount, &spec, bonus_range)
                {
                    let id = target.id;
                    let pos = target.pos;
                    let clarity = self.searchlight_clarity(pos);
                    let range = mount.pos.distance(pos);
                    let (duration, arc) = match gun {
                        Gun::Mortar => (
                            (0.43 + range / 1020.).clamp(0.56, 1.42),
                            (range * 0.36).clamp(94., 235.),
                        ),
                        Gun::Artillery => (
                            (0.22 + range / spec.speed).clamp(0.38, 1.3),
                            (range * 0.20).clamp(54., 155.),
                        ),
                        Gun::Missile => (
                            (0.18 + range / spec.speed).clamp(0.36, 1.42),
                            (range * 0.27).clamp(70., 190.),
                        ),
                        _ => ((range / spec.speed).clamp(0.06, 1.3), 0.),
                    };
                    let speed = if matches!(target.state, EnemyState::Advance) {
                        target.movement_speed(self.moat)
                            * clarity.map_or(1., |light| light.speed_multiplier())
                    } else {
                        0.
                    };
                    let lead = pos
                        + target.facing
                            * (speed * duration)
                                .min((target.pos.abs().max_element() - FORT - 24.).max(0.));
                    let aim = (lead - mount.pos).normalize_or_zero();
                    mount.aim = mount.aim.rotate(Vec2::from_angle(
                        mount.aim.angle_to(aim).clamp(-dt * 8., dt * 8.),
                    ));
                    let price = mount.shot_supply(&spec);
                    let stock = if gun == Gun::Flamethrower {
                        &mut self.fuel
                    } else {
                        &mut self.ammo
                    };
                    if mount.cooldown == 0. && mount.aim.dot(aim) > 0.97 && *stock >= price {
                        *stock -= price;
                        mount.cooldown = mount.shot_interval(&spec);
                        mount.recoil = 1.;
                        let start = mount.pos + aim * 33.;
                        let shot_id = self.id();
                        self.shots.push(Shot {
                            id: shot_id,
                            gun,
                            start,
                            end: lead,
                            elapsed: 0.,
                            duration,
                            damage: mount.shot_damage(&spec),
                            searchlight_bonus_at_impact: true,
                            splash: spec.splash * if mount.heavy { 1.24 } else { 1. },
                            target: id,
                            arc,
                        });
                        self.effect(
                            FxKind::Muzzle(gun),
                            start,
                            aim,
                            if gun == Gun::Flamethrower { 0.34 } else { 0.13 },
                            if gun == Gun::Flamethrower { 71. } else { 52. },
                        );
                        self.sounds.push(Sound::Fire(gun));
                    }
                }
            }
            self.mounts[i] = mount;
        }
    }

    fn projectiles(&mut self, dt: f32) {
        for shot in &mut self.shots {
            shot.elapsed += dt;
        }
        let mut impacts = Vec::new();
        let mut i = 0;
        while i < self.shots.len() {
            if self.shots[i].elapsed >= self.shots[i].duration {
                impacts.push(self.shots.swap_remove(i));
            } else {
                i += 1;
            }
        }
        for shot in impacts {
            let damage_kind = shot.gun.damage_kind();
            for enemy in &mut self.enemies {
                if !enemy.available() {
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
                let clarity = if shot.searchlight_bonus_at_impact {
                    strongest_beam(&self.searchlights, enemy.pos)
                } else {
                    None
                };
                let damage = shot.damage
                    * falloff
                    * enemy.kind.damage_multiplier(damage_kind)
                    * clarity.map_or(1., |light| light.damage_multiplier());
                if let Some(scrap) = hit_enemy(enemy, damage) {
                    self.kills += 1;
                    self.night_kills += 1;
                    self.scrap += scrap;
                }
            }
            let big = matches!(shot.gun, Gun::Mortar | Gun::Artillery | Gun::Missile);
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

fn hit_enemy(enemy: &mut Enemy, damage: f32) -> Option<u32> {
    enemy.life = (enemy.life - damage).max(0.);
    if enemy.life > 0. {
        if damage >= 3. && enemy.damage_flash == 0. {
            enemy.damage_flash = HIT_TIME;
        }
        return None;
    }
    enemy.death_origin = match enemy.state {
        EnemyState::Attack { time, .. } => DeathOrigin::Attack(time),
        _ if enemy.damage_flash > 0. => DeathOrigin::Hit(enemy.damage_flash),
        _ => DeathOrigin::Moving,
    };
    enemy.state = EnemyState::Dead(0.);
    Some(enemy.scrap_reward())
}

fn choose_target<'a>(
    enemies: &'a [Enemy],
    mount: &Mount,
    spec: &GunSpec,
    bonus_range: f32,
) -> Option<&'a Enemy> {
    let range = mount.weapon_range(spec, bonus_range);
    let cluster_radius_squared = spec.splash.max(70.).powi(2);
    let in_camp = mount.in_camp();
    enemies
        .iter()
        .filter_map(|enemy| {
            let offset = enemy.pos - mount.pos;
            let distance = offset.length_squared();
            if !enemy.available()
                || distance > range * range
                || (!in_camp && offset.dot(mount.outward) < -10.)
            {
                return None;
            }
            let score = match mount.target {
                Target::Nearest => 0.,
                Target::Strongest => -enemy.max_life,
                Target::Weakest => enemy.life,
                Target::Armored => -enemy.kind.armor(),
                Target::Cluster => {
                    -(enemies
                        .iter()
                        .filter(|other| {
                            other.available()
                                && other.pos.distance_squared(enemy.pos) < cluster_radius_squared
                        })
                        .count() as f32)
                }
            };
            Some((enemy, score, distance))
        })
        .min_by(|(_, a_score, a_distance), (_, b_score, b_distance)| {
            a_score
                .total_cmp(b_score)
                .then_with(|| a_distance.total_cmp(b_distance))
        })
        .map(|(enemy, _, _)| enemy)
}

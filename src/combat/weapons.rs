use bevy::{math::bounding::Aabb2d, prelude::*};
use serde::{Deserialize, Serialize};

use super::{Battle, FORT, Kind, Phase, WALL_DEPTH, WallTile};
use crate::outposts::research::Research;

pub(crate) const MAX_GUN_LEVEL: u8 = 5;
const ANTI_AIR_RATE_GAIN_PER_LEVEL: f32 = 0.15;
const TURRET_RATE_GAIN_PER_LEVEL: f32 = 0.05;
const MORTAR_SALVO_SIZES: [u8; MAX_GUN_LEVEL as usize] = [3, 4, 4, 5, 5];
const MISSILE_SALVO_SIZES: [u8; MAX_GUN_LEVEL as usize] = [3, 4, 6, 8, MISSILE_TUBES.len() as u8];
pub(crate) const MOUNT_WEAPON_SCALE: f32 = 0.9;
pub(crate) const MOUNT_RECOIL_DISTANCE: f32 = 5.2;
pub(crate) const MISSILE_LAUNCHER_SPRITE: (Vec2, Vec2) = (Vec2::new(34., 36.), Vec2::Y);
pub(crate) const MORTAR_SPRITE: (Vec2, Vec2) = (Vec2::new(40., 42.), Vec2::new(0., 1.5));
// Tube centers in mortar.png.
const MORTAR_TUBES: [Vec2; 6] = [
    Vec2::new(58., 31.),
    Vec2::new(76., 31.),
    Vec2::new(58., 17.),
    Vec2::new(76., 17.),
    Vec2::new(76., 46.),
    Vec2::new(58., 46.),
];
// Tube centers in missile-launcher.png, starting near the middle and spreading outward.
const MISSILE_TUBES: [Vec2; 10] = [
    Vec2::new(100., 27.),
    Vec2::new(50., 44.),
    Vec2::new(150., 44.),
    Vec2::new(70., 11.),
    Vec2::new(130., 11.),
    Vec2::new(50., 11.),
    Vec2::new(150., 11.),
    Vec2::new(70., 44.),
    Vec2::new(130., 44.),
    Vec2::new(110., 44.),
];
const FLAME_POWER_SAVE_CODES: [u8; 6] = [0, 1, 2, 4, 5, 6];
// Keep the saved power settings independent of the fuel charged for each burst.
const FLAME_FUEL: [u32; FLAME_POWER_SAVE_CODES.len()] = [0, 2, 3, 4, 6, 8];
pub(crate) const MAX_FLAME_POWER: u8 = (FLAME_FUEL.len() - 1) as u8;

// Keep ammo prices independent of infantry tuning. Extra damage costs less
// because a heavy projectile often loses part of its damage to overkill.
pub(super) const fn ammo_for_damage(base_damage: u32) -> u32 {
    const DAMAGE_PER_AMMO: u32 = 23;
    1 + base_damage
        .saturating_sub(DAMAGE_PER_AMMO)
        .div_ceil(2 * DAMAGE_PER_AMMO)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Target {
    #[serde(alias = "Nearest", alias = "Weakest")]
    Closest,
    #[serde(alias = "Armored")]
    Strongest,
    #[serde(alias = "Cluster")]
    Density,
    HeaviestArmor,
    // Older saves used `Weakest` as a name for `Closest`.
    #[serde(rename = "LowestHealth")]
    Weakest,
}

impl Target {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Closest => "Closest",
            Self::Strongest => "Strongest",
            Self::Density => "Density",
            Self::HeaviestArmor => "Armored",
            Self::Weakest => "Weakest",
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum AntiAirMode {
    #[default]
    Airborne,
    Ground,
    All,
}

impl AntiAirMode {
    pub(crate) const ALL: [Self; 3] = [Self::Airborne, Self::Ground, Self::All];

    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Airborne => "Airborne",
            Self::Ground => "Ground",
            Self::All => "All",
        }
    }

    fn is_airborne(&self) -> bool {
        *self == Self::Airborne
    }

    pub(super) fn allows(self, airborne: bool) -> bool {
        match self {
            Self::Airborne => airborne,
            Self::Ground => !airborne,
            Self::All => true,
        }
    }

    const fn fully_upgraded_speed(self) -> f32 {
        match self {
            Self::Airborne => 7.,
            Self::Ground => 5.,
            Self::All => 4.,
        }
    }

    fn base_speed(self, spec: &GunSpec) -> f32 {
        self.fully_upgraded_speed() / (Self::Airborne.fully_upgraded_speed() * spec.interval)
    }

    pub(crate) fn speed_range(self, spec: &GunSpec) -> (f32, f32) {
        let max = self.base_speed(spec);
        (max.round() * 0.5, (max * 2.).round() * 0.5)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum CannonRange {
    Close,
    #[default]
    Standard,
    Extended,
    Long,
    Maximum,
}

impl CannonRange {
    pub(crate) const ALL: [Self; 5] = [
        Self::Close,
        Self::Standard,
        Self::Long,
        Self::Extended,
        Self::Maximum,
    ];

    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Close => "Close",
            Self::Standard => "Standard",
            Self::Long => "Long",
            Self::Extended => "Extended",
            Self::Maximum => "Maximum",
        }
    }

    const fn range_multiplier(self) -> f32 {
        match self {
            Self::Close => 0.8,
            Self::Standard => 1.,
            Self::Long => 1.25,
            Self::Extended => 1.55,
            Self::Maximum => 1.8,
        }
    }

    pub(crate) const fn miss_chance(self) -> f32 {
        match self {
            Self::Close => 0.05,
            Self::Standard => 0.15,
            Self::Long => 0.30,
            Self::Extended => 0.45,
            Self::Maximum => 0.65,
        }
    }

    fn extra_ammo(self) -> u32 {
        Self::ALL.iter().position(|&range| range == self).unwrap() as u32
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Cadence {
    Half,
    ThreeQuarters,
    #[default]
    Full,
    FiveEighths,
    SevenEighths,
}

impl Cadence {
    pub(crate) const ALL: [Self; 5] = [
        Self::Half,
        Self::FiveEighths,
        Self::ThreeQuarters,
        Self::SevenEighths,
        Self::Full,
    ];

    const fn multiplier(self) -> f32 {
        match self {
            Self::Half => 0.5,
            Self::FiveEighths => 0.625,
            Self::ThreeQuarters => 0.75,
            Self::SevenEighths => 0.875,
            Self::Full => 1.,
        }
    }

    fn is_full(&self) -> bool {
        *self == Self::Full
    }

    pub(crate) fn interval(self, base: f32) -> f32 {
        base / self.multiplier()
    }

    const fn extra_ammo(self) -> u32 {
        // Even at full speed a turret fires less than once per second.
        match self {
            Self::Half | Self::FiveEighths => 0,
            Self::ThreeQuarters | Self::SevenEighths => 1,
            Self::Full => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[allow(clippy::enum_variant_names)] // Variant names are part of the save format.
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
    // Each additional whole shot per second or extra round selected in a salvo
    // adds one ammo to each projectile actually fired.
    fn ammo_per_round(&self, setting: u32) -> u32 {
        if setting == 0 {
            0
        } else {
            self.supply + setting - 1
        }
    }
}

impl Gun {
    pub(crate) const fn can_hit_air(self) -> bool {
        matches!(self, Self::HeavyMachineGun | Self::Turret)
    }

    pub(super) const fn can_target_yard(self) -> bool {
        matches!(
            self,
            Self::MachineGun | Self::HeavyMachineGun | Self::Turret | Self::Artillery
        )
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

    // The Armory lists all selectable settings, including salvos unlocked later.
    pub(crate) fn shot_supply_range(self) -> (u32, u32) {
        let spec = self.spec();
        let max = match self {
            Self::MachineGun | Self::Artillery => {
                spec.ammo_per_round(self.max_firing_speed().unwrap() as u32)
            }
            Self::Flamethrower => FLAME_FUEL[usize::from(MAX_FLAME_POWER)],
            Self::Mortar | Self::Missile => {
                let capacity = self.spec_at_level(MAX_GUN_LEVEL).max_salvo_size;
                spec.ammo_per_round(u32::from(capacity))
            }
            Self::Cannon => spec.supply + CannonRange::Maximum.extra_ammo(),
            Self::HeavyMachineGun => {
                spec.ammo_per_round(AntiAirMode::Airborne.speed_range(&spec).1 as u32)
            }
            Self::Turret => spec.supply + Cadence::Full.extra_ammo(),
        };
        (spec.supply, max)
    }

    pub(crate) fn watchtower_range_bonus(self, bonus: f32) -> f32 {
        match self {
            Self::Flamethrower => bonus * 0.6,
            _ => bonus,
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
            Self::Mortar => 0.08,
            Self::Missile => 0.12,
            _ => self.damage_kind().penetration(),
        }
    }

    #[cfg(test)]
    pub(crate) fn damage_multiplier(self, kind: Kind, boss: bool) -> f32 {
        self.damage_multiplier_with_penetration(kind, boss, self.penetration())
    }

    pub(super) fn damage_multiplier_with_penetration(
        self,
        kind: Kind,
        boss: bool,
        penetration: f32,
    ) -> f32 {
        let multiplier = kind.damage_multiplier_with_penetration(boss, penetration);
        multiplier
            * match self {
                Self::Flamethrower => 1. - kind.armor(boss),
                Self::Mortar | Self::Missile if boss => 0.70,
                Self::Turret if kind.flies() => 0.30,
                _ => 1.,
            }
    }

    pub(crate) const fn target_options(self) -> &'static [Target] {
        match self {
            Self::MachineGun => &[Target::Weakest, Target::Closest, Target::Strongest],
            Self::Artillery => &[Target::Closest, Target::Strongest, Target::HeaviestArmor],
            Self::HeavyMachineGun => &[],
            _ => &[Target::Closest, Target::Strongest, Target::Density],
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
        let level_index = level.clamp(1, MAX_GUN_LEVEL) - 1;
        let upgrades = f32::from(level_index);
        let damage_multiplier = 1. + upgrades * 0.34;
        match self {
            Self::MachineGun => {
                spec.damage += upgrades * 4.;
                spec.range += upgrades * 45.;
            }
            Self::Artillery => {
                spec.damage *= 1. + upgrades * 0.05;
                spec.penetration = (spec.penetration + upgrades * 0.10).min(1.);
                spec.range += upgrades * 140.;
            }
            Self::HeavyMachineGun => {
                spec.damage *= damage_multiplier;
                spec.interval /= 1. + upgrades * ANTI_AIR_RATE_GAIN_PER_LEVEL;
            }
            Self::Flamethrower => {
                spec.damage *= damage_multiplier;
                spec.splash += upgrades * 6.;
            }
            Self::Missile => {
                spec.interval /= 1. + upgrades * 0.12;
                spec.range += upgrades * 24.;
            }
            Self::Cannon | Self::Mortar | Self::Turret => {
                spec.damage *= damage_multiplier;
                spec.range += upgrades * 24.;
            }
        }
        match self {
            Self::Mortar => spec.max_salvo_size = MORTAR_SALVO_SIZES[usize::from(level_index)],
            Self::Turret => spec.interval /= 1. + upgrades * TURRET_RATE_GAIN_PER_LEVEL,
            Self::Missile => spec.max_salvo_size = MISSILE_SALVO_SIZES[usize::from(level_index)],
            _ => {}
        }
        spec
    }

    pub const fn spec(self) -> GunSpec {
        let (name, image, role, build, interval, range, damage, splash, speed) = match self {
            Self::MachineGun => (
                "Machine gun",
                "machine-gun",
                "Fast single-target fire against light ground enemies.",
                30,
                0.27,
                180.,
                24,
                0.,
                1550.,
            ),
            Self::Cannon => (
                "Cannon",
                "canon",
                "Short-range shells with a small blast against ground targets.",
                42,
                0.68,
                320.,
                53,
                42.,
                1200.,
            ),
            Self::HeavyMachineGun => (
                "Anti-air gun",
                "aaa",
                "High damage against flyers. Fires fastest in Airborne mode.",
                56,
                (1. + (MAX_GUN_LEVEL - 1) as f32 * ANTI_AIR_RATE_GAIN_PER_LEVEL)
                    / AntiAirMode::Airborne.fully_upgraded_speed(),
                345.,
                31,
                0.,
                1650.,
            ),
            Self::Flamethrower => (
                "Flamethrower",
                "flamethrower",
                "Area fire against unarmored ground enemies.",
                62,
                0.42,
                90.,
                60,
                64.,
                760.,
            ),
            Self::Artillery => (
                "Artillery",
                "artillery",
                "Heavy armor-piercing shot against a single ground target.",
                64,
                0.95,
                810.,
                155,
                0.,
                2200.,
            ),
            Self::Mortar => (
                "Mortar",
                "mortar",
                "Long-range shell salvos against ground hordes. Weak against armor and tougher brood.",
                78,
                1.58,
                940.,
                145,
                104.,
                520.,
            ),
            Self::Turret => (
                "Turret",
                "turret",
                "Pierces armor and passes through kills. Deals 30% damage to flyers.",
                95,
                1.40,
                790.,
                320,
                0.,
                1850.,
            ),
            Self::Missile => (
                "Missile launcher",
                "missile-launcher",
                "Long-range blasts against ground hordes. Weak against armor and tougher brood.",
                110,
                1.85,
                1060.,
                200,
                114.,
                720.,
            ),
        };
        GunSpec {
            name,
            image,
            role,
            build,
            supply: match self {
                Self::Flamethrower => FLAME_FUEL[1],
                _ => ammo_for_damage(damage),
            },
            interval,
            range,
            damage: damage as f32,
            penetration: self.penetration(),
            max_salvo_size: match self {
                Self::Mortar => MORTAR_SALVO_SIZES[0],
                Self::Missile => MISSILE_SALVO_SIZES[0],
                _ => 0,
            },
            splash,
            speed,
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
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    hold_fire: bool,
    #[serde(default, skip_serializing_if = "Cadence::is_full")]
    cadence: Cadence,
    // Position between the mode's minimum and maximum rates.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    anti_air_cadence: Option<f32>,
    #[serde(default, skip_serializing_if = "AntiAirMode::is_airborne")]
    pub(crate) anti_air_mode: AntiAirMode,
    #[serde(default, rename = "air_only", skip_serializing)]
    legacy_air_only: bool,
    #[serde(
        default,
        alias = "machine_gun_firing_speed",
        skip_serializing_if = "Option::is_none"
    )]
    pub(super) firing_speed: Option<f32>,
    #[serde(
        default,
        alias = "missile_salvo",
        skip_serializing_if = "Option::is_none"
    )]
    pub(crate) salvo_size: Option<u8>,
    #[serde(default)]
    pub(crate) cannon_range: CannonRange,
    #[serde(default, rename = "level", skip_serializing)]
    pub(super) legacy_level: u8,
    #[serde(default, alias = "heavy")]
    pub(super) high_flame: bool,
    // Older saves stored this setting as the original fuel multiplier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) flame_power: Option<u8>,
    pub cooldown: f32,
    pub recoil: f32,
}

impl Mount {
    pub(crate) fn new(pos: Vec2, outward: Vec2, gun: Option<Gun>) -> Self {
        Self {
            pos,
            outward,
            aim: outward,
            gun,
            target: gun.map_or(Target::Closest, Gun::default_target),
            rate: Rate::Normal,
            hold_fire: false,
            cadence: Cadence::Full,
            anti_air_cadence: None,
            anti_air_mode: AntiAirMode::Airborne,
            legacy_air_only: false,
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

    pub(super) fn copy_firing_settings(&mut self, source: Self) {
        self.target = source.target;
        self.rate = source.rate;
        self.hold_fire = source.hold_fire;
        self.cadence = source.cadence;
        self.anti_air_cadence = source.anti_air_cadence;
        self.anti_air_mode = source.anti_air_mode;
        self.firing_speed = source.firing_speed;
        self.salvo_size = source.salvo_size;
        self.cannon_range = source.cannon_range;
        self.high_flame = source.high_flame;
        self.flame_power = source.flame_power;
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

    pub(super) fn turn_toward(&mut self, aim: Vec2, max_turn: f32) -> bool {
        let turn = self.aim.angle_to(aim);
        if turn.abs() <= max_turn {
            self.aim = aim;
            true
        } else {
            self.aim = self
                .aim
                .rotate(Vec2::from_angle(turn.clamp(-max_turn, max_turn)));
            false
        }
    }

    pub(crate) fn shots_per_salvo(self, spec: &GunSpec) -> u8 {
        // Launchers in older saves fired once unless their fire rate was set to Hold.
        self.salvo_size
            .unwrap_or(u8::from(self.rate != Rate::Hold))
            .min(spec.max_salvo_size)
    }

    pub(crate) fn target_priority(self, gun: Gun) -> Target {
        match gun {
            Gun::HeavyMachineGun => Target::Closest,
            Gun::MachineGun if self.rate != Rate::Normal => gun.default_target(),
            Gun::MachineGun | Gun::Turret => self.target,
            _ if gun.target_options().contains(&self.target) => self.target,
            _ => gun.default_target(),
        }
    }

    pub(super) fn salvo_tube(self, gun: Gun, index: usize) -> Vec2 {
        let (pixel, image_size, (size, offset)) = match gun {
            Gun::Mortar => (MORTAR_TUBES[index], Vec2::new(134., 142.), MORTAR_SPRITE),
            Gun::Missile => (
                MISSILE_TUBES[index],
                Vec2::new(200., 170.),
                MISSILE_LAUNCHER_SPRITE,
            ),
            _ => unreachable!("Only salvo weapons have multiple tubes"),
        };
        let mouth = (pixel / image_size - Vec2::splat(0.5)) * Vec2::new(size.x, -size.y);
        let recoiled = (mouth + offset - Vec2::Y * MOUNT_RECOIL_DISTANCE) * MOUNT_WEAPON_SCALE;
        self.pos + Vec2::from_angle(Vec2::Y.angle_to(self.aim)).rotate(recoiled)
    }

    pub(super) fn set_anti_air_mode(&mut self, mode: AntiAirMode, spec: &GunSpec) {
        self.cooldown *=
            self.anti_air_speed(self.anti_air_mode, spec) / self.anti_air_speed(mode, spec);
        self.anti_air_mode = mode;
        self.rate = Rate::Normal;
    }

    pub(crate) fn anti_air_speed(self, mode: AntiAirMode, spec: &GunSpec) -> f32 {
        let (min, max) = mode.speed_range(spec);
        let speed = self
            .anti_air_cadence
            .filter(|position| (0. ..=1.).contains(position))
            .map_or_else(
                || mode.base_speed(spec) * self.cadence.multiplier(),
                |position| min + position * (max - min),
            );
        ((speed * 2.).round() * 0.5).clamp(min, max)
    }

    fn set_anti_air_speed(&mut self, speed: f32, spec: &GunSpec) {
        let (min, max) = self.anti_air_mode.speed_range(spec);
        let speed = ((speed * 2.).round() * 0.5).clamp(min, max);
        self.cooldown *= self.anti_air_speed(self.anti_air_mode, spec) / speed;
        self.anti_air_cadence = Some((speed - min) / (max - min));
    }

    fn resume_fire(&mut self, gun: Gun, spec: &GunSpec) {
        self.hold_fire = false;
        if self.shot_interval(gun, spec).is_none() {
            FiringSetting::tuning(*self, gun, spec).apply_tuning(self, gun, spec);
        }
        if self.rate == Rate::Hold {
            self.rate = Rate::Normal;
        }
    }

    pub(crate) fn restore_legacy_anti_air_mode(&mut self) {
        self.anti_air_mode = if self.legacy_air_only {
            AntiAirMode::Airborne
        } else {
            AntiAirMode::All
        };
    }

    pub(crate) fn firing_speed(self, spec: &GunSpec, limit: f32) -> f32 {
        let speed = self
            .firing_speed
            .filter(|speed| speed.is_finite())
            .unwrap_or_else(|| match (self.gun, self.rate) {
                (_, Rate::Hold) => 0.,
                (Some(Gun::MachineGun), Rate::Normal) => 2.,
                _ => (spec.interval * self.rate.interval()).recip(),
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

    pub(crate) fn turret_interval(self, spec: &GunSpec) -> f32 {
        self.cadence.interval(spec.interval)
    }

    pub(crate) fn shot_interval(self, gun: Gun, spec: &GunSpec) -> Option<f32> {
        if self.hold_fire {
            return None;
        }
        if let Some(limit) = gun.max_firing_speed() {
            let speed = self.firing_speed(spec, limit);
            return (speed > 0.).then(|| speed.recip());
        }
        match gun {
            Gun::Flamethrower => (self.flame_power() > 0).then_some(spec.interval),
            Gun::Mortar | Gun::Missile => (self.shots_per_salvo(spec) > 0).then_some(spec.interval),
            _ if self.rate == Rate::Hold => None,
            Gun::HeavyMachineGun => Some(self.anti_air_speed(self.anti_air_mode, spec).recip()),
            Gun::Turret => Some(self.turret_interval(spec)),
            _ => Some(spec.interval),
        }
    }

    pub(crate) fn shot_supply(self, spec: &GunSpec) -> u32 {
        match self.gun {
            Some(gun @ (Gun::MachineGun | Gun::Artillery)) => {
                let speed = self.firing_speed(spec, gun.max_firing_speed().unwrap());
                spec.ammo_per_round(speed as u32)
            }
            Some(Gun::Mortar | Gun::Missile) => {
                spec.ammo_per_round(u32::from(self.shots_per_salvo(spec)))
            }
            Some(Gun::Flamethrower) => FLAME_FUEL[usize::from(self.flame_power())],
            Some(Gun::Cannon) => spec.supply + self.cannon_range.extra_ammo(),
            Some(gun @ Gun::HeavyMachineGun) => {
                // Price the saved mode and slider position at the unupgraded rate.
                let base_speed = self.anti_air_speed(self.anti_air_mode, &gun.spec());
                spec.ammo_per_round(base_speed as u32)
            }
            Some(Gun::Turret) => spec.supply + self.cadence.extra_ammo(),
            None => spec.supply,
        }
    }

    pub(crate) fn weapon_range(self, spec: &GunSpec, bonus_range: f32) -> f32 {
        let bonus_range = self
            .gun
            .map_or(bonus_range, |gun| gun.watchtower_range_bonus(bonus_range));
        let range = spec.range + bonus_range;
        match self.gun {
            Some(Gun::Cannon) => range * self.cannon_range.range_multiplier(),
            Some(Gun::Flamethrower) => range * self.flame_range_multiplier(),
            _ => range,
        }
    }

    pub(crate) fn weapon_damage(self, spec: &GunSpec) -> f32 {
        match self.gun {
            Some(Gun::Flamethrower) => {
                let extra_power = self.flame_power().saturating_sub(1);
                spec.damage * (1. + 0.25 * f32::from(extra_power))
            }
            _ => spec.damage,
        }
    }

    pub(super) fn direct_fire_bounds(self) -> Aabb2d {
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

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) enum FiringSetting {
    Speed(f32),
    FlamePower(u8),
    SalvoSize(u8),
    Target(Target),
    CannonRange(CannonRange),
    Hold,
    AntiAir(AntiAirMode),
    Cadence(Cadence),
}

impl FiringSetting {
    pub(crate) fn tuning(mount: Mount, gun: Gun, spec: &GunSpec) -> Self {
        match gun {
            Gun::MachineGun | Gun::Artillery => Self::Speed(
                mount
                    .firing_speed(spec, gun.max_firing_speed().unwrap())
                    .max(1.),
            ),
            Gun::Flamethrower => Self::FlamePower(mount.flame_power().max(1)),
            Gun::Mortar | Gun::Missile => Self::SalvoSize(mount.shots_per_salvo(spec).max(1)),
            Gun::Cannon => Self::CannonRange(mount.cannon_range),
            Gun::HeavyMachineGun => Self::Speed(mount.anti_air_speed(mount.anti_air_mode, spec)),
            Gun::Turret => Self::Cadence(mount.cadence),
        }
    }

    pub(crate) fn focus(mount: Mount, gun: Gun, spec: &GunSpec) -> Self {
        if mount.shot_interval(gun, spec).is_none() {
            Self::Hold
        } else if gun == Gun::HeavyMachineGun {
            Self::AntiAir(mount.anti_air_mode)
        } else {
            Self::Target(mount.target_priority(gun))
        }
    }

    pub(super) fn supports(self, gun: Gun) -> bool {
        match self {
            Self::Speed(speed) if gun == Gun::HeavyMachineGun => {
                (1. ..=AntiAirMode::Airborne.fully_upgraded_speed()).contains(&speed)
            }
            Self::Speed(speed) => gun
                .max_firing_speed()
                .is_some_and(|max| (1. ..=max).contains(&speed)),
            Self::FlamePower(power) => {
                (1..=MAX_FLAME_POWER).contains(&power) && gun == Gun::Flamethrower
            }
            Self::SalvoSize(size) => (1..=10).contains(&size) && gun.fires_salvos(),
            Self::Target(target) => gun.target_options().contains(&target),
            Self::CannonRange(_) => gun == Gun::Cannon,
            Self::Hold => true,
            Self::AntiAir(_) => gun == Gun::HeavyMachineGun,
            Self::Cadence(_) => gun == Gun::Turret,
        }
    }

    pub(crate) fn apply(self, mount: &mut Mount, gun: Gun, spec: &GunSpec) {
        match self {
            Self::Hold => mount.hold_fire = true,
            Self::Target(target) => {
                mount.resume_fire(gun, spec);
                // Preserve rates inherited from older machine gun presets when choosing a target.
                if gun == Gun::MachineGun && mount.rate != Rate::Normal {
                    mount.firing_speed =
                        Some(mount.firing_speed(spec, gun.max_firing_speed().unwrap()));
                    mount.rate = Rate::Normal;
                }
                mount.target = target;
            }
            Self::AntiAir(mode) => {
                mount.set_anti_air_mode(mode, spec);
                mount.resume_fire(gun, spec);
            }
            tuning => {
                // Preserve the hold state when tuning weapons saved with a zero setting.
                mount.hold_fire = mount.shot_interval(gun, spec).is_none();
                tuning.apply_tuning(mount, gun, spec);
            }
        }
    }

    pub(crate) fn apply_tuning(self, mount: &mut Mount, gun: Gun, spec: &GunSpec) {
        match self {
            Self::Speed(speed) if gun == Gun::HeavyMachineGun => {
                mount.set_anti_air_speed(speed, spec);
            }
            Self::Speed(speed) => {
                mount.set_firing_speed(spec, gun.max_firing_speed().unwrap(), speed);
            }
            Self::FlamePower(power) => mount.set_flame_power(power),
            Self::SalvoSize(size) => mount.salvo_size = Some(size.min(spec.max_salvo_size)),
            Self::CannonRange(range) => mount.cannon_range = range,
            Self::Cadence(cadence) => {
                mount.cooldown *= mount.cadence.multiplier() / cadence.multiplier();
                mount.cadence = cadence;
            }
            _ => unreachable!("Only weapon tuning settings can be used with the slider"),
        }
    }
}

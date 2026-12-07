use bevy::prelude::*;

use crate::expeditions::Expeditions;

#[cfg(test)]
#[path = "../tests/battle.rs"]
mod tests;

pub const FIELD: f32 = 900.0;
pub const FORT: f32 = 224.0;
pub const FENCE: f32 = 319.0;
pub const HOME: Vec2 = Vec2::new(145.0, 0.0);
pub const LIGHT_POSITION: Vec2 = Vec2::new(112., 83.);
pub const LIGHT_RANGE: f32 = 605.;

#[derive(Clone, Copy, PartialEq, Eq)]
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

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Work {
    Balanced,
    Ammo,
    Fuel,
    Scrap,
}

impl Work {
    pub const ALL: [Self; 4] = [Self::Balanced, Self::Ammo, Self::Fuel, Self::Scrap];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Balanced => "Balanced",
            Self::Ammo => "Ammunition",
            Self::Fuel => "Fuel refining",
            Self::Scrap => "Salvage",
        }
    }

    pub fn output(self, population: u32) -> [u32; 3] {
        let workers = match self {
            Self::Balanced => [9, 2, 2],
            Self::Ammo => [14, 1, 1],
            Self::Fuel => [7, 4, 1],
            Self::Scrap => [7, 1, 4],
        };
        [
            48 + workers[0] * population,
            9 + workers[1] * population,
            8 + workers[2] * population,
        ]
    }
}

#[derive(Default)]
pub struct Perimeter {
    pub health: f32,
    pub built: bool,
    pub electric: bool,
    charge: f32,
}

impl Perimeter {
    pub const HP: f32 = 265.;
    pub fn intact(&self) -> bool {
        self.built && self.health > 0.
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TrapKind {
    Mine,
    Pit,
    Fire,
}

impl TrapKind {
    pub const ALL: [Self; 3] = [Self::Mine, Self::Pit, Self::Fire];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Mine => "Mine",
            Self::Pit => "Pit",
            Self::Fire => "Fire trap",
        }
    }

    pub const fn cost(self) -> [u32; 3] {
        match self {
            Self::Mine => [12, 4, 0],
            Self::Pit => [17, 0, 0],
            Self::Fire => [19, 0, 9],
        }
    }
}

pub struct Trap {
    pub id: u64,
    pub pos: Vec2,
    pub kind: TrapKind,
    pub charges: u8,
    cooldown: f32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Barrier {
    Fence,
    Wall,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Day,
    Night,
    Lost,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Nearest,
    Strongest,
    Weakest,
    Cluster,
}

impl Target {
    pub const ALL: [Self; 4] = [Self::Nearest, Self::Strongest, Self::Weakest, Self::Cluster];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Nearest => "Nearest",
            Self::Strongest => "Strongest",
            Self::Weakest => "Weakest",
            Self::Cluster => "Horde density",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

    pub const fn spec(self) -> GunSpec {
        let (name, image, role, build, supply, interval, range, damage, splash, speed) = match self
        {
            Self::MachineGun => (
                "Machine gun",
                "machine-gun",
                "Fast single-target fire",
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
                "Heavy direct fire",
                42,
                2,
                0.78,
                415.,
                53.,
                32.,
                1200.,
            ),
            Self::Rotary => (
                "Rotary turret",
                "turret",
                "High-volume crowd control",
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
                "Short-range fuel stream",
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
                "Arcing, area-damage shells",
                64,
                3,
                1.58,
                640.,
                82.,
                104.,
                520.,
            ),
            Self::Artillery => (
                "Artillery",
                "artillery",
                "Long-range shells",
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
                "Wide-area burst",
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
                "Fast fragmentation against clustered infected",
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
    pub const ALL: [Self; 10] = [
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
    ];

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

#[derive(Clone, Copy)]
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

#[derive(Clone, Copy)]
pub enum EnemyState {
    Emerging(f32),
    Advance,
    Attack {
        time: f32,
        landed: bool,
        barrier: Barrier,
    },
    Dead(f32),
}

pub struct Enemy {
    pub id: u64,
    pub pos: Vec2,
    pub facing: Vec2,
    pub life: f32,
    pub max_life: f32,
    pub kind: Kind,
    pub boss: bool,
    pub age: f32,
    pub damage_flash: f32,
    pub slow: f32,
    pub burn: f32,
    pub state: EnemyState,
}

impl Enemy {
    fn available(&self) -> bool {
        matches!(self.state, EnemyState::Advance | EnemyState::Attack { .. })
    }
}

pub struct Shot {
    pub id: u64,
    pub gun: Gun,
    pub start: Vec2,
    pub end: Vec2,
    pub elapsed: f32,
    pub duration: f32,
    pub damage: f32,
    pub splash: f32,
    pub target: u64,
    pub arc: f32,
}

impl Shot {
    pub fn position(&self) -> (Vec2, f32) {
        let t = (self.elapsed / self.duration).clamp(0., 1.);
        (self.start.lerp(self.end, t), self.arc * 4.0 * t * (1.0 - t))
    }
}

#[derive(Clone, Copy)]
pub enum FxKind {
    Muzzle(Gun),
    Blast(Gun),
    Hit,
    Dirt,
    MineBlast,
    Shock,
    TrapFire,
}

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
    Shot,
    Heavy,
    Blast,
}

#[derive(Resource)]
pub struct Battle {
    pub name: String,
    pub practice: bool,
    pub phase: Phase,
    pub night: u32,
    pub time: f32,
    pub duration: f32,
    pub wall: f32,
    pub wall_max: f32,
    pub wall_level: u32,
    pub material: Material,
    pub fence: Perimeter,
    pub traps: Vec<Trap>,
    pub tower: bool,
    pub searchlight: bool,
    pub beam: bool,
    pub beam_aim: Vec2,
    beam_fuel: f32,
    pub population: u32,
    pub arrivals: u32,
    pub work: Work,
    pub last_production: [u32; 3],
    pub expeditions: Expeditions,
    pub ammo: u32,
    pub fuel: u32,
    pub scrap: u32,
    pub kills: u32,
    pub night_kills: u32,
    pub mounts: Vec<Mount>,
    pub enemies: Vec<Enemy>,
    pub shots: Vec<Shot>,
    pub effects: Vec<Fx>,
    pub sounds: Vec<Sound>,
    pub light: f32,
    pub boss_warning: f32,
    pub total_time: f32,
    spawn_count: u32,
    next_spawn: f32,
    boss_sent: bool,
    next_id: u64,
    random: u64,
}

impl Battle {
    pub fn new(name: String, practice: bool) -> Self {
        let direction = [Vec2::Y, Vec2::X, Vec2::NEG_Y, Vec2::NEG_X];
        let mounts = direction
            .into_iter()
            .flat_map(|outward| {
                let tangent = Vec2::new(outward.y, -outward.x);
                [-135., 0., 135.].into_iter().map(move |offset| Mount {
                    pos: outward * FORT + tangent * offset,
                    outward,
                    aim: outward,
                    gun: (offset == 0.).then_some(if outward == Vec2::Y {
                        Gun::Mortar
                    } else if outward == Vec2::NEG_Y {
                        Gun::Cannon
                    } else {
                        Gun::MachineGun
                    }),
                    target: if outward == Vec2::Y {
                        Target::Cluster
                    } else {
                        Target::Nearest
                    },
                    rate: Rate::Normal,
                    level: 1,
                    heavy: false,
                    cooldown: 0.,
                    recoil: 0.,
                })
            })
            .collect();
        Self {
            name,
            practice,
            phase: Phase::Day,
            night: 1,
            time: 0.,
            duration: 0.,
            wall: 640.,
            wall_max: 640.,
            wall_level: 1,
            material: Material::Wood,
            fence: Perimeter::default(),
            traps: Vec::new(),
            tower: false,
            searchlight: false,
            beam: false,
            beam_aim: Vec2::Y,
            beam_fuel: 0.,
            population: 16,
            arrivals: 0,
            work: Work::Balanced,
            last_production: [0; 3],
            expeditions: Expeditions::default(),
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
        self.phase = Phase::Night;
        self.duration =
            if self.practice { 28. } else { 45. } + ((self.night - 1) as f32 * 2.).min(12.);
        self.time = 0.;
        self.next_spawn = 0.15;
        self.spawn_count = 0;
        self.night_kills = 0;
        self.boss_sent = false;
    }

    pub fn hostiles(&self) -> usize {
        self.enemies
            .iter()
            .filter(|e| !matches!(e.state, EnemyState::Dead(_)))
            .count()
    }

    pub fn install(&mut self, slot: usize, gun: Gun) -> bool {
        let Some(mount) = self.mounts.get_mut(slot) else {
            return false;
        };
        let price = gun.spec().build;
        if self.phase != Phase::Day || mount.gun.is_some() || self.scrap < price {
            return false;
        }
        self.scrap -= price;
        mount.gun = Some(gun);
        mount.target = if gun.spec().splash > 65. {
            Target::Cluster
        } else {
            Target::Nearest
        };
        true
    }

    pub fn upgrade_gun(&mut self, slot: usize) {
        let Some(mount) = self.mounts.get_mut(slot) else {
            return;
        };
        let cost = 25 * u32::from(mount.level);
        if self.phase == Phase::Day && mount.gun.is_some() && mount.level < 4 && self.scrap >= cost
        {
            mount.level += 1;
            self.scrap -= cost;
        }
    }

    pub fn repair(&mut self) {
        if self.phase == Phase::Day && self.wall < self.wall_max && self.scrap >= 12 {
            self.scrap -= 12;
            self.wall = (self.wall + 155.).min(self.wall_max);
        }
    }

    pub fn reinforce(&mut self) {
        let cost = self.wall_level * 32;
        if self.phase == Phase::Day && self.scrap >= cost {
            self.scrap -= cost;
            self.wall_level += 1;
            self.wall_max += 165.;
            self.wall += 165.;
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
        self.wall_max += health;
        self.wall += health;
    }

    pub fn build_fence(&mut self) {
        if self.phase == Phase::Day && !self.fence.built && self.scrap >= 39 {
            self.scrap -= 39;
            self.fence.built = true;
            self.fence.health = Perimeter::HP;
        }
    }

    pub fn repair_fence(&mut self) {
        if self.phase == Phase::Day
            && self.fence.built
            && self.fence.health < Perimeter::HP
            && self.scrap >= 15
        {
            self.scrap -= 15;
            self.fence.health = Perimeter::HP;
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

    pub fn build_tower(&mut self) {
        if self.phase == Phase::Day && !self.tower && self.scrap >= 55 {
            self.scrap -= 55;
            self.tower = true;
        }
    }

    pub fn build_light(&mut self) {
        if self.phase == Phase::Day && !self.searchlight && self.scrap >= 44 {
            self.scrap -= 44;
            self.searchlight = true;
        }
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
            && self
                .traps
                .iter()
                .all(|trap| trap.pos.distance_squared(pos) > 48. * 48.)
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
            charges: if kind == TrapKind::Pit { 5 } else { 1 },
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

    pub fn tick(&mut self, dt: f32) {
        if self.phase == Phase::Lost {
            return;
        }
        self.total_time += dt;
        let wanted = if self.phase == Phase::Night { 0.0 } else { 1.0 };
        self.light += (wanted - self.light) * (1.0 - (-2.1 * dt).exp());
        self.boss_warning = (self.boss_warning - dt).max(0.);
        for fx in &mut self.effects {
            fx.age += dt;
        }
        self.effects.retain(|fx| fx.age < fx.life);
        if self.phase == Phase::Night {
            self.time += dt;
            self.spawn_wave();
        }
        self.move_enemies(dt);
        if self.phase != Phase::Night {
            return;
        }
        if self.wall <= 0. {
            self.phase = Phase::Lost;
            self.beam = false;
            return;
        }
        self.defenses(dt);
        self.fire(dt);
        self.projectiles(dt);
        if self.time >= self.duration && self.hostiles() == 0 {
            self.phase = Phase::Day;
            self.shots.clear();
            self.beam = false;
            self.night += 1;
            self.arrivals = 2 + self.night.div_ceil(2).min(6);
            self.population += self.arrivals;
            self.resolve_expeditions();
            self.last_production = self.work.output(self.population);
            self.ammo += self.last_production[0];
            self.fuel += self.last_production[1];
            self.scrap += self.last_production[2];
        }
    }

    fn spawn_wave(&mut self) {
        if !self.boss_sent && self.time >= self.duration - 5.2 {
            self.boss_sent = true;
            self.boss_warning = 5.0;
            let boss = [Kind::Ogre, Kind::Bear, Kind::Warden][(self.night as usize - 1) % 3];
            self.spawn(boss, true);
        }
        if self.time < self.next_spawn || self.time > self.duration - 5.3 {
            return;
        }
        let interval =
            (1.02 - (self.night - 1) as f32 * 0.081 - 0.34 * self.time / self.duration).max(0.28);
        self.next_spawn += interval;
        for i in 0..(1 + self.night.saturating_sub(1).min(9) / 3) {
            self.spawn_count += 1;
            let index = self.spawn_count;
            let kind = if index % 12 == 0 {
                Kind::Burrower
            } else if self.night >= 3 && index % 11 == 0 {
                Kind::Warden
            } else if self.night >= 2 && index % 13 == 0 {
                Kind::Bear
            } else if self.night >= 2 && index % 8 == 0 {
                Kind::Feral
            } else if index % 7 == 0 {
                Kind::Crawler
            } else if index % 5 == 0 {
                Kind::Hound
            } else if index % 4 == 0 {
                Kind::Husk
            } else if (index + i) % 3 == 0 {
                Kind::Runner
            } else {
                Kind::Walker
            };
            self.spawn(kind, false);
        }
    }

    fn spawn(&mut self, kind: Kind, boss: bool) {
        let side = if boss && self.night == 1 {
            Vec2::Y
        } else {
            [Vec2::Y, Vec2::X, Vec2::NEG_Y, Vec2::NEG_X]
                [(self.spawn_count as usize + (self.rand() * 4.) as usize) % 4]
        };
        let tangent = Vec2::new(side.y, -side.x);
        let offset = (self.rand() * 2. - 1.) * if boss { 124. } else { FIELD - 35. };
        let digging = kind == Kind::Burrower;
        let pos = if digging {
            side * (FORT + 64. + self.rand() * 155.) + tangent * offset.clamp(-195., 195.)
        } else if boss {
            side * (FORT + 385.) + tangent * offset
        } else {
            side * (FIELD - 9.) + tangent * offset
        };
        let id = self.id();
        let health = kind.spec().health
            * (1. + 0.16 * (self.night - 1) as f32)
            * if boss { 1.42 } else { 1. };
        self.enemies.push(Enemy {
            id,
            pos,
            facing: (-pos).normalize_or_zero(),
            life: health,
            max_life: health,
            kind,
            boss,
            age: 0.,
            damage_flash: 0.,
            slow: 0.,
            burn: 0.,
            state: if digging {
                EnemyState::Emerging(0.)
            } else {
                EnemyState::Advance
            },
        });
        if digging {
            self.effect(FxKind::Dirt, pos, Vec2::Y, 1.12, 45.);
        }
    }

    fn move_enemies(&mut self, dt: f32) {
        let mut wall_loss = 0.0;
        let mut fence_loss = 0.0;
        let fence_intact = self.fence.intact();
        let power = 1.0 + 0.13 * (self.night - 1) as f32;
        for enemy in &mut self.enemies {
            enemy.age += dt;
            enemy.damage_flash = (enemy.damage_flash - dt).max(0.0);
            enemy.slow = (enemy.slow - dt).max(0.);
            if enemy.burn > 0. && enemy.available() {
                enemy.burn = (enemy.burn - dt).max(0.);
                if let Some(scrap) = hit_enemy(enemy, 19. * dt) {
                    self.kills += 1;
                    self.night_kills += 1;
                    self.scrap += scrap;
                    continue;
                }
            }
            let spec = enemy.kind.spec();
            match &mut enemy.state {
                EnemyState::Emerging(time) => {
                    *time += dt;
                    if *time >= 1.12 {
                        enemy.state = EnemyState::Advance;
                    }
                }
                EnemyState::Advance => {
                    let outside_fence = fence_intact && enemy.pos.abs().max_element() > FENCE - 4.;
                    let edge = Vec2::splat(if outside_fence { FENCE } else { FORT });
                    let toward = enemy.pos.clamp(-edge, edge) - enemy.pos;
                    let stop = 12. + spec.size * 0.14;
                    if toward.length() <= stop + 0.1 {
                        enemy.state = EnemyState::Attack {
                            time: 0.,
                            landed: false,
                            barrier: if outside_fence {
                                Barrier::Fence
                            } else {
                                Barrier::Wall
                            },
                        };
                    } else {
                        enemy.facing = toward.normalize_or_zero();
                        let speed = spec.speed * if enemy.slow > 0. { 0.43 } else { 1. };
                        enemy.pos += enemy.facing * (speed * dt).min(toward.length() - stop);
                    }
                }
                EnemyState::Attack {
                    time,
                    landed,
                    barrier,
                } => {
                    if *barrier == Barrier::Fence && !fence_intact {
                        enemy.state = EnemyState::Advance;
                        continue;
                    }
                    *time += dt;
                    if *time >= spec.interval * 0.48 && !*landed {
                        let hit = spec.damage * power * if enemy.boss { 1.55 } else { 1. };
                        match barrier {
                            Barrier::Fence => fence_loss += hit,
                            Barrier::Wall => wall_loss += hit,
                        }
                        *landed = true;
                    }
                    if *time >= spec.interval {
                        *time -= spec.interval;
                        *landed = false;
                    }
                }
                EnemyState::Dead(time) => *time += dt,
            }
        }
        self.wall = (self.wall - wall_loss * self.material.protection()).max(0.);
        self.fence.health = (self.fence.health - fence_loss).max(0.);
        self.enemies
            .retain(|enemy| !matches!(enemy.state, EnemyState::Dead(time) if time >= 3.2));
    }

    fn defenses(&mut self, dt: f32) {
        self.beam = false;
        if self.searchlight
            && self.fuel > 0
            && let Some(target) = self
                .enemies
                .iter()
                .filter(|enemy| {
                    enemy.available()
                        && enemy.pos.distance_squared(LIGHT_POSITION) < LIGHT_RANGE * LIGHT_RANGE
                })
                .min_by(|a, b| {
                    a.pos
                        .distance_squared(LIGHT_POSITION)
                        .total_cmp(&b.pos.distance_squared(LIGHT_POSITION))
                })
        {
            let direction = (target.pos - LIGHT_POSITION).normalize_or_zero();
            self.beam_aim = self.beam_aim.rotate(Vec2::from_angle(
                self.beam_aim.angle_to(direction).clamp(-dt * 2.8, dt * 2.8),
            ));
            self.beam_fuel += dt;
            if self.beam_fuel >= 4. {
                self.beam_fuel -= 4.;
                self.fuel -= 1;
            }
            self.beam = true;
        }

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
                            && let Some(scrap) = hit_enemy(enemy, 150. - distance * 0.7)
                        {
                            self.kills += 1;
                            self.night_kills += 1;
                            self.scrap += scrap;
                        }
                    }
                    self.effect(FxKind::MineBlast, pos, Vec2::Y, 0.68, 175.);
                    self.sounds.push(Sound::Blast);
                }
                TrapKind::Pit => {
                    let enemy = &mut self.enemies[target];
                    enemy.slow = 4.5;
                    if let Some(scrap) = hit_enemy(enemy, 28.) {
                        self.kills += 1;
                        self.night_kills += 1;
                        self.scrap += scrap;
                    }
                    self.effect(FxKind::Dirt, pos, Vec2::Y, 0.6, 48.);
                }
                TrapKind::Fire => {
                    self.effect(FxKind::TrapFire, pos, Vec2::Y, 3.8, 138.);
                }
            }
        }
        for fire in self
            .effects
            .iter()
            .filter(|fx| matches!(fx.kind, FxKind::TrapFire))
        {
            for enemy in &mut self.enemies {
                if enemy.available() && enemy.pos.distance_squared(fire.pos) < 65. * 65. {
                    enemy.burn = 2.8;
                }
            }
        }
    }

    fn fire(&mut self, dt: f32) {
        for i in 0..self.mounts.len() {
            let mut mount = self.mounts[i];
            mount.cooldown = (mount.cooldown - dt).max(0.);
            mount.recoil = (mount.recoil - dt * 5.4).max(0.);
            if let Some(gun) = mount.gun {
                let spec = gun.spec();
                if mount.rate != Rate::Hold
                    && let Some(target) = choose_target(
                        &self.enemies,
                        &mount,
                        &spec,
                        if self.tower { 92. } else { 0. },
                    )
                {
                    let id = target.id;
                    let pos = target.pos;
                    let lit = (pos - LIGHT_POSITION)
                        .normalize_or_zero()
                        .dot(self.beam_aim)
                        >= 0.954
                        && self.beam
                        && pos.distance_squared(LIGHT_POSITION) <= LIGHT_RANGE * LIGHT_RANGE;
                    let range = mount.pos.distance(pos);
                    let duration = (range / spec.speed).clamp(0.06, 1.3);
                    let speed = if matches!(target.state, EnemyState::Advance) {
                        target.kind.spec().speed * if target.slow > 0. { 0.43 } else { 1. }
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
                    let price = spec.supply + u32::from(mount.heavy);
                    let stock = if gun == Gun::Flamethrower {
                        &mut self.fuel
                    } else {
                        &mut self.ammo
                    };
                    if mount.cooldown == 0. && mount.aim.dot(aim) > 0.97 && *stock >= price {
                        *stock -= price;
                        mount.cooldown = spec.interval * mount.rate.interval();
                        mount.recoil = 1.;
                        let start = mount.pos + aim * 33.;
                        let shot_id = self.id();
                        let bonus = 1.
                            + (mount.level - 1) as f32 * 0.34
                            + if mount.heavy { 0.25 } else { 0. };
                        self.shots.push(Shot {
                            id: shot_id,
                            gun,
                            start,
                            end: lead,
                            elapsed: 0.,
                            duration,
                            damage: spec.damage * bonus * if lit { 1.18 } else { 1. },
                            splash: spec.splash * if mount.heavy { 1.24 } else { 1. },
                            target: id,
                            arc: if gun == Gun::Mortar {
                                (range * 0.29).clamp(83., 215.)
                            } else {
                                0.
                            },
                        });
                        self.effect(
                            FxKind::Muzzle(gun),
                            start,
                            aim,
                            if gun == Gun::Flamethrower { 0.34 } else { 0.13 },
                            if gun == Gun::Flamethrower { 71. } else { 52. },
                        );
                        self.sounds
                            .push(if gun == Gun::MachineGun || gun == Gun::Rotary {
                                Sound::Shot
                            } else {
                                Sound::Heavy
                            });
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
            for enemy in &mut self.enemies {
                if !enemy.available() {
                    continue;
                }
                let distance = enemy.pos.distance(shot.end);
                if distance > shot.splash && (enemy.id != shot.target || distance > 36.) {
                    continue;
                }
                let falloff = if shot.splash > 0. {
                    (1. - 0.48 * distance / shot.splash).clamp(0.48, 1.)
                } else {
                    1.
                };
                if let Some(scrap) = hit_enemy(enemy, shot.damage * falloff) {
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
    enemy.damage_flash = 0.15;
    if enemy.life > 0. {
        return None;
    }
    enemy.state = EnemyState::Dead(0.);
    Some(enemy.kind.spec().scrap * if enemy.boss { 2 } else { 1 })
}

fn choose_target<'a>(
    enemies: &'a [Enemy],
    mount: &Mount,
    spec: &GunSpec,
    bonus_range: f32,
) -> Option<&'a Enemy> {
    let range = spec.range + (mount.level - 1) as f32 * 24. + bonus_range;
    enemies
        .iter()
        .filter(|enemy| {
            let offset = enemy.pos - mount.pos;
            enemy.available()
                && offset.length_squared() <= range * range
                && offset.dot(mount.outward) >= -10.
        })
        .min_by(|a, b| {
            let score = |e: &Enemy| match mount.target {
                Target::Nearest => 0.,
                Target::Strongest => -e.max_life,
                Target::Weakest => e.life,
                Target::Cluster => {
                    -(enemies
                        .iter()
                        .filter(|other| {
                            other.available()
                                && other.pos.distance_squared(e.pos) < spec.splash.max(70.).powi(2)
                        })
                        .count() as f32)
                }
            };
            score(a).total_cmp(&score(b)).then_with(|| {
                a.pos
                    .distance_squared(mount.pos)
                    .total_cmp(&b.pos.distance_squared(mount.pos))
            })
        })
}

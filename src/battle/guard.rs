use std::cmp::Reverse;

use bevy::{math::FloatOrd, prelude::*};
use serde::{Deserialize, Serialize};

use crate::fort::{ARMORY_DOORS, Site, armory_door_point};

use super::{
    ATTACK_IMPACT, Battle, DamageKind, Enemy, EnemyState, FORT, FxKind, Gun, Job, Phase, Research,
    Shot, Sound, WALL_SIDES, WALL_TILE_WIDTH, WallTile, hit_enemy,
};

mod navigation;
use navigation::Yard;

pub(crate) const TOWER_CAPACITY: u32 = 2;
pub(crate) const TOWER_FIRE_RANGE_BONUS: f32 = 95.;
const POST_OFFSETS: [f32; 7] = [0., -2., 2., -1., 1., -3., 3.];
const RIFLE_RANGE: f32 = 265.;
const BAZOOKA_RANGE: f32 = 350.;
const BAZOOKA_AMMO: u32 = 3;
const BAZOOKA_SQUAD_SIZE: usize = 4;
const GUARD_EDGE: f32 = FORT - 17.;
const GUARD_HEALTH: f32 = 100.;
const MARINE_HEALTH: f32 = 150.;
const MARINE_DAMAGE_MULTIPLIER: f32 = 1.5;
const BREACH_POST_SPACING: f32 = 26.;
const BREACH_OFFSETS: [f32; 7] = [0., -1., 1., -2., 2., -3., 3.];
const BREACH_POST_ROWS: usize = 5;
const BREACH_REVIEW_INTERVAL: f32 = 0.25;
const RESPONSE_RANGE: f32 = 245.;
const DISPATCH_INTERVAL: f32 = 0.65;
const RALLY_POSTS: [(f32, f32); 6] = [
    (0., 0.),
    (29., 4.),
    (-27., 1.),
    (53., 17.),
    (-51., 20.),
    (8., 33.),
];
const WALK_CYCLE_LENGTH: f32 = 40.;
const RECOIL_TIME: f32 = 0.13;
const DOOR_TRAVEL_TIME: f32 = 0.46;
const DEPLOY_SPEED: f32 = 182.;

#[derive(Default, Serialize, Deserialize)]
pub(super) struct GuardDefense {
    focus: Option<WallTile>,
    until_review: f32,
    #[serde(default)]
    armory_open: f32,
    #[serde(default)]
    breaches: u32,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
enum Deployment {
    LeavingArmory { delay: f32 },
    TakingPost,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
struct RallyPost {
    tile: WallTile,
    slot: usize,
}

impl RallyPost {
    fn position(self, index: usize) -> Vec2 {
        let edge = patrol_edge(index);
        let (offset, setback) = RALLY_POSTS[self.slot];
        let along = self.tile.center().dot(self.tile.tangent());
        let offset = if along > 0. { -offset } else { offset };
        // Keep the rear positions close enough to fire over an intact wall.
        self.tile.outward() * (edge - setback).max(FORT - 31.)
            + self.tile.tangent() * (along + offset).clamp(-edge + 4., edge - 4.)
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(crate) struct Guard {
    pub(crate) pos: Vec2,
    pub(crate) facing: Vec2,
    stride: f32,
    moving: bool,
    recoil: f32,
    cooldown: f32,
    #[serde(default)]
    post_time: f32,
    #[serde(default)]
    rally: Option<RallyPost>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    breach: Option<WallTile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    deployment: Option<Deployment>,
    #[serde(skip)]
    detour: Option<(Vec2, Vec2)>,
    #[serde(default)]
    pub(crate) weapon: GuardWeapon,
    #[serde(default)]
    pub(crate) marine: bool,
    #[serde(default = "full_guard_health")]
    health: f32,
}

fn full_guard_health() -> f32 {
    GUARD_HEALTH
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum GuardWeapon {
    #[default]
    Rifle,
    Bazooka,
}

impl GuardWeapon {
    const fn ammo(self) -> u32 {
        match self {
            Self::Rifle => 1,
            Self::Bazooka => BAZOOKA_AMMO,
        }
    }

    fn range(self, in_tower: bool) -> f32 {
        let tower_bonus = if in_tower { TOWER_FIRE_RANGE_BONUS } else { 0. };
        match self {
            Self::Rifle => RIFLE_RANGE + tower_bonus,
            Self::Bazooka => BAZOOKA_RANGE + tower_bonus,
        }
    }
}

impl Guard {
    fn new(pos: Vec2, facing: Vec2, weapon: GuardWeapon) -> Self {
        Self {
            pos,
            facing,
            stride: 0.,
            moving: false,
            recoil: 0.,
            cooldown: 0.,
            post_time: 0.,
            rally: None,
            breach: None,
            deployment: None,
            detour: None,
            weapon,
            marine: false,
            health: GUARD_HEALTH,
        }
    }

    fn at_armory(index: usize, delay: f32, weapon: GuardWeapon) -> Self {
        let lintel = armory_door_point(Vec2::new(ARMORY_DOORS.center().x, ARMORY_DOORS.min.y));
        let lane = if index % 2 == 0 { -5. } else { 5. };
        let mut guard = Self::new(lintel + Vec2::new(lane, 24.), Vec2::NEG_Y, weapon);
        guard.deployment = Some(Deployment::LeavingArmory { delay });
        guard
    }

    pub(crate) fn leaving_armory(self) -> bool {
        matches!(self.deployment, Some(Deployment::LeavingArmory { .. }))
    }

    pub(crate) fn health_fraction(self) -> f32 {
        self.health / self.max_health()
    }

    fn max_health(self) -> f32 {
        if self.marine {
            MARINE_HEALTH
        } else {
            GUARD_HEALTH
        }
    }

    fn set_marine(&mut self, marine: bool) {
        if self.marine != marine {
            let fraction = self.health_fraction();
            self.marine = marine;
            self.health = fraction * self.max_health();
        }
    }

    fn damage_multiplier(self) -> f32 {
        if self.marine {
            MARINE_DAMAGE_MULTIPLIER
        } else {
            1.
        }
    }

    pub(super) fn alive(&self) -> bool {
        self.health > 0.
    }

    pub(crate) fn walk_phase(self) -> Option<f32> {
        (self.moving && self.recoil == 0.).then_some(self.stride)
    }

    pub(crate) fn frame(self) -> usize {
        const WALK_FRAMES: [usize; 8] = [0, 1, 1, 1, 0, 2, 2, 2];
        if self.recoil > 0. {
            3
        } else if let Some(phase) = self.walk_phase() {
            WALK_FRAMES[(phase * 8.).round() as usize % WALK_FRAMES.len()]
        } else {
            0
        }
    }

    fn walk(&mut self, step: Vec2) {
        let distance = step.length();
        self.moving = distance > 0.01;
        if self.moving {
            self.facing = step / distance;
            self.stride = (self.stride + distance / WALK_CYCLE_LENGTH).fract();
        }
        self.pos += step;
    }

    fn walk_to(&mut self, yard: &Yard, post: Vec2, budget: f32) -> bool {
        self.pos = yard.clear_position(self.pos);
        let post = yard.clear_position(post);
        if yard.clear(self.pos, post) {
            self.detour = None;
            self.walk((post - self.pos).clamp_length_max(budget));
            let arrived = self.pos.distance_squared(post) < 0.01;
            if arrived {
                self.pos = post;
            }
            return arrived;
        }

        let via = self
            .detour
            .filter(|&(goal, via)| {
                goal == post && self.pos.distance_squared(via) > 0.01 && yard.clear(self.pos, via)
            })
            .map(|(_, via)| via)
            .or_else(|| yard.waypoint(self.pos, post));
        self.detour = via.map(|via| (post, via));
        self.walk(via.map_or(Vec2::ZERO, |via| (via - self.pos).clamp_length_max(budget)));
        false
    }
}

impl Enemy {
    pub(super) fn fly_to_garrison(&mut self, guards: &mut [Guard], dt: f32, power: f32) -> bool {
        let tile = WallTile::at_position(self.approach * FORT);
        let attacking = match self.state {
            EnemyState::Assault { attack, .. } => attack,
            _ => None,
        };
        let entering = self.pos.abs().max_element() > FORT - 38.;
        let target = if entering {
            None
        } else {
            guards
                .iter_mut()
                .filter(|guard| guard.alive())
                .min_by_key(|guard| FloatOrd(self.pos.distance_squared(guard.pos)))
        };
        if !entering && target.is_none() {
            return true;
        }
        let destination = target.as_ref().map_or(Vec2::ZERO, |guard| guard.pos);
        let direction = destination - self.pos;
        self.facing = direction.normalize_or(self.facing);
        if let Some(guard) = target
            && direction.length_squared() <= self.stand_off().powi(2)
        {
            let interval = self.kind.spec().interval;
            let impact = interval * ATTACK_IMPACT;
            let time = attacking.unwrap_or(0.);
            if time < impact && time + dt >= impact {
                guard.health = (guard.health - self.strike_damage(power)).max(0.);
            }
            self.state = EnemyState::Assault {
                tile,
                attack: Some((time + dt) % interval),
            };
        } else {
            let speed = self.movement_speed(false);
            self.pos += self.facing * (speed * dt).min(direction.length());
            self.stride = (self.stride + dt * 3.4).fract();
            if !entering {
                self.state = EnemyState::Assault { tile, attack: None };
            }
        }
        false
    }

    pub(super) fn fight_soldiers(
        &mut self,
        guards: &mut [Guard],
        yard: &Yard,
        dt: f32,
        speed: f32,
        power: f32,
    ) -> Option<Vec2> {
        let EnemyState::Assault { tile, attack } = self.state else {
            return None;
        };
        let Some(guard) = guards
            .iter_mut()
            .filter(|guard| guard.alive() && !guard.leaving_armory())
            .min_by_key(|guard| FloatOrd(self.pos.distance_squared(guard.pos)))
        else {
            self.state = EnemyState::Assault { tile, attack: None };
            return None;
        };

        self.pos = yard.clear_position(self.pos);
        let to_guard = guard.pos - self.pos;
        let clear = yard.clear(self.pos, guard.pos);
        if clear && to_guard.length_squared() <= self.stand_off().powi(2) {
            self.detour = None;
            self.facing = to_guard.try_normalize().unwrap_or(self.facing);
            let interval = self.kind.spec().interval;
            let impact = interval * ATTACK_IMPACT;
            let time = attack.unwrap_or(0.);
            if time < impact && time + dt >= impact {
                guard.health = (guard.health - self.strike_damage(power)).max(0.);
            }
            self.state = EnemyState::Assault {
                tile,
                attack: Some((time + dt) % interval),
            };
            self.releases_spit(time, dt).then_some(guard.pos)
        } else {
            let target = if clear {
                self.detour = None;
                Some(guard.pos)
            } else {
                self.detour = self
                    .detour
                    .filter(|&via| {
                        self.pos.distance_squared(via) > 0.01 && yard.clear(self.pos, via)
                    })
                    .or_else(|| yard.waypoint(self.pos, guard.pos));
                self.detour
            };
            if let Some(target) = target {
                self.walk((target - self.pos).clamp_length_max(speed * dt), dt, &[]);
            }
            self.state = EnemyState::Assault { tile, attack: None };
            None
        }
    }
}

fn patrol_edge(index: usize) -> f32 {
    GUARD_EDGE - (index / (4 * POST_OFFSETS.len()) % 3) as f32 * 5.
}

fn breach_post(
    yard: &Yard,
    tile: WallTile,
    rank: &mut usize,
    occupied: &mut Vec<Vec2>,
) -> Option<Vec2> {
    while *rank < BREACH_POST_ROWS * BREACH_OFFSETS.len() {
        let row = *rank / BREACH_OFFSETS.len();
        let offset = BREACH_OFFSETS[*rank % BREACH_OFFSETS.len()] * BREACH_POST_SPACING;
        *rank += 1;

        let along = (tile.center().dot(tile.tangent()) + offset).clamp(-GUARD_EDGE, GUARD_EDGE);
        let depth = 16. + row as f32 * BREACH_POST_SPACING;
        let post =
            tile.outward() * (tile.exit().dot(tile.outward()) - depth) + tile.tangent() * along;
        if yard.open(post)
            && occupied
                .iter()
                .all(|other| other.distance_squared(post) >= (BREACH_POST_SPACING - 1.).powi(2))
        {
            occupied.push(post);
            return Some(post);
        }
    }
    None
}

fn patrol_post(yard: &Yard, index: usize, time: f32) -> Vec2 {
    let side = index % WALL_SIDES.len();
    let outward = WALL_SIDES[side];
    let tangent = Vec2::new(outward.y, -outward.x);
    let edge = patrol_edge(index);
    let slot = index / WALL_SIDES.len();
    let base = POST_OFFSETS[slot % POST_OFFSETS.len()] * (WALL_TILE_WIDTH - 3.)
        + (slot / POST_OFFSETS.len() % 3) as f32 * 11.;

    // Each soldier spends several seconds watching from either end of a short local route.
    let first_check = 4. + (index * 7 % 17) as f32 * 0.7;
    let interval = 13. + (index * 3 % 8) as f32;
    let shift = if time >= first_check && (time - first_check) % interval < 4. {
        let distance = 20. + (index % 5) as f32 * 3.;
        if base > 0. || (base == 0. && index % 2 == 0) {
            -distance
        } else {
            distance
        }
    } else {
        0.
    };
    let post = outward * edge + tangent * base.clamp(-edge + 4., edge - 4.);
    yard.wall_post(post, side, shift)
}

fn tower_seat(center: Vec2, tile: WallTile, seat: usize) -> Vec2 {
    center + tile.outward() * 4. + tile.tangent() * (seat as f32 * 19. - 9.5)
}

impl Battle {
    pub(crate) fn bazooka_count(&self) -> u32 {
        if self.researched(Research::Bazookas) {
            self.assigned(Job::Soldiers)
                .div_ceil(BAZOOKA_SQUAD_SIZE as u32)
        } else {
            0
        }
    }

    fn guard_weapon(&self, index: usize, total: usize) -> GuardWeapon {
        let squad = index / BAZOOKA_SQUAD_SIZE;
        let first = squad * BAZOOKA_SQUAD_SIZE;
        let size = (total - first).min(BAZOOKA_SQUAD_SIZE);
        // Rotate the launcher slot across the wall sides in each group of four.
        let launcher = first + (squad % BAZOOKA_SQUAD_SIZE).min(size - 1);
        if self.researched(Research::Bazookas) && index == launcher {
            GuardWeapon::Bazooka
        } else {
            GuardWeapon::Rifle
        }
    }

    pub(crate) fn watchtower_crew(&self) -> u32 {
        let capacity = self.active_watchtowers().count() as u32 * TOWER_CAPACITY;
        capacity.min(self.assigned(Job::Soldiers))
    }

    pub(crate) fn field_soldiers(&self) -> u32 {
        self.assigned(Job::Soldiers) - self.watchtower_crew()
    }

    pub(crate) fn garrison_position(&self, index: usize) -> Option<(Vec2, Vec2)> {
        let seat = index.checked_sub(self.field_soldiers() as usize)?;
        if seat >= self.watchtower_crew() as usize {
            return None;
        }
        let capacity = TOWER_CAPACITY as usize;
        let tower = self.active_watchtowers().nth(seat / capacity)?;
        Some((
            tower_seat(
                self.watchtower_position(tower.tile),
                tower.tile,
                seat % capacity,
            ),
            tower.tile.outward(),
        ))
    }

    pub(crate) fn guard_on_watchtower(&self, index: usize) -> bool {
        self.guards[index].breach.is_none()
            && self
                .garrison_position(index)
                .is_some_and(|(seat, _)| self.guards[index].pos.distance_squared(seat) < 0.01)
    }

    pub(super) fn remove_watchtower_casualties(&mut self, tile: WallTile) {
        let center = self.watchtower_position(tile);
        let before = self.guards.len();
        self.guards.retain(|guard| {
            (0..TOWER_CAPACITY as usize)
                .all(|seat| guard.pos.distance_squared(tower_seat(center, tile, seat)) >= 0.01)
        });
        self.record_guard_casualties(before);
    }

    pub(super) fn record_guard_casualties(&mut self, before: usize) {
        let casualties = before - self.guards.len();
        if casualties == 0 {
            return;
        }
        self.population -= casualties as u32;
        if let Some(hive) = &mut self.hive {
            hive.soldier_kills = hive.soldier_kills.saturating_add(casualties as u32);
        }
        if self.guards.is_empty() && self.phase == Phase::Night {
            self.phase = Phase::Lost;
        } else {
            self.sync_guard_roster();
        }
    }

    pub(super) fn deploy_guards(&mut self) {
        self.guard_defense = GuardDefense::default();
        self.guards.clear();
        self.sync_guard_roster();
    }

    pub(crate) fn armory_door_opening(&self) -> f32 {
        let progress = self.guard_defense.armory_open;
        progress * progress * (3. - 2. * progress)
    }

    pub(crate) fn sync_guard_roster(&mut self) {
        let headcount = self.assigned(Job::Soldiers) as usize;
        let marines = self.researched(Research::Marines);
        self.guards.truncate(headcount);
        let recruits = headcount - self.guards.len();
        let cadence = 0.17_f32.min(3. / recruits.max(1) as f32);
        let first = self.guards.len();
        for index in 0..headcount {
            let weapon = self.guard_weapon(index, headcount);
            if index >= first {
                let delay = (index - first) as f32 * cadence;
                self.guards.push(Guard::at_armory(index, delay, weapon));
            }
            let guard = &mut self.guards[index];
            guard.weapon = weapon;
            guard.set_marine(marines);
        }
    }

    fn busiest_wall(&self) -> Option<(WallTile, f32)> {
        let mut pressure = [0.; WallTile::COUNT];
        for enemy in self.enemies.iter().filter(|enemy| enemy.available()) {
            let (tile, weight) = match enemy.breach() {
                Some(tile) => (tile, 3.),
                None => {
                    let tile = WallTile::at_position(enemy.pos);
                    let distance = enemy.pos.distance(tile.contact(enemy.pos));
                    (tile, (1. - distance / RESPONSE_RANGE).max(0.))
                }
            };
            pressure[tile.index()] += weight;
            // Enemies on either side of a tile boundary can be part of the same group.
            for step in [-WALL_TILE_WIDTH, WALL_TILE_WIDTH] {
                let adjacent = WallTile::at(tile.outward(), tile.center() + tile.tangent() * step);
                if adjacent != tile {
                    pressure[adjacent.index()] += weight * 0.55;
                }
            }
        }
        WallTile::all()
            .filter_map(|tile| {
                let weight = pressure[tile.index()];
                (weight > 0.).then_some((tile, weight))
            })
            .max_by(|&(a, a_weight), &(b, b_weight)| {
                // Give an existing rally time to form when two sectors have similar pressure.
                let score = |tile, weight| {
                    if self.guard_defense.focus == Some(tile) {
                        weight * 1.18
                    } else {
                        weight
                    }
                };
                score(a, a_weight)
                    .total_cmp(&score(b, b_weight))
                    .then_with(|| b.index().cmp(&a.index()))
            })
    }

    fn dispatch_guard(&mut self, yard: &Yard, field_count: usize) -> bool {
        let threat = self.busiest_wall();
        self.guard_defense.focus = threat.map(|(tile, _)| tile);
        let mut wanted = 0;
        if let Some((tile, pressure)) = threat {
            let reserve = (field_count / 3).max(1);
            let capacity = field_count.saturating_sub(reserve).max(1);
            wanted = ((pressure / 1.7).ceil() as usize)
                .min(capacity)
                .min(RALLY_POSTS.len());
            let mut occupied = [false; RALLY_POSTS.len()];
            for rally in self.guards[..field_count]
                .iter()
                .filter_map(|guard| guard.rally)
            {
                if rally.tile == tile {
                    occupied[rally.slot] = true;
                }
            }
            if let Some(slot) = occupied[..wanted].iter().position(|&occupied| !occupied) {
                let rally = RallyPost { tile, slot };
                let destination = |index, guard: &Guard| {
                    let post = yard.wall_post(rally.position(index), tile.side(), 0.);
                    guard.pos.distance_squared(post)
                };
                if let Some((index, _)) = self.guards[..field_count]
                    .iter()
                    .enumerate()
                    .filter(|(_, guard)| {
                        guard.deployment.is_none()
                            && guard.rally.is_none_or(|current| {
                                current.tile != tile || current.slot >= wanted
                            })
                    })
                    .min_by(|(a, first), (b, second)| {
                        destination(*a, first).total_cmp(&destination(*b, second))
                    })
                {
                    self.guards[index].rally = Some(rally);
                    return true;
                }
            }
        }

        if let Some(guard) = self.guards[..field_count].iter_mut().rfind(|guard| {
            guard.rally.is_some_and(|rally| {
                Some(rally.tile) != self.guard_defense.focus || rally.slot >= wanted
            })
        }) {
            guard.rally = None;
            return true;
        }
        false
    }

    fn assign_breach_defenders(&mut self, breaches: &[WallTile]) {
        let mut threats = [0; WallTile::COUNT];
        for tile in self
            .enemies
            .iter()
            .filter(|enemy| !enemy.kind.flies())
            .filter_map(Enemy::breach)
        {
            threats[tile.index()] += 1;
        }
        let under_attack = breaches.iter().any(|tile| threats[tile.index()] > 0);
        let mut defended: Vec<_> = breaches
            .iter()
            .copied()
            .filter(|tile| !under_attack || threats[tile.index()] > 0)
            .collect();

        let mut assigned = [0; WallTile::COUNT];
        for guard in &self.guards {
            if let Some(tile) = guard.breach {
                assigned[tile.index()] += 1;
            }
        }
        // Give each threatened gap a share, with spare soldiers going to the busiest gaps.
        defended.sort_by_cached_key(|&tile| {
            let nearest = self
                .guards
                .iter()
                .map(|guard| FloatOrd(guard.pos.distance_squared(tile.contact(guard.pos))))
                .min();
            (
                Reverse(threats[tile.index()]),
                Reverse(assigned[tile.index()]),
                nearest,
                tile.index(),
            )
        });
        let mut wanted = [0; WallTile::COUNT];
        for tile in defended.iter().cycle().take(self.guards.len()) {
            wanted[tile.index()] += 1;
        }

        for tile in defended {
            let index = tile.index();
            while assigned[index] < wanted[index] {
                // Fill vacancies with the closest free guard or a guard from a surplus post.
                let guard = self
                    .guards
                    .iter_mut()
                    .filter(|guard| {
                        guard.breach.is_none_or(|current| {
                            assigned[current.index()] > wanted[current.index()]
                        })
                    })
                    .min_by_key(|guard| {
                        FloatOrd(guard.pos.distance_squared(tile.contact(guard.pos)))
                    })
                    .unwrap();
                if let Some(previous) = guard.breach.replace(tile) {
                    assigned[previous.index()] -= 1;
                }
                assigned[index] += 1;
            }
        }
    }

    pub(super) fn guard_yard(&self) -> Yard {
        let (parked, moving) = self
            .guard_jeep
            .unwrap_or_else(|| (self.jeep_parked(), None));
        Yard::new(self, parked, moving)
    }

    pub(super) fn tick_guards(&mut self, dt: f32) {
        let step = dt / DOOR_TRAVEL_TIME;
        let opening = self.guards.iter().any(|guard| guard.deployment.is_some());
        self.guard_defense.armory_open =
            (self.guard_defense.armory_open + if opening { step } else { -step }).clamp(0., 1.);
        if self.guards.is_empty() {
            return;
        }
        let yard = self.guard_yard();
        let breaches: Vec<_> = WallTile::all()
            .filter(|&tile| self.wall_section(tile).integrity == 0.)
            .collect();
        let breach_mask = breaches
            .iter()
            .fold(0, |mask, tile| mask | (1 << tile.index()));
        let breaches_changed = breach_mask != self.guard_defense.breaches;
        self.guard_defense.breaches = breach_mask;
        self.guard_defense.until_review -= dt;
        if breaches.is_empty() {
            for guard in &mut self.guards {
                guard.breach = None;
            }
            let field_count = (self.field_soldiers() as usize).min(self.guards.len());
            if field_count > 0 && (breaches_changed || self.guard_defense.until_review <= 0.) {
                self.guard_defense.until_review = if self.dispatch_guard(&yard, field_count) {
                    DISPATCH_INTERVAL
                } else {
                    0.2
                };
            }
        } else if breaches_changed || self.guard_defense.until_review <= 0. {
            self.assign_breach_defenders(&breaches);
            self.guard_defense.until_review = BREACH_REVIEW_INTERVAL;
        }
        let mut ranks = [0; WallTile::COUNT];
        let mut occupied = Vec::new();
        for index in 0..self.guards.len() {
            let mut guard = self.guards[index];
            guard.cooldown = (guard.cooldown - dt).max(0.);
            guard.recoil = (guard.recoil - dt).max(0.);
            let breach = guard.breach.and_then(|tile| {
                guard.rally = None;
                breach_post(&yard, tile, &mut ranks[tile.index()], &mut occupied)
                    .map(|post| (post, tile.outward()))
            });
            let tower = if guard.breach.is_none() {
                self.garrison_position(index)
            } else {
                None
            };
            let pace = (index * 7 % 11) as f32;
            if let Some(deployment) = guard.deployment {
                match deployment {
                    Deployment::LeavingArmory { delay } => {
                        if self.guard_defense.armory_open == 1. {
                            if delay > 0. {
                                guard.deployment = Some(Deployment::LeavingArmory {
                                    delay: (delay - dt).max(0.),
                                });
                            } else {
                                let (center, size) = Site::Armory.layout();
                                let exit = center.y - size.y * 0.5 - 16.;
                                guard.walk(
                                    Vec2::NEG_Y * ((guard.pos.y - exit).max(0.)).min(135. * dt),
                                );
                                if guard.pos.y <= exit {
                                    guard.deployment = Some(Deployment::TakingPost);
                                }
                            }
                        }
                    }
                    Deployment::TakingPost => {
                        let (post, facing) = breach.or(tower).unwrap_or_else(|| {
                            (
                                patrol_post(&yard, index, 0.),
                                WALL_SIDES[index % WALL_SIDES.len()],
                            )
                        });
                        if guard.walk_to(&yard, post, (DEPLOY_SPEED + pace * 1.8) * dt) {
                            guard.deployment = None;
                            guard.facing = facing;
                            guard.moving = false;
                        }
                    }
                }
                self.guards[index] = guard;
                continue;
            }
            let range = guard.weapon.range(tower.is_some());
            let last_facing = guard.facing;
            if let Some((pos, facing)) = tower {
                guard.rally = None;
                if guard.pos != pos {
                    guard.walk_to(&yard, pos, DEPLOY_SPEED * dt);
                    self.guards[index] = guard;
                    continue;
                }
                guard.moving = false;
                guard.facing = facing;
            } else if guard.recoil > 0. {
                guard.moving = false;
            } else {
                let (post, speed, outward) = if let Some((post, outward)) = breach {
                    (post, DEPLOY_SPEED + pace * 1.8, outward)
                } else if let Some(rally) = guard.rally {
                    let post = rally.position(index);
                    (
                        yard.wall_post(post, rally.tile.side(), 0.),
                        98. + pace * 1.6,
                        rally.tile.outward(),
                    )
                } else {
                    guard.post_time += dt;
                    (
                        patrol_post(&yard, index, guard.post_time),
                        46. + pace * 0.6,
                        WALL_SIDES[index % WALL_SIDES.len()],
                    )
                };
                guard.walk_to(&yard, post, speed * dt);
                if !guard.moving && guard.cooldown == 0. {
                    let turn = guard.facing.angle_to(outward).clamp(-3. * dt, 3. * dt);
                    guard.facing = guard.facing.rotate(Vec2::from_angle(turn));
                }
            }
            if guard.recoil > 0. {
                guard.facing = last_facing;
            } else if guard.cooldown == 0.
                && yard.open(guard.pos)
                && self.ammo >= guard.weapon.ammo()
                && let Some(target) = self.guard_target(guard.pos, range, guard.breach)
            {
                guard.moving = false;
                guard.facing = (target - guard.pos).normalize_or_zero();
                self.fire_guard(&mut guard, range);
            }
            self.guards[index] = guard;
        }
    }

    fn guard_target(&self, from: Vec2, range: f32, breach: Option<WallTile>) -> Option<Vec2> {
        self.enemies
            .iter()
            .filter(|enemy| enemy.available())
            .filter_map(|enemy| {
                let offset = enemy.pos - from;
                let distance = offset.length();
                (distance > 0.
                    && distance <= range
                    && self.guard_reach(from, offset / distance, range) >= distance
                    && self.can_see(enemy.pos))
                .then_some((enemy, distance))
            })
            .min_by(|(a, a_dist), (b, b_dist)| {
                let priority = |enemy: &Enemy| match enemy.breach() {
                    Some(tile) if Some(tile) == breach => 0,
                    Some(_) => 1,
                    None => 2,
                };
                priority(a)
                    .cmp(&priority(b))
                    .then_with(|| a_dist.total_cmp(b_dist))
            })
            .map(|(enemy, _)| enemy.pos)
    }

    fn guard_reach(&self, from: Vec2, direction: Vec2, range: f32) -> f32 {
        // A soldier at a firing position can shoot over that side of the wall.
        // From the yard, a shot needs a gap in the wall to reach the approach.
        let mut reach = range;
        for outward in WALL_SIDES {
            let heading = direction.dot(outward);
            let depth = FORT - from.dot(outward);
            if heading <= 0. || depth <= 32. {
                continue;
            }
            let distance = depth / heading;
            let crossing = from + direction * distance;
            if distance < reach
                && crossing.abs().max_element() <= FORT + 0.01
                && !self.wall_section(WallTile::at(outward, crossing)).open()
            {
                reach = distance;
            }
        }
        reach
    }

    fn guard_hit(&self, guard: &Guard, reach: f32) -> Option<(usize, f32)> {
        self.enemies
            .iter()
            .enumerate()
            .filter(|(_, enemy)| enemy.available())
            .filter_map(|(index, enemy)| {
                let offset = enemy.pos - guard.pos;
                let distance = offset.dot(guard.facing);
                let width = offset.perp_dot(guard.facing).abs();
                (distance > 0. && distance <= reach && width <= enemy.size() * 0.28)
                    .then_some((index, distance))
            })
            .min_by(|(_, a), (_, b)| a.total_cmp(b))
    }

    fn fire_guard(&mut self, guard: &mut Guard, range: f32) {
        if guard.cooldown > 0. || self.ammo < guard.weapon.ammo() || guard.facing == Vec2::ZERO {
            return;
        }
        self.ammo -= guard.weapon.ammo();
        let reach = self.guard_reach(guard.pos, guard.facing, range);
        match guard.weapon {
            GuardWeapon::Rifle => self.fire_rifle(guard, reach),
            GuardWeapon::Bazooka => self.fire_bazooka(guard, reach),
        }
    }

    fn fire_rifle(&mut self, guard: &mut Guard, reach: f32) {
        guard.cooldown = 0.91;
        guard.recoil = RECOIL_TIME;
        let hit = self.guard_hit(guard, reach);
        let muzzle = hit.map_or(19., |(_, distance)| (distance * 0.5).min(19.));
        let start = guard.pos + guard.facing * muzzle;
        let end = guard.pos + guard.facing * hit.map_or(reach, |(_, distance)| distance);
        if let Some((index, _)) = hit {
            let pos = self.enemies[index].pos;
            let damage =
                23. * guard.damage_multiplier() * self.weapon_damage_bonus(DamageKind::Bullet);
            let enemy = &mut self.enemies[index];
            let damage = damage * enemy.kind.damage_multiplier(DamageKind::Bullet, enemy.boss);
            if hit_enemy(enemy, damage) {
                self.kills += 1;
                self.night_kills += 1;
            }
            self.effect(FxKind::Hit, pos, guard.facing, 0.15, 20.);
        }
        self.effect(
            FxKind::Muzzle(Gun::MachineGun),
            start,
            guard.facing,
            0.10,
            23.,
        );
        self.effect(FxKind::RifleTrace(end), start, guard.facing, 0.07, 0.);
        self.sounds.push(Sound::Fire(Gun::MachineGun));
    }

    fn fire_bazooka(&mut self, guard: &mut Guard, reach: f32) {
        guard.cooldown = 2.8;
        guard.recoil = 0.24;
        let hit = self.guard_hit(guard, reach);
        let distance = hit.map_or(reach, |(_, distance)| distance);
        let right = Vec2::new(guard.facing.y, -guard.facing.x);
        let start = guard.pos
            + guard.facing * (distance * 0.5).min(20.)
            + right * 4. * (distance / 40.).min(1.);
        let end = guard.pos + guard.facing * distance;
        let id = self.id();
        let gun = Gun::Missile;
        self.shots.push(Shot {
            id,
            gun,
            start,
            end,
            elapsed: 0.,
            duration: (start.distance(end) / 610.).max(0.06),
            damage: 82. * guard.damage_multiplier() * self.weapon_damage_bonus(gun.damage_kind()),
            penetration: None,
            splash: 62. * self.weapon_splash_bonus(gun.damage_kind()),
            target: hit.map_or(0, |(index, _)| self.enemies[index].id),
            arc: 0.,
        });
        self.effect(FxKind::Muzzle(gun), start, guard.facing, 0.14, 31.);
        self.sounds.push(Sound::Fire(gun));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battle::tests::finish_guard_deployment;
    use crate::battle::{Kind, ResearchBlocker, SPIT_RELEASE, WALL_COLLAPSE_TIME, WallEquipment};

    fn unlock_bazookas(battle: &mut Battle) {
        battle.research_points = 30;
        battle.scrap = 300;
        assert!(!battle.can_research(Research::Bazookas));
        for project in [
            Research::CannonBlueprints,
            Research::ExplosiveOrdnance,
            Research::Bazookas,
        ] {
            assert!(battle.can_research(project));
            battle.complete_research(project);
        }
    }

    #[test]
    fn bazooka_research_equips_one_soldier_per_four_including_partial_groups() {
        let mut battle = Battle::new(true);
        battle.population += 5;
        let count = battle.assigned(Job::Soldiers) as usize;
        assert!((0..count).all(|index| battle.guard_weapon(index, count) == GuardWeapon::Rifle));
        unlock_bazookas(&mut battle);
        battle.start_night();
        battle.tick_guards(0.25);
        assert_eq!(battle.guards[0].frame(), 0);
        let launchers: Vec<_> = battle
            .guards
            .iter()
            .enumerate()
            .filter_map(|(index, guard)| (guard.weapon == GuardWeapon::Bazooka).then_some(index))
            .collect();
        assert_eq!(launchers, [0, 5, 8]);
        assert_eq!(launchers.len() as u32, battle.bazooka_count());
    }

    #[test]
    fn marine_research_upgrades_both_loadouts_after_loading() {
        let mut battle = Battle::new(true);
        assert!(matches!(
            battle.research_blocker(Research::Marines),
            Some(ResearchBlocker::Prerequisite(Research::Bazookas))
        ));
        unlock_bazookas(&mut battle);
        let spec = Research::Marines.spec();
        battle.research_points = spec.points;
        battle.scrap = spec.scrap;
        battle.complete_research(Research::Marines);

        let saved = crate::save::encode_binary("Marines", &battle).unwrap();
        let mut battle = crate::save::load_bytes(&saved).unwrap();
        battle.start_night();
        assert!(
            battle
                .guards
                .iter()
                .all(|guard| guard.marine && guard.health == 150.)
        );
        let mut rifle = battle.guards[1];
        let mut bazooka = battle.guards[0];
        assert!(rifle.weapon == GuardWeapon::Rifle);
        assert!(bazooka.weapon == GuardWeapon::Bazooka);

        battle.guards[0].health = 75.;
        battle.population += 1;
        battle.sync_guard_roster();
        assert_eq!(battle.guards[0].health_fraction(), 0.5);
        assert_eq!(battle.guards.last().unwrap().health, 150.);

        battle.spawn(Kind::Walker, false);
        battle.enemies[0].pos = Vec2::Y * (FORT + 80.);
        battle.enemies[0].life = 100.;
        for guard in [&mut rifle, &mut bazooka] {
            guard.pos = Vec2::Y * (FORT - 17.);
            guard.facing = Vec2::Y;
            let range = guard.weapon.range(false);
            battle.fire_guard(guard, range);
        }
        assert_eq!(battle.enemies[0].life, 100. - 23. * 1.5);
        let ordnance_bonus = battle.weapon_damage_bonus(Gun::Missile.damage_kind());
        assert_eq!(battle.shots[0].damage, 82. * 1.5 * ordnance_bonus);
    }

    #[test]
    fn guards_reinforce_the_largest_approaching_group_one_at_a_time() {
        let mut battle = Battle::new(true);
        battle.ammo = 0;
        battle.start_night();
        finish_guard_deployment(&mut battle);
        battle.guard_defense.until_review = 0.;
        let north = WallTile::at(Vec2::Y, Vec2::X * WALL_TILE_WIDTH);
        let south = WallTile::at(Vec2::NEG_Y, Vec2::ZERO);
        for (tile, distances) in [
            (north, [65., 65., 65., 65., 65., 65.]),
            (south, [38., 38., 32., 400., 400., 400.]),
        ] {
            for distance in distances {
                battle.spawn(Kind::Walker, false);
                let enemy = battle.enemies.last_mut().unwrap();
                enemy.pos = tile.center() + tile.outward() * distance;
            }
        }
        let assignments = |battle: &Battle| {
            battle
                .guards
                .iter()
                .filter_map(|guard| guard.rally)
                .map(|rally| rally.tile.index())
                .collect::<Vec<_>>()
        };
        battle.tick_guards(0.05);
        assert_eq!(assignments(&battle), [north.index()]);
        for _ in 0..10 {
            battle.tick_guards(0.05);
        }
        assert_eq!(assignments(&battle), [north.index()]);
        for _ in 0..5 {
            battle.tick_guards(0.05);
        }
        assert_eq!(assignments(&battle), [north.index(); 2]);
        for _ in 0..15 {
            battle.tick_guards(0.05);
        }
        assert_eq!(assignments(&battle), [north.index(); 3]);
        battle.enemies.clear();
        for _ in 0..16 {
            battle.tick_guards(0.05);
        }
        assert_eq!(assignments(&battle), [north.index(); 2]);
    }

    #[test]
    fn soldiers_leave_their_watchtowers_and_split_between_breaches() {
        let mut battle = Battle::new(true);
        let tower = WallEquipment::Watchtower;
        assert!(battle.place_wall_equipment(tower, tower.legacy_tile()));
        battle.start_night();
        finish_guard_deployment(&mut battle);
        assert!(battle.guard_on_watchtower(2));
        assert!(battle.guard_on_watchtower(3));

        let north = WallTile::at(Vec2::Y, Vec2::ZERO);
        let south = WallTile::at(Vec2::NEG_Y, Vec2::ZERO);
        let start = battle.guards.clone();
        battle.hit_wall(north, north.center(), 99.);
        battle.tick_guards(0.05);
        for (index, guard) in battle.guards.iter().enumerate() {
            assert!(guard.breach == Some(north));
            assert_ne!(guard.pos, start[index].pos);
            assert!(!battle.guard_on_watchtower(index));
        }

        for _ in 0..100 {
            battle.tick_guards(0.05);
        }
        for (index, guard) in battle.guards.iter().enumerate() {
            for other in &battle.guards[..index] {
                assert!(guard.pos.distance(other.pos) >= 24.);
            }
        }

        battle.hit_wall(south, south.center(), 99.);
        battle.tick_guards(0.05);
        for tile in [north, south] {
            assert_eq!(
                battle
                    .guards
                    .iter()
                    .filter(|guard| guard.breach == Some(tile))
                    .count(),
                2
            );
        }
    }

    #[test]
    fn soldiers_reinforce_an_occupied_breach_after_their_breach_clears() {
        let mut battle = Battle::new(true);
        battle.ammo = 0;
        battle.start_night();
        finish_guard_deployment(&mut battle);

        let north = WallTile::at(Vec2::Y, Vec2::ZERO);
        let south = WallTile::at(Vec2::NEG_Y, Vec2::ZERO);
        battle.hit_wall(north, north.center(), 99.);
        battle.tick_wall(WALL_COLLAPSE_TIME);
        battle.spawn_enemy(Kind::Walker, false, north.approach(), EnemyState::Advance);
        battle.move_enemies(0.05);
        for _ in 0..100 {
            battle.tick_guards(0.05);
        }
        assert!(
            battle
                .guards
                .iter()
                .all(|guard| guard.breach == Some(north))
        );

        battle.hit_wall(south, south.center(), 99.);
        battle.tick_wall(WALL_COLLAPSE_TIME);
        battle.tick_guards(0.05);
        battle.spawn_enemy(
            Kind::Walker,
            false,
            south.exit(),
            EnemyState::Assault {
                tile: south,
                attack: None,
            },
        );
        for _ in 0..20 {
            battle.tick_guards(0.05);
        }
        assert_eq!(
            battle
                .guards
                .iter()
                .filter(|guard| guard.breach == Some(south))
                .count(),
            2
        );
        battle.enemies.remove(0);
        for _ in 0..100 {
            battle.tick_guards(0.05);
        }
        assert!(
            battle
                .guards
                .iter()
                .all(|guard| guard.breach == Some(south))
        );
        assert!(
            battle
                .guards
                .iter()
                .all(|guard| guard.pos.distance(south.exit()) < 100.)
        );

        battle.ammo = 50;
        let life = battle.enemies[0].life;
        battle.tick_guards(0.05);
        assert!(battle.enemies[0].life < life);
    }

    #[test]
    fn a_spitter_launches_toward_a_soldier_before_damage() {
        let mut battle = Battle::new(true);
        let tile = WallTile::at(Vec2::Y, Vec2::ZERO);
        battle.start_night();
        finish_guard_deployment(&mut battle);
        battle.guards.truncate(1);
        let target = Vec2::new(140., GUARD_EDGE - 10.);
        let source = target + Vec2::X * 40.;
        assert!(battle.guard_yard().clear(source, target));
        battle.guards[0].pos = target;
        let health = battle.guards[0].health;
        battle.spawn_enemy(
            Kind::Spitter,
            false,
            source,
            EnemyState::Assault { tile, attack: None },
        );

        let interval = Kind::Spitter.spec().interval;
        battle.move_enemies(interval * SPIT_RELEASE + 0.001);
        assert_eq!(battle.guards[0].health, health);
        assert_eq!(battle.enemies[0].facing, Vec2::NEG_X);
        let spit = battle
            .effects
            .iter()
            .find(|fx| matches!(fx.kind, FxKind::Spit))
            .unwrap();
        assert_eq!(spit.pos, target);
        assert_eq!(spit.facing, Vec2::NEG_X);
        assert!(spit.size < source.distance(target));

        battle.move_enemies(interval * (ATTACK_IMPACT - SPIT_RELEASE));
        assert!(battle.guards[0].health < health);
    }

    #[test]
    fn infected_inside_the_wall_can_wound_and_kill_the_entire_garrison() {
        let mut battle = Battle::new(true);
        battle.assign(Job::Research, 5);
        battle.ammo = 0;
        battle.start_night();
        battle.next_spawn = battle.duration as f32 + 1.;
        battle.next_emergence = battle.next_spawn;
        battle.boss_sent = true;
        finish_guard_deployment(&mut battle);
        assert_eq!(battle.guards.len(), 2);
        let population = battle.population;
        let tile = WallTile::at(Vec2::Y, Vec2::ZERO);
        battle.hit_wall(tile, tile.center(), 99.);
        battle.tick_wall(WALL_COLLAPSE_TIME);
        battle.spawn_enemy(Kind::Walker, false, tile.approach(), EnemyState::Advance);
        for _ in 0..120 {
            battle.tick(0.05);
            if battle
                .guards
                .iter()
                .any(|guard| guard.health < GUARD_HEALTH)
            {
                break;
            }
        }
        assert!(battle.phase == Phase::Night);
        assert_eq!(battle.population, population);
        assert!(matches!(
            battle.enemies[0].state,
            EnemyState::Assault {
                attack: Some(_),
                ..
            }
        ));
        let health: Vec<_> = battle.guards.iter().map(|guard| guard.health).collect();
        assert!(health.iter().any(|&value| value < GUARD_HEALTH));
        let mut battle: Battle = ron::from_str(&ron::to_string(&battle).unwrap()).unwrap();
        assert!(battle.guards.iter().map(|guard| guard.health).eq(health));

        for _ in 0..800 {
            battle.tick(0.05);
            if battle.guards.len() == 1 {
                break;
            }
        }
        assert_eq!(battle.guards.len(), 1);
        assert_eq!(battle.population, population - 1);
        assert!(battle.phase == Phase::Night);

        for _ in 0..800 {
            battle.tick(0.05);
            if battle.phase == Phase::Lost {
                break;
            }
        }
        assert!(battle.guards.is_empty());
        assert_eq!(battle.population, population - 2);
        assert!(battle.phase == Phase::Lost);
    }

    #[test]
    fn walking_soldiers_cross_the_yard_on_clear_segments() {
        let battle = Battle::new(true);
        let yard = Yard::new(&battle, true, None);
        for (from, to, longest_path) in [
            (
                Vec2::new(-58., -GUARD_EDGE),
                Vec2::new(-58., GUARD_EDGE),
                590.,
            ),
            (
                Vec2::new(95., crate::fort::JEEP_POS.y),
                Vec2::new(190., crate::fort::JEEP_POS.y),
                200.,
            ),
        ] {
            assert!(!yard.clear(from, to));
            let mut guard = Guard::new(from, Vec2::Y, GuardWeapon::Rifle);
            let mut distance = 0.;
            for _ in 0..160 {
                let last = guard.pos;
                guard.walk_to(&yard, to, 5.);
                assert!(yard.clear(last, guard.pos), "{last} to {}", guard.pos);
                distance += last.distance(guard.pos);
                if guard.pos.distance(to) < 0.01 {
                    break;
                }
            }
            assert!(guard.pos.distance(to) < 0.01);
            assert!(distance < longest_path);
        }
    }

    #[test]
    fn legacy_guard_orders_are_ignored_when_loading() {
        let guard: Guard = ron::from_str(
            "(pos:(0.0,20.0),facing:(0.0,1.0),stride:0.0,moving:false,recoil:0.0,\
              cooldown:0.0,order:Some((50.0,60.0)))",
        )
        .unwrap();
        assert_eq!(guard.pos, Vec2::Y * 20.);
        assert!(guard.rally.is_none());
        assert_eq!(guard.health, GUARD_HEALTH);
    }

    #[test]
    fn a_bazooka_guard_fires_automatically_and_the_rocket_survives_loading() {
        let mut battle = Battle::new(true);
        unlock_bazookas(&mut battle);
        battle.start_night();
        finish_guard_deployment(&mut battle);
        let aim = Vec2::new(battle.guards[0].pos.x, FORT + 120.);
        for offset in [0., 40., 110.] {
            battle.spawn(Kind::Walker, false);
            let enemy = battle.enemies.last_mut().unwrap();
            enemy.pos = aim + offset * Vec2::X;
            enemy.life = 20.;
        }
        battle.ammo = BAZOOKA_AMMO - 1;
        battle.tick_guards(0.05);
        assert!(battle.shots.is_empty());
        battle.ammo = BAZOOKA_AMMO;
        battle.tick_guards(0.05);
        assert_eq!(battle.ammo, 0);
        assert_eq!(battle.guards[0].frame(), 3);
        assert_eq!(battle.shots.len(), 1);
        assert_eq!(battle.enemies[0].life, 20.);

        let mut restored: Battle = ron::from_str(&ron::to_string(&battle).unwrap()).unwrap();
        assert!(restored.guards[0].weapon == GuardWeapon::Bazooka);
        restored.projectiles(1.);
        assert_eq!(restored.night_kills, 2);
        assert_eq!(restored.enemies[2].life, 20.);
    }

    #[test]
    fn dusk_deployment_waits_for_the_doors_and_resumes_after_loading() {
        let mut battle = Battle::new(true);
        battle.start_night();
        let waiting = battle.guards[0].pos;
        battle.tick_guards(0.25);
        assert!((0. ..1.).contains(&battle.armory_door_opening()));
        assert_eq!(battle.guards[0].pos, waiting);
        for _ in 0..10 {
            battle.tick_guards(0.05);
        }
        assert_eq!(battle.armory_door_opening(), 1.);
        assert!(battle.guards[0].pos.y < waiting.y);
        assert!(battle.guards[0].walk_phase().is_some());

        let mut restored: Battle = ron::from_str(&ron::to_string(&battle).unwrap()).unwrap();
        restored.sync_guard_roster();
        assert_eq!(restored.guards[0].pos, battle.guards[0].pos);
        assert_eq!(restored.armory_door_opening(), 1.);
        finish_guard_deployment(&mut restored);
        assert!(
            restored
                .guards
                .iter()
                .all(|guard| guard.deployment.is_none())
        );
    }

    #[test]
    fn large_garrison_leaves_gate_and_equipped_mounts_clear() {
        let mut battle = Battle::new(true);
        battle.population = 144;
        for mount in battle.mounts.iter_mut().filter(|mount| !mount.in_field()) {
            mount.gun = Some(Gun::Turret);
        }
        battle.guard_jeep = Some((true, None));
        battle.start_night();
        let yard = Yard::new(&battle, true, None);
        for _ in 0..200 {
            battle.tick_guards(0.05);
        }
        for (index, guard) in battle.guards.iter().enumerate() {
            let post = patrol_post(&yard, index, 0.);
            assert!(
                guard.deployment.is_none(),
                "guard {index} at {} heading to {post}",
                guard.pos
            );
        }
        assert_eq!(battle.armory_door_opening(), 0.);
        assert!(battle.guards.iter().all(|guard| yard.open(guard.pos)));
        for tile in WallTile::all() {
            for slot in 0..RALLY_POSTS.len() {
                let rally = RallyPost { tile, slot };
                let post = yard.wall_post(rally.position(slot), tile.side(), 0.);
                assert!(yard.open(post), "rally slot {slot} at {post}");
            }
        }
    }
}

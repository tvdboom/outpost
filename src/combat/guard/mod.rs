use std::cmp::Reverse;

use bevy::{math::FloatOrd, prelude::*};
use serde::{Deserialize, Serialize};

use crate::{
    outposts::fort::{ARMORY_DOORS, DOOR_TRAVEL_TIME, Site, armory_door_point},
    utils::avoidance::{Crowd, Walker},
};

use super::{
    ATTACK_IMPACT, Battle, DamageKind, Enemy, EnemyState, FORT, FxKind, Gun, Job, Phase, Research,
    Shot, Sound, Trait, WALL_SIDES, WALL_TILE_WIDTH, WallTile, WeaponSource, report::NightHistory,
};

mod melee;
mod navigation;
mod patrol;
mod tower;
mod web;
pub(crate) use melee::KnifeStrike;
use navigation::Yard;
use tower::{TowerAccess, TowerPost};
pub(crate) use web::WebAttack;

pub(crate) const TOWER_CAPACITY: u32 = 2;
pub(crate) const TOWER_FIRE_RANGE_BONUS: f32 = 95.;
const POST_OFFSETS: [f32; 7] = [0., -2., 2., -1., 1., -3., 3.];
const RIFLE_RANGE: f32 = 245.;
const BAZOOKA_RANGE: f32 = 325.;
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
const BAZOOKA_RECOIL_TIME: f32 = 0.24;
const DOOR_WALK_SPEED: f32 = 135.;
const DEPLOY_SPEED: f32 = 182.;

#[derive(Default, Serialize, Deserialize)]
pub(super) struct GuardDefense {
    focus: Option<WallTile>,
    until_review: f32,
    #[serde(default)]
    armory_open: f32,
    #[serde(skip)]
    armory_opening: Option<bool>,
    #[serde(default)]
    breaches: u32,
    #[serde(default)]
    night_posts_assigned: bool,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
enum Deployment {
    LeavingArmory { delay: f32 },
    TakingPost,
    EnteringArmory,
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
    #[serde(default, alias = "kick", skip_serializing_if = "Option::is_none")]
    pub(crate) melee: Option<KnifeStrike>,
    #[serde(default)]
    suppressed: f32,
    #[serde(default)]
    post_time: f32,
    #[serde(default)]
    patrol_stop: u8,
    #[serde(default)]
    rally: Option<RallyPost>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    breach: Option<WallTile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    deployment: Option<Deployment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tower: Option<WallTile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tower_post: Option<TowerPost>,
    #[serde(skip)]
    detour: Option<(Vec2, Vec2)>,
    #[serde(default)]
    pub(crate) weapon: GuardWeapon,
    #[serde(default)]
    pub(crate) marine: bool,
    #[serde(default = "full_guard_health")]
    health: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    web: Option<web::WebbedGuard>,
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
    const fn base_damage(self) -> u32 {
        match self {
            Self::Rifle => 21,
            Self::Bazooka => 74,
        }
    }

    pub(crate) const fn ammo(self) -> u32 {
        super::weapons::ammo_for_damage(self.base_damage())
    }

    pub(crate) fn range(self, in_tower: bool) -> f32 {
        let tower_bonus = if in_tower { TOWER_FIRE_RANGE_BONUS } else { 0. };
        match self {
            Self::Rifle => RIFLE_RANGE + tower_bonus,
            Self::Bazooka => BAZOOKA_RANGE + tower_bonus,
        }
    }

    pub(crate) fn damage(self, marine: bool) -> f32 {
        self.base_damage() as f32 * if marine { MARINE_DAMAGE_MULTIPLIER } else { 1. }
    }

    pub(crate) const fn shot_interval(self) -> f32 {
        match self {
            Self::Rifle => 1.,
            Self::Bazooka => 2.8,
        }
    }

    pub(crate) const fn splash(self) -> f32 {
        match self {
            Self::Rifle => 0.,
            Self::Bazooka => 62.,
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
            melee: None,
            suppressed: 0.,
            post_time: 0.,
            patrol_stop: 0,
            rally: None,
            breach: None,
            deployment: None,
            tower: None,
            tower_post: None,
            detour: None,
            weapon,
            marine: false,
            health: GUARD_HEALTH,
            web: None,
        }
    }

    fn at_armory(index: usize, delay: f32, weapon: GuardWeapon) -> Self {
        let mut guard = Self::new(armory_interior(index), Vec2::NEG_Y, weapon);
        guard.deployment = Some(Deployment::LeavingArmory { delay });
        guard
    }

    pub(crate) fn leaving_armory(self) -> bool {
        matches!(self.deployment, Some(Deployment::LeavingArmory { .. }))
    }

    pub(crate) fn in_armory_doorway(self) -> bool {
        self.leaving_armory() || matches!(self.deployment, Some(Deployment::EnteringArmory))
    }

    pub(crate) fn inside_armory(self) -> bool {
        self.in_armory_doorway() && self.pos.y >= armory_interior(0).y
    }

    fn leave_armory(&mut self, delay: f32, doors_open: bool, dt: f32) -> bool {
        if !doors_open {
            return false;
        }
        if delay > 0. {
            self.deployment = Some(Deployment::LeavingArmory {
                delay: (delay - dt).max(0.),
            });
            return false;
        }
        let distance = self.pos.y - armory_exit_y();
        self.walk(Vec2::NEG_Y * distance.clamp(0., DOOR_WALK_SPEED * dt));
        self.pos.y <= armory_exit_y()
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

    pub(super) fn alive(&self) -> bool {
        self.health > 0.
    }

    fn on_patrol(&self) -> bool {
        self.tower_post.is_none()
    }

    pub(crate) fn walk_phase(self) -> Option<f32> {
        (self.moving && self.recoil == 0.).then_some(self.stride)
    }

    pub(crate) fn recoil_progress(self) -> Option<f32> {
        let duration = match self.weapon {
            GuardWeapon::Rifle => RECOIL_TIME,
            GuardWeapon::Bazooka => BAZOOKA_RECOIL_TIME,
        };
        (self.recoil > 0.).then(|| 1. - (self.recoil / duration).min(1.))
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
            let cycle = if self.tower.is_some() {
                18.
            } else {
                WALK_CYCLE_LENGTH
            };
            self.stride = (self.stride + distance / cycle).fract();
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
    pub(super) fn fly_to_garrison(
        &mut self,
        guards: &mut [Guard],
        dt: f32,
        night_history: &mut NightHistory,
        effects: &mut Vec<(FxKind, Vec2, Vec2, f32, f32)>,
    ) -> bool {
        let tile = WallTile::at_position(self.approach * FORT);
        let attacking = match self.state {
            EnemyState::Assault { attack, .. } => attack,
            _ => None,
        };
        let entering = self.pos.abs().max_element() > FORT - 38.;
        let needles = self.kind.has_special_ability(Trait::Needles);
        let range = self.stand_off();
        let tower_target = needles
            .then(|| {
                guards
                    .iter()
                    .enumerate()
                    .filter(|(_, guard)| {
                        guard.alive()
                            && guard.tower.is_some()
                            && guard.pos.distance_squared(self.pos) <= range.powi(2)
                    })
                    .min_by_key(|(_, guard)| FloatOrd(self.pos.distance_squared(guard.pos)))
                    .map(|(index, _)| index)
            })
            .flatten();
        let target = tower_target
            .or_else(|| {
                if entering {
                    return None;
                }
                guards
                    .iter()
                    .enumerate()
                    .filter(|(_, guard)| guard.alive())
                    .min_by_key(|(_, guard)| FloatOrd(self.pos.distance_squared(guard.pos)))
                    .map(|(index, _)| index)
            })
            .map(|index| &mut guards[index]);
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
            if self.releases_spit(time, dt) {
                effects.push(self.spit_effect(guard.pos, false));
            }
            if time < impact && time + dt >= impact {
                if needles && guard.tower.is_some() {
                    if guard.suppressed <= 0. {
                        effects.push((
                            FxKind::NeedleSuppression,
                            guard.pos,
                            self.facing,
                            0.55,
                            22.,
                        ));
                    }
                    guard.suppressed = 2.4;
                    guard.cooldown = guard.cooldown.max(0.24);
                }
                self.strike_soldier(guard, night_history);
            }
            self.state = EnemyState::Assault {
                tile,
                attack: Some((time + dt) % interval),
            };
        } else {
            let speed = self.movement_speed(false);
            let distance = direction.length();
            if self.kind.has_special_ability(Trait::Bank) {
                self.ability_state.flight_time += dt;
            }
            let bank = self.flight_bank()
                * 440.
                * dt
                * ((distance - self.stand_off()) / 70.).clamp(0., 1.);
            self.pos += self.facing * (speed * dt).min(distance) + self.facing.perp() * bank;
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
        night_history: &mut NightHistory,
    ) -> Option<Vec2> {
        let EnemyState::Assault { tile, attack } = self.state else {
            return None;
        };
        if self.kind.has_special_ability(Trait::Web)
            && self.cast_web(guards, yard, dt, night_history)
        {
            self.state = EnemyState::Assault { tile, attack: None };
            return None;
        }
        let Some(guard) = guards
            .iter_mut()
            .filter(|guard| guard.alive() && guard.on_patrol() && !guard.leaving_armory())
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
                self.strike_soldier(guard, night_history);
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

    fn strike_soldier(&self, guard: &mut Guard, night_history: &mut NightHistory) {
        let before = guard.health;
        guard.health = (before - self.strike_damage()).max(0.);
        night_history.soldier_hit(self.spawn_night, self.kind, before, guard.health);
    }
}

fn patrol_edge(index: usize) -> f32 {
    GUARD_EDGE - (index / (4 * POST_OFFSETS.len()) % 3) as f32 * 5.
}

fn armory_interior(index: usize) -> Vec2 {
    let lintel = armory_door_point(Vec2::new(ARMORY_DOORS.center().x, ARMORY_DOORS.min.y));
    let lane = if index.is_multiple_of(2) { -5. } else { 5. };
    lintel + Vec2::new(lane, 24.)
}

fn armory_exit_y() -> f32 {
    let (center, size) = Site::Armory.layout();
    center.y - size.y * 0.5 - 16.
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
        if base > 0. || (base == 0. && index.is_multiple_of(2)) {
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

impl Battle {
    pub(crate) fn bazooka_count(&self, soldiers: u32) -> u32 {
        if self.researched(Research::Bazookas) {
            soldiers.div_ceil(BAZOOKA_SQUAD_SIZE as u32)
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

    pub(crate) fn minimum_soldiers(&self) -> u32 {
        self.watchtowers().count() as u32 * TOWER_CAPACITY + 1
    }

    pub(crate) fn watchtower_crew(&self) -> u32 {
        self.watchtower_crew_for(self.assigned(Job::Soldiers))
    }

    pub(crate) fn watchtower_crew_for(&self, soldiers: u32) -> u32 {
        let available = soldiers.saturating_sub(1) / TOWER_CAPACITY;
        (self.active_watchtowers().count() as u32).min(available) * TOWER_CAPACITY
    }

    pub(crate) fn field_soldiers(&self) -> u32 {
        self.assigned(Job::Soldiers) - self.watchtower_crew()
    }

    fn garrison_post(&self, guard: Guard) -> Option<(TowerAccess, Vec2)> {
        guard.tower_post.map(|post| {
            let access = self.tower_access(post.tile);
            (access, access.seat(post.seat))
        })
    }

    #[cfg(test)]
    pub(crate) fn garrison_position(&self, index: usize) -> Option<(Vec2, Vec2)> {
        self.garrison_post(*self.guards.get(index)?)
            .map(|(access, seat)| (seat, access.tile.outward()))
    }

    #[cfg(test)]
    pub(crate) fn guard_on_watchtower(&self, index: usize) -> bool {
        self.guards[index].breach.is_none()
            && self
                .garrison_position(index)
                .is_some_and(|(seat, _)| self.guards[index].pos.distance_squared(seat) < 0.01)
    }

    pub(super) fn remove_watchtower_casualties(&mut self, tile: WallTile) -> u32 {
        let access = self.tower_access(tile);
        let before = self.guards.len();
        self.guards.retain(|guard| {
            (0..TOWER_CAPACITY as usize)
                .all(|seat| guard.pos.distance_squared(access.seat(seat)) >= 0.01)
        });
        self.release_tower_crew(tile);
        let casualties = before - self.guards.len();
        self.record_guard_casualties(before);
        casualties as u32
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
        if self.phase == Phase::Night {
            if self.guards.iter().any(Guard::on_patrol) {
                self.sync_guard_roster();
            } else {
                self.phase = Phase::Lost;
            }
        }
    }

    pub(super) fn deploy_guards(&mut self) {
        self.reset_guard_defense();
        self.staff_night_posts();
        self.sync_guard_roster();
        for guard in &mut self.guards {
            guard.deployment = Some(match guard.deployment {
                Some(leaving @ Deployment::LeavingArmory { .. }) => leaving,
                Some(Deployment::EnteringArmory) => Deployment::LeavingArmory { delay: 0. },
                _ => Deployment::TakingPost,
            });
            guard.post_time = 0.;
            guard.health = guard.max_health();
        }
    }

    pub(crate) fn armory_door_opening(&self) -> f32 {
        let progress = self.guard_defense.armory_open;
        progress * progress * (3. - 2. * progress)
    }

    fn reset_guard_defense(&mut self) {
        self.guard_defense = GuardDefense {
            armory_open: self.guard_defense.armory_open,
            armory_opening: self.guard_defense.armory_opening,
            ..default()
        };
    }

    fn move_armory_doors(&mut self, opening: bool, dt: f32) {
        let step = dt / DOOR_TRAVEL_TIME;
        let previous = self.guard_defense.armory_open;
        self.guard_defense.armory_open =
            (previous + if opening { step } else { -step }).clamp(0., 1.);
        self.cue_armory_door(previous);
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn cue_remote_armory_door(&mut self, previous: &Self) {
        self.guard_defense.armory_opening = previous.guard_defense.armory_opening;
        self.cue_armory_door(previous.guard_defense.armory_open);
    }

    fn cue_armory_door(&mut self, previous: f32) {
        let progress = self.guard_defense.armory_open;
        let opening = progress > previous;
        if progress != previous && self.guard_defense.armory_opening != Some(opening) {
            self.guard_defense.armory_opening = Some(opening);
            self.sounds.push(Sound::Door { opening });
        }
    }

    fn staff_night_posts(&mut self) {
        let field_count = self.field_soldiers() as usize;
        self.staff_guard_posts(field_count);
        let mut field = 0;
        self.guards.retain(|guard| {
            if guard.on_patrol() {
                field += 1;
                field <= field_count
            } else {
                true
            }
        });
        self.guard_defense.night_posts_assigned = true;
    }

    fn recruit_guards(&mut self, count: usize) {
        let headcount = self.assigned(Job::Soldiers) as usize;
        let first = self.guards.len();
        let recruits = count.saturating_sub(first);
        let cadence = 0.17_f32.min(3. / recruits.max(1) as f32);
        for index in first..count {
            let delay = (index - first) as f32 * cadence;
            self.guards.push(Guard::at_armory(
                index,
                delay,
                self.guard_weapon(index, headcount),
            ));
        }
    }

    pub(crate) fn sync_guard_roster(&mut self) {
        if self.phase == Phase::Night && !self.guard_defense.night_posts_assigned {
            self.staff_night_posts();
        }
        let headcount = self.assigned(Job::Soldiers) as usize;
        let marines = self.researched(Research::Marines);
        self.guards.truncate(headcount);
        self.recruit_guards(headcount);
        for index in 0..headcount {
            let weapon = self.guard_weapon(index, headcount);
            // Older saves record the seat position without recording the tower.
            let occupied_tower = self
                .garrison_post(self.guards[index])
                .filter(|&(_, seat)| self.guards[index].pos == seat)
                .map(|(tower, _)| tower.tile);
            let guard = &mut self.guards[index];
            guard.tower = guard.tower.or(occupied_tower);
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
            for rally in self.guards.iter().filter_map(|guard| guard.rally) {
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
                if let Some((index, _)) = self
                    .guards
                    .iter()
                    .enumerate()
                    .filter(|(_, guard)| {
                        guard.on_patrol()
                            && guard.deployment.is_none()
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

        if let Some(guard) = self.guards.iter_mut().rfind(|guard| {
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

        let field = self.guards.iter().filter(|guard| guard.on_patrol());
        let field_count = field.clone().count();
        let mut assigned = [0; WallTile::COUNT];
        for guard in field.clone() {
            if let Some(tile) = guard.breach {
                assigned[tile.index()] += 1;
            }
        }
        // Give each threatened gap a share, with spare soldiers going to the busiest gaps.
        defended.sort_by_cached_key(|&tile| {
            let nearest = field
                .clone()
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
        for tile in defended.iter().cycle().take(field_count) {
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
                        guard.on_patrol()
                            && guard.breach.is_none_or(|current| {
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
        self.fort_yard(true)
    }

    pub(crate) fn guard_poses(&self, crowd: &mut Crowd<usize>) -> Vec<Guard> {
        let mut guards = self.guards.clone();
        let mut walkers: Vec<_> = guards
            .iter()
            .enumerate()
            .filter(|(_, guard)| {
                guard.tower.is_none() && !guard.inside_armory() && guard.web.is_none()
            })
            .map(|(index, guard)| {
                let radius = if guard.marine || guard.weapon == GuardWeapon::Bazooka {
                    10.5
                } else {
                    9.
                };
                Walker::new(index, guard.pos, radius)
            })
            .collect();
        let mut yard = None;
        crowd.advance(self.total_time, &mut walkers, |anchor, offset| {
            // The navigation margin around buildings leaves room for feet.
            // Use some of that space to pass in the narrow alleys.
            let yard = yard.get_or_insert_with(|| {
                let (parked, moving) = self
                    .guard_jeep
                    .unwrap_or_else(|| (self.jeep_parked(), None));
                Yard::with_clearance(self, parked, moving, true, 6.)
            });
            yard.clip_detour(anchor, offset)
        });
        for walker in walkers {
            let guard = &mut guards[walker.id];
            guard.pos += walker.offset();
            if guard.walk_phase().is_some()
                && let Some(direction) = walker.direction()
            {
                guard.facing = direction;
            }
        }
        guards
    }

    pub(super) fn fort_yard(&self, avoid_camp_props: bool) -> Yard {
        let (parked, moving) = self
            .guard_jeep
            .unwrap_or_else(|| (self.jeep_parked(), None));
        Yard::new(self, parked, moving, avoid_camp_props)
    }

    pub(super) fn tick_guards(&mut self, dt: f32) {
        let opening = self.guards.iter().any(|guard| guard.deployment.is_some());
        self.move_armory_doors(opening, dt);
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
            let field_count = self.guards.iter().filter(|guard| guard.on_patrol()).count();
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
            if guard.web.is_some() {
                continue;
            }
            let suppressed = dt.min(guard.suppressed);
            guard.suppressed = (guard.suppressed - dt).max(0.);
            // Carry a partial tick into the next shot, but never bank idle time.
            let remaining = if guard.cooldown > 0. {
                guard.cooldown - dt + suppressed * 0.58
            } else {
                0.
            };
            guard.cooldown = remaining.max(0.);
            guard.recoil = (guard.recoil - dt).max(0.);
            let breach = guard.breach.and_then(|tile| {
                guard.rally = None;
                breach_post(&yard, tile, &mut ranks[tile.index()], &mut occupied)
                    .map(|post| (post, tile.outward()))
            });
            let tower = self.garrison_post(guard);
            let can_shoot = self.ammo >= guard.weapon.ammo();
            if can_shoot || tower.is_some() {
                guard.melee = None;
            }
            let pace = (index * 7 % 11) as f32;
            let deploy_speed = DEPLOY_SPEED + pace * 1.8;
            if let Some(Deployment::LeavingArmory { delay }) = guard.deployment {
                if guard.leave_armory(delay, self.guard_defense.armory_open == 1., dt) {
                    guard.deployment = Some(Deployment::TakingPost);
                }
                self.guards[index] = guard;
                continue;
            }
            if self.step_off_tower(&mut guard, tower.map(|(access, _)| access.tile), &yard, dt) {
                self.guards[index] = guard;
                continue;
            }
            let range = guard.weapon.range(tower.is_some());
            let last_facing = guard.facing;
            let deploying = guard.deployment.is_some();
            if let Some((access, seat)) = tower {
                guard.rally = None;
                if guard.pos != seat || guard.tower != Some(access.tile) {
                    self.move_guard_to_tower(&mut guard, &yard, access, seat, deploy_speed, dt);
                    self.guards[index] = guard;
                    continue;
                }
                guard.moving = false;
                guard.facing = access.tile.outward();
                guard.deployment = None;
            } else if guard.recoil > 0. {
                guard.moving = false;
            } else if !can_shoot && self.fight_with_knife(&mut guard, &yard, dt) {
                self.guards[index] = guard;
                continue;
            } else if deploying {
                let (post, facing) = breach.unwrap_or_else(|| {
                    (
                        patrol_post(&yard, index, 0.),
                        WALL_SIDES[index % WALL_SIDES.len()],
                    )
                });
                if guard.walk_to(&yard, post, deploy_speed * dt) {
                    guard.deployment = None;
                    guard.facing = facing;
                    guard.moving = false;
                }
            } else {
                let (post, speed, outward) = if let Some((post, outward)) = breach {
                    (post, deploy_speed, outward)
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
            } else if can_shoot
                && guard.cooldown == 0.
                && yard.open(guard.pos)
                && let Some(target) = self.guard_target(&guard, range, deploying)
            {
                guard.moving = false;
                guard.facing = (target - guard.pos).normalize_or_zero();
                self.fire_guard(&mut guard, range);
                guard.cooldown = (guard.cooldown + remaining).max(0.);
            }
            self.guards[index] = guard;
        }
    }

    fn guard_target(&self, guard: &Guard, range: f32, inside_only: bool) -> Option<Vec2> {
        let from = guard.pos;
        self.enemies
            .iter()
            .filter(|enemy| enemy.available())
            .filter_map(|enemy| {
                let inside = enemy.pos.abs().max_element() < FORT;
                if inside_only && !inside {
                    return None;
                }
                let offset = enemy.pos - from;
                let distance = offset.length();
                if distance == 0.
                    || distance > range
                    || self.wall_fire_reach(from, offset / distance, range, super::WALL_DEPTH)
                        < distance
                    || !self.can_see(enemy.pos)
                {
                    return None;
                }
                let priority = match enemy.breach() {
                    _ if inside => 0,
                    Some(tile) if Some(tile) == guard.breach => 1,
                    Some(_) => 2,
                    None => 3,
                };
                Some((enemy.pos, (priority, FloatOrd(distance))))
            })
            .min_by_key(|&(_, priority)| priority)
            .map(|(pos, _)| pos)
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
                (distance > 0. && distance <= reach && width <= enemy.direct_hit_width(guard.pos))
                    .then_some((index, distance))
            })
            .min_by(|(_, a), (_, b)| a.total_cmp(b))
    }

    fn fire_guard(&mut self, guard: &mut Guard, range: f32) {
        if guard.cooldown > 0. || self.ammo < guard.weapon.ammo() || guard.facing == Vec2::ZERO {
            return;
        }
        self.ammo -= guard.weapon.ammo();
        // A soldier at a firing position can shoot over the nearby wall.
        let reach = self.wall_fire_reach(guard.pos, guard.facing, range, super::WALL_DEPTH);
        match guard.weapon {
            GuardWeapon::Rifle => self.fire_rifle(guard, reach),
            GuardWeapon::Bazooka => self.fire_bazooka(guard, reach),
        }
    }

    fn fire_rifle(&mut self, guard: &mut Guard, reach: f32) {
        guard.cooldown = guard.weapon.shot_interval();
        guard.recoil = RECOIL_TIME;
        let hit = self.guard_hit(guard, reach);
        let muzzle = hit.map_or(19., |(_, distance)| (distance * 0.5).min(19.));
        let start = guard.pos + guard.facing * muzzle;
        let end = guard.pos + guard.facing * hit.map_or(reach, |(_, distance)| distance);
        if let Some((index, _)) = hit {
            let pos = self.enemies[index].pos;
            let damage =
                guard.weapon.damage(guard.marine) * self.weapon_damage_bonus(DamageKind::Bullet);
            let enemy = &mut self.enemies[index];
            let damage = damage * enemy.kind.damage_multiplier(DamageKind::Bullet, enemy.boss);
            let source = WeaponSource::infantry(guard.weapon, guard.marine);
            if self.night_history.hit_enemy(enemy, damage, source) {
                self.kills += 1;
                self.night_kills += 1;
            }
            if enemy.shell_faces(start) {
                let front = pos + enemy.facing * 19.;
                let facing = enemy.facing;
                self.effect(FxKind::ShellImpact, front, facing, 0.15, 74.);
            } else {
                self.effect(FxKind::Hit, pos, guard.facing, 0.15, 20.);
            }
        }
        self.effect(
            FxKind::Muzzle(Gun::MachineGun),
            start,
            guard.facing,
            0.10,
            23.,
        );
        self.effect(FxKind::RifleTrace(end), start, guard.facing, 0.07, 0.);
        self.sounds.push(Sound::Fire {
            gun: Gun::MachineGun,
            pos: start,
        });
    }

    fn fire_bazooka(&mut self, guard: &mut Guard, reach: f32) {
        guard.cooldown = guard.weapon.shot_interval();
        guard.recoil = BAZOOKA_RECOIL_TIME;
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
            guard_weapon: Some(guard.weapon),
            guard_marine: guard.marine,
            start,
            end,
            elapsed: 0.,
            launch_ammo: None,
            duration: (start.distance(end) / 610.).max(0.06),
            damage: guard.weapon.damage(guard.marine) * self.weapon_damage_bonus(gun.damage_kind()),
            penetration: None,
            splash: guard.weapon.splash() * self.weapon_splash_bonus(gun.damage_kind()),
            target: hit.map_or(0, |(index, _)| self.enemies[index].id),
            arc: 0.,
        });
        self.effect(FxKind::Muzzle(gun), start, guard.facing, 0.14, 31.);
        self.sounds.push(Sound::Fire { gun, pos: start });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat::tests::finish_guard_deployment;
    use crate::{
        combat::{EnemySize, Kind, SPIT_RELEASE, WALL_COLLAPSE_TIME, WallEquipment},
        outposts::{fort::CAMP_PROPS, research::ResearchBlocker},
    };

    #[test]
    fn a_rifle_spends_one_ammo_per_second_of_sustained_fire() {
        assert_eq!(GuardWeapon::Rifle.shot_interval(), 1.);
        assert_eq!(GuardWeapon::Rifle.ammo(), 1);
        assert_eq!(GuardWeapon::Bazooka.ammo(), 3);
        for dt in [1. / 60., 0.037_f32] {
            let mut battle = Battle::new(true);
            let post = RallyPost {
                tile: WallTile::at(Vec2::Y, Vec2::ZERO),
                slot: 0,
            };
            let mut guard = Guard::new(post.position(0), Vec2::Y, GuardWeapon::Rifle);
            guard.rally = Some(post);
            battle.guards = vec![guard];
            battle.guard_defense.until_review = 45.;
            battle.spawn_enemy(
                Kind::WoodAnt,
                false,
                guard.pos + Vec2::Y * 90.,
                EnemyState::Advance,
            );
            battle.enemies[0].life = 2_000.;
            let ammo = battle.ammo;
            for _ in 0..(40. / dt).round() as usize {
                battle.tick_guards(dt);
            }
            assert_eq!(ammo - battle.ammo, 40, "tick length {dt}");
            let traces = battle
                .effects
                .iter()
                .filter(|fx| matches!(fx.kind, FxKind::RifleTrace(_)));
            assert_eq!(traces.count(), 40);
        }
    }

    #[test]
    fn cinder_lance_prefers_a_tower_crew_while_outside_the_wall() {
        let mut battle = Battle::new(false);
        let pos = Vec2::new(0., FORT + 70.);
        battle.spawn_enemy(Kind::FireWasp, false, pos, EnemyState::Advance);
        let mut guards = [
            Guard::new(pos - Vec2::Y * 52., Vec2::Y, GuardWeapon::Rifle),
            Guard::new(pos - Vec2::Y * 100., Vec2::Y, GuardWeapon::Rifle),
        ];
        guards[1].tower = Some(WallTile::at_position(pos));
        let mut effects = Vec::new();
        assert!(!battle.enemies[0].fly_to_garrison(
            &mut guards,
            1.,
            &mut battle.night_history,
            &mut effects,
        ));
        assert_eq!(guards[0].suppressed, 0.);
        assert!(guards[1].suppressed > 0.);
        assert!(matches!(effects[0].0, FxKind::NeedleVolley));
        assert!(matches!(effects[1].0, FxKind::NeedleSuppression));
    }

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
        assert_eq!(launchers.len() as u32, battle.bazooka_count(count as u32));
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

        let saved = crate::platform::save::encode_binary("Marines", &battle).unwrap();
        let mut battle = crate::platform::save::load_bytes(&saved).unwrap();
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

        battle.spawn_enemy(
            Kind::WoodAnt,
            false,
            Vec2::Y * (FORT + 80.),
            EnemyState::Advance,
        );
        battle.enemies[0].life = 100.;
        for guard in [&mut rifle, &mut bazooka] {
            guard.pos = Vec2::Y * (FORT - 17.);
            guard.facing = Vec2::Y;
            let range = guard.weapon.range(false);
            battle.fire_guard(guard, range);
        }
        let rifle_damage = 21. * 1.5 * Kind::WoodAnt.damage_multiplier(DamageKind::Bullet, false);
        assert_eq!(battle.enemies[0].life, 100. - rifle_damage);
        let ordnance_bonus = battle.weapon_damage_bonus(Gun::Missile.damage_kind());
        assert_eq!(battle.shots[0].damage, 74. * 1.5 * ordnance_bonus);

        battle.projectiles(1.);
        let report = battle.night_history.current.as_ref().unwrap();
        for weapon in [GuardWeapon::Rifle, GuardWeapon::Bazooka] {
            let row = report
                .weapons
                .iter()
                .find(|row| row.source == WeaponSource::Marine(weapon))
                .unwrap();
            assert!(row.count > 0 && row.damage > 0.);
        }
        assert!(
            report
                .weapons
                .iter()
                .all(|row| !matches!(row.source, WeaponSource::Guard(_)))
        );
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
                let pos = tile.center() + tile.outward() * distance;
                battle.spawn_enemy(Kind::WoodAnt, false, pos, EnemyState::Advance);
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
    fn tower_crews_hold_their_posts_while_patrollers_split_between_breaches() {
        let mut battle = Battle::new(true);
        let tower = WallEquipment::Watchtower;
        battle.mark_researched(Research::GuardTowers);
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
        for (index, guard) in battle.guards[..2].iter().enumerate() {
            assert!(guard.breach == Some(north));
            assert_ne!(guard.pos, start[index].pos);
            assert!(!battle.guard_on_watchtower(index));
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
                1
            );
        }
        for (index, initial_guard) in start[..4].iter().enumerate().skip(2) {
            assert!(battle.guard_on_watchtower(index));
            assert_eq!(battle.guards[index].pos, initial_guard.pos);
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
        battle.spawn_enemy(Kind::WoodAnt, false, north.approach(), EnemyState::Advance);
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
            Kind::WoodAnt,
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
    fn soldiers_prioritize_brood_inside_the_fort_over_brood_approaching_the_breach() {
        let mut battle = Battle::new(true);
        battle.start_night();
        let tile = WallTile::at(Vec2::Y, Vec2::ZERO);
        battle.hit_wall(tile, tile.center(), 99.);
        battle.tick_wall(WALL_COLLAPSE_TIME);
        battle.guards = vec![Guard::new(Vec2::Y * 200., Vec2::Y, GuardWeapon::Rifle)];

        let approach = tile.center() + Vec2::Y * 8.;
        battle.spawn_enemy(
            Kind::WoodAnt,
            false,
            approach,
            EnemyState::Breach {
                tile,
                crossing: true,
            },
        );
        let yard = Vec2::new(40., 115.);
        battle.spawn_enemy(
            Kind::WoodAnt,
            false,
            yard,
            EnemyState::Assault { tile, attack: None },
        );
        let life = battle.enemies[0].life;
        let intruder_life = battle.enemies[1].life;

        battle.tick_guards(0.05);

        assert_eq!(battle.enemies[0].life, life);
        assert!(battle.enemies[1].life < intruder_life);
    }

    #[test]
    fn a_soldier_taking_post_fires_when_brood_crosses_the_wall() {
        let mut battle = Battle::new(true);
        battle.start_night();
        let tile = WallTile::at(Vec2::Y, Vec2::ZERO);
        battle.hit_wall(tile, tile.center(), 99.);
        battle.tick_wall(WALL_COLLAPSE_TIME);
        let mut guard = Guard::new(Vec2::Y * 90., Vec2::Y, GuardWeapon::Rifle);
        guard.deployment = Some(Deployment::TakingPost);
        battle.guards = vec![guard];
        battle.spawn_enemy(
            Kind::WoodAnt,
            false,
            tile.center() + Vec2::Y,
            EnemyState::Breach {
                tile,
                crossing: true,
            },
        );
        let life = battle.enemies[0].life;

        battle.tick_guards(0.05);
        assert_eq!(battle.enemies[0].life, life);
        battle.move_enemies(0.05);
        assert!(battle.enemies[0].pos.y < FORT);

        battle.tick_guards(0.05);

        assert!(matches!(
            battle.guards[0].deployment,
            Some(Deployment::TakingPost)
        ));
        assert!(battle.enemies[0].life < life);
    }

    #[test]
    fn a_venom_tick_launches_toward_a_soldier_before_damage() {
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
            Kind::VenomTick,
            false,
            source,
            EnemyState::Assault { tile, attack: None },
        );

        let interval = Kind::VenomTick.spec().interval;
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
        let wound = health - battle.guards[0].health;
        assert!(wound > 0.);

        battle.guards[0].health = 1.;
        battle.enemies[0].state = EnemyState::Assault {
            tile,
            attack: Some(0.),
        };
        battle.move_enemies(interval * ATTACK_IMPACT + 0.001);
        assert_eq!(battle.phase, Phase::Lost);
        let report = battle.night_history.current.as_ref().unwrap();
        let [(kind, tally)] = &report.enemies[..] else {
            panic!("expected one enemy type in the report");
        };
        assert_eq!(*kind, Kind::VenomTick);
        assert_eq!(tally.spawned, 1);
        assert_eq!(tally.soldier_damage, wound + 1.);
        assert_eq!(tally.soldiers_killed, 1);
        assert_eq!(tally.structure_damage, 0.);
    }

    #[test]
    fn brood_inside_the_wall_can_wound_and_kill_the_entire_garrison() {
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
        battle.spawn_enemy(Kind::WoodAnt, false, tile.approach(), EnemyState::Advance);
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
    fn the_hive_wins_when_the_last_patroller_falls_with_a_tower_crew_alive() {
        use crate::hive::Side;

        let mut battle = Battle::siege(Side::Hive);
        let tower = WallEquipment::Watchtower;
        battle.mark_researched(Research::GuardTowers);
        assert!(battle.place_wall_equipment(tower, tower.legacy_tile()));
        battle.start_night();
        finish_guard_deployment(&mut battle);
        battle.ammo = 0;
        assert_eq!(
            battle
                .guards
                .iter()
                .filter(|guard| guard.on_patrol())
                .count(),
            2
        );

        let kind = Kind::FireWasp;
        let tile = WallTile::at(Vec2::Y, Vec2::ZERO);
        battle.spawn_enemy(kind, false, Vec2::ZERO, EnemyState::Advance);
        for expected in [None, Some(Side::Hive)] {
            let guard = &mut battle.guards[0];
            guard.pos = Vec2::ZERO;
            guard.health = 1.;
            battle.enemies[0].pos = guard.pos;
            battle.enemies[0].state = EnemyState::Assault {
                tile,
                attack: Some(kind.spec().interval * ATTACK_IMPACT - 0.01),
            };
            battle.tick(0.02);
            assert_eq!(battle.winner(), expected);
            assert_eq!(
                battle
                    .guards
                    .iter()
                    .filter(|guard| guard.tower_post.is_some())
                    .count(),
                2
            );
        }

        assert_eq!(battle.phase, Phase::Lost);
        assert_eq!(battle.guards.len(), 2);
        assert_eq!(battle.hive.as_ref().unwrap().soldier_kills, 2);
    }

    #[test]
    fn walking_soldiers_cross_the_yard_on_clear_segments() {
        let battle = Battle::new(true);
        let yard = Yard::new(&battle, true, None, true);
        let workbench = CAMP_PROPS[6].pos + Vec2::Y * 6.;
        for (from, to, longest_path) in [
            (
                Vec2::new(-58., -GUARD_EDGE),
                Vec2::new(-58., GUARD_EDGE),
                590.,
            ),
            (
                Vec2::new(95., crate::outposts::fort::JEEP_POS.y),
                Vec2::new(190., crate::outposts::fort::JEEP_POS.y),
                200.,
            ),
            (workbench - Vec2::X * 55., workbench + Vec2::X * 95., 200.),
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
    fn only_large_and_huge_ground_brood_cross_camp_props_when_chasing() {
        let workbench = CAMP_PROPS[6].pos + Vec2::Y * 6.;
        let from = workbench - Vec2::X * 55.;
        let to = workbench + Vec2::X * 154.;
        let tile = WallTile::at(Vec2::NEG_X, from);
        for (kind, boss, size) in [
            (Kind::DustMite, false, EnemySize::Tiny),
            (Kind::WoodAnt, false, EnemySize::Small),
            (Kind::RedScorpion, false, EnemySize::Medium),
            (Kind::RedScorpion, true, EnemySize::Large),
            (Kind::CrownTarantula, true, EnemySize::Huge),
        ] {
            assert_eq!(kind.size_class(boss), size);
            let mut battle = Battle::new(true);
            battle.start_night();
            battle.guards = vec![Guard::new(to, Vec2::NEG_X, GuardWeapon::Rifle)];
            battle.spawn_enemy(kind, boss, from, EnemyState::Assault { tile, attack: None });
            let yard = battle.guard_yard();
            assert!(!yard.clear(from, to));
            assert!(battle.fort_yard(false).clear(from, to));

            let mut crossed = false;
            let mut attacked = false;
            for _ in 0..360 {
                let previous = battle.enemies[0].pos;
                battle.move_enemies(1. / 60.);
                crossed |= !yard.clear(previous, battle.enemies[0].pos);
                if battle
                    .guards
                    .first()
                    .is_none_or(|guard| guard.health < GUARD_HEALTH)
                {
                    attacked = true;
                    break;
                }
            }
            assert!(attacked, "{kind:?} ({size:?}) could not reach the soldier");
            assert_eq!(crossed, size >= EnemySize::Large, "{kind:?} ({size:?})");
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
            let pos = aim + offset * Vec2::X;
            battle.spawn_enemy(Kind::WoodAnt, false, pos, EnemyState::Advance);
            let enemy = battle.enemies.last_mut().unwrap();
            enemy.life = 20.;
        }
        battle.ammo = GuardWeapon::Bazooka.ammo() - 1;
        battle.tick_guards(0.05);
        assert!(battle.shots.is_empty());
        battle.ammo = GuardWeapon::Bazooka.ammo();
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
        assert!(matches!(
            battle.sounds.as_slice(),
            [Sound::Door { opening: true }]
        ));
        assert!(battle.guards[0].pos.y < waiting.y);
        assert!(battle.guards[0].walk_phase().is_some());

        let mut restored: Battle = ron::from_str(&ron::to_string(&battle).unwrap()).unwrap();
        restored.sync_guard_roster();
        assert_eq!(restored.guards[0].pos, battle.guards[0].pos);
        assert_eq!(restored.armory_door_opening(), 1.);
        finish_guard_deployment(&mut restored);
        assert!(matches!(
            restored.sounds.as_slice(),
            [Sound::Door { opening: false }]
        ));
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
        let yard = Yard::new(&battle, true, None, true);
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

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use super::{
    Battle, DamageKind, Enemy, EnemyState, FORT, FxKind, Gun, Job, Sound, WALL_SIDES,
    WALL_TILE_WIDTH, WallTile, hit_enemy,
};

pub(super) const MAX_GUARDS: usize = WALL_SIDES.len() * POST_OFFSETS.len();
const POST_OFFSETS: [f32; 7] = [0., -2., 2., -1., 1., -3., 3.];
const RIFLE_RANGE: f32 = 265.;
const GUARD_SPEED: f32 = 137.;
const RECOIL_TIME: f32 = 0.13;

#[derive(Clone, Copy, Default)]
pub(crate) struct GuardInput {
    pub(crate) movement: Vec2,
    pub(crate) aim: Option<Vec2>,
    pub(crate) fire: bool,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(crate) struct Guard {
    pub(crate) pos: Vec2,
    pub(crate) facing: Vec2,
    stride: f32,
    moving: bool,
    recoil: f32,
    cooldown: f32,
}

impl Guard {
    pub(crate) fn muster(index: usize) -> Self {
        Self {
            pos: Vec2::new(
                -77. + (index % 7) as f32 * 23.,
                -9. - (index / 7) as f32 * 21.,
            ),
            facing: WALL_SIDES[index % WALL_SIDES.len()],
            stride: 0.,
            moving: false,
            recoil: 0.,
            cooldown: 0.,
        }
    }

    pub(crate) fn frame(self) -> usize {
        if self.recoil > 0. {
            3
        } else if self.moving {
            [0, 1, 0, 2][(self.stride * 4.) as usize]
        } else {
            0
        }
    }

    fn walk(&mut self, step: Vec2) {
        let distance = step.length();
        self.moving = distance > 0.01;
        if self.moving {
            self.facing = step / distance;
            self.stride = (self.stride + distance / 49.).fract();
            self.pos += step;
        }
    }
}

impl Battle {
    pub(super) fn deploy_guards(&mut self) {
        self.guard_input = None;
        self.guards = (0..self.assigned(Job::Soldiers) as usize)
            .map(Guard::muster)
            .collect();
    }

    pub(super) fn tick_guards(&mut self, dt: f32) {
        if self.guards.is_empty() {
            return;
        }
        let breaches: Vec<_> = WallTile::all()
            .filter(|&tile| {
                self.wall_section(tile).open()
                    && self.enemies.iter().any(|enemy| matches!(
                        enemy.state, EnemyState::Breach { tile: destination, .. } if destination == tile
                    ))
            })
            .collect();
        for index in 0..self.guards.len() {
            let mut guard = self.guards[index];
            guard.cooldown = (guard.cooldown - dt).max(0.);
            guard.recoil = (guard.recoil - dt).max(0.);
            if let Some(input) = self.guard_input.filter(|_| index == 0) {
                let edge = Vec2::splat(FORT - 15.);
                let destination =
                    (guard.pos + input.movement * GUARD_SPEED * dt).clamp(-edge, edge);
                guard.walk(destination - guard.pos);
                if let Some(aim) = input.aim
                    && let Ok(direction) = Dir2::new(aim - guard.pos)
                {
                    guard.facing = *direction;
                    if input.fire {
                        self.fire_rifle(&mut guard);
                    }
                }
            } else {
                let outward = WALL_SIDES[index % WALL_SIDES.len()];
                let tangent = Vec2::new(outward.y, -outward.x);
                let offset = POST_OFFSETS[index / WALL_SIDES.len()] * WALL_TILE_WIDTH + 19.;
                let post = outward * (FORT - 18.) + tangent * offset;
                let breach = breaches.iter().min_by(|a, b| {
                    a.exit()
                        .distance_squared(post)
                        .total_cmp(&b.exit().distance_squared(post))
                });
                let destination = breach.map_or(post, |tile| {
                    tile.exit() - tile.outward() * (27. + (index / 7) as f32 * 12.)
                        + tile.tangent() * ((index % 7) as f32 - 3.) * 22.
                });
                let edge = Vec2::splat(FORT - 15.);
                let destination = destination.clamp(-edge, edge);
                guard.walk((destination - guard.pos).clamp_length_max(GUARD_SPEED * dt));
                if !guard.moving {
                    guard.facing =
                        breach.map_or(outward, |tile| (tile.center() - guard.pos).normalize());
                }
                if let Some(target) = self.guard_target(guard.pos) {
                    guard.facing = (target - guard.pos).normalize_or_zero();
                    self.fire_rifle(&mut guard);
                }
            }
            self.guards[index] = guard;
        }
    }

    fn guard_target(&self, from: Vec2) -> Option<Vec2> {
        self.enemies
            .iter()
            .filter(|enemy| enemy.available())
            .filter_map(|enemy| {
                let offset = enemy.pos - from;
                let distance = offset.length();
                (distance > 0.
                    && distance <= RIFLE_RANGE
                    && self.rifle_reach(from, offset / distance) >= distance)
                    .then_some((enemy, distance))
            })
            .min_by(|(a, a_dist), (b, b_dist)| {
                let priority = |enemy: &Enemy| !matches!(enemy.state, EnemyState::Breach { .. });
                priority(a)
                    .cmp(&priority(b))
                    .then_with(|| a_dist.total_cmp(b_dist))
            })
            .map(|(enemy, _)| enemy.pos)
    }

    fn rifle_reach(&self, from: Vec2, direction: Vec2) -> f32 {
        // A soldier at a firing position can shoot over that side of the wall.
        // From the yard, a shot needs a gap in the wall to reach the approach.
        let mut reach = RIFLE_RANGE;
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

    fn fire_rifle(&mut self, guard: &mut Guard) {
        if guard.cooldown > 0. || self.ammo == 0 || guard.facing == Vec2::ZERO {
            return;
        }
        self.ammo -= 1;
        guard.cooldown = 0.91;
        guard.recoil = RECOIL_TIME;
        let start = guard.pos + guard.facing * 19.;
        let reach = self.rifle_reach(guard.pos, guard.facing);
        let hit = self
            .enemies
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
            .min_by(|(_, a), (_, b)| a.total_cmp(b));
        let end = guard.pos + guard.facing * hit.map_or(reach, |(_, distance)| distance);
        if let Some((index, _)) = hit {
            let pos = self.enemies[index].pos;
            let clarity = self
                .searchlight_clarity(pos)
                .map_or(1., |light| light.damage_multiplier());
            let enemy = &mut self.enemies[index];
            let damage = 23. * clarity * enemy.kind.damage_multiplier(DamageKind::Bullet);
            if let Some(scrap) = hit_enemy(enemy, damage) {
                self.kills += 1;
                self.night_kills += 1;
                self.scrap += scrap;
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
}

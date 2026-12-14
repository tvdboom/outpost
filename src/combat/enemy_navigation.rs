use std::{cmp::Reverse, collections::BinaryHeap};

use bevy::prelude::*;

use super::{
    Enemy, EnemySize, FIELD, FORT, Kind, Trap,
    scenery::{first_hit, footprints, overlaps, walk_step},
};

const CELL: f32 = 24.;
const HALF: i32 = (FIELD / CELL) as i32 + 3;
const WIDTH: usize = (HALF * 2 + 1) as usize;
const UNREACHABLE: u16 = u16::MAX;
const MAX_BARRIER_DETOUR: f32 = 144.;
const TRAP_PASSAGE_REACH: f32 = 96.;
const NEIGHBORS: [(IVec2, u16); 8] = [
    (IVec2::new(0, 1), 10),
    (IVec2::new(1, 0), 10),
    (IVec2::new(0, -1), 10),
    (IVec2::new(-1, 0), 10),
    (IVec2::new(1, 1), 14),
    (IVec2::new(1, -1), 14),
    (IVec2::new(-1, -1), 14),
    (IVec2::new(-1, 1), 14),
];

// All advancing enemies share the route costs for the current scenery.
pub(super) struct Navigation {
    pub(super) hidden: u64,
    cost: Vec<u16>,
    barriers: Vec<(Vec2, f32)>,
}

impl Navigation {
    fn new(hidden: u64) -> Self {
        Self::with_barriers(hidden, &[])
    }

    fn with_barriers(hidden: u64, traps: &[Trap]) -> Self {
        let obstacles: Vec<_> = footprints(hidden).collect();
        let barriers: Vec<_> = traps.iter().flat_map(Trap::barrier_footprints).collect();
        let largest = Kind::HIVE
            .into_iter()
            .map(|kind| kind.spec().size)
            .fold(0., f32::max);
        // Inflate the circles enough to keep links between grid points clear.
        let clearance = largest * 1.16 * 0.21 + 7.;
        let barrier_clearance = Kind::HIVE
            .into_iter()
            .filter(|kind| !kind.flies() && kind.size_class(false) < EnemySize::Large)
            .map(|kind| kind.spec().size)
            .fold(0., f32::max)
            * 0.15
            + 7.;
        let mut blocked = vec![false; WIDTH * WIDTH];
        let mut cost = vec![UNREACHABLE; WIDTH * WIDTH];
        let mut frontier = BinaryHeap::new();
        for index in 0..cost.len() {
            let pos = cell(index).as_vec2() * CELL;
            blocked[index] = obstacles.iter().any(|&(center, radius)| {
                pos.distance_squared(center) < (radius + clearance).powi(2)
            }) || barriers.iter().any(|&(center, radius)| {
                pos.distance_squared(center) < (radius + barrier_clearance).powi(2)
            });
            if pos.abs().max_element() <= FORT {
                cost[index] = 0;
                frontier.push(Reverse((0, index)));
            }
        }

        while let Some(Reverse((current_cost, index))) = frontier.pop() {
            if current_cost != cost[index] {
                continue;
            }
            let current = cell(index);
            for (offset, weight) in NEIGHBORS {
                let Some(next) = index_of(current + offset) else {
                    continue;
                };
                let corner_blocked = offset.x != 0
                    && offset.y != 0
                    && (blocked[index_of(current + IVec2::new(offset.x, 0)).unwrap()]
                        || blocked[index_of(current + IVec2::new(0, offset.y)).unwrap()]);
                if !blocked[next] && !corner_blocked && current_cost + weight < cost[next] {
                    cost[next] = current_cost + weight;
                    frontier.push(Reverse((cost[next], next)));
                }
            }
        }
        Self {
            hidden,
            cost,
            barriers,
        }
    }

    fn waypoint(&self, origin: Vec2, clearance: f32) -> Option<Vec2> {
        self.route_point(origin, clearance, 0.).map(|(pos, _)| pos)
    }

    fn barrier_contact(&self, origin: Vec2, step: Vec2, clearance: f32) -> bool {
        self.barriers.iter().any(|&(center, radius)| {
            circle_contact(origin, step, center, radius + clearance).is_some()
        })
    }

    fn trap_passage(
        &self,
        traps: &[Trap],
        origin: Vec2,
        target: Vec2,
        clearance: f32,
        ground_clearance: f32,
    ) -> Option<Vec2> {
        let clear = |from: Vec2, to: Vec2| {
            let step = to - from;
            !self.barrier_contact(from, step, clearance)
                && first_hit(
                    self.hidden,
                    from,
                    step.normalize_or_zero(),
                    step.length(),
                    ground_clearance,
                )
                .is_none()
        };
        traps
            .iter()
            .filter(|trap| !trap.kind.is_barrier())
            .flat_map(|trap| {
                let center = trap.pos;
                let offset = center - origin;
                let center_clear = offset.length_squared() <= TRAP_PASSAGE_REACH.powi(2)
                    && !self.barrier_contact(center, Vec2::ZERO, clearance);
                NEIGHBORS.into_iter().filter_map(move |(direction, _)| {
                    let forward = direction.as_vec2().normalize();
                    if !center_clear
                        || offset.dot(forward) <= 0.
                        || (target - center).dot(forward) <= 0.
                    {
                        return None;
                    }
                    // A trap flanked by barriers can be a usable gap between the coarse grid cells.
                    let side = forward.perp() * (trap.kind.footprint() + CELL);
                    if !self.barrier_contact(center, side, clearance)
                        || !self.barrier_contact(center, -side, clearance)
                    {
                        return None;
                    }
                    let depth = CELL + clearance;
                    let entry = center - forward * depth;
                    let exit = center + forward * depth;
                    let waypoint = if clear(origin, exit) {
                        exit
                    } else if clear(origin, entry) && clear(entry, exit) {
                        entry
                    } else {
                        return None;
                    };
                    Some((
                        waypoint,
                        origin.distance(waypoint) + waypoint.distance(exit),
                    ))
                })
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(waypoint, _)| waypoint)
    }

    fn route_point(
        &self,
        origin: Vec2,
        clearance: f32,
        barrier_clearance: f32,
    ) -> Option<(Vec2, f32)> {
        let cell = (origin / CELL).round().as_ivec2();
        let on_grid = origin.distance_squared(cell.as_vec2() * CELL) < 0.0025;
        // A brood that has reached a route waypoint must progress down the cost field.
        let current_cost = on_grid
            .then(|| index_of(cell))
            .flatten()
            .map(|index| self.cost[index]);
        let mut best = None;
        let mut best_score = f32::INFINITY;
        for y in -2..=2 {
            for x in -2..=2 {
                let candidate = cell + IVec2::new(x, y);
                let Some(index) = index_of(candidate) else {
                    continue;
                };
                let cost = self.cost[index];
                let pos = candidate.as_vec2() * CELL;
                let displacement = pos - origin;
                let distance = displacement.length();
                let score = f32::from(cost) * (CELL / 10.) + distance;
                if cost != UNREACHABLE
                    && current_cost.is_none_or(|current| cost < current)
                    && score < best_score
                    && distance > 0.05
                    && !self.barrier_contact(origin, displacement, barrier_clearance)
                    && first_hit(
                        self.hidden,
                        origin,
                        displacement / distance,
                        distance,
                        clearance,
                    )
                    .is_none()
                {
                    best = Some((pos, score));
                    best_score = score;
                }
            }
        }
        best
    }

    pub(super) fn advance_step(
        navigation: &mut Option<Self>,
        hidden: u64,
        detour: &mut Option<Vec2>,
        origin: Vec2,
        target: Vec2,
        budget: f32,
        clearance: f32,
    ) -> Vec2 {
        // An escort can start at its formation slot or wait behind a stationary bastion.
        if budget <= 0. || target == origin {
            return Vec2::ZERO;
        }
        if overlaps(hidden, origin, clearance) {
            *detour = None;
            return walk_step(hidden, origin, target, budget, clearance);
        }

        if let Some(waypoint) = *detour {
            let offset = waypoint - origin;
            let distance = offset.length();
            if distance > budget {
                return offset * (budget / distance);
            }
            *detour = None;
            return offset;
        }

        let offset = target - origin;
        let distance = offset.length();
        let heading = offset / distance;
        if first_hit(hidden, origin, heading, distance, clearance).is_none() {
            return heading * budget.min(distance);
        }

        let navigation = navigation.get_or_insert_with(|| Self::new(hidden));
        let Some(waypoint) = navigation.waypoint(origin, clearance) else {
            return walk_step(hidden, origin, target, budget, clearance);
        };
        let offset = waypoint - origin;
        let distance = offset.length();
        if distance > budget {
            *detour = Some(waypoint);
        }
        offset * (budget.min(distance) / distance)
    }
}

#[derive(Default)]
pub(super) struct NavigationCache {
    pub(super) ground: Option<Navigation>,
    pub(super) barriers: Option<Navigation>,
}

impl NavigationCache {
    pub(super) fn can_approach_fort(&mut self, pos: Vec2, clearance: f32, hidden: u64) -> bool {
        let target = pos * (FORT / pos.abs().max_element());
        let offset = target - pos;
        let distance = offset.length();
        if first_hit(hidden, pos, offset / distance, distance, clearance).is_none() {
            return true;
        }
        if self.ground.as_ref().is_some_and(|nav| nav.hidden != hidden) {
            self.ground = None;
        }
        self.ground
            .get_or_insert_with(|| Navigation::new(hidden))
            .waypoint(pos, clearance)
            .is_some()
    }

    pub(super) fn around_barriers(
        &mut self,
        enemy: &mut Enemy,
        traps: &[Trap],
        hidden: u64,
        target: Vec2,
        budget: f32,
    ) -> Option<Vec2> {
        let origin = enemy.pos;
        let size = enemy.size();
        let detour = &mut enemy.barrier_detour;
        let routed = self
            .barriers
            .get_or_insert_with(|| Navigation::with_barriers(hidden, traps));
        let clearance = size * 0.15;
        if let Some(waypoint) = *detour {
            let offset = waypoint - origin;
            if offset.length_squared() > 0.0025 {
                return Some(offset.clamp_length_max(budget));
            }
            if !routed.barrier_contact(origin, target - origin, clearance) {
                *detour = None;
                return None;
            }
        }

        let ground_clearance = size * 0.21;
        if let Some(waypoint) =
            routed.trap_passage(traps, origin, target, clearance, ground_clearance)
        {
            *detour = Some(waypoint);
            return Some((waypoint - origin).clamp_length_max(budget));
        }
        let (waypoint, score) = routed.route_point(origin, ground_clearance, clearance)?;
        if detour.is_none() {
            let direct = self.ground.get_or_insert_with(|| Navigation::new(hidden));
            let baseline = direct
                .route_point(origin, ground_clearance, 0.)
                .map_or_else(
                    || (origin.abs().max_element() - FORT).max(0.),
                    |(_, score)| score,
                );
            if score > baseline + MAX_BARRIER_DETOUR {
                return None;
            }
        }
        *detour = Some(waypoint);
        Some((waypoint - origin).clamp_length_max(budget))
    }
}

pub(super) fn circle_contact(origin: Vec2, step: Vec2, center: Vec2, radius: f32) -> Option<f32> {
    let offset = center - origin;
    let length = step.length_squared();
    let closest = if length > 0. {
        (offset.dot(step) / length).clamp(0., 1.)
    } else {
        0.
    };
    ((offset - step * closest).length_squared() <= radius.powi(2)).then_some(closest)
}

fn cell(index: usize) -> IVec2 {
    IVec2::new((index % WIDTH) as i32 - HALF, (index / WIDTH) as i32 - HALF)
}

fn index_of(cell: IVec2) -> Option<usize> {
    (cell.abs().max_element() <= HALF)
        .then(|| (cell.y + HALF) as usize * WIDTH + (cell.x + HALF) as usize)
}

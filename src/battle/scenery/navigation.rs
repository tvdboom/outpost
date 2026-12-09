use std::{cmp::Reverse, collections::BinaryHeap};

use bevy::prelude::*;

use super::{first_hit, footprints, overlaps, walk_step};
use crate::battle::{FIELD, FORT, Kind};

const CELL: f32 = 24.;
const HALF: i32 = (FIELD / CELL) as i32 + 3;
const WIDTH: usize = (HALF * 2 + 1) as usize;
const UNREACHABLE: u16 = u16::MAX;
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
pub(in crate::battle) struct Navigation {
    pub(in crate::battle) hidden: u64,
    cost: Vec<u16>,
}

impl Navigation {
    fn new(hidden: u64) -> Self {
        let obstacles: Vec<_> = footprints(hidden).collect();
        let largest = Kind::ALL
            .into_iter()
            .map(|kind| kind.spec().size)
            .fold(0., f32::max);
        // Inflate the circles enough to keep links between grid points clear.
        let clearance = largest * 1.16 * 0.21 + 7.;
        let mut blocked = vec![false; WIDTH * WIDTH];
        let mut cost = vec![UNREACHABLE; WIDTH * WIDTH];
        let mut frontier = BinaryHeap::new();
        for index in 0..cost.len() {
            let pos = cell(index).as_vec2() * CELL;
            blocked[index] = obstacles.iter().any(|&(center, radius)| {
                pos.distance_squared(center) < (radius + clearance).powi(2)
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
        Self { hidden, cost }
    }

    fn waypoint(&self, origin: Vec2, clearance: f32) -> Option<Vec2> {
        let cell = (origin / CELL).round().as_ivec2();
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
                    && score < best_score
                    && distance > 0.05
                    && first_hit(
                        self.hidden,
                        origin,
                        displacement / distance,
                        distance,
                        clearance,
                    )
                    .is_none()
                {
                    best = Some(pos);
                    best_score = score;
                }
            }
        }
        best
    }

    pub(in crate::battle) fn advance_step(
        navigation: &mut Option<Self>,
        hidden: u64,
        detour: &mut Option<Vec2>,
        origin: Vec2,
        target: Vec2,
        budget: f32,
        clearance: f32,
    ) -> Vec2 {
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

fn cell(index: usize) -> IVec2 {
    IVec2::new((index % WIDTH) as i32 - HALF, (index / WIDTH) as i32 - HALF)
}

fn index_of(cell: IVec2) -> Option<usize> {
    (cell.abs().max_element() <= HALF)
        .then(|| (cell.y + HALF) as usize * WIDTH + (cell.x + HALF) as usize)
}

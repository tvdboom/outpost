use bevy::{
    math::bounding::{Aabb2d, RayCast2d},
    prelude::*,
};

use super::{Battle, FORT, GUARD_EDGE, WALL_SIDES, WALL_TILE_WIDTH, WallTile};
use crate::fort::{ANTENNA_FOOTING, ANTENNA_FOOTING_SIZE, GATE_POS, JEEP_POS, JEEP_SIZE, Site};

const CLEARANCE: f32 = 12.;
const CORNER_CLEARANCE: f32 = 1.;
const POST_LIMIT: f32 = GUARD_EDGE - 4.;
const EMPLACEMENT_CLEARANCE: f32 = 42.;
const WALL_LANE_DEPTH: f32 = 42.;

pub(in crate::battle) struct Yard {
    obstacles: Vec<Aabb2d>,
    wall_spans: [Vec<(f32, f32)>; WALL_SIDES.len()],
}

impl Yard {
    pub(super) fn new(battle: &Battle, parked: bool, moving: Option<Aabb2d>) -> Self {
        let padded = |bounds: Aabb2d| Aabb2d {
            min: bounds.min - Vec2::splat(CLEARANCE),
            max: bounds.max + Vec2::splat(CLEARANCE),
        };
        let mut obstacles = Vec::with_capacity(Site::ALL.len() + battle.mounts.len() + 3);
        for site in Site::ALL {
            let (center, size) = site.layout();
            obstacles.push(padded(Aabb2d::new(center, size * 0.5)));
        }
        if battle.has_broadcast_antenna() {
            obstacles.push(padded(Aabb2d::new(
                ANTENNA_FOOTING,
                ANTENNA_FOOTING_SIZE * 0.5,
            )));
        }
        if parked {
            obstacles.push(padded(Aabb2d::new(JEEP_POS, JEEP_SIZE * 0.5)));
        }
        obstacles.extend(moving.map(padded));
        obstacles.extend(
            battle
                .mounts
                .iter()
                .filter(|mount| mount.gun.is_some() && mount.in_camp())
                .map(|mount| padded(Aabb2d::new(mount.pos, Vec2::splat(25.)))),
        );
        let wall_spans = WALL_SIDES.map(|outward| {
            let tangent = Vec2::new(outward.y, -outward.x);
            let gate = WallTile::at(Vec2::NEG_Y, GATE_POS);
            let mut lanes: Vec<_> = battle
                .mounts
                .iter()
                .filter(|mount| mount.gun.is_some() && mount.outward == outward)
                .filter_map(|mount| {
                    let tile = mount.wall_tile()?;
                    (!battle.wall_section(tile).open())
                        .then_some((mount.pos.dot(tangent), EMPLACEMENT_CLEARANCE))
                })
                .collect();
            if outward == gate.outward() && !battle.wall_section(gate).open() {
                lanes.push((GATE_POS.dot(tangent), WALL_TILE_WIDTH * 0.5 + CLEARANCE));
            }
            lanes.sort_unstable_by(|a, b| (a.0 - a.1).total_cmp(&(b.0 - b.1)));
            let mut spans = Vec::with_capacity(lanes.len() + 1);
            let mut start = -POST_LIMIT;
            for (along, half_width) in lanes {
                obstacles.push(Aabb2d::new(
                    outward * FORT + tangent * along,
                    outward.abs() * WALL_LANE_DEPTH + tangent.abs() * half_width,
                ));
                let end = (along - half_width - CORNER_CLEARANCE).min(POST_LIMIT);
                if start < end {
                    spans.push((start, end));
                }
                start = start.max(along + half_width + CORNER_CLEARANCE);
            }
            if start < POST_LIMIT {
                spans.push((start, POST_LIMIT));
            }
            spans
        });
        Self {
            obstacles,
            wall_spans,
        }
    }

    pub(super) fn wall_post(&self, pos: Vec2, side: usize, shift: f32) -> Vec2 {
        let outward = WALL_SIDES[side];
        let tangent = Vec2::new(outward.y, -outward.x);
        let spans = &self.wall_spans[side];
        let width: f32 = spans.iter().map(|(start, end)| end - start).sum();
        let mut offset =
            ((pos.dot(tangent) + POST_LIMIT) / (2. * POST_LIMIT)).clamp(0., 1.) * width;
        // Spread the posts across the open stretches so guards don't pile up next to a mount.
        for (index, &(start, end)) in spans.iter().enumerate() {
            let length = end - start;
            if offset <= length || index == spans.len() - 1 {
                let along = (start + offset).min(end);
                let target = along + shift;
                let target = if (start..=end).contains(&target) {
                    target
                } else {
                    (along - shift).clamp(start, end)
                };
                return self.clear_position(outward * pos.dot(outward) + tangent * target);
            }
            offset -= length;
        }
        pos
    }

    fn contains(bounds: &Aabb2d, point: Vec2) -> bool {
        point.cmpge(bounds.min).all() && point.cmple(bounds.max).all()
    }

    pub(super) fn clear(&self, from: Vec2, to: Vec2) -> bool {
        let offset = to - from;
        if let Ok(direction) = Dir2::new(offset) {
            let cast = RayCast2d::new(from, direction, offset.length());
            self.obstacles
                .iter()
                .all(|bounds| cast.aabb_intersection_at(bounds).is_none())
        } else {
            self.open(from)
        }
    }

    pub(super) fn open(&self, point: Vec2) -> bool {
        self.obstacles
            .iter()
            .all(|bounds| !Self::contains(bounds, point))
    }

    pub(super) fn clear_position(&self, point: Vec2) -> Vec2 {
        if self.open(point) {
            return point;
        }
        // A vehicle can move into a guard's path, and old saves can put guards inside buildings.
        self.obstacles
            .iter()
            .flat_map(|bounds| {
                let min = bounds.min - Vec2::splat(CORNER_CLEARANCE);
                let max = bounds.max + Vec2::splat(CORNER_CLEARANCE);
                let nearest = point.clamp(min, max);
                [
                    Vec2::new(min.x, nearest.y),
                    Vec2::new(max.x, nearest.y),
                    Vec2::new(nearest.x, min.y),
                    Vec2::new(nearest.x, max.y),
                ]
                .into_iter()
                .chain(corners(bounds))
            })
            .filter(|candidate| {
                candidate.abs().max_element() <= GUARD_EDGE && self.open(*candidate)
            })
            .min_by(|a, b| {
                a.distance_squared(point)
                    .total_cmp(&b.distance_squared(point))
            })
            .unwrap_or(point)
    }

    pub(super) fn waypoint(&self, from: Vec2, to: Vec2) -> Option<Vec2> {
        // Search the shortest chain of visible corners, working back from the destination.
        let points: Vec<_> = [to, from]
            .into_iter()
            .chain(
                self.obstacles
                    .iter()
                    .flat_map(corners)
                    .filter(|point| point.abs().max_element() <= GUARD_EDGE && self.open(*point)),
            )
            .collect();
        let mut distance = vec![f32::INFINITY; points.len()];
        let mut settled = vec![false; points.len()];
        let mut next = None;
        let mut current = 0;
        distance[current] = 0.;
        while current != 1 && distance[current].is_finite() {
            settled[current] = true;
            for (index, &point) in points
                .iter()
                .enumerate()
                .filter(|(index, _)| !settled[*index])
            {
                let cost = distance[current] + point.distance(points[current]);
                if cost < distance[index] && self.clear(points[current], point) {
                    distance[index] = cost;
                    if index == 1 {
                        next = Some(points[current]);
                    }
                }
            }
            current = (0..points.len())
                .filter(|&index| !settled[index])
                .min_by(|&a, &b| distance[a].total_cmp(&distance[b]))?;
        }
        next
    }
}

fn corners(bounds: &Aabb2d) -> [Vec2; 4] {
    let min = bounds.min - Vec2::splat(CORNER_CLEARANCE);
    let max = bounds.max + Vec2::splat(CORNER_CLEARANCE);
    [min, Vec2::new(min.x, max.y), max, Vec2::new(max.x, min.y)]
}

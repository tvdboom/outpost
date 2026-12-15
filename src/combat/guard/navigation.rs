use bevy::{
    math::bounding::{Aabb2d, RayCast2d},
    prelude::*,
};

use super::{Battle, FORT, GUARD_EDGE, WALL_SIDES, WALL_TILE_WIDTH, WallTile};
use crate::outposts::fort::{
    ANTENNA_FOOTING, ANTENNA_FOOTING_SIZE, CAMP_PROPS, CampProp, GATE_POS, JEEP_POS, JEEP_SIZE,
    Site,
};

const CLEARANCE: f32 = 12.;
const CORNER_CLEARANCE: f32 = 1.;
const POST_LIMIT: f32 = GUARD_EDGE - 4.;
const EMPLACEMENT_CLEARANCE: f32 = 42.;
const WALL_LANE_DEPTH: f32 = 42.;
const TOWER_POST_CLEARANCE: f32 = 31.;

pub(in crate::combat) struct Yard {
    obstacles: Vec<Aabb2d>,
    wall_spans: [Vec<(f32, f32)>; WALL_SIDES.len()],
    tower_posts: [Vec<f32>; WALL_SIDES.len()],
}

impl Yard {
    pub(super) fn new(
        battle: &Battle,
        parked: bool,
        moving: Option<Aabb2d>,
        avoid_camp_props: bool,
    ) -> Self {
        Self::with_clearance(battle, parked, moving, avoid_camp_props, CLEARANCE)
    }

    pub(super) fn with_clearance(
        battle: &Battle,
        parked: bool,
        moving: Option<Aabb2d>,
        avoid_camp_props: bool,
        clearance: f32,
    ) -> Self {
        let padded = |bounds: Aabb2d| Aabb2d {
            min: bounds.min - Vec2::splat(clearance),
            max: bounds.max + Vec2::splat(clearance),
        };
        let mut obstacles = Vec::with_capacity(Site::ALL.len() + battle.mounts.len() + 3);
        for site in Site::ALL {
            let (center, size) = site.layout();
            obstacles.push(padded(Aabb2d::new(center, size * 0.5)));
        }
        if avoid_camp_props {
            obstacles.extend(CAMP_PROPS.iter().map(CampProp::footprint));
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
        let mut tower_posts = std::array::from_fn(|_| Vec::new());
        for tower in battle.active_watchtowers() {
            let tile = tower.tile;
            tower_posts[tile.side()].push(tile.center().dot(tile.tangent()));
        }
        Self {
            obstacles,
            wall_spans,
            tower_posts,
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
                let post = self.clear_position(outward * pos.dot(outward) + tangent * target);
                return self.clear_tower_post(post, side, tangent);
            }
            offset -= length;
        }
        pos
    }

    fn clear_tower_post(&self, post: Vec2, side: usize, tangent: Vec2) -> Vec2 {
        let towers = &self.tower_posts[side];
        let clears_stairs = |along: f32| {
            towers
                .iter()
                .all(|center| (along - center).abs() >= TOWER_POST_CLEARANCE)
        };
        let along = post.dot(tangent);
        if clears_stairs(along) {
            return post;
        }
        // Keep the existing spacing unless the post is directly in front of a tower.
        towers
            .iter()
            .flat_map(|center| [center - TOWER_POST_CLEARANCE, center + TOWER_POST_CLEARANCE])
            .filter(|&edge| edge.abs() <= POST_LIMIT && clears_stairs(edge))
            .map(|edge| post + tangent * (edge - along))
            .filter(|&candidate| self.open(candidate))
            .min_by(|a, b| {
                a.distance_squared(post)
                    .total_cmp(&b.distance_squared(post))
            })
            .unwrap_or(post)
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

    pub(super) fn clip_detour(&self, anchor: Vec2, offset: Vec2) -> Vec2 {
        let limit = anchor.abs().max(Vec2::splat(GUARD_EDGE));
        let offset = (anchor + offset).clamp(-limit, limit) - anchor;
        let Ok(direction) = Dir2::new(offset) else {
            return Vec2::ZERO;
        };
        let distance = offset.length();
        let cast = RayCast2d::new(anchor, direction, distance);
        let Some((hit, bounds)) = self
            .obstacles
            .iter()
            .filter_map(|bounds| cast.aabb_intersection_at(bounds).map(|hit| (hit, bounds)))
            .min_by(|a, b| a.0.total_cmp(&b.0))
        else {
            return offset;
        };
        // Keep the part parallel to the obstacle. Losing the whole detour
        // at a fence would slide both walkers back onto the same spot.
        let stop = direction * (hit - 0.1).max(0.);
        let point = anchor + stop;
        let outside = (bounds.min - point).max(point - bounds.max);
        let slide = if outside.x > outside.y {
            Vec2::new(stop.x, offset.y)
        } else {
            Vec2::new(offset.x, stop.y)
        };
        if self.clear(point, anchor + slide) {
            slide
        } else {
            stop
        }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{combat::WallEquipment, outposts::research::Research};

    #[test]
    fn wall_posts_keep_the_tower_entrance_clear() {
        let mut battle = Battle::new(true);
        for mount in &mut battle.mounts {
            mount.gun = None;
        }
        let tower = WallEquipment::Watchtower;
        let tile = tower.legacy_tile();
        battle.mark_researched(Research::GuardTowers);
        assert!(battle.place_wall_equipment(tower, tile));
        let yard = battle.guard_yard();
        let center = tile.center() - tile.outward() * 17.;
        let right = tile.tangent();
        let left_post = center - right * 37.;
        let right_post = center + right * 21.;

        assert_eq!(yard.wall_post(left_post, tile.side(), 0.), left_post);
        let right_post = yard.wall_post(right_post, tile.side(), 0.);
        assert_eq!(right_post, center + right * TOWER_POST_CLEARANCE);
        assert!(yard.open(right_post));
    }
}

use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap, VecDeque},
};

use bevy::prelude::*;

use super::{Battle, EngineeringBlocker, FIELD, Trap, TrapKind};

pub(crate) const BARRIER_SEGMENT_LENGTH: f32 = 48.;
const SNAP_DISTANCE: f32 = 14.;
const SEGMENT_RADIUS: f32 = 13.;
const END_CLEARANCE: f32 = 6.;
const TRAP_EDGE_CLEARANCE: f32 = 0.5;
const MIN_SEGMENT_LENGTH: f32 = 6.;
pub(super) const SEGMENTS_PER_SLOT: usize = 2;
const MAX_ROUTE_EXTRA: i32 = 60;
const DIRECTIONS: [IVec2; 8] = [
    IVec2::X,
    IVec2::new(1, 1),
    IVec2::Y,
    IVec2::new(-1, 1),
    IVec2::NEG_X,
    IVec2::new(-1, -1),
    IVec2::NEG_Y,
    IVec2::new(1, -1),
];

#[derive(Clone, Copy)]
pub(crate) struct BarrierSegment {
    pub(crate) pos: Vec2,
    pub(crate) angle: f32,
    pub(crate) length: f32,
}

impl BarrierSegment {
    fn new(start: Vec2, end: Vec2) -> Self {
        let step = end - start;
        Self {
            pos: start.lerp(end, 0.5),
            angle: step.to_angle(),
            length: step.length(),
        }
    }

    pub(super) fn ends(self) -> [Vec2; 2] {
        let half = Vec2::from_angle(self.angle) * (self.length * 0.5);
        [self.pos - half, self.pos + half]
    }

    fn samples(self, inset: f32) -> impl Iterator<Item = Vec2> {
        let half = (self.length * 0.5 - inset).max(0.);
        let step = Vec2::from_angle(self.angle) * half;
        let intervals = (half / (BARRIER_SEGMENT_LENGTH * 0.25) - 0.001).ceil() as u32;
        (0..=intervals).map(move |index| {
            let fraction = index as f32 / intervals.max(1) as f32;
            self.pos + step * (2. * fraction - 1.)
        })
    }

    pub(super) fn placement_footprint(self) -> impl Iterator<Item = (Vec2, f32)> {
        // The samples overlap across the whole ground footprint, including diagonal joints.
        self.samples(0.).map(|pos| (pos, SEGMENT_RADIUS + 5.))
    }

    // A row needs its full width alongside a bank or rail, but only room for
    // the last post where it runs up to one.
    fn perimeter_radius(self, pos: Vec2) -> f32 {
        let across = Vec2::from_angle(self.angle).perp().abs() * SEGMENT_RADIUS;
        let width = if pos.x.abs() > pos.y.abs() {
            across.x
        } else {
            across.y
        };
        width.max(END_CLEARANCE)
    }

    pub(super) fn overlaps_perimeter(self, overlaps: impl Fn(Vec2, f32) -> bool) -> bool {
        self.samples(0.)
            .any(|pos| overlaps(pos, self.perimeter_radius(pos)))
    }

    fn fit_perimeter(self, battle: &Battle, first: bool, last: bool) -> Option<Self> {
        if !battle.fence.built && !battle.moat {
            return Some(self);
        }
        let blocked = |pos| battle.trap_overlaps_perimeter(pos, self.perimeter_radius(pos));
        let [a, b] = self.ends();
        // Only trim a free end. Never leave a gap at a joint or cross a perimeter.
        let reverse = first && !blocked(b);
        let origin = if reverse { b } else { a };
        if blocked(origin) {
            return None;
        }
        let mut clear = origin;
        for sample in self.samples(0.).skip(1) {
            let mut stop = if reverse { a + (b - sample) } else { sample };
            if !blocked(stop) {
                clear = stop;
                continue;
            }
            if !reverse && !last {
                return None;
            }
            // Locate the edge within a fraction of a world unit.
            for _ in 0..9 {
                let mid = clear.midpoint(stop);
                if blocked(mid) {
                    stop = mid;
                } else {
                    clear = mid;
                }
            }
            let length = origin.distance(clear);
            return (length >= MIN_SEGMENT_LENGTH).then_some(Self {
                pos: origin.midpoint(clear),
                length,
                ..self
            });
        }
        Some(self)
    }

    pub(super) fn overlaps_trap(self, pos: Vec2, radius: f32) -> bool {
        self.trap_interval(pos, radius).is_some()
    }

    fn trap_interval(self, pos: Vec2, radius: f32) -> Option<(f32, f32)> {
        let direction = Vec2::from_angle(self.angle);
        let offset = pos - self.pos;
        let across = (direction.perp_dot(offset).abs() - SEGMENT_RADIUS).max(0.);
        let reach_squared = radius.powi(2) - across.powi(2);
        if reach_squared <= 0. {
            return None;
        }
        let center = offset.dot(direction);
        let reach = reach_squared.sqrt();
        let half = self.length * 0.5;
        let start = (center - reach).max(-half);
        let end = (center + reach).min(half);
        (start < end).then_some((start, end))
    }

    fn append_trap_clear_pieces(self, traps: &[Trap], pieces: &mut Vec<Self>) {
        let mut occupied: Vec<_> = traps
            .iter()
            .filter(|trap| !trap.kind.is_barrier())
            .filter_map(|trap| {
                self.trap_interval(trap.pos, trap.kind.footprint() + TRAP_EDGE_CLEARANCE)
            })
            .collect();
        if occupied.is_empty() {
            pieces.push(self);
            return;
        }
        occupied.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let direction = Vec2::from_angle(self.angle);
        let mut start = -self.length * 0.5;
        for (blocked_start, blocked_end) in occupied
            .into_iter()
            .chain(std::iter::once((self.length * 0.5, self.length * 0.5)))
        {
            if blocked_start - start >= MIN_SEGMENT_LENGTH {
                pieces.push(Self {
                    pos: self.pos + direction * ((start + blocked_start) * 0.5),
                    angle: self.angle,
                    length: blocked_start - start,
                });
            }
            start = start.max(blocked_end);
        }
    }
}

pub(crate) struct BarrierLine {
    pub(crate) segments: Vec<BarrierSegment>,
    pub(crate) slots: usize,
    pub(crate) scrap: u32,
    pub(crate) status: BarrierLineStatus,
}

pub(crate) struct BarrierSale {
    pub(crate) ids: Vec<u64>,
    pub(crate) scrap: u32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum BarrierLineStatus {
    Clear,
    Blocked,
    Occupied,
    Capacity,
    Supplies,
    Unavailable,
}

impl Battle {
    pub(crate) fn shock_trap_barrier_angle(&self, pos: Vec2) -> Option<f32> {
        // A barrier can end just outside the opening it leaves around the trap.
        let reach = TrapKind::Shock.footprint() + SEGMENT_RADIUS + MIN_SEGMENT_LENGTH;
        self.traps
            .iter()
            .filter_map(Trap::barrier_segment)
            .filter_map(|segment| {
                let distance = point_segment_distance_squared(pos, segment.ends());
                (distance <= reach.powi(2)).then_some((distance, segment.angle))
            })
            .min_by(|(a, _), (b, _)| a.total_cmp(b))
            .map(|(_, angle)| angle)
    }

    pub(crate) fn barrier_at(&self, point: Vec2) -> Option<u64> {
        self.traps
            .iter()
            .filter(|trap| trap.kind.is_barrier())
            .filter_map(|trap| {
                let (distance, reach) = trap.barrier_segment().map_or_else(
                    || (point.distance_squared(trap.pos), trap.kind.footprint()),
                    |segment| {
                        (
                            point_segment_distance_squared(point, segment.ends()),
                            SNAP_DISTANCE,
                        )
                    },
                );
                (distance <= reach.powi(2) && self.can_see(trap.pos)).then_some((trap.id, distance))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(id, _)| id)
    }

    pub(crate) fn barrier_sale(&self, start: u64, end: u64) -> Option<BarrierSale> {
        if self.phase != super::Phase::Day {
            return None;
        }
        let barriers: Vec<_> = self
            .traps
            .iter()
            .filter(|trap| trap.kind.is_barrier() && self.can_see(trap.pos))
            .collect();
        let first = barriers.iter().position(|trap| trap.id == start)?;
        let last = barriers.iter().position(|trap| trap.id == end)?;
        let mut previous = vec![None; barriers.len()];
        previous[first] = Some(first);
        let mut frontier = VecDeque::from([first]);
        while let Some(here) = frontier.pop_front() {
            if here == last {
                let mut ids = Vec::new();
                let mut scrap = 0;
                let mut index = last;
                loop {
                    let trap = barriers[index];
                    ids.push(trap.id);
                    scrap += trap.sell_value();
                    if index == first {
                        ids.reverse();
                        return Some(BarrierSale { ids, scrap });
                    }
                    index = previous[index]?;
                }
            }
            for (index, next) in barriers.iter().enumerate() {
                if previous[index].is_none() && barriers_join(barriers[here], next, &self.traps) {
                    previous[index] = Some(here);
                    frontier.push_back(index);
                }
            }
        }
        None
    }

    pub(super) fn sell_barriers(&mut self, start: u64, end: u64) -> bool {
        let Some(sale) = self.barrier_sale(start, end) else {
            return false;
        };
        self.traps.retain(|trap| !sale.ids.contains(&trap.id));
        self.navigation.barriers = None;
        self.refund_sale(sale.scrap);
        true
    }

    pub(crate) fn barrier_start(&self, point: Vec2) -> Vec2 {
        self.snapped_barrier_end(point)
            .map_or(point, |(end, _)| end)
    }

    fn snapped_barrier_end(&self, point: Vec2) -> Option<(Vec2, Vec2)> {
        self.traps
            .iter()
            .filter_map(Trap::barrier_segment)
            .flat_map(|segment| segment.ends().map(|end| (end, end - segment.pos)))
            .filter(|(end, _)| end.distance_squared(point) <= SNAP_DISTANCE.powi(2))
            .min_by(|(a, _), (b, _)| {
                a.distance_squared(point)
                    .total_cmp(&b.distance_squared(point))
            })
    }

    pub(crate) fn barrier_line(
        &self,
        kind: TrapKind,
        start: Vec2,
        end: Vec2,
    ) -> Option<BarrierLine> {
        if !kind.is_barrier()
            || ![start, end]
                .into_iter()
                .all(|pos| pos.is_finite() && pos.abs().max_element() <= FIELD)
        {
            return None;
        }
        let joint = self.snapped_barrier_end(start);
        let start = joint.map_or(start, |(point, _)| point);
        let offset = end - start;
        let close = offset.length_squared() < (BARRIER_SEGMENT_LENGTH * 0.5).powi(2);
        // Before choosing a direction, show a stake centered on the cursor and aligned with the fort.
        let heading = if close {
            joint.map_or_else(
                || {
                    if start.x.abs() > start.y.abs() {
                        Vec2::Y
                    } else {
                        Vec2::X
                    }
                },
                |(_, forward)| forward,
            )
        } else {
            offset
        };
        let mut directions = DIRECTIONS;
        directions.sort_by(|a, b| {
            b.as_vec2()
                .normalize()
                .dot(heading)
                .total_cmp(&a.as_vec2().normalize().dot(heading))
        });
        let fit = |segment: BarrierSegment, first, last| {
            let segment = segment.fit_perimeter(self, first, last)?;
            segment
                .placement_footprint()
                .all(|(pos, radius)| self.trap_ground_clear(pos, radius))
                .then_some(segment)
        };
        let plan = |heading: IVec2, check_ground: bool| {
            let step = heading.as_vec2() * BARRIER_SEGMENT_LENGTH;
            let anchor = if joint.is_some() {
                start
            } else {
                start - step * 0.5
            };
            let mut first_end = anchor + step;
            let mut first = BarrierSegment::new(anchor, first_end);
            if check_ground {
                first = fit(first, joint.is_none(), true)?;
            }
            if close {
                return Some(vec![first]);
            }
            // Start the grid at a clipped bank or fence instead of charging for
            // a stub when there is room for a full section along the drag.
            let edge = first.ends()[0];
            if !edge.abs_diff_eq(anchor, 0.01)
                && (end - edge).dot(step) >= step.length_squared()
                && let Some(full) = fit(BarrierSegment::new(edge, edge + step), false, false)
            {
                first = full;
                first_end = edge + step;
            }
            let mut rest = find_route(first_end, end, |next, last| {
                segments_clear(first.ends(), next.ends())
                    && (!check_ground || fit(next, false, last).is_some())
            })?;
            if check_ground && let Some(last) = rest.last_mut() {
                if !first.ends()[1].abs_diff_eq(first_end, 0.01) {
                    return None;
                }
                *last = fit(*last, false, true)?;
            }
            Some(std::iter::once(first).chain(rest).collect())
        };
        let route = directions
            .into_iter()
            .take(if close { 1 } else { 3 })
            .find_map(|heading| plan(heading, true));
        let blocked = route.is_none();
        let route = route
            .or_else(|| plan(directions[0], false))
            .unwrap_or_default();
        let mut segments = Vec::with_capacity(route.len());
        for segment in route {
            segment.append_trap_clear_pieces(&self.traps, &mut segments);
        }
        segments.retain(|segment| {
            self.traps
                .iter()
                .filter(|trap| trap.kind.is_barrier())
                .all(|trap| {
                    if let Some(other) = trap.barrier_segment() {
                        segments_clear(segment.ends(), other.ends())
                    } else {
                        !segment.overlaps_trap(trap.pos, trap.kind.footprint())
                    }
                })
        });
        let slots = segments.len().div_ceil(SEGMENTS_PER_SLOT);
        let scrap = kind.barrier_segment_cost() * segments.len() as u32;
        let status = match self.barrier_build_blocker(kind) {
            Some(EngineeringBlocker::Daylight | EngineeringBlocker::Research(_)) => {
                BarrierLineStatus::Unavailable
            }
            _ if blocked => BarrierLineStatus::Blocked,
            _ if slots > self.trap_capacity_remaining() => BarrierLineStatus::Capacity,
            _ if scrap > self.scrap => BarrierLineStatus::Supplies,
            _ if segments.is_empty() => BarrierLineStatus::Occupied,
            _ => BarrierLineStatus::Clear,
        };
        Some(BarrierLine {
            segments,
            slots,
            scrap,
            status,
        })
    }

    pub(super) fn place_barrier_line(&mut self, kind: TrapKind, start: Vec2, end: Vec2) -> bool {
        let Some(line) = self.barrier_line(kind, start, end) else {
            return false;
        };
        if line.status != BarrierLineStatus::Clear {
            return false;
        }
        self.scrap -= line.scrap;
        for group in line.segments.chunks(SEGMENTS_PER_SLOT) {
            let slot = self.next_id;
            for segment in group {
                let trap = self.push_trap(kind, segment.pos, Some(segment.angle));
                trap.barrier_span = Some(segment.length);
                trap.barrier_slot = Some(slot);
            }
        }
        self.sounds
            .push(super::Sound::Construction(super::Construction::Trap(kind)));
        true
    }
}

fn barriers_join(first: &Trap, second: &Trap, traps: &[Trap]) -> bool {
    if first.barrier_slot.is_some() && first.barrier_slot == second.barrier_slot {
        return true;
    }
    let (Some(first), Some(second)) = (first.barrier_segment(), second.barrier_segment()) else {
        return false;
    };
    for a in first.ends() {
        for b in second.ends() {
            let gap = b - a;
            if gap.length_squared() <= 0.01 {
                return true;
            }
            // A trap can split a line into two pieces whose ends still face each other.
            if gap.length_squared() <= 112_f32.powi(2)
                && (a - first.pos).dot(gap) > 0.
                && (b - second.pos).dot(-gap) > 0.
                && traps
                    .iter()
                    .filter(|trap| !trap.kind.is_barrier())
                    .any(|trap| {
                        let radius = trap.kind.footprint();
                        let reach = radius + SEGMENT_RADIUS + MIN_SEGMENT_LENGTH;
                        a.distance_squared(trap.pos) <= reach.powi(2)
                            && b.distance_squared(trap.pos) <= reach.powi(2)
                            && point_segment_distance_squared(trap.pos, [a, b]) <= radius.powi(2)
                    })
            {
                return true;
            }
        }
    }
    false
}

impl Trap {
    pub(crate) fn barrier_segment(&self) -> Option<BarrierSegment> {
        self.barrier_angle.map(|angle| BarrierSegment {
            pos: self.pos,
            angle,
            length: self.barrier_span.unwrap_or(BARRIER_SEGMENT_LENGTH),
        })
    }

    pub(crate) fn sell_value(&self) -> u32 {
        if self.barrier_angle.is_some() {
            self.kind.barrier_segment_cost() / 2
        } else {
            self.kind.sell_value()
        }
    }

    pub(super) fn barrier_footprints(&self) -> impl Iterator<Item = (Vec2, f32)> {
        let standing = self.barrier_health() > 0.;
        let (radius, segment) = match self.barrier_segment() {
            Some(segment) => (SEGMENT_RADIUS.min(segment.length * 0.5), Some(segment)),
            None => (23., None),
        };
        // Keep the round collision caps within the built length so that the opening over a trap is walkable.
        segment
            .into_iter()
            .flat_map(move |segment| segment.samples(radius))
            .chain(segment.is_none().then_some(self.pos))
            .filter(move |_| standing)
            .map(move |center| (center, radius))
    }
}

fn find_route(
    origin: Vec2,
    end: Vec2,
    clear: impl Fn(BarrierSegment, bool) -> bool,
) -> Option<Vec<BarrierSegment>> {
    let offset = (end - origin) / BARRIER_SEGMENT_LENGTH;
    // At a midpoint, prefer the nearer cell to the anchor and keep exact joins stable.
    let goal = ((offset.abs() + Vec2::splat(0.4999)).floor() * offset.signum()).as_ivec2();
    let pos = |cell: IVec2| origin + cell.as_vec2() * BARRIER_SEGMENT_LENGTH;
    if goal == IVec2::ZERO {
        return Some(Vec::new());
    }
    if !DIRECTIONS
        .into_iter()
        .any(|direction| clear(BarrierSegment::new(pos(goal - direction), pos(goal)), true))
    {
        return None;
    }
    let estimate = |cell: IVec2| {
        let dist = (goal - cell).abs();
        10 * dist.max_element() + 4 * dist.min_element()
    };
    let limit = estimate(IVec2::ZERO) + MAX_ROUTE_EXTRA;
    let mut visited = HashMap::from([(IVec2::ZERO, (0, IVec2::ZERO))]);
    let mut frontier = BinaryHeap::from([Reverse((estimate(IVec2::ZERO), 0, 0, 0))]);
    while let Some(Reverse((_, negative_cost, x, y))) = frontier.pop() {
        let cost = -negative_cost;
        let here = IVec2::new(x, y);
        if cost != visited[&here].0 {
            continue;
        }
        if here == goal {
            let mut path = Vec::new();
            let mut cell = here;
            while cell != IVec2::ZERO {
                let previous = visited[&cell].1;
                let segment = BarrierSegment::new(pos(previous), pos(cell));
                if path
                    .iter()
                    .any(|next: &BarrierSegment| !segments_clear(next.ends(), segment.ends()))
                {
                    return None;
                }
                path.push(segment);
                cell = previous;
            }
            path.reverse();
            return Some(path);
        }
        for direction in DIRECTIONS {
            let next = here + direction;
            let cost = cost
                + if direction.x != 0 && direction.y != 0 {
                    14
                } else {
                    10
                };
            let score = cost + estimate(next);
            if score <= limit
                && visited.get(&next).is_none_or(|(old, _)| cost < *old)
                && clear(BarrierSegment::new(pos(here), pos(next)), next == goal)
            {
                visited.insert(next, (cost, here));
                frontier.push(Reverse((score, -cost, next.x, next.y)));
            }
        }
    }
    None
}

fn segments_clear(a: [Vec2; 2], b: [Vec2; 2]) -> bool {
    let shared = a.iter().any(|first| {
        b.iter()
            .any(|second| first.distance_squared(*second) < 0.01)
    });
    if shared {
        // Connected ends can touch, while placing a segment back over itself is blocked.
        return (a[0] + a[1]).distance_squared(b[0] + b[1]) > 1.;
    }
    let first = a[1] - a[0];
    let second = b[1] - b[0];
    let determinant = first.perp_dot(second);
    if determinant.abs() > 0.01 {
        let gap = b[0] - a[0];
        let range = 0. ..=1.;
        if range.contains(&(gap.perp_dot(second) / determinant))
            && range.contains(&(gap.perp_dot(first) / determinant))
        {
            return false;
        }
    }
    a.into_iter()
        .all(|point| point_segment_distance_squared(point, b) >= (2. * SEGMENT_RADIUS).powi(2))
        && b.into_iter()
            .all(|point| point_segment_distance_squared(point, a) >= (2. * SEGMENT_RADIUS).powi(2))
}

fn point_segment_distance_squared(point: Vec2, [start, end]: [Vec2; 2]) -> f32 {
    let step = end - start;
    let along = (point - start).dot(step) / step.length_squared();
    point.distance_squared(start + step * along.clamp(0., 1.))
}

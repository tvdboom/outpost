use std::f32::consts::TAU;

use bevy_egui::egui::{Color32, Painter, Pos2, Rect, Vec2, load::SizedTexture, vec2};

use super::{
    Map, Motion, Path, Stage, TUNNEL_SHRINK, Worker, floor_perspective, project, scale, shadow,
    smoothstep, tunnel_appearance,
};
use crate::{
    combat::{EnemySize, Kind},
    hive::{
        Hive,
        animation::{
            COLONY_BROOD_FACINGS, COLONY_BROOD_FLOOR_TILT, COLONY_BROOD_FOOT_Y,
            COLONY_BROOD_HEIGHT, COLONY_BROOD_WIDTH, CROWN_STRIDE, ColonySheet, HEAVY_STRIDE,
            SWING_FRACTION,
        },
    },
    ui::{
        assets::COLONY_BROOD_KINDS,
        hive::colony::paths::Passage::{
            self, Hatchery, LowerAssault, Queen, Rear, Scavenger, UpperAssault,
        },
    },
};

const EARLY_PATHS: [(Passage, Passage); 3] = [
    (Queen, LowerAssault),
    (Hatchery, LowerAssault),
    (Queen, Hatchery),
];
const LARGE_PATHS: [(Passage, Passage); 6] = [
    (Queen, LowerAssault),
    (Hatchery, UpperAssault),
    (LowerAssault, UpperAssault),
    (Queen, Hatchery),
    (Hatchery, LowerAssault),
    (Queen, UpperAssault),
];

const EARLY_BROOD_CIRCUIT: &[Passage] =
    &[Scavenger, Rear, Queen, Hatchery, LowerAssault, Scavenger];
const WEST_BROOD_CIRCUIT: &[Passage] = &[Scavenger, Rear, Queen, Scavenger];
// The broad outer paths leave room for the siege brood to turn without
// sweeping the clutch or walking along the narrow shelf behind the queen.
const HEAVY_CIRCUIT: &[Passage] = &[Scavenger, LowerAssault, Hatchery, Scavenger];
const HEAVY_STARTS: [f32; 3] = [0.13, 0.48, 0.81];
const LATE_BROOD_CIRCUIT: &[Passage] = &[
    Scavenger,
    Rear,
    Queen,
    Hatchery,
    UpperAssault,
    LowerAssault,
    Scavenger,
];

fn passages(stage: Stage) -> &'static [(Passage, Passage)] {
    if matches!(stage, Stage::Expanded | Stage::Mature) {
        &LARGE_PATHS
    } else {
        &EARLY_PATHS
    }
}

#[derive(Clone, Copy)]
struct PassageTrip {
    ground: Pos2,
    heading: Vec2,
    stride: f32,
    recess: f32,
}

impl PassageTrip {
    fn new(path: &Path, stride: f32, returning: bool, lane: f32) -> Self {
        let (distance, direction) = if returning {
            (path.length - stride, -1.)
        } else {
            (stride, 1.)
        };
        let recess = distance.min(path.length - distance);
        let offset = direction * lane * smoothstep(recess / TUNNEL_SHRINK);
        let (ground, heading) = path.lane(distance, offset, 25.);
        Self {
            ground,
            heading: heading * direction,
            stride,
            recess,
        }
    }
}

fn commute(stage: Stage, time: f32, index: usize, speed: f32, lane: f32) -> PassageTrip {
    let paths = passages(stage);
    let (a, b) = paths[index % paths.len()];
    let path = stage.routes().between(a, b);
    let leg_time = path.length / speed + 0.9;
    let t = (time + index as f32 * 17.73).rem_euclid(2. * leg_time);
    let stride = ((t % leg_time - 0.45) * speed).clamp(0., path.length);
    PassageTrip::new(path, stride, t >= leg_time, lane)
}

fn worker_count(stage: Stage) -> usize {
    [1, 4, 8, 14][stage as usize]
}

pub(super) fn workers(workers: &mut Vec<Worker>, stage: Stage, time: f32) {
    for index in 0..worker_count(stage) {
        let speed = 49. + (index % 5) as f32 * 4.7;
        let lane = 3. + (index % 4) as f32 * 2.7;
        let trip = commute(stage, time + 3., index, speed, lane);
        workers.push(Worker {
            ground: trip.ground,
            heading: trip.heading,
            motion: Motion::Walk(trip.stride),
            tunnel_distance: trip.recess,
            visibility: 1.,
            size: 0.91 + 0.045 * (index % 4) as f32,
            cargo: None,
        });
    }
}

pub(super) struct Brood {
    row: usize,
    trip: PassageTrip,
}

impl Brood {
    pub(super) fn heavy(&self) -> bool {
        self.row >= ColonySheet::HEAVY.first
    }

    fn kind(&self) -> Kind {
        COLONY_BROOD_KINDS[self.row]
    }

    pub fn ground(&self) -> Pos2 {
        self.trip.ground
    }

    pub(super) fn tunnel_distance(&self) -> f32 {
        self.trip.recess
    }

    fn width(&self) -> f32 {
        // Give the siege armor a wider stance. The Crown still needs room
        // to pass other travelers at the junction in front of the queen.
        let kind = self.kind();
        let width_factor = match kind.size_class(false) {
            EnemySize::Huge => 1.8,
            EnemySize::Large => 2.45,
            EnemySize::Medium => 2.,
            _ => 1.875,
        };
        kind.spec().size * width_factor
    }

    fn sprite(&self, map: &Map, recess_scale: f32) -> (Pos2, f32) {
        let size = self.width() * floor_perspective(self.ground()) * recess_scale;
        let height_above_ground = COLONY_BROOD_FOOT_Y - COLONY_BROOD_HEIGHT as f32 * 0.5;
        let center = project(map, self.ground())
            - vec2(0., height_above_ground / COLONY_BROOD_WIDTH as f32 * size) * scale(map);
        (center, size)
    }

    pub(super) fn footprint(&self, map: &Map) -> (Pos2, f32) {
        let (recess_scale, _) = tunnel_appearance(self.trip.recess);
        let (center, size) = self.sprite(map, recess_scale);
        (center, size * scale(map).x * 0.29 / recess_scale.sqrt())
    }

    pub(super) fn heading(&self) -> Vec2 {
        self.trip.heading
    }

    pub(super) fn steer(&mut self, offset: Vec2, direction: Option<Vec2>) {
        self.trip.ground += offset;
        if let Some(direction) = direction {
            self.trip.heading = direction;
        }
    }

    pub(super) fn draw(&self, painter: &Painter, map: &Map, texture: SizedTexture, opacity: f32) {
        let (recess_scale, recess_alpha) = tunnel_appearance(self.trip.recess);
        let alpha = recess_alpha * opacity;
        if alpha <= 0. {
            return;
        }
        let (center, size) = self.sprite(map, recess_scale);
        let unit = scale(map);
        let ground = project(map, self.ground());
        shadow(
            painter,
            ground,
            vec2(0.32, 0.14) * size * unit,
            alpha * 0.78,
        );
        let sheet = if self.heavy() {
            ColonySheet::HEAVY
        } else {
            ColonySheet::REGULAR
        };
        let cell = vec2(sheet.width as f32, sheet.height as f32);
        // Convert the distance a planted foot sweeps back in the model
        // to a full cycle in map units, independent of tunnel scaling.
        let cycle =
            |sweep| self.width() * sweep / ((1. - SWING_FRACTION) * COLONY_BROOD_WIDTH as f32);
        let step_length = match self.kind() {
            Kind::RhinoBeetle | Kind::Bombardier => cycle(HEAVY_STRIDE),
            Kind::CrownTarantula => cycle(CROWN_STRIDE),
            Kind::RootGrub => 16.,
            kind => (kind.spec().size * 0.64).max(16.),
        };
        let phase = self.trip.stride / step_length;
        let frame = (phase.fract() * sheet.frames as f32) as u32;
        let heading = self.heading() / vec2(1., COLONY_BROOD_FLOOR_TILT);
        let turn = heading.angle() / TAU * COLONY_BROOD_FACINGS as f32;
        let facing = (turn.round() as i32).rem_euclid(COLONY_BROOD_FACINGS as i32) as u32;
        let (x, y) = sheet.cel(self.row, facing, frame);
        let corner = vec2(x as f32, y as f32);
        let uv = Rect::from_min_max(
            ((corner + Vec2::splat(0.5)) / texture.size).to_pos2(),
            ((corner + cell - Vec2::splat(0.5)) / texture.size).to_pos2(),
        );
        painter.image(
            texture.id,
            Rect::from_center_size(center, cell * (size / cell.x) * unit),
            uv,
            Color32::from_rgb(240, 224, 207).gamma_multiply(alpha),
        );
    }
}

fn occasional(kind: Kind) -> bool {
    kind.size_class(false) >= EnemySize::Medium
        || matches!(kind, Kind::VenomTick | Kind::SpringCricket)
}

struct Roster {
    rows: Vec<usize>,
    slots: usize,
    fixed: usize,
}

impl Roster {
    fn new(hive: &Hive, include: impl Fn(Kind) -> bool, limit: usize) -> Self {
        let counts = COLONY_BROOD_KINDS.map(|kind| {
            if include(kind) {
                hive.army_kind(kind)
            } else {
                0
            }
        });
        // Take one of each owned species before repeating any. Finish the
        // last round so the same species don't always get the spare slots.
        let mut rows = Vec::new();
        let mut fixed = 0;
        for round in 0..limit {
            fixed = rows.len();
            for (row, count) in counts.into_iter().enumerate() {
                if count > round {
                    rows.push(row);
                }
            }
            if rows.len() == fixed || rows.len() >= limit {
                break;
            }
        }
        Self {
            slots: rows.len().min(limit),
            rows,
            fixed,
        }
    }

    fn row(&self, slot: usize, departure: i64) -> usize {
        if slot < self.fixed {
            return self.rows[slot];
        }
        // Only the last round shares slots. Swap species inside tunnels.
        let step = self.slots - self.fixed;
        let choices = (self.rows.len() - slot).div_ceil(step);
        let choice = departure.rem_euclid(choices as i64) as usize;
        self.rows[slot + choice * step]
    }
}

pub(super) fn brood(stage: Stage, hive: &Hive, time: f32) -> Vec<Brood> {
    let capacity = [8, 12, 16, 20][stage as usize].min(4 + hive.army_size() / 2);
    // Keep at least one rotation for medium brood. Spare space in a sparse
    // army can show all three large species even on the first map.
    let budget = (capacity / 4).max(2);
    let small_count: usize = COLONY_BROOD_KINDS
        .into_iter()
        .filter(|&kind| !occasional(kind))
        .map(|kind| hive.army_kind(kind))
        .sum();
    let room = capacity.saturating_sub(small_count).max(budget);
    let heavy_limit = (room - 1).min(HEAVY_STARTS.len());
    let heavy = Roster::new(
        hive,
        |kind| kind.size_class(false) >= EnemySize::Large,
        heavy_limit,
    );
    let medium = Roster::new(
        hive,
        |kind| occasional(kind) && kind.size_class(false) < EnemySize::Large,
        budget.min(room - heavy.slots),
    );
    let small = Roster::new(
        hive,
        |kind| !occasional(kind),
        capacity - medium.slots - heavy.slots,
    );
    let routes = stage.routes();
    let regular = small.slots + medium.slots;
    (0..regular + heavy.slots)
        .filter_map(|slot| {
            // Worker commutes already cover the east. Keep a few brood on
            // the shorter loop through the scavengers' ledge and rear tunnel.
            let (passages, order) = if slot >= regular {
                (HEAVY_CIRCUIT, slot - regular)
            } else if slot % 4 == 2 {
                (WEST_BROOD_CIRCUIT, slot / 4)
            } else {
                let full = match stage {
                    Stage::Starter | Stage::Growing => EARLY_BROOD_CIRCUIT,
                    Stage::Expanded | Stage::Mature => LATE_BROOD_CIRCUIT,
                };
                (full, slot - (slot + 1) / 4)
            };
            let paths = passages.windows(2).map(|p| routes.between(p[0], p[1]));
            let circuit: f32 = paths.clone().map(|path| path.length).sum();
            // Stagger the heavy walkers on one circuit at a common pace.
            // Running it in reverse can put two on the same ramp in lockstep.
            let returning = slot < regular && order % 2 == 1;
            let (speed, lane, start) = if slot >= regular {
                (49., 8., HEAVY_STARTS[order])
            } else {
                let mut rng = fastrand::Rng::with_seed(slot as u64);
                (
                    49. + rng.f32() * 19.,
                    5. + rng.f32() * 9.,
                    (order as f32 * 0.618_034).fract() - 0.14,
                )
            };
            let distance = circuit * start + time * if returning { -speed } else { speed };
            let lap = (distance / circuit).floor() as i64;
            let mut stride = distance.rem_euclid(circuit);
            let (route, path) = paths.clone().enumerate().find(|&(_, path)| {
                if stride < path.length {
                    return true;
                }
                stride -= path.length;
                false
            })?;
            let departure = lap * paths.len() as i64 + route as i64;
            let row = if slot < small.slots {
                small.row(slot, departure)
            } else if slot < regular {
                medium.row(slot - small.slots, departure)
            } else {
                heavy.row(order, departure)
            };
            if returning {
                stride = path.length - stride;
            }
            // Brief bursts between tunnel mouths. Keep the feet in sync by
            // advancing the animation and the position by the same distance.
            let burst = match COLONY_BROOD_KINDS[row] {
                Kind::SpringCricket => 9.,
                Kind::SandSpider | Kind::NeedleThrips => 5.,
                _ => 2.,
            };
            let open_floor = smoothstep(stride.min(path.length - stride) / TUNNEL_SHRINK - 1.);
            stride += burst * (stride * 0.06).sin() * open_floor;
            let trip = PassageTrip::new(path, stride, returning, lane);
            Some(Brood { row, trip })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hive::Order;
    use bevy_egui::egui::pos2;

    #[test]
    fn larger_colonies_have_more_worker_traffic() {
        let counts = Stage::ALL.map(worker_count);
        assert!(counts.windows(2).all(|pair| pair[0] < pair[1]));
    }

    #[test]
    fn roaming_brood_keep_battle_size_order_and_scale_around_their_feet() {
        use super::super::ART_SIZE;

        let map = Map::new(Rect::from_min_size(Pos2::ZERO, ART_SIZE), 0.);
        let ground = map.rect.center();
        let mut widths = Vec::new();
        for (row, kind) in COLONY_BROOD_KINDS.into_iter().enumerate() {
            let walker = Brood {
                row,
                trip: PassageTrip {
                    ground,
                    heading: Vec2::X,
                    stride: 0.,
                    recess: 60.,
                },
            };
            let (center, width) = walker.sprite(&map, 1.);
            let (smaller, half) = walker.sprite(&map, 0.5);
            assert_eq!(width * 0.5, half);
            assert!(smaller.distance(ground.lerp(center, 0.5)) < 0.001);
            widths.push((kind.spec().size, width));
        }
        widths.sort_by(|a, b| a.0.total_cmp(&b.0));
        // Undermaw and Silt widow have the same battle size.
        for &[(size_a, width_a), (size_b, width_b)] in widths.array_windows() {
            assert_eq!(size_a.total_cmp(&size_b), width_a.total_cmp(&width_b));
        }
    }

    #[test]
    fn tunnel_traffic_rotates_through_owned_brood_at_every_stage() {
        let mut hive = Hive::default();
        hive.apply_cheat(true);
        hive.nests = 7;
        assert!(brood(Stage::Mature, &hive, 3.).is_empty());

        let kinds = COLONY_BROOD_KINDS;
        for kind in [Kind::DiveDragonfly, Kind::FireWasp, Kind::LanternMoth] {
            assert!(hive.apply(Order::AddBrood(hive.hatch_for_purchase(kind), 1), false, 0.));
        }
        assert!(brood(Stage::Mature, &hive, 3.).is_empty());
        hive.begin_night();
        hive.dawn();
        let (regular, heavy) = kinds.split_at(ColonySheet::HEAVY.first);
        for group in [regular, heavy] {
            for &kind in group {
                assert!(hive.apply(Order::AddBrood(hive.hatch_for_purchase(kind), 1), false, 0.));
            }
            // Spread purchases across days to stay within the breeding capacity.
            hive.begin_night();
            hive.dawn();
        }
        assert_eq!(hive.refundable_brood(Kind::LanternMoth), 0);

        for stage in Stage::ALL {
            let mut seen = [false; COLONY_BROOD_KINDS.len()];
            for time in 0..360 {
                let travelers = brood(stage, &hive, time as f32 * 0.5);
                let mut present = [false; COLONY_BROOD_KINDS.len()];
                for traveler in travelers {
                    let index = kinds
                        .iter()
                        .position(|&kind| kind == traveler.kind())
                        .unwrap();
                    assert!(!present[index], "{stage:?} at {time}");
                    present[index] = true;
                    seen[index] |= traveler.trip.recess > TUNNEL_SHRINK;
                }
            }
            assert!(seen.into_iter().all(|visible| visible), "{stage:?}");
        }
    }

    #[test]
    fn a_single_traveler_is_visible_between_brief_tunnel_crossings() {
        let mut hive = Hive::default();
        let kind = Kind::SandSpider;
        assert!(hive.apply(Order::AddBrood(hive.hatch_for_purchase(kind), 1), false, 0.));
        for stage in Stage::ALL {
            let mut hidden_frames = 0;
            let mut reaches_tunnel = false;
            for step in 0..1800 {
                let travelers = brood(stage, &hive, step as f32 * 0.05);
                assert_eq!(travelers.len(), 1);
                let visibility = tunnel_appearance(travelers[0].trip.recess).1;
                reaches_tunnel |= visibility < 0.5;
                if visibility < 0.5 {
                    hidden_frames += 1;
                    // The two halves of the fade still fit within 0.7 s at walking pace.
                    assert!(hidden_frames <= 14, "{stage:?} at {step}");
                } else {
                    hidden_frames = 0;
                }
            }
            assert!(reaches_tunnel, "{stage:?}");
        }
        assert!(hive.apply(Order::RemoveBrood(kind, 1), false, 0.));
        assert!(brood(Stage::Starter, &hive, 0.).is_empty());
    }

    #[test]
    fn single_species_army_can_fill_multiple_traffic_slots() {
        let mut hive = Hive::default();
        let kind = Kind::WoodAnt;
        assert!(hive.apply(Order::AddBrood(hive.hatch_for_purchase(kind), 4), false, 0.));
        for stage in Stage::ALL {
            let travelers = brood(stage, &hive, 0.);
            assert_eq!(travelers.len(), 4);
            assert!(travelers.iter().all(|traveler| traveler.kind() == kind));
        }
    }

    #[test]
    fn busy_armies_fill_the_paths_with_mostly_small_travelers() {
        let mut hive = Hive::default();
        hive.grant_brood(6);
        for (stage, limit) in Stage::ALL.into_iter().zip([8, 12, 16, 20]) {
            for time in 0..120 {
                let travelers = brood(stage, &hive, time as f32);
                assert_eq!(travelers.len(), limit);
                let larger = travelers.iter().filter(|b| occasional(b.kind())).count();
                assert!((1..=limit / 4).contains(&larger));
                for kind in COLONY_BROOD_KINDS {
                    let count = travelers.iter().filter(|b| b.kind() == kind).count();
                    assert!(count <= hive.army_kind(kind));
                    assert!(count > 0 || occasional(kind));
                }
            }
        }
    }

    #[test]
    fn adding_more_of_a_kind_grows_traffic_without_moving_existing_walkers() {
        let mut hive = Hive::default();
        hive.apply_cheat(true);
        hive.nests = 7;
        let order = hive.hatch_for_purchase(Kind::WoodAnt);
        assert!(hive.apply(Order::AddBrood(order, 10), false, 0.));
        let before = brood(Stage::Mature, &hive, 27.);
        assert!(hive.apply(Order::AddBrood(order, 20), false, 0.));
        let after = brood(Stage::Mature, &hive, 27.);
        assert!(after.len() > before.len());
        for (a, b) in before.iter().zip(after) {
            assert_eq!(a.ground(), b.ground());
        }
    }

    #[test]
    fn brood_enter_and_leave_the_west_and_center_tunnels_at_every_stage() {
        let mut hive = Hive::default();
        let kind = Kind::SandSpider;
        assert!(hive.apply(Order::AddBrood(hive.hatch_for_purchase(kind), 1), false, 0.));
        for stage in Stage::ALL {
            for passage in [Scavenger, Rear, Queen] {
                let path = stage.routes().between(LowerAssault, passage);
                let end = path.position(path.length);
                let mut entering = false;
                let mut leaving = false;
                for step in 0..6000 {
                    let traveler = &brood(stage, &hive, step as f32 * 0.025)[0];
                    let to_tunnel = end - traveler.ground();
                    if (10. ..25.).contains(&to_tunnel.length()) {
                        let direction = traveler.heading().dot(to_tunnel);
                        entering |= direction > 0.;
                        leaving |= direction < 0.;
                    }
                }
                assert!(entering && leaving, "{stage:?} at {passage:?}");
            }
        }
    }

    #[test]
    fn rear_passage_follows_the_ledge_and_keeps_moving_through_the_fade() {
        for stage in [Stage::Expanded, Stage::Mature] {
            let path = stage.routes().between(Scavenger, Rear);
            for returning in [false, true] {
                let mut previous = None;
                let mut fading = 0;
                for step in 0..path.length as usize {
                    let trip = PassageTrip::new(path, step as f32, returning, 14.);
                    let feet = trip.ground;
                    if (390. ..=555.).contains(&feet.x) {
                        assert!((163. ..=187.).contains(&feet.y), "{feet:?}");
                    }
                    let (size, alpha) = tunnel_appearance(trip.recess);
                    if let Some((last, last_size, last_alpha)) = previous
                        && alpha > 0.
                        && alpha < 1.
                    {
                        fading += 1;
                        assert!(feet.distance(last) > 0.65);
                        assert!((size > last_size) == (alpha > last_alpha));
                    }
                    previous = Some((feet, size, alpha));
                }
                assert!(fading >= 60);
            }
        }
    }

    #[test]
    fn mature_assault_passages_only_fade_inside_the_mouth() {
        let routes = Stage::Mature.routes();
        for (tunnel, lip) in [
            (LowerAssault, pos2(1140., 485.)),
            (UpperAssault, pos2(1113., 397.)),
        ] {
            let path = routes.between(Queen, tunnel);
            let (scale, opacity) = tunnel_appearance(lip.distance(path.position(path.length)));
            assert!(scale > 0.85);
            assert_eq!(opacity, 1.);
            assert_eq!(tunnel_appearance(0.).1, 0.);
        }
    }
}

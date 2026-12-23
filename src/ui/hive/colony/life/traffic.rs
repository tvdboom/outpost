use std::f32::consts::TAU;

use bevy_egui::egui::{Color32, Id, Painter, Pos2, Rect, Vec2, load::SizedTexture, vec2};

use super::{
    Floor, Map, Motion, Path, ResidentId, Stage, TUNNEL_EXTRA, TUNNEL_SHRINK, Worker,
    floor_perspective, project, scale, shadow, smoothstep, tunnel_distance, tunnel_light,
    tunnel_scale,
};
use crate::{
    combat::{EnemySize, Kind},
    hive::{
        Hive,
        animation::{
            COLONY_BROOD_FACINGS, COLONY_BROOD_FLOOR_TILT, COLONY_BROOD_FOOT_Y,
            COLONY_BROOD_HEIGHT, COLONY_BROOD_WIDTH, COLONY_FOOT_SWEEP, ColonySheet,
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
const SWARM_PATHS: [(Passage, Passage); 6] = [
    (Scavenger, Hatchery),
    (Hatchery, LowerAssault),
    (Rear, LowerAssault),
    (Queen, LowerAssault),
    (Scavenger, Rear),
    (Queen, Hatchery),
];

const EARLY_BROOD_CIRCUIT: &[Passage] =
    &[Scavenger, Rear, Queen, Hatchery, LowerAssault, Scavenger];
const WEST_BROOD_CIRCUIT: &[Passage] = &[Scavenger, Rear, Queen, Scavenger];
// The broad outer paths leave room for the siege brood to turn without
// sweeping the clutch or walking along the narrow shelf behind the queen.
const HEAVY_CIRCUIT: &[Passage] = &[Scavenger, LowerAssault, Hatchery, Scavenger];
const HEAVY_LIMIT: usize = 3;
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
    // Hide the turn (or a change of species) at the back of the tunnel.
    const TURNAROUND: f32 = 0.32;

    fn duration(path: &Path, speed: f32) -> f32 {
        (path.length + 2. * TUNNEL_EXTRA) / speed + Self::TURNAROUND
    }

    fn stride_at(path: &Path, speed: f32, elapsed: f32) -> f32 {
        let duration = Self::duration(path, speed);
        let near = elapsed.min(duration - elapsed);
        let travel = ((near - Self::TURNAROUND * 0.5) * speed).max(0.);
        let distance = tunnel_distance(travel);
        if elapsed < duration * 0.5 {
            distance
        } else {
            path.length - distance
        }
    }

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

fn commute(path: &Path, time: f32, index: usize, speed: f32, lane: f32) -> PassageTrip {
    let leg_time = PassageTrip::duration(path, speed);
    let t = (time + index as f32 * 17.73).rem_euclid(2. * leg_time);
    let stride = PassageTrip::stride_at(path, speed, t % leg_time);
    PassageTrip::new(path, stride, t >= leg_time, lane)
}

fn worker_count(stage: Stage) -> usize {
    [1, 4, 8, 14][stage as usize]
}

pub(super) fn workers(workers: &mut Vec<Worker>, stage: Stage, time: f32) {
    let paths = passages(stage);
    for index in 0..worker_count(stage) {
        let speed = 49. + (index % 5) as f32 * 4.7;
        let lane = 3. + (index % 4) as f32 * 2.7;
        let (a, b) = paths[index % paths.len()];
        let trip = commute(stage.routes().between(a, b), time + 3., index, speed, lane);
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

#[derive(Clone, Copy)]
struct WalkCycle {
    time: f32,
    ground: Pos2,
    heading: Vec2,
    phase: f32,
}

impl WalkCycle {
    fn advance(&mut self, brood: &Brood, time: f32) {
        let dt = time - self.time;
        let ground = brood.ground();
        let delta = ground - self.ground;
        if !(0. ..=0.25).contains(&dt) || delta.length() > 60. {
            // A new route or a reopened view can put this slot in another tunnel.
            self.heading = brood.heading();
            self.phase = 0.;
        } else if dt > 0. {
            // Measure actual travel after avoidance, undoing the camera tilt.
            // Limit the cadence of tiny brood so individual steps stay readable.
            let distance = (delta / vec2(1., COLONY_BROOD_FLOOR_TILT)).length();
            let sweep =
                brood.floor_width() * COLONY_FOOT_SWEEP[brood.row] / COLONY_BROOD_WIDTH as f32;
            let cycles = distance * (1. - SWING_FRACTION) / sweep;
            self.phase = (self.phase + cycles.min(dt * 4.6)).fract();
            let follow = 1. - (-dt * if brood.heavy() { 9. } else { 16. }).exp();
            self.heading =
                bevy_egui::egui::lerp(self.heading..=brood.heading(), follow).normalized();
        }
        self.time = time;
        self.ground = ground;
    }
}

impl Brood {
    pub(super) fn heavy(&self) -> bool {
        self.row >= ColonySheet::HEAVY.first
    }

    pub(super) fn kind(&self) -> Kind {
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

    fn floor_width(&self) -> f32 {
        let feet = self.ground();
        let mut width = self.width() * floor_perspective(feet);
        if self.kind() == Kind::CrownTarantula {
            // The western ramp recedes above the pool. Bring the widest
            // stance in gradually, also shortening the distance per step.
            let ramp = smoothstep((525. - feet.x) / 160.) * smoothstep((feet.y - 150.) / 115.);
            width *= 1. - 0.17 * ramp;
        }
        width
    }

    fn sprite(&self, map: &Map, recess_scale: f32) -> (Pos2, f32) {
        let size = self.floor_width() * recess_scale;
        let height_above_ground = COLONY_BROOD_FOOT_Y - COLONY_BROOD_HEIGHT as f32 * 0.5;
        let center = project(map, self.ground())
            - vec2(0., height_above_ground / COLONY_BROOD_WIDTH as f32 * size) * scale(map);
        (center, size)
    }

    pub(super) fn footprint(&self, map: &Map) -> (Pos2, f32) {
        let recess_scale = tunnel_scale(self.trip.recess);
        let (center, _) = self.sprite(map, recess_scale);
        let radius = if self.heavy() { 0.37 } else { 0.30 };
        (
            center,
            self.floor_width() * scale(map).x * radius * recess_scale.sqrt(),
        )
    }

    pub(super) fn paint_bounds(&self, map: &Map) -> Rect {
        let (center, size) = self.sprite(map, tunnel_scale(self.trip.recess));
        let extent =
            vec2(1., COLONY_BROOD_HEIGHT as f32 / COLONY_BROOD_WIDTH as f32) * size * scale(map);
        // Include the small residual sprite rotation so the order changes
        // before any of the painted legs can overlap another resident.
        Rect::from_center_size(center, extent).expand(extent.length() * 0.08)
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

    pub(super) fn draw(
        &self,
        painter: &Painter,
        map: &Map,
        texture: SizedTexture,
        opacity: f32,
        id: ResidentId,
        time: f32,
    ) {
        let recess_scale = tunnel_scale(self.trip.recess);
        if opacity <= 0. || recess_scale <= 0. {
            return;
        }
        let (center, size) = self.sprite(map, recess_scale);
        let unit = scale(map);
        let ground = project(map, self.ground());
        shadow(
            painter,
            ground,
            vec2(0.32, 0.14) * size * unit,
            opacity * 0.78,
        );
        let sheet = if self.heavy() {
            ColonySheet::HEAVY
        } else {
            ColonySheet::REGULAR
        };
        let cell = vec2(sheet.width as f32, sheet.height as f32);
        let walk = painter.ctx().data_mut(|data| {
            let key = Id::new(("brood-walk", id, self.row));
            let cycle = data.get_temp_mut_or_insert_with(key, || WalkCycle {
                time,
                ground: self.ground(),
                heading: self.heading(),
                phase: (self.trip.stride / self.width()).fract(),
            });
            cycle.advance(self, time);
            *cycle
        });
        let frame = (walk.phase * sheet.frames as f32) as u32;
        let heading = walk.heading / vec2(1., COLONY_BROOD_FLOOR_TILT);
        let turn = heading.angle() / TAU * COLONY_BROOD_FACINGS as f32;
        let facing = (turn.round() as i32).rem_euclid(COLONY_BROOD_FACINGS as i32) as u32;
        let (x, y) = sheet.cel(self.row, facing, frame);
        let corner = vec2(x as f32, y as f32);
        let uv = Rect::from_min_max(
            ((corner + Vec2::splat(0.5)) / texture.size).to_pos2(),
            ((corner + cell - Vec2::splat(0.5)) / texture.size).to_pos2(),
        );
        // Ease the turn between the twelve camera views without ghosting the legs.
        let residual = (turn - turn.round()) * TAU / COLONY_BROOD_FACINGS as f32;
        super::rotated_image(
            painter,
            texture.id,
            Rect::from_center_size(center, cell * (size / cell.x) * unit),
            uv,
            residual * COLONY_BROOD_FLOOR_TILT,
            tunnel_light(self.trip.recess, Color32::from_rgb(240, 224, 207))
                .gamma_multiply(opacity),
        );
    }
}

fn occasional(kind: Kind) -> bool {
    kind.size_class(false) >= EnemySize::Medium
}

struct Roster {
    rows: Vec<usize>,
    slots: usize,
    fixed: usize,
}

impl Roster {
    fn new(
        counts: &[usize; COLONY_BROOD_KINDS.len()],
        include: impl Fn(Kind) -> bool,
        limit: usize,
    ) -> Self {
        // Take one of each owned species before repeating any. Finish the
        // last round so the same species don't always get the spare slots.
        let mut rows = Vec::new();
        let mut fixed = 0;
        for round in 0..limit {
            fixed = rows.len();
            for (row, &count) in counts.iter().enumerate() {
                if count > round && include(COLONY_BROOD_KINDS[row]) {
                    rows.push(row);
                }
            }
            if rows.len() == fixed || rows.len() >= limit {
                break;
            }
        }
        if rows.len() <= limit {
            fixed = rows.len();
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

// A continuous walk around a chamber. Look across the seam when turning so
// a circuit never resets the heading, moves a foot or fades the traveler.
fn wander(floor: &Floor, path: &Path, time: f32, slot: usize) -> PassageTrip {
    let mut rng = fastrand::Rng::with_seed(85 + slot as u64);
    let speed = 34. + rng.f32() * 14.;
    let direction = if rng.bool() { 1. } else { -1. };
    let phase = slot as f32 * 0.618_034 + 0.23;
    let stride = path.length * phase + time * speed * direction;
    let point = |lead: f32| path.position((stride + lead).rem_euclid(path.length));
    let chord = point(14.) - point(-14.);
    let center = point(0.);
    let sway =
        (4. + 2.5 * (time * 1.3 + phase).sin()).min((floor.rock_clearance(center) - 7.).max(0.));
    PassageTrip {
        ground: center + chord.rot90() * (direction * sway / 28.),
        heading: chord.normalized() * direction,
        stride: time * speed,
        recess: f32::INFINITY,
    }
}

pub(super) fn brood(stage: Stage, hive: &Hive, time: f32) -> Vec<Brood> {
    // Reserve extra places for tiny army members throughout the chamber.
    // Keep the first of each species available for tunnel traffic.
    let mut counts = COLONY_BROOD_KINDS.map(|kind| hive.army_kind(kind));
    let tiny = Roster::new(
        &counts.map(|count| count.saturating_sub(1)),
        |kind| kind.size_class(false) == EnemySize::Tiny,
        [18, 28, 40, 52][stage as usize],
    );
    for &row in &tiny.rows[..tiny.slots] {
        counts[row] -= 1;
    }
    let capacity = [8, 12, 16, 20][stage as usize].min(4 + hive.army_size() / 2);
    // Keep at least one rotation for medium brood. Spare space in a sparse
    // army can show all three large species even on the first map.
    let budget = (capacity / 4).max(2);
    let small_count: usize = COLONY_BROOD_KINDS
        .into_iter()
        .zip(counts)
        .filter(|(kind, _)| !occasional(*kind))
        .map(|(_, count)| count)
        .sum();
    let room = capacity.saturating_sub(small_count).max(budget);
    let heavy_limit = (room - 1).min(HEAVY_LIMIT);
    let heavy = Roster::new(
        &counts,
        |kind| kind.size_class(false) >= EnemySize::Large,
        heavy_limit,
    );
    let medium = Roster::new(
        &counts,
        |kind| occasional(kind) && kind.size_class(false) < EnemySize::Large,
        budget.min(room - heavy.slots),
    );
    // Let common smaller brood occupy more of the hive as the army grows.
    // Keep the existing medium and siege budgets for the narrow passages.
    let small = Roster::new(
        &counts,
        |kind| !occasional(kind),
        capacity - medium.slots - heavy.slots + [6, 10, 14, 18][stage as usize],
    );
    let routes = stage.routes();
    let regular = small.slots + medium.slots;
    let roaming_limit = [18, 26, 36, 44][stage as usize];
    (0..regular + heavy.slots + tiny.slots)
        .filter_map(|slot| {
            if slot >= regular + heavy.slots {
                let index = slot - regular - heavy.slots;
                // Spread tiny brood between the open floors. Larger swarms
                // also use the tunnel routes so they don't bunch up.
                let trip = if index < roaming_limit {
                    wander(stage.floor(), routes.roaming(index), time, index)
                } else {
                    let mut rng = fastrand::Rng::with_seed(710 + index as u64);
                    let speed = 42. + rng.f32() * 17.;
                    let lane = 3. + rng.f32() * 7.;
                    let index = index - roaming_limit;
                    let (a, b) = SWARM_PATHS[index % SWARM_PATHS.len()];
                    commute(routes.between(a, b), time + 11., index, speed, lane)
                };
                return Some(Brood {
                    row: tiny.rows[index],
                    trip,
                });
            }
            if slot < small.fixed && slot % 5 == 1 {
                let index = slot / 5;
                let trip = wander(
                    stage.floor(),
                    routes.roaming(index),
                    time,
                    roaming_limit + index,
                );
                return Some(Brood {
                    row: small.rows[slot],
                    trip,
                });
            }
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
            let paths = passages.windows(2).map(|p| {
                if slot >= regular {
                    routes.siege(p[0], p[1])
                } else {
                    routes.between(p[0], p[1])
                }
            });
            // Stagger the heavy walkers on one circuit at a common pace.
            // Running it in reverse can put two on the same ramp in lockstep.
            let returning = slot < regular && order % 2 == 1;
            let (speed, lane, start) = if slot >= regular {
                // Equal spacing puts oncoming traffic at the wide junction.
                (43., 4., 0.13 + order as f32 / HEAVY_LIMIT as f32)
            } else {
                let mut rng = fastrand::Rng::with_seed(slot as u64);
                (
                    49. + rng.f32() * 19.,
                    5. + rng.f32() * 9.,
                    (order as f32 * 0.618_034).fract() - 0.14,
                )
            };
            let circuit: f32 = paths
                .clone()
                .map(|path| PassageTrip::duration(path, speed))
                .sum();
            let clock = circuit * start + if returning { -time } else { time };
            let lap = (clock / circuit).floor() as i64;
            let mut elapsed = clock.rem_euclid(circuit);
            let (route, path) = paths.clone().enumerate().find(|&(_, path)| {
                let duration = PassageTrip::duration(path, speed);
                if elapsed < duration {
                    return true;
                }
                elapsed -= duration;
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
            let mut stride = PassageTrip::stride_at(path, speed, elapsed);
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
    fn tunnel_travel_resizes_and_shades_both_workers_and_brood_at_full_opacity() {
        use super::super::{ART_SIZE, draw_worker};
        use bevy_egui::egui::{Context, Shape, TextureId};

        let ctx = Context::default();
        let map = Map::new(Rect::from_min_size(Pos2::ZERO, ART_SIZE), 0.);
        let worker_texture = SizedTexture::new(TextureId::User(1), [2304., 768.]);
        let sheet = ColonySheet::REGULAR;
        let (width, height) = sheet.dimensions(ColonySheet::HEAVY.first);
        let brood_texture = SizedTexture::new(TextureId::User(2), [width as f32, height as f32]);
        let mut previous_width = [0.; 2];
        let mut previous_light = [0; 2];
        for (frame, recess) in [0., 1., 17., 40., 68.].into_iter().enumerate() {
            let worker = Worker {
                ground: pos2(300., 200.),
                heading: Vec2::X,
                motion: Motion::Walk(0.),
                tunnel_distance: recess,
                visibility: 1.,
                size: 1.,
                cargo: None,
            };
            let brood = Brood {
                row: 0,
                trip: PassageTrip {
                    ground: pos2(500., 200.),
                    heading: Vec2::X,
                    stride: 0.,
                    recess,
                },
            };
            let mut output = ctx.run_ui(Default::default(), |view| {
                let painter = view.painter();
                draw_worker(painter, &map, worker_texture, None, &worker, 1.);
                brood.draw(
                    painter,
                    &map,
                    brood_texture,
                    1.,
                    ResidentId::Brood(0),
                    frame as f32 / 30.,
                );
            });
            output.textures_delta.clear();
            for (index, texture) in [worker_texture, brood_texture].into_iter().enumerate() {
                let mesh = output.shapes.iter().find_map(|shape| match &shape.shape {
                    Shape::Mesh(mesh) if mesh.texture_id == texture.id => Some(mesh),
                    _ => None,
                });
                if recess == 0. {
                    assert!(mesh.is_none());
                } else {
                    let mesh = mesh.expect("a creature in the tunnel should be visible");
                    assert!(mesh.vertices.iter().all(|v| v.color.a() == 255));
                    let width = mesh.calc_bounds().width();
                    assert!(width > previous_width[index]);
                    previous_width[index] = width;
                    let light = mesh.vertices[0].color.r();
                    assert!(light >= previous_light[index]);
                    previous_light[index] = light;
                }
            }
        }
    }

    #[test]
    fn west_ramp_brood_stay_behind_the_queen_when_smaller_insects_pass_in_front() {
        use super::super::{ART_SIZE, Resident, queen::Queen, queen_depth, resident_paint_order};
        use bevy_egui::egui::TextureId;

        let texture = SizedTexture::new(TextureId::User(1), [1., 1.]);
        for stage in Stage::ALL {
            let map = Map::new(
                Rect::from_min_size(Pos2::ZERO, ART_SIZE),
                stage as usize as f32,
            );
            let floor = stage.floor();
            for width in [174., 320., 448.] {
                let queen = Queen::new(floor, width, Vec2::ONE, 0., 0.);
                let queen_bounds = queen.mesh(&map, texture, 1.).calc_bounds();
                let x = queen.landmark(Queen::MOUTH).x + 0.05 * width;
                let resident = |kind, index, ground| {
                    let row = COLONY_BROOD_KINDS.iter().position(|&k| k == kind).unwrap();
                    let trip = PassageTrip {
                        ground,
                        heading: Vec2::Y,
                        stride: 0.,
                        recess: f32::INFINITY,
                    };
                    (
                        ResidentId::Brood(index),
                        Resident::Brood(Brood { row, trip }, texture),
                    )
                };
                let rear = resident(Kind::CrownTarantula, 0, pos2(x, floor.queen_anchor.y - 20.));
                let front = resident(Kind::WoodAnt, 1, pos2(x, floor.queen_anchor.y + 5.));
                let rear_bounds = rear.1.paint_bounds(&map, None);
                assert!(rear_bounds.intersects(queen_bounds));
                assert!(rear_bounds.intersects(front.1.paint_bounds(&map, None)));
                assert!(queen_depth(&rear, floor, &queen) < floor.queen_anchor.y);
                assert!(queen_depth(&front, floor, &queen) >= floor.queen_anchor.y);
                let residents = [rear, front];
                let (order, foreground) =
                    resident_paint_order(&residents, &map, None, 1, Some(queen_bounds));
                assert_eq!(order, [0, 1]);
                assert_eq!(foreground, 1, "{stage:?} at queen width {width}");
                let (order, _) = resident_paint_order(&residents, &map, None, 1, None);
                assert_eq!(order, [1, 0]);
            }
        }
    }

    #[test]
    fn smaller_brood_can_cross_under_large_brood_without_detouring_or_switching_layers() {
        use super::super::{ART_SIZE, Resident, resident_paint_order, spacing};
        use bevy_egui::egui::{Context, TextureId};

        let stage = Stage::Starter;
        let map = Map::new(Rect::from_min_size(Pos2::ZERO, ART_SIZE), 0.);
        let texture = SizedTexture::new(TextureId::User(1), [1., 1.]);
        for (small, large) in [
            (Kind::DustMite, Kind::CrownTarantula),
            (Kind::WoodAnt, Kind::RhinoBeetle),
            (Kind::BroodSpider, Kind::CrownTarantula),
        ] {
            let ctx = Context::default();
            for step in 0..=120 {
                let time = step as f32 / 30.;
                let x = 70. - time * 35.;
                let grounds = [pos2(740. - x, 650. + x * 0.4), pos2(740. + x, 650.)];
                let mut residents = [small, large].map(|kind| {
                    let index = usize::from(kind == large);
                    let row = COLONY_BROOD_KINDS.iter().position(|&k| k == kind).unwrap();
                    let trip = PassageTrip {
                        ground: grounds[index],
                        heading: if index == 0 { Vec2::X } else { -Vec2::X },
                        stride: time * 35.,
                        recess: f32::INFINITY,
                    };
                    (
                        ResidentId::Brood(index),
                        Resident::Brood(Brood { row, trip }, texture),
                    )
                });
                spacing::arrange(&ctx, &mut residents, &map, stage, time, None);
                for ((_, resident), ground) in residents.iter().zip(grounds) {
                    let Resident::Brood(brood, _) = resident else {
                        unreachable!()
                    };
                    assert!(
                        brood.ground().distance(ground) < 0.01,
                        "{small:?} and {large:?} at {time}s, {:?} vs {ground:?}",
                        brood.ground()
                    );
                }
                if x.abs() < 15. {
                    // The smaller traveler crosses from the foreground to the
                    // background as they pass beneath the larger creature.
                    residents.sort_by(|a, b| a.1.depth().total_cmp(&b.1.depth()));
                    let (order, _) = resident_paint_order(&residents, &map, None, 1, None);
                    assert_eq!(residents[order[0]].0, ResidentId::Brood(0));
                }
            }
        }
    }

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
    fn a_single_traveler_takes_time_to_turn_inside_the_tunnel() {
        let mut hive = Hive::default();
        let kind = Kind::SandSpider;
        assert!(hive.apply(Order::AddBrood(hive.hatch_for_purchase(kind), 1), false, 0.));
        for stage in Stage::ALL {
            let mut hidden_frames = 0;
            let mut reaches_tunnel = false;
            for step in 0..1800 {
                let travelers = brood(stage, &hive, step as f32 * 0.05);
                assert_eq!(travelers.len(), 1);
                let deep_inside = travelers[0].trip.recess < 17.;
                reaches_tunnel |= deep_inside;
                if deep_inside {
                    hidden_frames += 1;
                    // Entering, turning and leaving the back of the tunnel
                    // takes at most two seconds.
                    assert!(hidden_frames <= 40, "{stage:?} at {step}");
                } else {
                    if hidden_frames > 0 && step > hidden_frames {
                        assert!(hidden_frames >= 26, "{stage:?} at {step}");
                    }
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
        hive.grant_brood(30);
        for (stage, limit) in Stage::ALL.into_iter().zip([32, 50, 70, 90]) {
            for time in 0..120 {
                let travelers = brood(stage, &hive, time as f32);
                assert_eq!(travelers.len(), limit);
                let tiny = travelers
                    .iter()
                    .filter(|b| b.kind().size_class(false) == EnemySize::Tiny);
                assert!(tiny.count() >= limit / 2);
                let larger = travelers.iter().filter(|b| occasional(b.kind())).count();
                assert!((1..=limit / 8).contains(&larger));
                let roaming = travelers
                    .iter()
                    .filter(|b| b.tunnel_distance().is_infinite());
                let east = roaming.clone().filter(|b| b.ground().x > 800.).count();
                let beside_queen = roaming
                    .filter(|b| {
                        b.ground().x > stage.floor().queen_anchor.x + 70.
                            && b.ground().y < stage.floor().queen_anchor.y
                    })
                    .count();
                assert!(
                    east >= limit / 8 && beside_queen >= limit / 18,
                    "{stage:?} at {time}"
                );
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
        assert_eq!(before.len(), 10);
        assert!(hive.apply(Order::AddBrood(order, 20), false, 0.));
        let after = brood(Stage::Mature, &hive, 27.);
        assert_eq!(after.len(), 30);
        for (a, b) in before.iter().zip(after) {
            assert_eq!(a.ground(), b.ground());
        }
        assert!(hive.apply(Order::RemoveBrood(Kind::WoodAnt, 20), false, 0.));
        assert_eq!(brood(Stage::Mature, &hive, 27.).len(), 10);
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
    fn both_ends_of_each_passage_slow_down_while_shrinking() {
        for stage in Stage::ALL {
            for passage in [Scavenger, Rear, Queen, Hatchery, LowerAssault, UpperAssault] {
                if passage == UpperAssault && matches!(stage, Stage::Starter | Stage::Growing) {
                    continue;
                }
                let other = if passage == Queen { Scavenger } else { Queen };
                let path = stage.routes().between(passage, other);
                for speed in [43., 68.] {
                    let duration = PassageTrip::duration(path, speed);
                    let at = |t| PassageTrip::stride_at(path, speed, t);
                    assert_eq!(at(0.1), 0.);
                    assert_eq!(at(duration - 0.1), path.length);
                    let mut last = 0.;
                    let mut shrinking = 0;
                    for frame in 1..=180 {
                        let time = frame as f32 / 60.;
                        let distance = at(time);
                        assert!((distance + at(duration - time) - path.length).abs() < 0.001);
                        assert!((0. ..=speed / 60. + 0.001).contains(&(distance - last)));
                        last = distance;
                        if (0.05..0.95).contains(&tunnel_scale(distance)) {
                            shrinking += 1;
                        }
                    }
                    assert!(
                        shrinking >= 34,
                        "{stage:?} {passage:?} {speed}: {shrinking}"
                    );
                }
            }
        }
    }

    #[test]
    fn siege_brood_keep_to_the_dry_bank_and_pass_on_the_open_floor() {
        let mut hive = Hive::default();
        hive.grant_brood(6);
        for stage in Stage::ALL {
            let mut saw_crown = false;
            for step in 0..1200 {
                let walkers = brood(stage, &hive, step as f32 * 0.1);
                for walker in walkers.iter().filter(|b| b.heavy() && b.ground().x < 395.) {
                    let feet = walker.ground();
                    for other in walkers
                        .iter()
                        .filter(|b| b.heavy() && !std::ptr::eq(*b, walker))
                    {
                        assert!(feet.distance(other.ground()) > 115., "{stage:?} at {step}");
                    }
                    if walker.kind() == Kind::CrownTarantula && (220. ..360.).contains(&feet.x) {
                        saw_crown = true;
                        // Clearance for the downhill legs, not just the body's center.
                        let toe = feet + vec2(-0.25, 0.11) * walker.floor_width();
                        let rim = match stage {
                            Stage::Starter => 457. + (toe.x - 185.) * 0.45,
                            Stage::Growing => 428. + (toe.x - 185.) * 0.40,
                            _ => 425. + (toe.x - 185.) * 0.53,
                        };
                        assert!(toe.y < rim, "{stage:?} at {step}: {toe:?} / {rim}");
                    }
                }
            }
            assert!(saw_crown, "{stage:?}");
        }
    }

    #[test]
    fn owned_insects_roam_the_lower_walk_and_both_eastern_floors() {
        let mut hive = Hive::default();
        let kind = Kind::DustMite;
        assert!(hive.apply(Order::AddBrood(hive.hatch_for_purchase(kind), 5), false, 0.));
        for stage in Stage::ALL {
            let mut left = false;
            let mut below = false;
            let mut east = false;
            let mut beside_queen = false;
            let mut last = [None; 4];
            for step in 0..1200 {
                let travelers = brood(stage, &hive, step as f32 * 0.05);
                assert_eq!(travelers.len(), 5);
                assert!(travelers.iter().all(|b| b.kind() == kind));
                for (traveler, last) in travelers[1..].iter().zip(&mut last) {
                    assert!(traveler.tunnel_distance().is_infinite());
                    let feet = traveler.ground();
                    assert!(
                        stage.floor().rock_clearance(feet) > 6.,
                        "{stage:?} at {feet:?}"
                    );
                    if let Some(previous) = *last {
                        assert!(feet.distance(previous) < 4., "{stage:?} {feet:?}");
                    }
                    *last = Some(feet);
                    left |= feet.x < 160. && feet.y > 550.;
                    below |= (540. ..650.).contains(&feet.x) && feet.y > 700.;
                    east |= feet.x > 900. && feet.y > 600.;
                    beside_queen |= feet.x > stage.floor().queen_anchor.x + 95.
                        && feet.y < stage.floor().queen_anchor.y;
                }
            }
            assert!(left && below && east && beside_queen, "{stage:?}");
        }
        assert!(hive.apply(Order::RemoveBrood(kind, 5), false, 0.));
        assert!(brood(Stage::Mature, &hive, 0.).is_empty());
    }

    #[test]
    fn planted_feet_follow_floor_travel_and_rest_at_a_stop() {
        for row in 0..COLONY_BROOD_KINDS.len() {
            let ground = pos2(600., 400.);
            let mut brood = Brood {
                row,
                trip: PassageTrip {
                    ground,
                    heading: Vec2::X,
                    stride: 0.,
                    recess: 80.,
                },
            };
            let mut walk = WalkCycle {
                time: 0.,
                ground,
                heading: Vec2::X,
                phase: 0.,
            };
            brood.trip.ground.x +=
                brood.width() * floor_perspective(ground) * COLONY_FOOT_SWEEP[brood.row]
                    / COLONY_BROOD_WIDTH as f32;
            walk.advance(&brood, 0.2);
            assert!((walk.phase - (1. - SWING_FRACTION)).abs() < 0.001);
            let phase = walk.phase;
            walk.advance(&brood, 0.4);
            assert_eq!(walk.phase, phase);
            walk.advance(&brood, 5.);
            assert_eq!(walk.phase, 0.);
        }
    }

    #[test]
    fn rear_passage_follows_the_ledge_and_keeps_moving_while_changing_size() {
        for stage in [Stage::Expanded, Stage::Mature] {
            let path = stage.routes().between(Scavenger, Rear);
            for returning in [false, true] {
                let mut previous = None;
                let mut resizing = 0;
                for step in 0..path.length as usize {
                    let trip = PassageTrip::new(path, step as f32, returning, 14.);
                    let feet = trip.ground;
                    if (390. ..=555.).contains(&feet.x) {
                        assert!((163. ..=187.).contains(&feet.y), "{feet:?}");
                    }
                    let size = tunnel_scale(trip.recess);
                    if let Some((last, last_size, last_recess)) = previous
                        && size > 0.
                        && size < 1.
                    {
                        resizing += 1;
                        assert!(feet.distance(last) > 0.65);
                        assert_eq!(size > last_size, trip.recess > last_recess);
                    }
                    previous = Some((feet, size, trip.recess));
                }
                assert!(resizing >= 60);
            }
        }
    }

    #[test]
    fn mature_assault_passages_keep_most_of_their_size_at_the_mouth() {
        let routes = Stage::Mature.routes();
        for (tunnel, lip) in [
            (LowerAssault, pos2(1110., 497.)),
            (UpperAssault, pos2(1087., 420.)),
        ] {
            let path = routes.between(Queen, tunnel);
            let scale = tunnel_scale(lip.distance(path.position(path.length)));
            assert!(scale > 0.85);
            assert_eq!(tunnel_scale(0.), 0.);
        }
    }
}

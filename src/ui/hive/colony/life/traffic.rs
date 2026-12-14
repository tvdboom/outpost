use std::f32::consts::TAU;

use bevy_egui::egui::{Color32, Painter, Pos2, Rect, Vec2, load::SizedTexture, vec2};

use super::{
    Map, Motion, Path, Stage, Worker, floor_perspective, project, scale, shadow, smoothstep,
    tunnel_appearance,
};
use crate::{
    combat::Kind,
    hive::{
        Hive,
        animation::{
            COLONY_BROOD_FACINGS, COLONY_BROOD_FLOOR_TILT, COLONY_BROOD_FOOT_Y,
            COLONY_BROOD_FRAMES, COLONY_BROOD_HEIGHT, COLONY_BROOD_WIDTH, colony_brood_cel,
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
const LATE_BROOD_CIRCUIT: &[Passage] = &[
    Scavenger,
    Rear,
    Queen,
    Hatchery,
    UpperAssault,
    LowerAssault,
    Scavenger,
];
const BROOD_WALK_SPEED: f32 = 53.;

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
        // Lead into turns so travelers don't visibly pivot at each corner.
        let heading = (path.position(distance + 16.) - path.position(distance - 16.)).normalized()
            * direction;
        let recess = distance.min(path.length - distance);
        let lane = heading.rot90() * lane * smoothstep(recess / 40.);
        Self {
            ground: path.position(distance) + lane,
            heading,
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
            chamber: None,
        });
    }
}

pub(super) struct Brood {
    row: usize,
    trip: PassageTrip,
}

impl Brood {
    fn kind(&self) -> Kind {
        COLONY_BROOD_KINDS[self.row]
    }

    pub fn ground(&self) -> Pos2 {
        self.trip.ground
    }

    pub(super) fn sprite(&self, map: &Map) -> (Pos2, f32, f32) {
        let (recess_scale, recess_alpha) = tunnel_appearance(self.trip.recess);
        let size =
            self.kind().spec().size * 1.625 * floor_perspective(self.ground()) * recess_scale;
        let height_above_ground = COLONY_BROOD_FOOT_Y - COLONY_BROOD_HEIGHT as f32 * 0.5;
        let center = project(map, self.ground())
            - vec2(0., height_above_ground / COLONY_BROOD_WIDTH as f32 * size) * scale(map);
        (center, size, recess_alpha)
    }

    pub(super) fn heading(&self) -> Vec2 {
        self.trip.heading
    }

    pub(super) fn draw(
        &self,
        painter: &Painter,
        map: &Map,
        texture: SizedTexture,
        offset: Vec2,
        opacity: f32,
    ) {
        let (center, size, recess_alpha) = self.sprite(map);
        let alpha = recess_alpha * opacity;
        if alpha <= 0. {
            return;
        }
        let unit = scale(map);
        let ground = project(map, self.ground()) + offset;
        shadow(
            painter,
            ground,
            vec2(0.32, 0.14) * size * unit,
            alpha * 0.78,
        );
        let cell = vec2(COLONY_BROOD_WIDTH as f32, COLONY_BROOD_HEIGHT as f32);
        let step_length = (self.kind().spec().size * 0.64).max(16.);
        let phase = self.trip.stride / step_length;
        let frame = (phase.fract() * COLONY_BROOD_FRAMES as f32) as u32;
        let heading = self.trip.heading / vec2(1., COLONY_BROOD_FLOOR_TILT);
        let turn = heading.angle() / TAU * COLONY_BROOD_FACINGS as f32;
        let facing = (turn.round() as i32).rem_euclid(COLONY_BROOD_FACINGS as i32) as u32;
        let (x, y) = colony_brood_cel(self.row as u32, facing, frame);
        let corner = vec2(x as f32, y as f32);
        let uv = Rect::from_min_max(
            ((corner + Vec2::splat(0.5)) / texture.size).to_pos2(),
            ((corner + cell - Vec2::splat(0.5)) / texture.size).to_pos2(),
        );
        painter.image(
            texture.id,
            Rect::from_center_size(center + offset, cell * (size / cell.x) * unit),
            uv,
            Color32::from_rgb(240, 224, 207).gamma_multiply(alpha),
        );
    }
}

pub(super) fn brood(stage: Stage, hive: &Hive, time: f32) -> Vec<Brood> {
    let owned: Vec<_> = COLONY_BROOD_KINDS
        .into_iter()
        .enumerate()
        .map(|(row, kind)| (row, hive.army_kind(kind)))
        .filter(|&(_, count)| count > 0)
        .collect();
    let slots = [2, 3, 3, 4][stage as usize].min(owned.iter().map(|&(_, count)| count).sum());
    if slots == 0 {
        return Vec::new();
    }

    let mut rows: Vec<_> = owned.iter().map(|&(row, _)| row).collect();
    // Give each species a slot before adding more travelers of the same kind.
    let extra = slots.saturating_sub(rows.len());
    rows.extend(
        owned
            .into_iter()
            .flat_map(|(row, count)| std::iter::repeat_n(row, count - 1))
            .take(extra),
    );

    let circuit_passages = match stage {
        Stage::Starter | Stage::Growing => EARLY_BROOD_CIRCUIT,
        Stage::Expanded | Stage::Mature => LATE_BROOD_CIRCUIT,
    };
    let routes = stage.routes();
    let paths = circuit_passages
        .windows(2)
        .map(|pair| routes.between(pair[0], pair[1]));
    let circuit: f32 = paths.clone().map(|path| path.length).sum();
    // Every leg leaves from the previous leg's destination. Alternate the direction
    // of travel by slot and space departures so the entrances stay in use.
    (0..slots)
        .filter_map(|offset| {
            let speed = if offset % 2 == 0 {
                BROOD_WALK_SPEED
            } else {
                -BROOD_WALK_SPEED
            };
            let distance = time * speed + circuit * (offset as f32 / slots as f32 - 0.14);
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
            // Each slot cycles through its own share of the roster.
            let choices = (rows.len() - offset).div_ceil(slots);
            let choice = departure.rem_euclid(choices as i64) as usize;
            let row = rows[offset + choice * slots];
            let returning = speed < 0.;
            let stride = if returning {
                path.length - stride
            } else {
                stride
            };
            let trip = PassageTrip::new(path, stride, returning, 7. + 2. * offset as f32);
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
    fn tunnel_traffic_rotates_through_owned_small_brood_at_every_stage() {
        let mut hive = Hive::default();
        hive.apply_cheat(true);
        hive.nests = 7;
        assert!(brood(Stage::Mature, &hive, 3.).is_empty());

        let kinds = COLONY_BROOD_KINDS;
        for kind in [Kind::StagBeetle, Kind::FireWasp, Kind::LanternMoth] {
            assert!(hive.apply(Order::AddBrood(hive.hatch_for_purchase(kind), 1), false, 0.));
        }
        assert!(brood(Stage::Mature, &hive, 3.).is_empty());
        for kind in kinds {
            assert!(hive.apply(Order::AddBrood(hive.hatch_for_purchase(kind), 1), false, 0.));
        }
        // Today's purchases can become an existing roster between days.
        hive.begin_night();
        hive.dawn();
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
                    seen[index] |= traveler.trip.recess > 32.;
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
                    assert!(hidden_frames <= 5, "{stage:?} at {step}");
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
        for (stage, slots) in Stage::ALL.into_iter().zip([2, 3, 3, 4]) {
            let travelers = brood(stage, &hive, 0.);
            assert_eq!(travelers.len(), slots);
            assert!(travelers.iter().all(|traveler| traveler.kind() == kind));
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
    fn mature_assault_passages_keep_travelers_full_size_at_the_mouth() {
        let routes = Stage::Mature.routes();
        for (tunnel, lip) in [
            (LowerAssault, pos2(1140., 485.)),
            (UpperAssault, pos2(1113., 397.)),
        ] {
            let path = routes.between(Queen, tunnel);
            assert_eq!(
                tunnel_appearance(lip.distance(path.position(path.length))),
                (1., 1.)
            );
            assert_eq!(tunnel_appearance(0.).1, 0.);
        }
    }
}

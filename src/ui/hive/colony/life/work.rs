use bevy_egui::egui::{Painter, Pos2, Vec2, load::SizedTexture, pos2, vec2};

use super::{
    Floor, LAND_AT, Map, Motion, Path, ResidentId, Stage, Worker, fermentation, paint_egg, project,
    queen::Queen, scale, shadow, smoothstep,
};
use crate::hive::{Hive, WorkerRole};

mod layout;
mod props;
use layout::{Routes, Station};
pub(super) use props::Cargo;

const PICK_UP: f32 = LAND_AT + 0.32;
const APPROACH_NEST: f32 = 0.54;
const GRASP_EGG: f32 = 0.58;
const LEAVE_NEST: f32 = 0.58;
const LIFT_TIME: f32 = APPROACH_NEST + GRASP_EGG + LEAVE_NEST;
const SET_DOWN: f32 = 1.16;
const DELIVERY_SPEED: f32 = 92.;
const RETURN_SPEED: f32 = 86.;
const CHAMBER_WORKER_LIMIT: usize = 10;
pub(super) const SCAVENGE_ANIMATION_SECS: f32 = 8.;
const WORKER_SIZE: [f32; Stage::ALL.len()] = [0.83, 0.90, 0.95, 1.];
const NEST_SLOTS: [Vec2; 8] = [
    vec2(-23., -10.),
    vec2(-8., -12.),
    vec2(7., -11.),
    vec2(22., -8.),
    vec2(-24., 3.),
    vec2(-9., 7.),
    vec2(7., 8.),
    vec2(22., 5.),
];
pub(super) const EGG_SIZE: Vec2 = vec2(16., 19.);

#[derive(Clone, Copy)]
struct BroodSchedule {
    interval: f32,
    couriers: i32,
}

impl BroodSchedule {
    fn for_stage(stage: Stage) -> Self {
        match stage {
            Stage::Starter => Self {
                interval: 9.5,
                couriers: 2,
            },
            Stage::Growing => Self {
                interval: 7.2,
                couriers: 3,
            },
            Stage::Expanded => Self {
                interval: 5.6,
                couriers: 3,
            },
            Stage::Mature => Self {
                interval: 4.7,
                couriers: 4,
            },
        }
    }

    fn clock(self, time: f32) -> (i32, f32) {
        (
            (time / self.interval).floor() as i32,
            time.rem_euclid(self.interval),
        )
    }
}

fn walking(path: &Path, distance: f32, forward: bool, size: f32, lane: f32) -> Worker {
    let direction = if forward { 1. } else { -1. };
    let blend = smoothstep(distance.min(path.length - distance) / 34.);
    let (ground, heading) = path.lane(distance, direction * lane * blend, 24.);
    Worker {
        ground,
        heading: heading * direction,
        motion: Motion::Walk(if forward {
            distance
        } else {
            path.length - distance
        }),
        tunnel_distance: f32::INFINITY,
        visibility: 1.,
        size,
        cargo: None,
    }
}

fn tending(ground: Pos2, target: Pos2, phase: f32, size: f32) -> Worker {
    Worker {
        ground,
        heading: (target - ground).normalized(),
        motion: Motion::Work(phase),
        tunnel_distance: f32::INFINITY,
        visibility: 1.,
        size,
        cargo: None,
    }
}

// Each shift pauses for two or three touches at a station before starting the next walk.
fn shift(station: &Station, time: f32, speed: f32, size: f32, pauses: [f32; 2]) -> Worker {
    let route = &station.path;
    let [gather, work] = pauses;
    let travel = route.length / speed;
    let t = time.rem_euclid(gather + work + 2. * travel);
    if t < gather {
        tending(route.position(0.), station.source, t * 1.8, size)
    } else if t < gather + travel {
        walking(route, (t - gather) * speed, true, size, 4.)
    } else if t < gather + travel + work {
        let elapsed = t - gather - travel;
        tending(
            route.position(route.length),
            station.destination,
            elapsed * 1.65,
            size,
        )
    } else {
        let remaining = gather + work + 2. * travel - t;
        walking(route, remaining * speed, false, size, 4.)
    }
}

pub(super) fn fermentation(
    painter: &Painter,
    map: &Map,
    workers: &mut Vec<Worker>,
    stage: Stage,
    time: f32,
    (opened, opacity): (f32, f32),
) {
    let visibility = smoothstep((opened - 0.6) / 0.4);
    if visibility <= 0. {
        return;
    }
    let crew = if matches!(stage, Stage::Expanded | Stage::Mature) {
        2
    } else {
        1
    };
    for (index, &(ground, bubble)) in layout::FERMENTATION.iter().take(crew).enumerate() {
        let phase = time / 0.9 + index as f32 * 0.43;
        let mut worker = tending(ground, bubble, phase, 0.96);
        worker.visibility = visibility;
        fermentation::stir(painter, map, bubble, phase, opacity * visibility);
        workers.push(worker);
    }
}

pub(super) fn chambers(workers: &mut Vec<Worker>, stage: Stage, hive: &Hive, time: f32) {
    let routes = Routes::get(stage);
    let worker_size = WORKER_SIZE[stage as usize];
    let researchers = hive.assigned(WorkerRole::Evolution) as usize;
    for (index, station) in routes.study.iter().take(researchers).enumerate() {
        workers.push(shift(
            station,
            time + index as f32 * 1.37,
            27.,
            worker_size,
            [2.4, 2.8],
        ));
    }
}

pub(super) fn attendants(
    stage: Stage,
    count: usize,
    time: f32,
    queen: &Queen,
) -> impl Iterator<Item = Worker> {
    // Contact points on the painted feet, lower leg plates and edge of the abdomen.
    const PERCHES: [(Vec2, f32); CHAMBER_WORKER_LIMIT] = [
        (vec2(180., 409.), 1.),
        (vec2(622., 391.), -1.),
        (vec2(365., 393.), 1.),
        (vec2(509., 397.), -1.),
        (vec2(728., 352.), 1.),
        (vec2(43., 392.), -1.),
        (vec2(226., 365.), -1.),
        (vec2(395., 410.), -1.),
        (vec2(650., 397.), 1.),
        (vec2(804., 361.), -1.),
    ];
    let size = WORKER_SIZE[stage as usize];
    PERCHES
        .into_iter()
        .take(count)
        .enumerate()
        .map(move |(index, (spot, facing))| {
            const APPROACH: f32 = 0.8;
            const GROOM: f32 = 2.64;
            const BACK_AWAY: f32 = 0.69;
            let clock = (time + index as f32 * 0.91).rem_euclid(APPROACH + GROOM + BACK_AWAY);
            let station = queen.landmark(spot) + vec2(-19. * facing, 6.) * size;
            let outside = station + vec2(-8. * facing, 26.) * size;
            let touch = queen.contact(spot);
            let work_age = clock - APPROACH;
            if (0. ..GROOM).contains(&work_age) {
                tending(station, touch, work_age / (GROOM / 3.), size)
            } else {
                let progress = smoothstep(clock / APPROACH)
                    * (1. - smoothstep((work_age - GROOM) / BACK_AWAY));
                let ground = outside.lerp(station, progress);
                let mut worker = tending(ground, station + vec2(20. * facing, -6.), 0., size);
                worker.motion = Motion::Walk(progress * outside.distance(station));
                worker
            }
        })
}

pub(super) fn attendants_during_departure(remaining: usize, crew: usize) -> usize {
    remaining.min(CHAMBER_WORKER_LIMIT.saturating_sub(crew))
}

pub(super) fn departing_scavengers(
    stage: Stage,
    remaining: usize,
    crew: usize,
    started: f32,
    time: f32,
    queen: &Queen,
) -> Vec<(ResidentId, Worker)> {
    let mouth = match stage {
        Stage::Starter => pos2(269., 91.),
        Stage::Growing => pos2(273., 91.),
        Stage::Expanded | Stage::Mature => pos2(265., 88.),
    };
    (0..crew)
        .filter_map(|index| {
            let steps_off = started + index as f32 * 0.28;
            let slot = remaining + index;
            let mut worker = attendants(stage, slot + 1, time.min(steps_off), queen).nth(slot)?;
            if time <= steps_off {
                return Some((ResidentId::Attendant(slot), worker));
            }
            let path = Path::new(vec![
                worker.ground,
                worker.ground + vec2(-12., 25.),
                pos2(462., 448.),
                pos2(387., 428.),
                pos2(329., 393.),
                pos2(288., 349.),
                pos2(249., 308.),
                pos2(246., 271.),
                pos2(278., 234.),
                pos2(284., 191.),
                pos2(281., 153.),
                pos2(274., 121.),
                mouth,
            ]);
            let distance = (time - steps_off) * 112.;
            if distance >= path.length {
                return None;
            }
            let recess = path.length - distance;
            let lane = (index as f32 % 3. - 1.) * 7.;
            let offset = lane * smoothstep(distance / 35.) * smoothstep(recess / 35.);
            (worker.ground, worker.heading) = path.lane(distance, offset, 24.);
            worker.motion = Motion::Walk(distance);
            worker.tunnel_distance = recess;
            Some((ResidentId::Attendant(slot), worker))
        })
        .collect()
}

fn nest_slot(cycle: i32) -> usize {
    cycle.rem_euclid(NEST_SLOTS.len() as i32) as usize
}

pub(super) fn laying_egg(stage: Stage, time: f32) -> (Pos2, f32) {
    let (cycle, age) = BroodSchedule::for_stage(stage).clock(time);
    (stage.floor().nest + NEST_SLOTS[nest_slot(cycle)], age)
}

// The oldest egg occupies the slot the queen will refill on the next lay.
fn pickup_slot(cycle: i32) -> usize {
    (nest_slot(cycle) + 1) % NEST_SLOTS.len()
}

fn nest_eggs(floor: &Floor, cycle: i32, age: f32) -> impl Iterator<Item = (Pos2, f32)> {
    let laying = nest_slot(cycle);
    let collecting = pickup_slot(cycle);
    NEST_SLOTS
        .into_iter()
        .enumerate()
        .filter_map(move |(slot, offset)| {
            if (slot == laying && age < LAND_AT) || (slot == collecting && age >= PICK_UP) {
                return None;
            }
            let tilt = (slot as f32 * 2.37).sin() * 0.21;
            let bounce = if slot == laying {
                let settle = (age - LAND_AT) / (PICK_UP - LAND_AT);
                (settle * 11.).sin() * (1. - smoothstep(settle)) * 0.15
            } else {
                0.
            };
            Some((floor.nest + offset, tilt + bounce))
        })
}

fn hatchery_slot(tray: Pos2, cycle: i32) -> Pos2 {
    let slots = [vec2(-7., -3.), vec2(4., 2.), vec2(14., -2.)];
    tray + slots[cycle.rem_euclid(slots.len() as i32) as usize]
}

fn collecting_egg(start: Pos2, spot: Pos2, time: f32) -> Worker {
    let contact = spot + vec2(9., 16.);
    if (APPROACH_NEST..APPROACH_NEST + GRASP_EGG).contains(&time) {
        let age = time - APPROACH_NEST;
        let mut worker = tending(contact, spot, age * 2., 0.96);
        worker.cargo = Some(Cargo::new(spot, smoothstep(age / GRASP_EGG)));
        return worker;
    }

    let carrying = time >= APPROACH_NEST + GRASP_EGG;
    let (from, to, phase) = if carrying {
        (
            contact,
            start,
            (time - APPROACH_NEST - GRASP_EGG) / LEAVE_NEST,
        )
    } else {
        (start, contact, time / APPROACH_NEST)
    };
    let progress = smoothstep(phase);
    let ground = from.lerp(to, progress) + vec2(0., (progress * std::f32::consts::PI).sin() * 5.);
    let mut worker = tending(ground, to, 0., 0.96);
    worker.heading = (to - from).normalized();
    worker.motion = Motion::Walk(from.distance(to) * progress);
    worker.cargo = Some(if carrying {
        Cargo::held()
    } else {
        Cargo::new(spot, 0.)
    });
    worker
}

fn courier(
    routes: &Routes,
    schedule: BroodSchedule,
    age: f32,
    spot: Pos2,
    destination: Pos2,
) -> Worker {
    let route = &routes.delivery;
    // Each courier returns in the opposite lane while its replacement picks up the next egg.
    let t = (age - PICK_UP).rem_euclid(schedule.interval * schedule.couriers as f32);
    let travel = route.length / DELIVERY_SPEED;
    let arrived = LIFT_TIME + travel;
    if t < LIFT_TIME {
        collecting_egg(route.position(0.), spot, t)
    } else if t < arrived {
        let mut worker = walking(route, (t - LIFT_TIME) * DELIVERY_SPEED, true, 0.96, 7.);
        worker.cargo = Some(Cargo::held());
        worker
    } else if t < arrived + SET_DOWN {
        let t = t - arrived;
        let grip = 1. - smoothstep((t - 0.12) / 0.81);
        let mut worker = tending(route.position(route.length), destination, t * 1.55, 0.96);
        worker.cargo = Some(Cargo::new(destination, grip));
        worker
    } else {
        let distance = route.length - (t - arrived - SET_DOWN) * RETURN_SPEED;
        if distance > 0. {
            walking(route, distance, false, 0.96, 7.)
        } else {
            tending(route.position(0.), spot, t * 0.67, 0.96)
        }
    }
}

pub(super) fn brood(
    painter: &Painter,
    map: &Map,
    egg: SizedTexture,
    workers: &mut Vec<(ResidentId, Worker)>,
    stage: Stage,
    time: f32,
    opacity: f32,
) {
    let routes = Routes::get(stage);
    let schedule = BroodSchedule::for_stage(stage);
    let (cycle, age) = schedule.clock(time);
    let floor = stage.floor();
    for (point, tilt) in nest_eggs(floor, cycle, age) {
        bed_egg(painter, map, egg, point, tilt, opacity);
    }
    for since in 0..schedule.couriers {
        let batch = cycle - since;
        let worker = courier(
            routes,
            schedule,
            age + since as f32 * schedule.interval,
            floor.nest + NEST_SLOTS[pickup_slot(batch)],
            hatchery_slot(routes.tray, batch),
        );
        workers.push((
            ResidentId::Courier(batch.rem_euclid(schedule.couriers)),
            worker,
        ));
    }
    let ready = PICK_UP + LIFT_TIME + routes.delivery.length / DELIVERY_SPEED + SET_DOWN;
    let incubation = (schedule.interval * 0.8).clamp(8.6, 12.);
    let exit_time = (routes.emergence.length + 55.) / 53.;
    let visible_cycles = ((ready + incubation + exit_time) / schedule.interval).ceil() as i32;
    for since in 0..visible_cycles {
        let lifetime = age + since as f32 * schedule.interval - ready;
        if lifetime < 0. {
            continue;
        }
        let slot = hatchery_slot(routes.tray, cycle - since);
        if lifetime < incubation {
            let stir = smoothstep((lifetime - incubation + 0.88) / 0.75);
            bed_egg(
                painter,
                map,
                egg,
                slot,
                (lifetime * 30.).sin() * 0.21 * stir,
                opacity,
            );
        } else {
            let elapsed = lifetime - incubation;
            props::shell(painter, map, egg, slot, elapsed, opacity);
            if let Some(worker) = newborn(&routes.emergence, slot, elapsed) {
                workers.push((ResidentId::Newborn(cycle - since), worker));
            }
        }
    }
}

fn bed_egg(painter: &Painter, map: &Map, egg: SizedTexture, point: Pos2, tilt: f32, opacity: f32) {
    let center = project(map, point);
    let size = EGG_SIZE * scale(map);
    shadow(
        painter,
        center + size * vec2(0., 0.35),
        size * vec2(0.57, 0.25),
        opacity * 0.55,
    );
    paint_egg(painter, egg, center, size, tilt, opacity);
}

fn newborn(path: &Path, slot: Pos2, elapsed: f32) -> Option<Worker> {
    let entrance = path.position(0.);
    let approach = slot.distance(entrance);
    let distance = elapsed * 53. - approach;
    if distance >= path.length {
        return None;
    }
    let mut worker = walking(
        path,
        distance.max(0.),
        true,
        0.41 + 0.22 * smoothstep(elapsed / 1.8),
        0.,
    );
    if distance < 0. {
        worker.ground = slot.lerp(entrance, 1. + distance / approach);
        worker.heading = (entrance - slot).normalized();
        worker.motion = Motion::Walk(elapsed * 53.);
    }
    worker.visibility = smoothstep(elapsed / 0.38);
    worker.tunnel_distance = path.length - distance;
    Some(worker)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        hive::Order,
        ui::hive::{Chamber, colony::paths::ART_SIZE},
    };

    #[test]
    fn workforce_assignments_control_each_chamber_at_every_stage() {
        let mut hive = Hive::default();
        let assign = |hive: &mut Hive, role: WorkerRole, workers| {
            assert!(hive.apply(
                Order::Assign {
                    chamber: role as usize,
                    workers,
                },
                false,
                0.
            ));
        };
        for _ in 0..3 {
            hive.apply_cheat(false);
        }
        for role in WorkerRole::SPECIALISTS {
            assign(&mut hive, role, 0);
        }
        for stage in Stage::ALL {
            for role in [WorkerRole::Queen, WorkerRole::Evolution] {
                let tends_queen = matches!(role, WorkerRole::Queen);
                let chamber = if tends_queen {
                    Chamber::Queen
                } else {
                    Chamber::Evolution
                };
                let floor = stage.room_bounds(chamber).expand(0.02);
                let specialist = if tends_queen {
                    WorkerRole::Evolution
                } else {
                    role
                };
                for (assigned, visible) in [(1, 1), (2, 2), (5, 5), (10, 10), (12, 10), (0, 0)] {
                    let specialists = if tends_queen {
                        hive.population() - assigned
                    } else {
                        assigned
                    };
                    assign(&mut hive, specialist, specialists);
                    for step in 0..40 {
                        let time = step as f32 * 0.25;
                        let workers = if tends_queen {
                            let queen = Queen::new(stage.floor(), 174., Vec2::ONE, time, 0.);
                            let count = hive.assigned(WorkerRole::Queen) as usize;
                            attendants(stage, count, time, &queen).collect::<Vec<_>>()
                        } else {
                            let mut workers = Vec::new();
                            chambers(&mut workers, stage, &hive, time);
                            workers
                        };
                        assert_eq!(workers.len(), visible, "{role:?} in {stage:?}");
                        for worker in workers {
                            let ground = (worker.ground.to_vec2() / ART_SIZE).to_pos2();
                            assert!(
                                floor.contains(ground),
                                "{role:?} in {stage:?} at {ground:?}"
                            );
                            assert_eq!(worker.visibility, 1.);
                            assert_eq!(worker.tunnel_distance, f32::INFINITY);
                        }
                    }
                }
                if tends_queen {
                    assign(&mut hive, specialist, 0);
                }
            }
        }
    }

    #[test]
    fn courier_carries_the_egg_to_the_hatchery_and_returns_before_its_next_lay() {
        for stage in Stage::ALL {
            let routes = Routes::get(stage);
            let schedule = BroodSchedule::for_stage(stage);
            let spot = stage.floor().nest + NEST_SLOTS[pickup_slot(0)];
            let tray = hatchery_slot(routes.tray, 0);
            let arrival = PICK_UP + LIFT_TIME + routes.delivery.length / DELIVERY_SPEED;
            let sample = |t| courier(routes, schedule, t, spot, tray);
            let start = sample(PICK_UP);
            let at_nest = sample(PICK_UP + APPROACH_NEST + GRASP_EGG * 0.5);
            let halfway = sample((PICK_UP + LIFT_TIME + arrival) * 0.5);
            let delivered = sample(arrival + 0.001);
            let returning = sample(arrival + SET_DOWN + 0.2);
            let next_pickup = PICK_UP + schedule.couriers as f32 * schedule.interval;
            assert!(
                arrival + SET_DOWN + routes.delivery.length / RETURN_SPEED < next_pickup,
                "{stage:?}"
            );
            assert!(sample(PICK_UP - 0.01).cargo.is_none(), "{stage:?}");
            assert_eq!(start.ground, routes.delivery.position(0.));
            assert!(at_nest.cargo.is_some() && at_nest.ground.distance(spot) < 21.);
            assert!(halfway.cargo.is_some() && halfway.ground.x > start.ground.x + 150.);
            assert!(delivered.cargo.is_some() && delivered.ground.distance(tray) < 25.);
            assert!(
                returning.cargo.is_none()
                    && returning.ground.distance(tray) > delivered.ground.distance(tray)
            );
            let next = sample(next_pickup + 0.001);
            assert!(next.ground.distance(start.ground) < 0.1);
            assert!(next.cargo.is_some());
        }
    }

    #[test]
    fn pickups_leave_room_for_the_next_lay_while_the_nest_stays_full() {
        let floor = Stage::Mature.floor();
        for cycle in 0..(2 * NEST_SLOTS.len() as i32) {
            let laying = floor.nest + NEST_SLOTS[nest_slot(cycle)];
            let collecting = floor.nest + NEST_SLOTS[pickup_slot(cycle)];
            let laid = |age| {
                nest_eggs(floor, cycle, age)
                    .map(|(point, _)| point)
                    .collect::<Vec<_>>()
            };
            let before = laid(LAND_AT - 0.01);
            let landed = laid(LAND_AT + 0.01);
            let after = laid(PICK_UP + 0.01);
            assert_eq!(before.len(), NEST_SLOTS.len() - 1);
            assert!(landed.contains(&laying) && landed.contains(&collecting));
            assert_eq!(after.len(), NEST_SLOTS.len() - 1);
            assert!(!after.contains(&collecting));
            assert_eq!(collecting, floor.nest + NEST_SLOTS[nest_slot(cycle + 1)]);
        }
    }

    #[test]
    fn exactly_the_dispatched_crew_leaves_through_the_tunnel() {
        for stage in Stage::ALL {
            let queen = Queen::new(stage.floor(), 250., Vec2::ONE, 0., 0.);
            for crew in [2, 4, 6] {
                let sample = |time| departing_scavengers(stage, 2, crew, 0., time, &queen);
                let start = sample(0.);
                assert_eq!(start.len(), crew);
                assert_eq!(
                    start[0].1.ground,
                    attendants(stage, 3, 0., &queen).nth(2).unwrap().ground
                );
                let walking = sample(3.);
                assert_eq!(walking.len(), crew);
                assert!(
                    walking
                        .iter()
                        .all(|(_, worker)| matches!(worker.motion, Motion::Walk(_)))
                );
                assert!((0..80).any(|step| {
                    sample(step as f32 * 0.1)
                        .iter()
                        .any(|(_, worker)| worker.tunnel_distance <= 12. && worker.ground.y < 120.)
                }));
                assert!(sample(SCAVENGE_ANIMATION_SECS).is_empty());
            }
        }
    }

    #[test]
    fn fermentation_crew_keeps_facing_the_resin_throughout_the_loop() {
        let ctx = bevy_egui::egui::Context::default();
        let map = Map::new(
            bevy_egui::egui::Rect::from_min_size(Pos2::ZERO, vec2(1200., 800.)),
            3.,
        );
        let sample = |time, opened| {
            let mut workers = Vec::new();
            let mut output = ctx.run_ui(Default::default(), |view| {
                fermentation(
                    view.painter(),
                    &map,
                    &mut workers,
                    Stage::Mature,
                    time,
                    (opened, 1.),
                );
            });
            output.textures_delta.clear();
            workers
        };
        assert!(sample(0., 0.).is_empty());
        for step in 0..24 {
            let workers = sample(step as f32 * 0.25, 1.);
            assert_eq!(workers.len(), 2);
            for (worker, &(ground, bubble)) in workers.iter().zip(&layout::FERMENTATION) {
                assert_eq!(worker.visibility, 1.);
                assert_eq!(worker.tunnel_distance, f32::INFINITY);
                assert_eq!(worker.ground, ground);
                assert_eq!(worker.heading, (bubble - ground).normalized());
                assert!(matches!(worker.motion, Motion::Work(_)));
            }
        }
    }

    #[test]
    fn attendants_step_up_to_the_queen_and_face_her_while_grooming() {
        let stage = Stage::Mature;
        let hive = Hive::default();
        assert!(hive.assigned(WorkerRole::Queen) > 0);
        let sample = |time| {
            let queen = Queen::new(stage.floor(), 525., Vec2::ONE, time, 0.);
            attendants(
                stage,
                hive.assigned(WorkerRole::Queen) as usize,
                time,
                &queen,
            )
            .next()
            .unwrap()
        };
        let waiting = sample(0.);
        let approaching = sample(0.4);
        let grooming = sample(1.4);
        let backing = sample(3.8);
        let target = Queen::new(stage.floor(), 525., Vec2::ONE, 1.4, 0.).contact(vec2(180., 409.));

        assert!(matches!(approaching.motion, Motion::Walk(_)));
        assert!(matches!(grooming.motion, Motion::Work(_)));
        assert!(matches!(backing.motion, Motion::Walk(_)));
        assert!(waiting.ground.distance(target) > approaching.ground.distance(target));
        assert!(approaching.ground.distance(target) > grooming.ground.distance(target));
        assert!(backing.ground.distance(target) > grooming.ground.distance(target));
        assert!(
            grooming
                .heading
                .dot((target - grooming.ground).normalized())
                > 0.99
        );
    }

    #[test]
    fn hatchery_eggs_release_young_at_each_delivery_slot() {
        for stage in Stage::ALL {
            let routes = Routes::get(stage);
            for cycle in 0..3 {
                let slot = hatchery_slot(routes.tray, cycle);
                assert_eq!(newborn(&routes.emergence, slot, 0.).unwrap().ground, slot);
                let moving = newborn(&routes.emergence, slot, 0.5).unwrap();
                assert!(moving.ground.distance(slot) > 10.);
                assert!(newborn(&routes.emergence, slot, 8.).is_none());
            }
        }
    }
}

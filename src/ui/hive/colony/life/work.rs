use bevy_egui::egui::{Painter, Pos2, Vec2, load::SizedTexture, vec2};

use super::{
    Floor, LAND_AT, Map, Motion, Path, Stage, Worker, paint_egg, project, scale, shadow, smoothstep,
};
use crate::hive::{Hive, WorkerRole};

mod layout;
mod props;
use layout::{Routes, Station};
pub(super) use props::Cargo;
use props::Load;

const PICK_UP: f32 = LAND_AT + 0.32;
const APPROACH_NEST: f32 = 0.54;
const GRASP_EGG: f32 = 0.58;
const LEAVE_NEST: f32 = 0.58;
const LIFT_TIME: f32 = APPROACH_NEST + GRASP_EGG + LEAVE_NEST;
const SET_DOWN: f32 = 1.16;
const DELIVERY_SPEED: f32 = 92.;
const RETURN_SPEED: f32 = 86.;
const FORAGE_PAUSES: [f32; 2] = [1.05, 1.35];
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
    let heading = path.heading(distance) * if forward { 1. } else { -1. };
    let blend = smoothstep(distance.min(path.length - distance) / 34.);
    Worker {
        ground: path.position(distance) + heading.rot90() * lane * blend,
        heading,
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

enum Stop {
    Source(f32),
    Destination(f32),
    Walking(bool),
}

// Each shift pauses for two or three touches at a station before starting the next walk.
fn shift(station: &Station, time: f32, speed: f32, size: f32, pauses: [f32; 2]) -> (Worker, Stop) {
    let route = &station.path;
    let [gather, work] = pauses;
    let travel = route.length / speed;
    let t = time.rem_euclid(gather + work + 2. * travel);
    if t < gather {
        let progress = t / gather;
        (
            tending(route.position(0.), station.source, t * 1.8, size),
            Stop::Source(progress),
        )
    } else if t < gather + travel {
        (
            walking(route, (t - gather) * speed, true, size, 4.),
            Stop::Walking(true),
        )
    } else if t < gather + travel + work {
        let elapsed = t - gather - travel;
        let progress = elapsed / work;
        (
            tending(
                route.position(route.length),
                station.destination,
                elapsed * 1.65,
                size,
            ),
            Stop::Destination(progress),
        )
    } else {
        let remaining = gather + work + 2. * travel - t;
        (
            walking(route, remaining * speed, false, size, 4.),
            Stop::Walking(false),
        )
    }
}

fn staff(stage: Stage, hive: &Hive, role: WorkerRole) -> usize {
    (hive.assigned(role) as usize).min(stage as usize + 2)
}

fn forage_worker(station: &Station, time: f32, speed: f32, size: f32) -> Worker {
    let (mut worker, _) = shift(station, time, speed, size, FORAGE_PAUSES);
    worker.tunnel_distance = worker.ground.distance(station.path.position(0.));
    worker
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
    for (index, station) in layout::fermentation().iter().take(crew).enumerate() {
        let (mut worker, stop) = shift(station, time + index as f32 * 2.7, 34., 0.96, [1.32, 2.83]);
        worker.visibility = visibility;
        if let Stop::Destination(progress) = stop {
            props::stir_ferment(
                painter,
                map,
                station.destination,
                progress,
                opacity * visibility,
            );
        }
        workers.push(worker);
    }
}

pub(super) fn chambers(
    painter: &Painter,
    map: &Map,
    workers: &mut Vec<Worker>,
    stage: Stage,
    hive: &Hive,
    time: f32,
    opacity: f32,
) {
    let routes = Routes::get(stage);
    let worker_size = [0.83, 0.90, 0.95, 1.][stage as usize];
    let forage_roles = [WorkerRole::Biomass, WorkerRole::Resin, WorkerRole::Essence];
    for (role, station) in forage_roles.into_iter().zip(&routes.forage) {
        let count = staff(stage, hive, role);
        let role_offset = role as usize as f32;
        let speed = 42. + 4. * role_offset;
        let period = 2. * station.path.length / speed + FORAGE_PAUSES.into_iter().sum::<f32>();
        for index in 0..count {
            let clock = time + 1.8 * role_offset + period * index as f32 / count as f32;
            workers.push(forage_worker(station, clock, speed, worker_size * 0.92));
        }
    }

    let researchers = staff(stage, hive, WorkerRole::Evolution);
    if researchers > 0 {
        let station = &routes.sample;
        let (mut collector, stop) = shift(station, time + 1.2, 39., worker_size, [1.5, 2.55]);
        let mut stirring = 0.;
        match stop {
            Stop::Source(progress) => {
                let grip = smoothstep((progress - 0.29) / 0.56);
                collector.cargo = Some(Cargo::new(Load::Essence, station.source, grip).fade(grip));
                props::ripples(
                    painter,
                    map,
                    station.source,
                    (progress * 1.8).fract(),
                    opacity,
                );
            }
            Stop::Destination(progress) => {
                stirring = smoothstep((progress - 0.25) / 0.33)
                    * (1. - 0.58 * smoothstep((progress - 0.7) / 0.3));
                let grip = 1. - smoothstep((progress - 0.1) / 0.44);
                let fade = 1. - smoothstep((progress - 0.54) / 0.2);
                collector.cargo =
                    Some(Cargo::new(Load::Essence, station.destination, grip).fade(fade));
            }
            Stop::Walking(true) => collector.cargo = Some(Cargo::held(Load::Essence)),
            Stop::Walking(false) => {}
        }
        workers.push(collector);

        for index in 1..researchers {
            let station = &routes.mixing;
            let (mut mixer, stop) = shift(
                station,
                time + index as f32 * 1.84,
                31.,
                worker_size * 0.94,
                [1.32, 3.2],
            );
            mixer.ground += [Vec2::ZERO, vec2(-15., 4.), vec2(12., -3.), vec2(-8., 14.)][index - 1];
            if let Stop::Destination(progress) = stop {
                mixer.heading = (station.destination - mixer.ground).normalized();
                stirring = stirring.max(0.75 * (progress * std::f32::consts::PI).sin());
            }
            workers.push(mixer);
        }
        props::mixing_bed(painter, map, station.destination, time, stirring, opacity);
    }

    let (groomer, _) = shift(&routes.grooming, time + 0.5, 33., worker_size, [2.4, 2.7]);
    workers.push(groomer);

    let nurses = if stage as usize >= Stage::Expanded as usize {
        2
    } else {
        1
    };
    for (index, station) in routes.nurses.iter().take(nurses).enumerate() {
        let (nurse, _) = shift(
            station,
            time + index as f32 * 2.73,
            33. + index as f32 * 4.,
            worker_size * 0.9,
            [2.14, 2.73],
        );
        workers.push(nurse);
    }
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
        worker.cargo = Some(Cargo::new(Load::Egg, spot, smoothstep(age / GRASP_EGG)));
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
        Cargo::held(Load::Egg)
    } else {
        Cargo::new(Load::Egg, spot, 0.)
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
        worker.cargo = Some(Cargo::held(Load::Egg));
        worker
    } else if t < arrived + SET_DOWN {
        let t = t - arrived;
        let grip = 1. - smoothstep((t - 0.12) / 0.81);
        let mut worker = tending(route.position(route.length), destination, t * 1.55, 0.96);
        worker.cargo = Some(Cargo::new(Load::Egg, destination, grip));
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
    workers: &mut Vec<Worker>,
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
        workers.push(courier(
            routes,
            schedule,
            age + since as f32 * schedule.interval,
            floor.nest + NEST_SLOTS[pickup_slot(batch)],
            hatchery_slot(routes.tray, batch),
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
                workers.push(worker);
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
    use crate::hive::Order;

    #[test]
    fn workforce_assignments_control_each_chamber_at_every_stage() {
        let ctx = bevy_egui::egui::Context::default();
        for stage in Stage::ALL {
            let mut hive = Hive::default();
            for role in WorkerRole::ALL {
                let chamber = role as usize;
                assert!(hive.apply(
                    Order::Assign {
                        chamber,
                        workers: 0
                    },
                    false,
                    0.
                ));
            }
            let map = Map::new(
                bevy_egui::egui::Rect::from_min_size(Pos2::ZERO, vec2(1200., 800.)),
                stage as usize as f32,
            );
            let snapshot = |hive: &Hive| {
                let mut workers = Vec::new();
                let mut output = ctx.run_ui(Default::default(), |view| {
                    chambers(view.painter(), &map, &mut workers, stage, hive, 1.4, 1.);
                });
                output.textures_delta.clear();
                workers
            };
            let baseline = snapshot(&hive).len();
            for role in WorkerRole::ALL {
                let chamber = role as usize;
                assert!(hive.apply(
                    Order::Assign {
                        chamber,
                        workers: 1
                    },
                    false,
                    0.
                ));
                let workers = snapshot(&hive);
                assert_eq!(workers.len(), baseline + 1);
                let assigned = workers[0].ground;
                let y = if matches!(role, WorkerRole::Evolution) {
                    450. ..=670.
                } else {
                    80. ..=207.
                };
                assert!(
                    assigned.x < 400. && y.contains(&assigned.y),
                    "{stage:?} at {assigned:?}"
                );
                assert!(hive.apply(
                    Order::Assign {
                        chamber,
                        workers: 0
                    },
                    false,
                    0.
                ));
                assert_eq!(snapshot(&hive).len(), baseline);
            }
            assert!(hive.apply(
                Order::Assign {
                    chamber: WorkerRole::Biomass as usize,
                    workers: 5
                },
                false,
                0.
            ));
            assert_eq!(snapshot(&hive).len(), baseline + stage as usize + 2);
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
    fn foragers_emerge_stop_to_gather_and_return_to_the_same_tunnel() {
        for stage in Stage::ALL {
            for station in &Routes::get(stage).forage {
                let speed = 42.;
                let arrival = FORAGE_PAUSES[0] + station.path.length / speed;
                let tucked_away = forage_worker(station, 0.1, speed, 1.);
                let working = forage_worker(station, arrival + 0.15, speed, 1.);
                let returning =
                    forage_worker(station, arrival + FORAGE_PAUSES[1] + 0.15, speed, 1.);
                assert_eq!(tucked_away.tunnel_distance, 0.);
                assert!(matches!(working.motion, Motion::Work(_)));
                assert!(returning.tunnel_distance < working.tunnel_distance);
                assert!(working.cargo.is_none() && returning.cargo.is_none());
            }
        }
    }

    #[test]
    fn fermentation_crew_works_on_the_floor_and_stays_visible_when_open() {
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
            for worker in workers {
                assert_eq!(worker.visibility, 1.);
                assert_eq!(worker.tunnel_distance, f32::INFINITY);
                assert!((480. ..=710.).contains(&worker.ground.x));
                assert!((640. ..=700.).contains(&worker.ground.y));
            }
        }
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

use bevy_egui::egui::{Color32, Painter, Pos2, Rect, Vec2, vec2};

use super::{
    Map, Motion, Path, Stage, Worker, project, rotated_image, scale, shadow, smoothstep,
    tunnel_appearance,
};
use crate::ui::hive::colony::paths::Passage::{self, Hatchery, LowerAssault, Queen, UpperAssault};
use crate::{
    combat::Kind,
    hive::{Hive, animation::BroodMotion},
    ui::interface::Interface,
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

#[derive(Clone, Copy)]
struct PassageTrip {
    ground: Pos2,
    heading: Vec2,
    stride: f32,
    recess: f32,
}

fn commute(stage: Stage, time: f32, index: usize, speed: f32, lane: f32) -> PassageTrip {
    let paths = if matches!(stage, Stage::Expanded | Stage::Mature) {
        &LARGE_PATHS[..]
    } else {
        &EARLY_PATHS[..]
    };
    let (a, b) = paths[index % paths.len()];
    let path: &Path = stage.routes().between(a, b);
    let leg_time = path.length / speed + 0.9;
    let t = (time + index as f32 * 17.73).rem_euclid(2. * leg_time);
    let stride = ((t % leg_time - 0.45) * speed).clamp(0., path.length);
    let (distance, direction) = if t < leg_time {
        (stride, 1.)
    } else {
        (path.length - stride, -1.)
    };
    let heading = path.heading(distance) * direction;
    let recess = distance.min(path.length - distance);
    let lane = heading.rot90() * lane * smoothstep(recess / 40.);
    PassageTrip {
        ground: path.position(distance) + lane,
        heading,
        stride,
        recess,
    }
}

fn worker_count(stage: Stage, hive: &Hive) -> usize {
    [1, 4, 8, 14][stage as usize] + hive.free_workers().min(2) as usize
}

pub(super) fn workers(workers: &mut Vec<Worker>, stage: Stage, hive: &Hive, time: f32) {
    for index in 0..worker_count(stage, hive) {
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
    kind: Kind,
    trip: PassageTrip,
    phase: f32,
}

impl Brood {
    pub fn ground(&self) -> Pos2 {
        self.trip.ground
    }

    pub(super) fn draw(&self, painter: &Painter, map: &Map, ui: &Interface, opacity: f32) {
        let flying = self.kind.flies();
        let (motion, texture) = if flying {
            (BroodMotion::Fly, ui.hive_brood[1])
        } else {
            (BroodMotion::Walk, ui.hive_brood[0])
        };
        let Some(texture) = texture else { return };
        let (recess_scale, alpha) = tunnel_appearance(self.trip.recess);
        if alpha <= 0. {
            return;
        }
        let size = self.kind.stats(false).size * 0.86 * recess_scale;
        let unit = scale(map);
        let ground = project(map, self.ground());
        let height = if flying {
            size * (0.32 + self.phase.sin() * 0.05)
        } else {
            0.
        };
        let center = ground - vec2(0., size * 0.10 + height) * unit;
        let alpha = alpha * opacity;
        shadow(
            painter,
            ground,
            vec2(0.35, 0.15) * size * unit,
            alpha * if flying { 0.54 } else { 0.75 },
        );
        let half_cell = BroodMotion::CELL as f32 * 0.5;
        let frame = (self.phase.rem_euclid(1.) * motion.frames() as f32) as u32;
        let cell = self.kind.brood_index() as u32 * motion.frames() + frame;
        let corner = vec2(
            (cell % motion.columns()) as f32,
            (cell / motion.columns()) as f32,
        ) * half_cell;
        let uv = Rect::from_min_max(
            ((corner + Vec2::splat(0.5)) / texture.size).to_pos2(),
            ((corner + Vec2::splat(half_cell - 0.5)) / texture.size).to_pos2(),
        );
        rotated_image(
            painter,
            texture.id,
            Rect::from_center_size(center, Vec2::splat(size * unit.x)),
            uv,
            self.trip.heading.angle() + std::f32::consts::FRAC_PI_2,
            Color32::from_rgb(225, 195, 164).gamma_multiply(alpha),
        );
    }
}

pub(super) fn brood(stage: Stage, hive: &Hive, time: f32) -> Vec<Brood> {
    let count = [0, 1, 3, 5][stage as usize];
    if count == 0 {
        return Vec::new();
    }
    let kinds: Vec<_> = Kind::HIVE
        .into_iter()
        .filter(|&kind| hive.unlock_requirement(kind).is_none())
        .collect();
    let step = (kinds.len() / count).max(1);
    (0..count)
        .map(|index| {
            let kind = kinds[(index * step + 1) % kinds.len()];
            let speed = kind.brood().speed.clamp(49., 88.);
            let trip = commute(stage, time + 9.5, index + 2, speed, 13.);
            let phase = if kind.flies() {
                time * 4.4
            } else {
                trip.stride / (kind.stats(false).size * 0.43)
            };
            Brood { kind, trip, phase }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_egui::egui::pos2;

    #[test]
    fn larger_colonies_have_more_worker_and_brood_traffic() {
        let hive = Hive::default();
        let counts = Stage::ALL.map(|stage| worker_count(stage, &hive));
        assert!(counts.windows(2).all(|pair| pair[0] < pair[1]));
        assert!(brood(Stage::Starter, &hive, 0.).is_empty());
        let mature = brood(Stage::Mature, &hive, 0.);
        assert!(mature.len() > brood(Stage::Expanded, &hive, 0.).len());
        assert!(mature.iter().any(|other| other.kind != mature[0].kind));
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

use bevy_egui::egui::{Pos2, Rect, Vec2, load::SizedTexture};

use super::{Map, Motion, Resident, Stage, project, scale, smoothstep, tunnel_appearance};

// Space the bodies while letting legs and antennae pass over one another.
const WORKER_RADIUS: f32 = 0.28;
const BROOD_RADIUS: f32 = 0.23;
const STEERING_RANGE: f32 = 1.65;
const MAX_PASSES: usize = 32;

struct Footprint {
    resident: usize,
    center: Pos2,
    radius: f32,
    visibility: f32,
    heading: Vec2,
    mobility: f32,
    bounds: Rect,
    offset: Vec2,
}

impl Footprint {
    fn new(
        index: usize,
        resident: &Resident,
        map: &Map,
        stage: Stage,
        texture: Option<SizedTexture>,
    ) -> Option<Self> {
        let unit = scale(map);
        let (center, radius, visibility, heading, mobility, chamber) = match resident {
            Resident::Worker(worker) | Resident::Attendant(worker, _) => {
                let texture = texture?;
                let (size, alpha) = tunnel_appearance(worker.tunnel_distance);
                let feet = project(map, worker.ground);
                let bounds = worker.sprite_bounds(feet, unit.x * size, texture);
                let (heading, mobility) = match worker.motion {
                    Motion::Walk(_) => (worker.heading, 1.),
                    Motion::Work(_) => (Vec2::ZERO, 0.3),
                };
                (
                    bounds.center(),
                    WORKER_RADIUS * bounds.width().max(bounds.height()),
                    alpha * worker.visibility,
                    heading,
                    mobility,
                    worker.chamber,
                )
            }
            Resident::Brood(brood) => {
                let (center, size, alpha) = brood.sprite(map);
                (
                    center,
                    BROOD_RADIUS * size * unit.x,
                    alpha,
                    brood.heading(),
                    0.7,
                    None,
                )
            }
        };
        let bounds = chamber.map_or(Rect::EVERYTHING, |room| {
            let room = stage.room_bounds(room).expand(0.018);
            Rect::from_min_max(map.position(room.min), map.position(room.max))
                .union(Rect::from_min_max(center, center))
        });
        (visibility > 0. && radius > 0.).then_some(Self {
            resident: index,
            center,
            radius,
            visibility: (visibility * 4.).min(1.),
            heading: (heading * unit).normalized(),
            mobility,
            bounds,
            offset: Vec2::ZERO,
        })
    }

    fn clearance(&self, other: &Self) -> f32 {
        // A traveler in the dark should make room gradually as it fades in.
        (self.radius + other.radius) * self.visibility.min(other.visibility)
    }

    fn share(&self, other: &Self) -> f32 {
        let a = self.mobility * other.visibility;
        let b = other.mobility * self.visibility;
        a / (a + b)
    }

    fn steer(&mut self, other: &mut Self) {
        // Use the planned paths so the detour eases in and out at a crossing.
        let delta = other.center - self.center;
        let clearance = self.clearance(other);
        let reach = clearance * STEERING_RANGE;
        let distance = delta.length();
        if distance >= reach {
            return;
        }

        let across = (other.heading - self.heading * 0.4).rot90().normalized();
        // Favor the open side, easing between sides as paths curve. A straight-on
        // meeting uses the same passing side as the tunnel paths.
        let lateral = delta.dot(across) / clearance;
        let side = across * (2. * smoothstep(1. + lateral / 0.10) - 1.);
        let strength = clearance * smoothstep(1. - distance / reach);
        let shift = (delta / reach + side * 1.2) * strength;
        let share = self.share(other);
        self.offset -= shift * share;
        other.offset += shift * (1. - share);
    }

    fn separate(&mut self, other: &mut Self, tolerance: f32) -> bool {
        let delta = other.center + other.offset - (self.center + self.offset);
        let distance = delta.length();
        let overlap = self.clearance(other) - distance;
        if overlap <= tolerance {
            return false;
        }

        let direction = if distance > 0. {
            delta / distance
        } else {
            Vec2::Y
        };
        let shift = direction * overlap;
        // Let passing traffic give way first so workers stay close to their stations.
        let first = self.move_by(-shift * self.share(other));
        let second = other.move_by(shift + first);
        let rest = self.move_by(second - first - shift);
        (second - first - rest).length_sq() > tolerance * tolerance
    }

    fn move_by(&mut self, delta: Vec2) -> Vec2 {
        let previous = self.offset;
        self.offset = (self.center + self.offset + delta).clamp(self.bounds.min, self.bounds.max)
            - self.center;
        self.offset - previous
    }
}

pub(super) fn arrange(
    residents: &mut [(Resident, Vec2)],
    map: &Map,
    stage: Stage,
    texture: Option<SizedTexture>,
) {
    let mut footprints: Vec<_> = residents
        .iter()
        .enumerate()
        .filter_map(|(index, (resident, _))| Footprint::new(index, resident, map, stage, texture))
        .collect();
    resolve(&mut footprints, 0.01 * scale(map).x);
    for footprint in footprints {
        residents[footprint.resident].1 = footprint.offset;
    }
}

fn resolve(footprints: &mut [Footprint], tolerance: f32) {
    visit_pairs(footprints, Footprint::steer);
    for footprint in footprints.iter_mut() {
        let offset = std::mem::take(&mut footprint.offset);
        let limit = footprint.radius * 1.25;
        footprint.move_by(offset * (limit / offset.length().max(limit)));
    }
    for _ in 0..MAX_PASSES {
        let mut moved = false;
        visit_pairs(footprints, |a, b| moved |= a.separate(b, tolerance));
        if !moved {
            break;
        }
    }
}

fn visit_pairs(
    mut footprints: &mut [Footprint],
    mut visit: impl FnMut(&mut Footprint, &mut Footprint),
) {
    while let Some((first, others)) = footprints.split_first_mut() {
        for other in others.iter_mut() {
            visit(first, other);
        }
        footprints = others;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_egui::egui::pos2;

    #[test]
    fn travelers_ease_aside_and_back_during_close_passes() {
        let traveler = |center, heading, radius, mobility| Footprint {
            resident: 0,
            center,
            radius,
            visibility: 1.,
            heading,
            mobility,
            bounds: Rect::EVERYTHING,
            offset: Vec2::ZERO,
        };
        for (heading, relative_speed) in [(-Vec2::X, 100.), (Vec2::X, 35.)] {
            for lane in [-20., -10., -4., 0., 4., 10., 20.] {
                let mut previous = Vec2::ZERO;
                let mut biggest_detour = 0_f32;
                for frame in -120..=120 {
                    let gap = frame as f32 * relative_speed / 60.;
                    let mut pair = [
                        traveler(pos2(gap, lane), Vec2::X, 11., 1.),
                        traveler(Pos2::ZERO, heading, 21., 0.7),
                    ];
                    resolve(&mut pair, 0.01);
                    let [worker, soldier] = pair;
                    let separation =
                        (worker.center + worker.offset).distance(soldier.center + soldier.offset);
                    assert!(separation >= 31.98, "{heading:?} at frame {frame}");
                    assert!(
                        (worker.offset - previous).length() < 1.5,
                        "{heading:?} at frame {frame} in lane {lane}: {previous:?} to {:?}",
                        worker.offset,
                    );
                    biggest_detour = biggest_detour.max(worker.offset.length());
                    previous = worker.offset;
                }
                assert!((10. ..20.).contains(&biggest_detour));
                assert_eq!(previous, Vec2::ZERO);
            }
        }
    }
}

use bevy::math::Vec2 as WorldVec;
use bevy_egui::egui::{Context, Id, Vec2, load::SizedTexture, vec2};

use super::{Map, Motion, Resident, ResidentId, Stage, project, scale, tunnel_appearance};
use crate::utils::avoidance::{Crowd, Walker};

#[derive(Clone, Default)]
struct Traffic {
    layout: Option<(Stage, Vec2)>,
    crowd: Crowd<ResidentId>,
}

pub(super) fn arrange(
    ctx: &Context,
    residents: &mut [(ResidentId, Resident)],
    map: &Map,
    stage: Stage,
    time: f32,
    texture: Option<SizedTexture>,
) {
    // Measure only the body in the projected view. Reserve some room inside
    // the tunnel so two travelers can split lanes before they fade into view.
    let unit = scale(map);
    if unit.x <= 0. || unit.y <= 0. {
        return;
    }
    let mut walkers = Vec::with_capacity(residents.len());
    for (id, resident) in residents.iter() {
        let (center, radius) = match resident {
            Resident::Worker(worker) | Resident::Attendant(worker, _) => {
                let texture = texture.expect("workers are added only when their texture is loaded");
                let (size, _) = tunnel_appearance(worker.tunnel_distance);
                let bounds =
                    worker.sprite_bounds(project(map, worker.ground), unit.x * size, texture);
                (
                    bounds.center(),
                    bounds.width() * 0.25 * worker.visibility / size.sqrt(),
                )
            }
            Resident::Brood(brood) => {
                let (center, size, _) = brood.sprite(map);
                (center, size * unit.x * 0.23)
            }
        };
        let relative = (center - map.rect.min) / unit.x;
        walkers.push(Walker::new(
            *id,
            WorldVec::new(relative.x, -relative.y),
            radius / unit.x,
        ));
    }
    ctx.data_mut(|data| {
        let traffic = data.get_temp_mut_or_default::<Traffic>(Id::new("hive-traffic"));
        let layout = (stage, map.rect.size());
        if traffic.layout.replace(layout) != Some(layout) {
            traffic.crowd = Crowd::default();
        }
        traffic
            .crowd
            .advance(time, &mut walkers, |_, offset| offset);
    });
    for ((id, resident), walker) in residents.iter_mut().zip(walkers) {
        let to_map = |v: WorldVec| vec2(v.x, -v.y * unit.x / unit.y);
        let offset = to_map(walker.offset());
        let direction = walker.direction().map(|v| to_map(v).normalized());
        match resident {
            Resident::Worker(worker) | Resident::Attendant(worker, _) => {
                worker.ground += offset;
                if matches!(
                    id,
                    ResidentId::Traveler(_) | ResidentId::Newborn(_) | ResidentId::Courier(_)
                ) && matches!(worker.motion, Motion::Walk(_))
                    && let Some(direction) = direction
                    && direction.dot(worker.heading) > 0.5
                {
                    worker.heading = direction;
                }
            }
            Resident::Brood(brood) => brood.steer(offset, direction),
        }
    }
}

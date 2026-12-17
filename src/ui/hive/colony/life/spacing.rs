use bevy::math::Vec2 as WorldVec;
use bevy_egui::egui::{Context, Id, Vec2, load::SizedTexture, vec2};

use super::{
    Map, Motion, Resident, ResidentId, Stage, TUNNEL_SHRINK, project, scale, smoothstep,
    tunnel_appearance,
};
use crate::{
    ui::hive::colony::paths::rear_shelf,
    utils::avoidance::{Crowd, Walker},
};

#[derive(Clone, Default)]
struct Traffic {
    layout: Option<(Stage, Vec2)>,
    crowd: Crowd<ResidentId>,
}

struct Body {
    anchor: WorldVec,
    center: WorldVec,
    radius: f32,
    heading: Vec2,
    tunnel_distance: f32,
    mobility: f32,
}

impl Body {
    fn nest_clearance(&self) -> f32 {
        // The large shells overhang the footprint used for passing other legs.
        (self.radius * 1.5 + 10.).max(34.)
    }
}

// Steering anticipates passes on the open floor. After narrowing the lanes
// at a ledge or entrance, resolve any remaining body contact locally.
fn separate(bodies: &mut [Body]) -> bool {
    let mut moved = false;
    for i in 0..bodies.len() {
        let (before, rest) = bodies.split_at_mut(i);
        let a = &mut rest[0];
        for b in before {
            let delta = a.center - b.center;
            let gap = a.radius + b.radius;
            if a.radius > 0. && b.radius > 0. && delta.length_squared() < gap * gap {
                let push = (delta.normalize_or(WorldVec::Y) * gap - delta)
                    / (a.mobility + b.mobility).max(1.);
                a.center += push * a.mobility;
                b.center -= push * b.mobility;
                moved |= push.length_squared() > 0.1 * 0.1;
            }
        }
    }
    moved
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
    let to_map = |v: WorldVec| vec2(v.x, -v.y * unit.x / unit.y);
    let to_world = |v: Vec2| WorldVec::new(v.x, -v.y * unit.y / unit.x);
    // Keep bodies outside the whole clutch, including the slot about to be
    // filled. The courier reaches in with its mandibles from the near edge.
    let nest = stage.floor().nest;
    let clear_nest = |center: WorldVec, clearance: f32| {
        let delta = to_map(center) - nest.to_vec2();
        let nearest = vec2(delta.x.clamp(-23., 23.), 0.);
        let outward = delta - nearest;
        if outward.length_sq() >= clearance * clearance {
            center
        } else {
            let normal = if outward == Vec2::ZERO {
                Vec2::Y
            } else {
                outward.normalized()
            };
            to_world(nest.to_vec2() + nearest + normal * clearance)
        }
    };
    let mut walkers = Vec::with_capacity(residents.len());
    let mut bodies = Vec::with_capacity(residents.len());
    for (id, resident) in residents.iter() {
        let (center, radius, heading, tunnel_distance) = match resident {
            Resident::Worker(worker) => {
                let texture = texture.expect("workers are added only when their texture is loaded");
                let (size, _) = tunnel_appearance(worker.tunnel_distance);
                let bounds =
                    worker.sprite_bounds(project(map, worker.ground), unit.x * size, texture);
                (
                    bounds.center(),
                    bounds.width() * 0.25 * worker.visibility / size.sqrt(),
                    worker.heading,
                    worker.tunnel_distance,
                )
            }
            Resident::Brood(brood, _) => {
                let (center, radius) = brood.footprint(map);
                (center, radius, brood.heading(), brood.tunnel_distance())
            }
        };
        let relative = (center - map.rect.min) / unit.x;
        let anchor = WorldVec::new(relative.x, -relative.y);
        let radius = radius / unit.x;
        walkers.push(Walker::new(*id, anchor, radius));
        // Other ants yield to the one holding a leaf against the queen's jaws.
        let mobility = match resident {
            Resident::Worker(worker) if let Motion::Feed(reach) = worker.motion => 1. - reach,
            // Smaller travelers step around the siege brood on narrow ramps.
            Resident::Brood(brood, _) if brood.heavy() => 0.45,
            _ => 1.,
        };
        bodies.push(Body {
            anchor,
            center: anchor,
            radius: radius * 0.74,
            heading,
            tunnel_distance,
            mobility,
        });
    }
    ctx.data_mut(|data| {
        let traffic = data.get_temp_mut_or_default::<Traffic>(Id::new("hive-traffic"));
        let layout = (stage, map.rect.size());
        if traffic.layout.replace(layout) != Some(layout) {
            traffic.crowd = Crowd::default();
        }
        traffic.crowd.advance(time, &mut walkers, |center, offset| {
            clear_nest(center + offset, 34.) - center
        });
    });
    for (walker, body) in walkers.iter().zip(&mut bodies) {
        // Allow passing sideways, but shed any delay before the fade so the
        // feet keep advancing with the change in scale.
        let mut offset = to_map(walker.offset());
        let freedom = smoothstep(body.tunnel_distance / TUNNEL_SHRINK - 0.5);
        offset -= body.heading * offset.dot(body.heading) * (1. - freedom);
        let shelf = rear_shelf(to_map(body.anchor).to_pos2());
        offset.y += (offset.y.clamp(-7., 7.) - offset.y) * shelf;
        let opacity = tunnel_appearance(body.tunnel_distance).1;
        body.radius *= opacity;
        body.center = clear_nest(
            body.anchor + to_world(offset) * opacity * body.mobility,
            body.nest_clearance(),
        );
    }
    // Keep the nest clear on each pass. A large shell pushed back from
    // the eggs can otherwise settle on top of a passing worker.
    for _ in 0..10 {
        let moved = separate(&mut bodies);
        for body in &mut bodies {
            body.center = clear_nest(body.center, body.nest_clearance());
        }
        if !moved {
            break;
        }
    }
    for (((id, resident), walker), body) in residents.iter_mut().zip(walkers).zip(bodies) {
        let offset = to_map(body.center - body.anchor);
        let direction = walker
            .direction()
            .filter(|_| body.tunnel_distance > TUNNEL_SHRINK)
            .map(|v| to_map(v).normalized());
        match resident {
            Resident::Worker(worker) => {
                worker.ground += offset;
                if matches!(
                    id,
                    ResidentId::Traveler(_)
                        | ResidentId::Newborn(_)
                        | ResidentId::Courier(_)
                        | ResidentId::Forager(_)
                ) && matches!(worker.motion, Motion::Walk(_))
                    && let Some(direction) = direction
                    && direction.dot(worker.heading) > 0.5
                {
                    worker.heading = direction;
                }
            }
            Resident::Brood(brood, _) => brood.steer(offset, direction),
        }
    }
}

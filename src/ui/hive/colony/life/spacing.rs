use bevy::math::Vec2 as WorldVec;
use bevy_egui::egui::{Context, Id, Vec2, load::SizedTexture, vec2};

use super::{
    Map, Motion, Resident, ResidentId, Stage, TUNNEL_SHRINK, project, scale, smoothstep,
    tunnel_scale,
};
use crate::{
    combat::EnemySize,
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
    size_class: EnemySize,
    heading: Vec2,
    tunnel_distance: f32,
    rock_edges: Vec<(WorldVec, f32)>,
    mobility: f32,
    contact_mobility: f32,
}

impl Body {
    fn nest_clearance(&self) -> f32 {
        // The large shells overhang the footprint used for passing other legs.
        (self.radius * 1.5 + 10.).max(34.)
    }

    fn keep_on_trail(&mut self) {
        // Slide along the face. Two insects meeting on the narrow trail
        // can still step ahead or hang back to let each other past.
        for &(normal, clearance) in &self.rock_edges {
            let inward = -(self.center - self.anchor).dot(normal);
            if inward > clearance {
                self.center += normal * (inward - clearance);
            }
        }
    }
}

pub(super) fn bodies_collide(a: EnemySize, b: EnemySize) -> bool {
    // Smaller residents can walk beneath brood at least two size classes larger.
    // Use their species sizes so entering a tunnel never changes the rule.
    (a as u8).abs_diff(b as u8) < 2
}

// Steering anticipates passes on the open floor. After narrowing the lanes
// at a ledge or entrance, resolve any remaining body contact locally.
fn separate(bodies: &mut [Body]) -> f32 {
    let mut largest_push: f32 = 0.;
    for i in 0..bodies.len() {
        let (before, rest) = bodies.split_at_mut(i);
        let a = &mut rest[0];
        for b in before {
            if !bodies_collide(a.size_class, b.size_class) {
                continue;
            }
            let delta = a.center - b.center;
            let gap = a.radius + b.radius;
            if a.radius > 0. && b.radius > 0. && delta.length_squared() < gap * gap {
                let push = (delta.normalize_or(WorldVec::Y) * gap - delta)
                    / (a.contact_mobility + b.contact_mobility).max(1.);
                a.center += push * a.contact_mobility;
                b.center -= push * b.contact_mobility;
                largest_push = largest_push.max(push.length_squared());
            }
        }
    }
    largest_push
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
    // the tunnel so two travelers can split lanes as they grow into view.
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
                let size = tunnel_scale(worker.tunnel_distance);
                let bounds =
                    worker.sprite_bounds(project(map, worker.ground), unit.x * size, texture);
                (
                    bounds.center(),
                    worker.width() * unit.x * 0.25 * worker.visibility * size.sqrt(),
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
        // Measure clearance at the feet, not the elevated sprite center.
        // Limit movement in projected units even on very wide screens.
        let feet = match resident {
            Resident::Worker(worker) => worker.ground,
            Resident::Brood(brood, _) => brood.ground(),
        };
        let rock_edges = stage
            .floor()
            .rock_boundaries(feet)
            .filter(|&(_, gap)| gap < 120.)
            .map(|(outward, gap)| {
                let normal = WorldVec::new(outward.x, -outward.y * unit.x / unit.y);
                let limit = (gap - radius.min(5.)).max(0.) / normal.length();
                (normal.normalize_or_zero(), limit)
            })
            .collect();
        walkers.push(Walker::new(*id, anchor, radius));
        // Other ants yield to the one feeding at the queen's jaws.
        let (mobility, contact_mobility) = match resident {
            Resident::Worker(worker) if let Motion::Feed(reach) = worker.motion => {
                (1. - reach, 1. - reach)
            }
            // Siege brood give less ground to similarly sized travelers.
            Resident::Brood(brood, _) if brood.heavy() => {
                // There is no passing lane for a shell on the west ramp.
                // Ease into single file before the bank starts to narrow.
                let steering = 0.45 * smoothstep((brood.ground().x - 395.) / 90.);
                // Still make a small sidestep for a feeding worker whose
                // mouth must stay in contact with the queen.
                (steering, steering.max(0.08))
            }
            _ => (1., 1.),
        };
        bodies.push(Body {
            anchor,
            center: anchor,
            radius: radius * 0.74,
            size_class: resident.size_class(),
            heading,
            tunnel_distance,
            rock_edges,
            mobility,
            contact_mobility,
        });
    }
    ctx.data_mut(|data| {
        let traffic = data.get_temp_mut_or_default::<Traffic>(Id::new("hive-traffic"));
        let layout = (stage, map.rect.size());
        if traffic.layout.replace(layout) != Some(layout) {
            traffic.crowd = Crowd::default();
        }
        traffic.crowd.advance_with_filter(
            time,
            &mut walkers,
            |i, j| {
                bodies[i].radius > 0.
                    && bodies[j].radius > 0.
                    && bodies_collide(bodies[i].size_class, bodies[j].size_class)
            },
            |center, offset| clear_nest(center + offset, 34.) - center,
        );
    });
    for (walker, body) in walkers.iter().zip(&mut bodies) {
        // Allow passing sideways, but shed any delay inside the tunnel so the
        // feet keep advancing with the change in scale.
        // A wide body can accumulate a large steering offset in single file.
        // Bound its side step before restoring mobility at the junction.
        let mut offset = to_map(walker.offset().clamp_length_max(72.));
        let freedom = smoothstep(body.tunnel_distance / TUNNEL_SHRINK - 0.5);
        offset -= body.heading * offset.dot(body.heading) * (1. - freedom);
        let shelf = rear_shelf(to_map(body.anchor).to_pos2());
        offset.y += (offset.y.clamp(-7., 7.) - offset.y) * shelf;
        let size = tunnel_scale(body.tunnel_distance);
        body.radius *= size.sqrt();
        body.center = clear_nest(
            body.anchor + to_world(offset) * size * body.mobility,
            body.nest_clearance(),
        );
        body.keep_on_trail();
    }
    // Local contact resolution can push a resident back onto a rock or egg
    // even when its original steering offset was safe.
    // At a bottleneck, making room can involve a whole line of walkers.
    // Spend extra passes only while there is still significant contact.
    for pass in 0..96 {
        let push_sq = separate(&mut bodies);
        for body in &mut bodies {
            body.center = clear_nest(body.center, body.nest_clearance());
            body.keep_on_trail();
        }
        if push_sq <= 0.1 * 0.1 || (pass >= 9 && push_sq <= 1.) {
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
                        | ResidentId::Forager(..)
                ) && matches!(worker.motion, Motion::Walk(_))
                    && let Some(direction) = direction
                    && direction.dot(worker.heading) > 0.5
                {
                    worker.heading = direction;
                }
            }
            Resident::Brood(brood, _) => {
                let direction = direction.filter(|_| body.mobility > 0.3);
                brood.steer(offset, direction);
            }
        }
    }
}

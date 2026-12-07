use bevy::prelude::*;

use super::{MOAT_INNER, MOAT_OUTER};

// The original clearing is blended over the wider terrain. Its baked-in
// woodland, wrecks and old fence are left outside the four approach lanes.
pub(crate) const CLEARING_HALF: f32 = 800.;
pub(crate) const CLEARING_CENTER: Vec2 = Vec2::new(0., -40.);

#[derive(Clone, Copy)]
pub(crate) enum PropKind {
    Spruce,
    Pine,
    Boulder,
    Brush,
}

pub(crate) struct Prop {
    pub kind: PropKind,
    pub pos: Vec2,
    pub width: f32,
    pub radius: f32,
    pub angle: f32,
}

impl Prop {
    const fn new(kind: PropKind, x: f32, y: f32, width: f32, radius: f32, angle: f32) -> Self {
        Self {
            kind,
            pos: Vec2::new(x, y),
            width,
            radius,
            angle,
        }
    }

    fn overlaps(&self, pos: Vec2, clearance: f32) -> bool {
        self.radius > 0. && self.pos.distance_squared(pos) < (self.radius + clearance).powi(2)
    }
}

use PropKind::{Boulder, Brush, Pine, Spruce};

// Keep solid scenery out of the fence, the ground spawn sites, and the
// fort's interior. Only a few objects sit on the shoulders of the access roads.
static PROPS: [Prop; 36] = [
    Prop::new(Spruce, -379., 243., 94., 22., -0.07),
    Prop::new(Pine, -455., 289., 69., 18., 0.07),
    Prop::new(Boulder, -382., 164., 45., 20., 0.27),
    Prop::new(Pine, -234., 389., 76., 24., -0.08),
    Prop::new(Spruce, -319., 453., 106., 26., 0.12),
    Prop::new(Pine, 124., 583., 77., 24., 0.10),
    Prop::new(Spruce, 368., 253., 108., 26., 0.07),
    Prop::new(Pine, 449., 318., 72., 19., -0.15),
    Prop::new(Boulder, 403., 171., 54., 24., -0.71),
    Prop::new(Pine, 238., 379., 76., 20., -0.08),
    Prop::new(Spruce, 410., -227., 96., 23., -0.12),
    Prop::new(Pine, 482., -290., 74., 20., 0.10),
    Prop::new(Spruce, 302., -419., 113., 27., 0.08),
    Prop::new(Boulder, 218., -390., 52., 23., 0.21),
    Prop::new(Pine, 608., -125., 79., 24., -0.07),
    Prop::new(Spruce, -374., -263., 102., 25., 0.05),
    Prop::new(Pine, -457., -325., 74., 21., -0.13),
    Prop::new(Boulder, -396., -183., 57., 25., -0.45),
    Prop::new(Pine, -239., -409., 78., 22., 0.10),
    Prop::new(Boulder, -117., -551., 59., 26., 0.51),
    Prop::new(Boulder, -614., -109., 63., 28., -0.32),
    Prop::new(Brush, -349., 180., 51., 0., 0.45),
    Prop::new(Brush, -394., 218., 66., 0., -0.28),
    Prop::new(Brush, -421., 301., 69., 0., 0.93),
    Prop::new(Brush, -261., 344., 48., 0., -0.25),
    Prop::new(Brush, -331., 415., 65., 0., 2.75),
    Prop::new(Brush, 114., 560., 64., 0., 0.31),
    Prop::new(Brush, 366., 220., 78., 0., -0.32),
    Prop::new(Brush, 432., 290., 71., 0., 0.15),
    Prop::new(Brush, 206., 359., 56., 0., 1.15),
    Prop::new(Brush, 401., -250., 71., 0., 0.28),
    Prop::new(Brush, 344., -402., 74., 0., -0.67),
    Prop::new(Brush, 211., -366., 48., 0., 0.83),
    Prop::new(Brush, -364., -278., 71., 0., 0.23),
    Prop::new(Brush, -422., -315., 65., 0., 2.89),
    Prop::new(Brush, -216., -393., 57., 0., -1.32),
];

pub(crate) fn props(hidden: u64) -> impl Iterator<Item = (usize, &'static Prop)> {
    PROPS
        .iter()
        .enumerate()
        .filter(move |(index, _)| hidden & (1 << index) == 0)
}

pub(super) fn overlaps(hidden: u64, pos: Vec2, clearance: f32) -> bool {
    props(hidden).any(|(_, prop)| prop.overlaps(pos, clearance))
}

pub(super) fn hide_at(hidden: u64, pos: Vec2, clearance: f32) -> u64 {
    props(hidden)
        .filter(|(_, prop)| prop.overlaps(pos, clearance))
        .fold(hidden, |mask, (index, _)| mask | (1 << index))
}

pub(super) fn clear_moat(hidden: u64) -> u64 {
    props(hidden)
        .filter(|(_, prop)| {
            let edge = prop.pos.abs().max_element();
            let clearance = prop.radius.max(9.);
            edge + clearance > MOAT_INNER && edge - clearance < MOAT_OUTER
        })
        .fold(hidden, |mask, (index, _)| mask | (1 << index))
}

fn first_hit(
    hidden: u64,
    origin: Vec2,
    direction: Vec2,
    reach: f32,
    clearance: f32,
) -> Option<(f32, &'static Prop)> {
    props(hidden)
        .filter(|(_, prop)| prop.radius > 0.)
        .filter_map(|(_, prop)| {
            let offset = prop.pos - origin;
            let along = offset.dot(direction);
            let across = offset.perp_dot(direction);
            let radius = prop.radius + clearance;
            if along <= 0. || across.abs() >= radius {
                return None;
            }
            let entry = (along - (radius * radius - across * across).sqrt()).max(0.);
            (entry < reach).then_some((entry, prop))
        })
        .min_by(|(a, _), (b, _)| a.total_cmp(b))
}

pub(super) fn walk_step(
    hidden: u64,
    origin: Vec2,
    target: Vec2,
    budget: f32,
    clearance: f32,
) -> Vec2 {
    // A save from before scenery was added can start inside a new footprint.
    // Step out on the nearest side before resuming the route.
    if let Some((_, prop)) = props(hidden).find(|(_, prop)| prop.overlaps(origin, clearance)) {
        let outward = (origin - prop.pos).try_normalize().unwrap_or(Vec2::X);
        return outward * budget;
    }

    let delta = target - origin;
    let distance = delta.length();
    let mut direction = delta.normalize_or_zero();
    let mut step = budget.min(distance);
    if let Some((_, prop)) = first_hit(
        hidden,
        origin,
        direction,
        (budget + 42.).min(distance),
        clearance + 3.,
    ) {
        let center = prop.pos - origin;
        // Take the tangent on the same side as the direct route, with a little
        // extra room to keep the feet clear while the sprite turns.
        let side = center.perp_dot(direction).signum();
        let tangent = ((prop.radius + clearance + 5.) / center.length())
            .min(1.)
            .asin();
        direction = center
            .normalize()
            .rotate(Vec2::from_angle(side * (tangent + 0.03)));
        if let Some((entry, _)) = first_hit(hidden, origin, direction, step, clearance) {
            step = (entry - 0.01).max(0.);
        }
    }
    direction * step
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battle::{FIELD, Kind, WALL_SIDES};

    #[test]
    fn enemies_detour_around_the_roadside_props_and_keep_advancing() {
        let mut detoured = 0;
        for side in WALL_SIDES {
            let tangent = side.perp();
            for lane in [-112., -100., 0., 100., 112.] {
                for kind in [Kind::Walker, Kind::Ravager, Kind::Ogre] {
                    let spec = kind.spec();
                    let clearance = spec.size * 1.16 * 0.21;
                    let mut pos = side * FIELD + tangent * lane;
                    for _ in 0..1100 {
                        let forward = pos.dot(side) - 440.;
                        if forward <= 0.1 {
                            break;
                        }
                        let target = pos - side * forward;
                        let step = walk_step(0, pos, target, spec.speed * 0.016, clearance);
                        assert!(step.length_squared() > 0.);
                        for (_, prop) in props(0).filter(|(_, prop)| prop.radius > 0.) {
                            let along = (prop.pos - pos).dot(step) / step.length_squared();
                            let closest = pos + step * along.clamp(0., 1.);
                            assert!(!prop.overlaps(closest, clearance));
                        }
                        pos += step;
                    }
                    assert!(pos.dot(side) < 440.1);
                    detoured += usize::from((pos.dot(tangent) - lane).abs() > 1.);
                }
            }
        }
        assert!(detoured >= 12);
    }

    #[test]
    fn a_legacy_trap_keeps_its_ground_clear() {
        let pos = Vec2::new(124., 583.);
        assert!(overlaps(0, pos, 24.));
        assert!(!overlaps(hide_at(0, pos, 24.), pos, 24.));
    }
}

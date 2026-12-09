use bevy::prelude::*;

use super::{FORT_SCALE, MOAT_INNER, MOAT_OUTER};

mod navigation;
pub(super) use navigation::Navigation;

// The original clearing is blended over the wider terrain.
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
            pos: Vec2::new(x * FORT_SCALE, y * FORT_SCALE),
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

// Ground footprints for the old fence, wrecks, and trees painted into the clearing.
// The fence corners use overlapping circles to cover the continuous rails.
const CLEARING_OBSTACLES: &[(f32, f32, f32)] = &[
    (-715., 363., 53.),
    (-656., 409., 48.),
    (-615., 470., 48.),
    (-555., 515., 49.),
    (-504., 552., 44.),
    (-447., 588., 57.),
    (-366., 619., 53.),
    (-681., 613., 101.),
    (-530., 679., 77.),
    (292., 589., 46.),
    (365., 623., 52.),
    (439., 576., 54.),
    (510., 534., 47.),
    (572., 476., 53.),
    (627., 412., 47.),
    (672., 342., 49.),
    (647., 555., 89.),
    (562., 637., 86.),
    (-715., -364., 54.),
    (-672., -438., 52.),
    (-643., -503., 56.),
    (-588., -559., 53.),
    (-519., -594., 43.),
    (-464., -629., 74.),
    (-592., -655., 70.),
    (-702., -629., 83.),
    (-318., -674., 45.),
    (679., -304., 58.),
    (654., -402., 52.),
    (621., -474., 49.),
    (651., -541., 52.),
    (655., -630., 76.),
    (496., -660., 77.),
    (360., -723., 61.),
];

fn footprints(hidden: u64) -> impl Iterator<Item = (Vec2, f32)> {
    props(hidden)
        .filter(|(_, prop)| prop.radius > 0.)
        .map(|(_, prop)| (prop.pos, prop.radius))
        .chain(
            CLEARING_OBSTACLES
                .iter()
                .map(|&(x, y, radius)| (Vec2::new(x, y), radius)),
        )
}

pub(crate) fn overlaps(hidden: u64, pos: Vec2, clearance: f32) -> bool {
    footprints(hidden)
        .any(|(center, radius)| pos.distance_squared(center) < (radius + clearance).powi(2))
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
) -> Option<(f32, Vec2, f32)> {
    footprints(hidden)
        .filter_map(|(center, radius)| {
            let offset = center - origin;
            let along = offset.dot(direction);
            let across = offset.perp_dot(direction);
            let radius = radius + clearance;
            if along <= 0. || along - radius >= reach || across.abs() >= radius {
                return None;
            }
            let entry = (along - (radius * radius - across * across).sqrt()).max(0.);
            (entry < reach).then_some((entry, offset, radius))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
}

pub(super) fn walk_step(
    hidden: u64,
    origin: Vec2,
    target: Vec2,
    budget: f32,
    clearance: f32,
) -> Vec2 {
    // Older saves can have enemies standing inside footprints added later.
    if let Some((center, _)) = footprints(hidden)
        .find(|&(center, radius)| origin.distance_squared(center) < (radius + clearance).powi(2))
    {
        let outward = (origin - center).try_normalize().unwrap_or(Vec2::X);
        return outward * budget;
    }

    let delta = target - origin;
    let distance = delta.length();
    let step = budget.min(distance);
    if step <= 0. {
        return Vec2::ZERO;
    }
    let direction = delta / distance;
    let lookahead = (budget + 42.).min(distance);
    let Some((_, center, radius)) = first_hit(hidden, origin, direction, lookahead, clearance + 3.)
    else {
        return direction * step;
    };

    let side = center.perp_dot(direction).signum();
    let tangent = (radius / center.length()).min(1.).asin() + 0.04;
    let toward_center = center.normalize();
    // Try the closer tangent first and check it against every obstacle in the step.
    for sign in [side, -side] {
        let detour = toward_center.rotate(Vec2::from_angle(sign * tangent));
        if first_hit(hidden, origin, detour, step, clearance).is_none() {
            return detour * step;
        }
    }

    let (entry, _, _) =
        first_hit(hidden, origin, direction, step, clearance).unwrap_or((step, Vec2::ZERO, 0.));
    direction * (entry - 0.02).max(0.)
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
        let pos = Vec2::new(124., 583.) * FORT_SCALE;
        assert!(overlaps(0, pos, 24.));
        assert!(!overlaps(hide_at(0, pos, 24.), pos, 24.));
    }
}

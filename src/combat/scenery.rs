use std::sync::LazyLock;

use bevy::prelude::*;

use super::{FORT_SCALE, MOAT_INNER, MOAT_OUTER};

pub(crate) const CLEARING_HALF: f32 = 800.;
pub(crate) const CLEARING_CENTER: Vec2 = Vec2::new(0., -40.);
pub(crate) const CLEARING_ART_SCALE: f32 = 1.10;
pub(crate) const CLEARING_TEXTURE_SIZE: f32 = 1254.;
pub(crate) const CLEARING_FIELD_WIDTH: f32 = 2. * CLEARING_HALF * CLEARING_ART_SCALE;
pub(crate) const CLEARING_GAP: f32 = 240.;
const CLEARING_START: f32 = 440.;
const CLEARING_FULL: f32 = 590.;
const CLEARING_RELEASE: f32 = 1450.;
const CLEARING_END: f32 = 3650.;
pub(crate) const CLEARING_REMAP: Vec4 = Vec4::new(
    CLEARING_START,
    CLEARING_FULL + CLEARING_GAP,
    CLEARING_RELEASE + CLEARING_GAP,
    CLEARING_END,
);

pub(crate) const fn clearing_distance(pos: Vec2) -> f32 {
    let (x, y) = (pos.x.abs(), pos.y.abs());
    let (near, far) = (x.min(y), x.max(y));
    let fraction = near / far.max(1.);
    far + 0.19 * near * fraction * fraction
}

// Spread the old woodland away from the moat and return to the original scale
// before reaching the edge of the map. The shader uses the inverse transform.
pub(crate) const fn widen_clearing(pos: Vec2) -> Vec2 {
    let distance = clearing_distance(pos);
    let push = CLEARING_GAP
        * (((distance - CLEARING_START) / (CLEARING_FULL - CLEARING_START)).clamp(0., 1.)
            - ((distance - CLEARING_RELEASE) / (CLEARING_END - CLEARING_RELEASE)).clamp(0., 1.));
    let scale = 1. + push / distance.max(1.);
    Vec2::new(pos.x * scale, pos.y * scale)
}

fn clearing_art_position(pos: Vec2) -> Vec2 {
    let distance = clearing_distance(pos);
    let remap = CLEARING_REMAP;
    let push = CLEARING_GAP
        * (((distance - remap.x) / (remap.y - remap.x)).clamp(0., 1.)
            - ((distance - remap.z) / (remap.w - remap.z)).clamp(0., 1.));
    pos * (1. - push / distance.max(1.))
}

// Trace the inner edge of the sand in clearing.png, with short extensions at
// the four open roads. The surrounding wrecks, tree line and old fence are
// painted into the map, so individual collision footprints cannot cover them.
const HATCH_BOUNDARY_PIXELS: &[Vec2] = &[
    Vec2::new(145., 570.),
    Vec2::new(148., 455.),
    Vec2::new(158., 370.),
    Vec2::new(182., 299.),
    Vec2::new(225., 245.),
    Vec2::new(275., 200.),
    Vec2::new(408., 185.),
    Vec2::new(460., 120.),
    Vec2::new(580., 112.),
    Vec2::new(596., 45.),
    Vec2::new(650., 45.),
    Vec2::new(670., 112.),
    Vec2::new(790., 120.),
    Vec2::new(814., 175.),
    Vec2::new(925., 185.),
    Vec2::new(990., 225.),
    Vec2::new(1040., 280.),
    Vec2::new(1070., 365.),
    Vec2::new(1075., 520.),
    Vec2::new(1112., 572.),
    Vec2::new(1180., 588.),
    Vec2::new(1192., 600.),
    Vec2::new(1192., 633.),
    Vec2::new(1125., 647.),
    Vec2::new(1090., 680.),
    Vec2::new(1083., 747.),
    Vec2::new(1055., 830.),
    Vec2::new(1005., 905.),
    Vec2::new(955., 965.),
    Vec2::new(895., 1010.),
    Vec2::new(800., 1056.),
    Vec2::new(680., 1080.),
    Vec2::new(660., 1160.),
    Vec2::new(600., 1160.),
    Vec2::new(585., 1080.),
    Vec2::new(460., 1080.),
    Vec2::new(355., 1058.),
    Vec2::new(268., 1010.),
    Vec2::new(200., 952.),
    Vec2::new(155., 880.),
    Vec2::new(126., 790.),
    Vec2::new(113., 680.),
    Vec2::new(115., 651.),
    Vec2::new(50., 639.),
    Vec2::new(50., 594.),
];

pub(super) fn hatch_terrain_clear(pos: Vec2, clearance: f32) -> bool {
    // Work in the same unwidened texture space as the terrain shader. Allow
    // room for the visible opening as well as the brood's center.
    let scale = CLEARING_TEXTURE_SIZE / CLEARING_FIELD_WIDTH;
    let point = (clearing_art_position(pos) - CLEARING_CENTER) * Vec2::new(1., -1.) * scale
        + Vec2::splat(CLEARING_TEXTURE_SIZE * 0.5);
    let clearance_squared = (clearance * scale).powi(2);
    let mut inside = false;
    let mut start = *HATCH_BOUNDARY_PIXELS.last().unwrap();
    for &end in HATCH_BOUNDARY_PIXELS {
        let edge = end - start;
        let offset = point - start;
        let along = (offset.dot(edge) / edge.length_squared()).clamp(0., 1.);
        if (offset - edge * along).length_squared() <= clearance_squared {
            return false;
        }
        if (start.y > point.y) != (end.y > point.y)
            && point.x < start.x + edge.x * (offset.y / edge.y)
        {
            inside = !inside;
        }
        start = end;
    }
    inside
}

#[derive(Clone, Copy)]
pub(crate) enum PropKind {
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
        let pos = Vec2::new(x * FORT_SCALE, y * FORT_SCALE);
        let pos = if pos.x.abs().max(pos.y.abs()) > MOAT_OUTER + 16. {
            widen_clearing(pos)
        } else {
            pos
        };
        Self {
            kind,
            pos,
            width,
            radius,
            angle,
        }
    }

    fn overlaps(&self, pos: Vec2, clearance: f32) -> bool {
        self.radius > 0. && self.pos.distance_squared(pos) < (self.radius + clearance).powi(2)
    }
}

use PropKind::{Boulder, Brush};

// The clearing has been stripped of standing trees. Retain the original prop
// indices so saved scenery masks still refer to the same rocks and brush.
static PROPS: [(usize, Prop); 21] = [
    (2, Prop::new(Boulder, -382., 164., 45., 20., 0.27)),
    (8, Prop::new(Boulder, 403., 171., 54., 24., -0.71)),
    (13, Prop::new(Boulder, 218., -390., 52., 23., 0.21)),
    (17, Prop::new(Boulder, -396., -183., 57., 25., -0.45)),
    (19, Prop::new(Boulder, -117., -551., 59., 26., 0.51)),
    (20, Prop::new(Boulder, -614., -109., 63., 28., -0.32)),
    (21, Prop::new(Brush, -349., 180., 51., 0., 0.45)),
    (22, Prop::new(Brush, -394., 218., 66., 0., -0.28)),
    (23, Prop::new(Brush, -421., 301., 69., 0., 0.93)),
    (24, Prop::new(Brush, -261., 344., 48., 0., -0.25)),
    (25, Prop::new(Brush, -331., 415., 65., 0., 2.75)),
    (26, Prop::new(Brush, 114., 560., 64., 0., 0.31)),
    (27, Prop::new(Brush, 366., 220., 78., 0., -0.32)),
    (28, Prop::new(Brush, 432., 290., 71., 0., 0.15)),
    (29, Prop::new(Brush, 206., 359., 56., 0., 1.15)),
    (30, Prop::new(Brush, 401., -250., 71., 0., 0.28)),
    (31, Prop::new(Brush, 344., -402., 74., 0., -0.67)),
    (32, Prop::new(Brush, 211., -366., 48., 0., 0.83)),
    (33, Prop::new(Brush, -364., -278., 71., 0., 0.23)),
    (34, Prop::new(Brush, -422., -315., 65., 0., 2.89)),
    (35, Prop::new(Brush, -216., -393., 57., 0., -1.32)),
];

pub(crate) fn props(hidden: u64) -> impl Iterator<Item = (usize, &'static Prop)> {
    PROPS
        .iter()
        .filter_map(move |(index, prop)| (hidden & (1 << index) == 0).then_some((*index, prop)))
}

// Ground footprints for the old fence, wrecks, and trees painted into the clearing.
// The fence corners use overlapping circles to cover the continuous rails.
const CLEARING_OBSTACLES: &[(f32, f32, f32)] = &[
    (-716., 110., 40.),
    (-691., 146., 38.),
    (690., 174., 38.),
    (714., 205., 39.),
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

static CLEARING_FOOTPRINTS: LazyLock<Vec<(Vec2, f32)>> = LazyLock::new(|| {
    CLEARING_OBSTACLES
        .iter()
        .map(|&(x, y, radius)| {
            let original =
                CLEARING_CENTER + (Vec2::new(x, y) - CLEARING_CENTER) * CLEARING_ART_SCALE;
            let center = widen_clearing(original);
            let width_scale = center.length() / original.length();
            (center, radius * CLEARING_ART_SCALE * width_scale)
        })
        .collect()
});

pub(super) fn footprints(hidden: u64) -> impl Iterator<Item = (Vec2, f32)> {
    props(hidden)
        .filter(|(_, prop)| prop.radius > 0.)
        .map(|(_, prop)| (prop.pos, prop.radius))
        .chain(CLEARING_FOOTPRINTS.iter().copied())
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

pub(super) fn first_hit(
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
    use crate::combat::{FIELD, Kind, WALL_SIDES};

    #[test]
    fn hatches_stay_inside_the_painted_fence_or_close_on_an_open_road() {
        let world_at_pixel = |x, y| {
            let local = (Vec2::new(x, y) / CLEARING_TEXTURE_SIZE - 0.5)
                * Vec2::new(CLEARING_FIELD_WIDTH, -CLEARING_FIELD_WIDTH);
            widen_clearing(CLEARING_CENTER + local)
        };
        for (x, y) in [
            (295., 280.),
            (950., 300.),
            (285., 915.),
            (945., 895.),
            (625., 58.),
            (85., 617.),
            (1160., 615.),
            (628., 1143.),
        ] {
            assert!(hatch_terrain_clear(world_at_pixel(x, y), 12.), "{x}, {y}");
        }
        for (x, y) in [
            (240., 1140.),
            (430., 1150.),
            (850., 1120.),
            (1140., 1040.),
            (625., 1220.),
            (625., 15.),
            (15., 617.),
            (1235., 615.),
        ] {
            assert!(!hatch_terrain_clear(world_at_pixel(x, y), 12.), "{x}, {y}");
        }
        assert!(!hatch_terrain_clear(world_at_pixel(625., 58.), 50.));
    }

    #[test]
    fn enemies_detour_around_the_roadside_props_and_keep_advancing() {
        let mut detoured = 0;
        for side in WALL_SIDES {
            let tangent = side.perp();
            for artwork_lane in [-112., -100., 0., 100., 112.] {
                let lane = widen_clearing(side * 690. + tangent * artwork_lane).dot(tangent);
                for kind in [Kind::WoodAnt, Kind::RedScorpion, Kind::RhinoBeetle] {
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
        assert!(detoured > 0);
    }

    #[test]
    fn a_legacy_trap_keeps_its_ground_clear() {
        let pos = widen_clearing(Vec2::new(-117., -551.) * FORT_SCALE);
        assert!(overlaps(0, pos, 24.));
        let hidden = hide_at(0, pos, 24.);
        assert_eq!(hidden, 1 << 19);
        assert!(!overlaps(hidden, pos, 24.));
    }

    #[test]
    fn enlarged_clearing_aligns_art_and_obstacles() {
        for bearing in [Vec2::X, Vec2::NEG_Y, Vec2::new(0.8, 0.6)] {
            for distance in [300., 640., 800., 1600., 2600., 3800.] {
                let original = bearing * distance;
                let world = widen_clearing(original);
                assert!(clearing_art_position(world).abs_diff_eq(original, 0.001));
            }
        }
        assert_eq!(widen_clearing(Vec2::X * 400.), Vec2::X * 400.);
        assert_eq!(PROPS[0].1.pos, Vec2::new(-382., 164.) * FORT_SCALE);
        assert_eq!(widen_clearing(Vec2::X * 600.).x, 600. + CLEARING_GAP);
        assert_eq!(widen_clearing(Vec2::X * 800.).x, 800. + CLEARING_GAP);
    }
}

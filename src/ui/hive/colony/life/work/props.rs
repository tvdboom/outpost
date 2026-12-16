use bevy_egui::egui::{
    Color32, Mesh, Painter, Pos2, Rect, Shape, Vec2, lerp, load::SizedTexture, pos2, vec2,
};

use super::{EGG_SIZE, Map, Stage, layout, paint_egg, project, scale, shadow, smoothstep};
use crate::hive::animation::{WORKER_WALK_FRAMES, worker_pose};

pub(in super::super) enum Cargo {
    Egg { spot: Pos2, grip: f32 },
    Leaf { lift: f32, portion: f32 },
}

// Mandibles in the worker atlas, relative to the feet in units of sprite
// width. Follow the actual frame's two walking beats or single tending reach.
fn mandibles(row: u8, phase: f32) -> Vec2 {
    let jaw = match row % 3 {
        1 => vec2(122., 91.),
        2 => vec2(125., 65.),
        _ => vec2(129., 90.),
    };
    let (reach, bob) = worker_pose(phase, row >= 3);
    let motion = vec2(3.8 * reach, bob + 4.2 * reach);
    (jaw + motion - vec2(72., 128. * 0.76)) / 144.
}

const LEAF_SCALE: f32 = 0.016;
const RAISED: Vec2 = vec2(8., -18.);

pub(super) fn feeding_reach(portion: f32) -> Vec2 {
    mandibles(5, 0.5) + RAISED * (LEAF_SCALE * portion)
}

impl Cargo {
    pub(super) const HELD_EGG: Self = Self::Egg {
        spot: Pos2::ZERO,
        grip: 1.,
    };

    pub(in super::super) fn paint(
        &self,
        painter: &Painter,
        map: &Map,
        egg: Option<SizedTexture>,
        (bounds, row, phase, facing): (Rect, u8, f32, f32),
        tunnel_scale: f32,
        opacity: f32,
    ) {
        let (spot, grip) = match *self {
            Self::Leaf { lift, portion } => {
                let frames = WORKER_WALK_FRAMES as f32;
                let frame = (phase.rem_euclid(1.) * frames).floor() / frames;
                let feet = bounds.center_top() + vec2(0., bounds.height() * 0.76);
                let stem = feet + mandibles(row, frame) * vec2(facing, 1.) * bounds.width();
                let sway = if row < 3 {
                    1.6 * (phase * std::f32::consts::TAU).sin()
                } else {
                    0.
                };
                let mut tip = lerp(vec2(19., -3.)..=RAISED, lift);
                tip.x = (tip.x + sway) * facing;
                let unit = Vec2::splat(bounds.width() * LEAF_SCALE * portion);
                leaf(painter, stem, tip, unit, opacity);
                return;
            }
            Self::Egg { spot, grip } => (spot, grip),
        };
        let (reach, lip) = match row % 3 {
            1 => (0.39, 0.74),
            2 => (0.43, 0.54),
            _ => (0.43, 0.64),
        };
        let pitch = (phase * std::f32::consts::TAU).cos();
        let mouth = bounds.center_top() + bounds.size() * vec2(facing * reach, lip + pitch * 0.023);
        let unit = scale(map) * tunnel_scale;
        let ground = project(map, spot);
        let center = ground.lerp(mouth - vec2(0., 4.) * unit, grip)
            - vec2(0., 4. * (std::f32::consts::PI * grip).sin()) * unit;
        if grip < 1. {
            shadow(
                painter,
                ground + vec2(0., 7.) * unit,
                vec2(9., 4.) * unit,
                0.53 * opacity * (1. - grip),
            );
        }
        if let Some(egg) = egg {
            paint_egg(
                painter,
                egg,
                center,
                EGG_SIZE * unit,
                facing * pitch * 0.15 * grip,
                opacity,
            );
        }
    }
}

pub(in super::super) fn biomass_patch(painter: &Painter, map: &Map, stage: Stage, opacity: f32) {
    let at = project(map, layout::biomass_source(stage));
    let unit = scale(map) * 0.77;
    shadow(painter, at, vec2(23., 8.) * unit, opacity * 0.85);
    for (x, y, dx, dy, shade) in [
        (-6., 1., -16., -6., 0.56),
        (-5., -1., 12., -8., 0.65),
        (4., 1., -15., -7., 0.82),
        (-2., 4., 14., -4., 0.69),
    ] {
        leaf(
            painter,
            at + vec2(x, y) * unit,
            vec2(dx, dy),
            unit * vec2(1., 0.7),
            opacity * shade,
        );
    }
}

// Two faces meet along a pale midrib, like the leaf in the forager portrait.
fn leaf(painter: &Painter, stem: Pos2, tip: Vec2, unit: Vec2, opacity: f32) {
    if opacity <= 0. {
        return;
    }
    let across = vec2(tip.y * tip.x.signum(), -tip.x.abs()).normalized();
    let point = |along: f32, width: f32| stem + (tip * along + across * width) * unit;
    let mut mesh = Mesh::default();
    for (i, (along, width, light, dark)) in [
        (0.06, 0., [108, 99, 46], [67, 67, 32]),
        (0.26, 4.7, [127, 128, 52], [63, 70, 30]),
        (0.49, 5.9, [164, 159, 73], [87, 97, 36]),
        (0.54, 4.7, [125, 131, 47], [65, 78, 28]),
        (0.62, 5.3, [151, 150, 58], [86, 97, 34]),
        (0.78, 3.8, [122, 127, 46], [67, 76, 28]),
        (1., 0., [187, 176, 88], [128, 132, 52]),
    ]
    .into_iter()
    .enumerate()
    {
        for (offset, [r, g, b]) in [(width, light), (0., [132, 134, 50]), (-width, dark)] {
            mesh.colored_vertex(
                point(along, offset),
                Color32::from_rgb(r, g, b).gamma_multiply(opacity),
            );
        }
        if i > 0 {
            let prev = (i as u32 - 1) * 3;
            for a in [prev, prev + 1] {
                mesh.add_triangle(a, a + 1, a + 3);
                mesh.add_triangle(a + 1, a + 3, a + 4);
            }
        }
    }
    painter.add(Shape::mesh(mesh));
    let vein = Color32::from_rgb(196, 179, 100).gamma_multiply(opacity);
    painter.line_segment([stem, point(0.94, 0.)], (unit.x, vein));
    for (along, width) in [(0.23, 4.7), (0.36, -4.5), (0.52, 3.3)] {
        painter.line_segment(
            [point(along, 0.), point(along + 0.2, width)],
            (unit.x * 0.64, vein.gamma_multiply(0.68)),
        );
    }
}

pub(super) fn shell(
    painter: &Painter,
    map: &Map,
    egg: SizedTexture,
    at: Pos2,
    elapsed: f32,
    opacity: f32,
) {
    let fade = 1. - smoothstep((elapsed - 0.25) / 0.94);
    if fade <= 0. {
        return;
    }
    let split = smoothstep(elapsed / 0.31);
    let center = project(map, at);
    let size = EGG_SIZE * scale(map);
    for (side, u) in [(-1., 0.), (1., 0.5)] {
        let bounds = Rect::from_center_size(
            center + size * vec2(side * (0.25 + 0.24 * split), 0.26 * split),
            size * vec2(0.5, 1. - 0.48 * split),
        );
        let uv = Rect::from_min_max(pos2(u, 0.), pos2(u + 0.5, 1.));
        painter.image(
            egg.id,
            bounds,
            uv,
            Color32::WHITE.gamma_multiply(fade * opacity),
        );
    }
}

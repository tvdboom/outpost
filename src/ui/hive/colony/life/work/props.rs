use bevy_egui::egui::{
    Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, Vec2, load::SizedTexture, pos2, vec2,
};

use super::{EGG_SIZE, Map, paint_egg, project, scale, shadow, smoothstep};

#[derive(Clone, Copy)]
pub(super) enum Load {
    Egg,
    Essence,
}

pub(in super::super) struct Cargo {
    load: Load,
    spot: Pos2,
    grip: f32,
    opacity: f32,
}

impl Cargo {
    pub(super) fn new(load: Load, spot: Pos2, grip: f32) -> Self {
        Self {
            load,
            spot,
            grip,
            opacity: 1.,
        }
    }

    pub(super) fn held(load: Load) -> Self {
        Self::new(load, Pos2::ZERO, 1.)
    }

    pub(super) fn fade(mut self, opacity: f32) -> Self {
        self.opacity = opacity;
        self
    }

    pub(in super::super) fn paint(
        &self,
        painter: &Painter,
        map: &Map,
        egg: Option<SizedTexture>,
        (mouth, pitch, tunnel_scale): (Pos2, f32, f32),
        opacity: f32,
    ) {
        let unit = scale(map) * tunnel_scale;
        let ground = project(map, self.spot);
        let lift = if matches!(self.load, Load::Egg) {
            4.
        } else {
            2.
        };
        let center = ground.lerp(mouth - vec2(0., lift) * unit, self.grip)
            - vec2(0., 4. * (std::f32::consts::PI * self.grip).sin()) * unit;
        let alpha = opacity * self.opacity;
        if self.grip < 1. {
            shadow(
                painter,
                ground + vec2(0., 7.) * unit,
                vec2(9., 4.) * unit,
                0.53 * alpha * (1. - self.grip),
            );
        }
        if matches!(self.load, Load::Egg) {
            if let Some(egg) = egg {
                paint_egg(
                    painter,
                    egg,
                    center,
                    EGG_SIZE * unit,
                    pitch * 0.15 * self.grip,
                    alpha,
                );
            }
        } else {
            paint_essence(painter, center, unit * 0.76, alpha);
        }
    }
}

fn paint_essence(painter: &Painter, at: Pos2, unit: Vec2, alpha: f32) {
    for (x, y, w, h, color) in [
        (0., 0.6, 6.4, 5.7, Color32::from_rgb(78, 118, 113)),
        (0., -1.2, 5.1, 4.5, Color32::from_rgb(141, 189, 167)),
        (0.8, 0.6, 3.9, 3.2, Color32::from_rgb(98, 154, 140)),
        (-1.9, -3.1, 1.6, 1.15, Color32::from_rgb(209, 234, 195)),
    ] {
        painter.add(Shape::ellipse_filled(
            at + vec2(x, y) * unit,
            vec2(w, h) * unit,
            color.gamma_multiply(alpha),
        ));
    }
}

pub(super) fn ripples(painter: &Painter, map: &Map, at: Pos2, progress: f32, opacity: f32) {
    let unit = scale(map) * 0.83;
    let color = Color32::from_rgb(146, 193, 176)
        .gamma_multiply(opacity * 0.62 * smoothstep(progress * 7.) * (1. - progress));
    painter.add(Shape::ellipse_stroke(
        project(map, at),
        vec2(3. + 13. * progress, 1.4 + 5.4 * progress) * unit,
        Stroke::new(unit.x * 0.9, color),
    ));
}

pub(super) fn stir_ferment(painter: &Painter, map: &Map, at: Pos2, progress: f32, opacity: f32) {
    let unit = scale(map);
    let center = project(map, at);
    for bubble in 0..3 {
        let age = (progress * 2.7 + bubble as f32 * 0.29).fract();
        let spread = smoothstep(age);
        let offset = vec2((bubble as f32 - 1.) * 10., 2. - 5. * age) * unit;
        let gleam = Color32::from_rgb(194, 139, 72)
            .gamma_multiply((age * std::f32::consts::PI).sin() * opacity * 0.7);
        painter.add(Shape::ellipse_stroke(
            center + offset,
            vec2(2. + spread * 9., 0.9 + spread * 3.8) * unit,
            Stroke::new(0.9 * unit.x, gleam),
        ));
        if age < 0.45 {
            painter.circle_filled(
                center + offset - vec2(0., 8. * age) * unit,
                (1. + age * 2.) * unit.x,
                gleam,
            );
        }
    }
}

pub(super) fn mixing_bed(
    painter: &Painter,
    map: &Map,
    at: Pos2,
    time: f32,
    pulse: f32,
    opacity: f32,
) {
    let center = project(map, at);
    let unit = scale(map) * 0.83;
    shadow(
        painter,
        center + vec2(0., 4.) * unit,
        vec2(24., 11.) * unit,
        opacity * 0.72,
    );

    let rim = [
        (-16., -2.),
        (-12., -6.),
        (-4., -8.),
        (5., -7.),
        (12., -5.),
        (16., -1.),
        (14., 3.),
        (6., 6.),
        (-4., 7.),
        (-13., 5.),
        (-17., 1.),
    ];
    let sides = rim.len() as u32;
    let mut stone = Mesh::default();
    stone.colored_vertex(
        center,
        Color32::from_rgb(65, 103, 87).gamma_multiply(opacity),
    );
    for (row, size) in [0.63, 0.87, 1.].into_iter().enumerate() {
        for (i, &(x, y)) in rim.iter().enumerate() {
            let grain = ((i * 13 + row * 17) % 21) as u8;
            let color = match row {
                0 => Color32::from_rgb(49 + grain, 68 + grain, 57 + grain),
                1 => Color32::from_rgb(100 + grain, 85 + grain, 61 + grain),
                _ => Color32::from_rgb(64 + grain, 51 + grain, 37 + grain),
            };
            stone.colored_vertex(
                center + vec2(x, y) * unit * size,
                color.gamma_multiply(opacity),
            );
            let a = 1 + row as u32 * sides + i as u32;
            let b = 1 + row as u32 * sides + (i as u32 + 1) % sides;
            if row == 0 {
                stone.add_triangle(0, a, b);
            } else {
                stone.add_triangle(a - sides, a, b - sides);
                stone.add_triangle(b - sides, a, b);
            }
        }
    }
    painter.add(Shape::mesh(stone));
    let reflection =
        Color32::from_rgb(142, 175, 140).gamma_multiply(opacity * (0.52 + 0.4 * pulse));
    painter.line_segment(
        [
            center + vec2(-6., -1.) * unit,
            center + vec2(-2. + (time * 2.4).sin(), -2.3) * unit,
        ],
        Stroke::new(0.9 * unit.x, reflection),
    );
    if pulse > 0. {
        let light = Color32::from_rgb_additive(54, 105, 74);
        painter.add(Shape::ellipse_filled(
            center - vec2(0., 2.) * unit,
            vec2(8.4, 3.4) * unit,
            light.gamma_multiply(opacity * pulse),
        ));
        for i in 0..4 {
            let phase = (time * 1.38 + i as f32 * 0.24).fract();
            let drift = (phase * 5. + i as f32 * 2.1).sin() * (3. + 6. * phase);
            let color = Color32::from_rgb(189, 216, 154)
                .gamma_multiply(opacity * pulse * (phase * std::f32::consts::PI).sin());
            painter.circle_filled(
                center + vec2(drift, -3. - 19. * phase) * unit,
                (1.55 - 0.55 * phase) * unit.x,
                color,
            );
        }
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

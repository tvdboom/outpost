use bevy_egui::egui::{Color32, Painter, Pos2, Shape, Stroke, Vec2, pos2, vec2};

use super::{Map, project, scale, smoothstep};

const AMBER: Color32 = Color32::from_rgb(239, 162, 76);
const GLINT: Color32 = Color32::from_rgb(255, 221, 149);

pub(super) fn surface(painter: &Painter, map: &Map, time: f32, opacity: f32) {
    // Each site sits on the painted resin, with room for its ripple to reach the rim.
    let unit = scale(map);
    for (at, period, offset, radius) in [
        (pos2(558., 650.), 3.63, 0.21, 4.7),
        (pos2(580., 641.), 4.52, 1.3, 5.4),
        (pos2(590., 662.), 3.28, 2.65, 5.7),
        (pos2(610., 649.), 4.19, 0.72, 6.5),
        (pos2(637., 655.), 4.78, 3.61, 4.8),
    ] {
        let elapsed = (time + offset).rem_euclid(period);
        let center = project(map, at);
        let swell = elapsed / 0.84;
        if swell < 1. {
            let growth = smoothstep(swell);
            let radius = radius * growth;
            let alpha = opacity * smoothstep(swell * 4.);
            bubble(painter, center, unit, vec2(radius, radius * 0.67), alpha);
        } else {
            let pop = (elapsed - 0.84) / 0.67;
            if pop < 1. {
                let spread = radius * (0.95 + 1.65 * smoothstep(pop));
                ripple(painter, center, unit, spread, opacity * 0.72 * (1. - pop));
            }
        }
    }
}

pub(super) fn stir(painter: &Painter, map: &Map, at: Pos2, phase: f32, opacity: f32) {
    // The front leg reaches the surface just after the middle of its work cycle.
    let phase = phase.rem_euclid(1.);
    let unit = scale(map);
    let center = project(map, at);
    if phase < 0.54 {
        let swell = smoothstep(phase / 0.35);
        let press = smoothstep((phase - 0.39) / 0.15);
        let radii = vec2(5.4 + 1.6 * press, 3.8 - 3.4 * press) * swell;
        bubble(painter, center, unit, radii, opacity * swell);
        return;
    }
    let age = (phase - 0.54) / 0.45;
    if age >= 1. {
        return;
    }
    let spread = 1. - (1. - age).powi(2);
    ripple(
        painter,
        center,
        unit,
        2. + 16. * spread,
        opacity * (1. - age),
    );
    ripple(
        painter,
        center,
        unit,
        1. + 10. * spread,
        opacity * 0.58 * (1. - age) * smoothstep(age * 5.),
    );
    let splash = age / 0.52;
    if splash < 1. {
        let lift = 4. * splash * (1. - splash);
        for (x, y, height, size) in [(-8., -1., 5., 1.35), (2., -2., 8., 1.6), (7., 2., 4., 1.1)] {
            let tip = center + vec2(x * splash, y * splash - height * lift) * unit;
            painter.add(Shape::ellipse_filled(
                tip,
                vec2(size, size * 0.82) * unit,
                GLINT.gamma_multiply(opacity * lift * 0.84),
            ));
        }
    }
}

fn bubble(painter: &Painter, center: Pos2, unit: Vec2, radii: Vec2, opacity: f32) {
    let dome = center - vec2(0., radii.y * 0.52) * unit;
    painter.add(Shape::ellipse_filled(
        dome,
        radii * unit,
        Color32::from_rgb(97, 52, 21).gamma_multiply(opacity * 0.9),
    ));
    arc(
        painter,
        dome,
        radii * unit,
        [-2.92, -0.24],
        Stroke::new(1.15 * unit.x, AMBER.gamma_multiply(opacity * 0.73)),
    );
    painter.add(Shape::ellipse_filled(
        dome - radii * vec2(0.31, 0.55) * unit,
        radii * vec2(0.31, 0.19) * unit,
        GLINT.gamma_multiply(opacity * 0.82),
    ));
}

fn ripple(painter: &Painter, center: Pos2, unit: Vec2, radius: f32, opacity: f32) {
    let radii = vec2(radius, radius * 0.25) * unit;
    for (angles, color, strength) in [([-2.9, -0.16], AMBER, 0.63), ([0.15, 2.94], GLINT, 0.82)] {
        arc(
            painter,
            center,
            radii,
            angles,
            Stroke::new(1.12 * unit.x, color.gamma_multiply(opacity * strength)),
        );
    }
}

fn arc(painter: &Painter, center: Pos2, radii: Vec2, [start, end]: [f32; 2], stroke: Stroke) {
    let points = (0..=12)
        .map(|step| {
            let (sin, cos) = (start + (end - start) * step as f32 / 12.).sin_cos();
            center + vec2(cos, sin) * radii
        })
        .collect();
    painter.add(Shape::line(points, stroke));
}

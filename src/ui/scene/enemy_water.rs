use std::f32::consts::TAU;

use bevy::prelude::*;

use crate::utils::math::smoothstep;
use crate::{
    combat::{Enemy, MOAT_INNER, MOAT_OUTER, moat_clearance},
    ui::assets::Art,
};

use super::{Painter, enemy_depth, north_angle};

const RIPPLE_GROUP: u8 = 61;

fn visible_fraction(enemy: &Enemy, clearance: f32) -> f32 {
    let bob = (enemy.stride * TAU * 2.).cos() * 0.018;
    1. - (0.40 + bob) * smoothstep(clearance / 13.)
}

fn waterline(pos: Vec2, angle: f32, height: f32, visible: f32) -> Vec2 {
    pos + Vec2::from_angle(angle).perp() * height * (0.5 - visible)
}

fn draw_above_water(
    p: &mut Painter,
    enemy: &Enemy,
    mut sprite: Sprite,
    surface: Vec2,
    z: f32,
    angle: f32,
    visible: f32,
) -> f32 {
    if visible <= 0. {
        return z;
    }
    let frame = sprite.rect.as_mut().unwrap();
    frame.max.y = frame.min.y + frame.height() * visible;
    let size = sprite.custom_size.as_mut().unwrap();
    size.y *= visible;
    // Keep the bottom of the cropped cel at the waterline as the body sinks.
    let center = surface + Vec2::from_angle(angle).perp() * size.y * 0.5;
    p.brood_body(enemy, sprite, center, z, angle)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_wading(
    p: &mut Painter,
    art: &Art,
    enemy: &Enemy,
    sprite: Sprite,
    pos: Vec2,
    z: f32,
    angle: f32,
    clearance: f32,
    light: f32,
) -> f32 {
    let size = enemy.size();
    let visible = visible_fraction(enemy, clearance);
    let surface = waterline(pos, angle, sprite.custom_size.unwrap().y, visible);
    let body_depth = draw_above_water(p, enemy, sprite, surface, z, angle, visible);

    let depth = smoothstep(clearance / 10.);
    let wake = enemy.pos.lerp(surface, 0.65);
    ripple(
        p,
        art,
        enemy.id * 3,
        wake,
        Vec2::new(0.48, 0.17) * size,
        z,
        light,
        0.69 * depth,
    );
    for foot in 0..2 {
        let age = (enemy.stride + foot as f32 * 0.5).fract();
        let side = if foot == 0 { -1. } else { 1. };
        let origin = wake + size * (enemy.facing.perp() * side * 0.16 - enemy.facing * age * 0.12);
        ripple(
            p,
            art,
            enemy.id * 3 + 1 + foot,
            origin,
            Vec2::new(0.19, 0.10) * size * (0.7 + age * 1.4),
            z,
            light,
            depth * smoothstep(age / 0.12) * (1. - age) * 0.72,
        );
    }
    body_depth
}

pub(super) fn draw_brood_sinking(
    p: &mut Painter,
    art: &Art,
    enemy: &Enemy,
    sprite: Sprite,
    time: f32,
    clearance: f32,
    light: f32,
) -> f32 {
    let size = enemy.size();
    let angle = north_angle(enemy.facing);
    let z = 3.3 + enemy_depth(enemy.pos.y);
    let start = visible_fraction(enemy, clearance);
    let sink = smoothstep(time / 0.96);
    let surface = waterline(enemy.pos, angle, sprite.custom_size.unwrap().y, start)
        .lerp(moat_surface(enemy.pos), sink * 0.5);
    let opacity = sprite.color.alpha();
    let body_depth = draw_above_water(p, enemy, sprite, surface, z, angle, start * (1. - sink));
    for (index, delay) in [(0, 0.), (1, 0.25), (2, 0.50)] {
        let age = (time - delay) / 0.87;
        if (0. ..1.).contains(&age) {
            ripple(
                p,
                art,
                enemy.id * 3 + index,
                moat_surface(surface),
                Vec2::new(0.54, 0.22) * size * (0.6 + age * 0.9),
                z,
                light,
                smoothstep(age / 0.12) * (1. - age) * 0.87 * opacity,
            );
        }
    }
    body_depth
}

#[allow(clippy::too_many_arguments)]
fn ripple(
    p: &mut Painter,
    art: &Art,
    id: u64,
    pos: Vec2,
    size: Vec2,
    z: f32,
    light: f32,
    opacity: f32,
) {
    let Some(clearance) = moat_clearance(true, pos) else {
        return;
    };
    let normal = bank_normal(pos);
    let along_bank = MOAT_OUTER - pos.dot(normal.perp()).abs();
    let size = size.min(Vec2::new(along_bank, clearance) * 2.);
    if size.min_element() > 1. && opacity > 0. {
        p.image(
            RIPPLE_GROUP,
            id,
            &art.water_ripple,
            size,
            pos,
            z + 0.012,
            north_angle(normal),
            foam(light, opacity),
        );
    }
}

fn bank_normal(pos: Vec2) -> Vec2 {
    if pos.x.abs() > pos.y.abs() {
        Vec2::X
    } else {
        Vec2::Y
    }
}

fn moat_surface(pos: Vec2) -> Vec2 {
    // Foam at a bank stays just inside the water, even when the body straddles the shore.
    let margin = 5.;
    let normal = bank_normal(pos);
    let tangent = normal.perp();
    let across = pos.dot(normal);
    let along = pos.dot(tangent);
    normal * (across.signum() * across.abs().clamp(MOAT_INNER + margin, MOAT_OUTER - margin))
        + tangent * along.clamp(-MOAT_OUTER + margin, MOAT_OUTER - margin)
}

fn foam(light: f32, opacity: f32) -> Color {
    let shade = 0.71 + light * 0.29;
    Color::srgba(0.61 * shade, 0.83 * shade, 0.83 * shade, opacity)
}

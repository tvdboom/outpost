use std::f32::consts::TAU;

use bevy::prelude::*;

use crate::{
    assets::{Art, UnitArt},
    battle::{DROWNING_LIFETIME, DeathOrigin, Enemy, Kind, MOAT_INNER, MOAT_OUTER, moat_clearance},
};

use super::{
    Painter, death_source_pose, enemy_death::smooth, enemy_depth, enemy_frame, lighting,
    north_angle,
};

const RIPPLE_GROUP: u8 = 61;
const SPLASH_GROUP: u8 = 62;
const WADING_POSE_GROUP: u8 = 63;
const SINK_DURATION: f32 = 1.16;

fn visible_fraction(enemy: &Enemy, clearance: f32) -> f32 {
    // Movement atlases are nose-first. Low and quadrupedal enemies show less of their backs.
    let waist = match enemy.kind {
        Kind::Hound
        | Kind::Crawler
        | Kind::Bear
        | Kind::Ravager
        | Kind::Ironback
        | Kind::DreadHound
        | Kind::Razorback
        | Kind::DreadBear => 0.53,
        Kind::Walker | Kind::Husk | Kind::Burrower | Kind::Spitter => 0.56,
        _ => 0.60,
    };
    let bob = (enemy.stride * TAU * 2.).cos() * 0.018;
    1. - (1. - waist + bob) * smooth(clearance / 13.)
}

fn waterline(pos: Vec2, angle: f32, height: f32, visible: f32) -> Vec2 {
    pos + Vec2::from_angle(angle).perp() * height * (0.5 - visible)
}

fn draw_above_water(
    p: &mut Painter,
    group: u8,
    id: u64,
    mut sprite: Sprite,
    surface: Vec2,
    z: f32,
    angle: f32,
    visible: f32,
) {
    if visible <= 0. {
        return;
    }
    let frame = sprite.rect.as_mut().unwrap();
    frame.max.y = frame.min.y + frame.height() * visible;
    let size = sprite.custom_size.as_mut().unwrap();
    size.y *= visible;
    // Keep the bottom of the cropped cel at the waterline as the body sinks.
    let center = surface + Vec2::from_angle(angle).perp() * size.y * 0.5;
    p.sprite(group, id, sprite, center, z, angle);
}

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
) {
    let size = enemy.size();
    let visible = visible_fraction(enemy, clearance);
    let surface = waterline(pos, angle, sprite.custom_size.unwrap().y, visible);
    draw_above_water(p, 9, enemy.id, sprite, surface, z, angle, visible);

    let depth = smooth(clearance / 10.);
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
            depth * smooth(age / 0.12) * (1. - age) * 0.72,
        );
    }
}

pub(super) fn draw_brood_sinking(
    p: &mut Painter,
    art: &Art,
    enemy: &Enemy,
    sprite: Sprite,
    time: f32,
    clearance: f32,
    light: f32,
) {
    let size = enemy.size();
    let angle = north_angle(enemy.facing);
    let z = 3.3 + enemy_depth(enemy.pos.y);
    let start = visible_fraction(enemy, clearance);
    let sink = smooth(time / 0.96);
    let surface = waterline(enemy.pos, angle, sprite.custom_size.unwrap().y, start)
        .lerp(moat_surface(enemy.pos), sink * 0.5);
    draw_above_water(p, 9, enemy.id, sprite, surface, z, angle, start * (1. - sink));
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
                smooth(age / 0.12) * (1. - age) * 0.87,
            );
        }
    }
}

pub(super) fn draw_drowning(
    p: &mut Painter,
    art: &Art,
    unit: &UnitArt,
    enemy: &Enemy,
    time: f32,
    clearance: f32,
    light: f32,
) {
    let size = enemy.size();
    let (source, frame, mut offset, scale) = death_source_pose(unit, enemy);
    let mut start = visible_fraction(enemy, clearance);
    let time = if let DeathOrigin::Leap(leap) = enemy.death_origin {
        // Lower an airborne body to the surface before cropping it into the water.
        let drop = 0.24 * leap.height().sqrt();
        let descent = if drop > 0. {
            (time / drop).min(1.).powi(2)
        } else {
            1.
        };
        offset *= 1. - descent;
        start = 1. - (1. - start) * descent;
        (time - drop).max(0.)
    } else {
        time
    };
    let facing = north_angle(enemy.facing);
    let start_line = waterline(enemy.pos + offset, facing, size * scale.y, start);
    let sink = smooth((time - 0.15) / (SINK_DURATION - 0.15));
    let fight = (time * 18.).sin() * smooth(time / 0.14) * (1. - sink);
    let surface = start_line.lerp(moat_surface(enemy.pos), sink * 0.65)
        + enemy.facing.perp() * (size * fight * 0.065);
    let visible = (start + 0.035 * fight) * (1. - sink);
    let angle = facing + 0.28 * fight;
    let shake = 1. - 0.035 * fight;
    let dimensions = scale.lerp(Vec2::ONE, sink) * Vec2::new(shake, 1. / shake) * size;
    let z = 3.2 + enemy_depth(enemy.pos.y);
    let reaction = smooth(time / 0.16);
    let react_frame = 12 + (time * 12.).min(5.) as usize;
    for (group, sheet, cel, opacity, depth) in [
        (WADING_POSE_GROUP, source, frame, 1. - reaction, z),
        (9, &unit.actions, react_frame, reaction, z + 0.001),
    ] {
        if visible > 0. && opacity > 0. {
            draw_above_water(
                p,
                group,
                enemy.id,
                Sprite {
                    image: sheet.clone(),
                    rect: Some(enemy_frame(unit, cel)),
                    custom_size: Some(dimensions),
                    color: lighting(light, 0.79, opacity),
                    ..default()
                },
                surface,
                depth,
                angle,
                visible,
            );
        }
    }

    let wake = moat_surface(enemy.pos.lerp(surface, 0.44));
    for (i, start, duration) in [
        (0, 0., 0.74),
        (1, 0.31, 0.92),
        (2, 0.70, DROWNING_LIFETIME - 0.70),
    ] {
        let age = (time - start) / duration;
        if (0. ..1.).contains(&age) {
            let onset = smooth(age / 0.14);
            // Carry the wading wake into the first ripple so it stays visible as the body sinks.
            let carry = if i == 0 && !matches!(enemy.death_origin, DeathOrigin::Leap(_)) {
                1. - onset
            } else {
                0.
            };
            let pos = wake.lerp(enemy.pos.lerp(surface, 0.65), carry);
            let shape =
                (Vec2::new(0.62, 0.31) * (0.55 + age * 0.85)).lerp(Vec2::new(0.48, 0.17), carry);
            let strength = onset * 0.96 + carry * 0.69 * smooth(clearance / 10.);
            ripple(
                p,
                art,
                enemy.id * 3 + i,
                pos,
                shape * size,
                z,
                light,
                strength * (1. - age).powi(2),
            );
        }
    }

    for i in 0..6 {
        let age = (time - 0.06 - i as f32 * 0.18) / 0.55;
        if !(0. ..1.).contains(&age) {
            continue;
        }
        let drift = Vec2::from_angle(enemy.id as f32 * 0.83 + i as f32 * 2.4);
        let pos = wake + drift * size * (0.07 + age * 0.17);
        let bubble = (size * (0.021 + age * 0.045)).clamp(2., 8.);
        if moat_clearance(true, pos).is_some_and(|room| room > bubble * 0.5) {
            p.image(
                SPLASH_GROUP,
                enemy.id * 6 + i,
                &art.water_ripple,
                Vec2::splat(bubble),
                pos,
                z + 0.018,
                0.,
                foam(light, smooth(age / 0.18) * (1. - age) * 0.93),
            );
        }
    }
}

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

use std::f32::consts::TAU;

use bevy::prelude::*;

use super::{Painter, enemy_depth, rect};
use crate::{
    combat::{Enemy, FIRE_TRAP_RADIUS, Fx},
    ui::assets::Art,
};

const FLAME_CELL: UVec2 = UVec2::new(80, 96);
const ATLAS_COLUMNS: u32 = 8;
pub(super) const FLAME_FRAMES: usize = 24;
const SMOKE_VARIANTS: usize = 4;
const SCORCH_GROUP: u8 = 48;
const IGNITION_GROUP: u8 = 49;
const GLOW_GROUP: u8 = 50;
const FLAME_GROUP: u8 = 51;
const SMOKE_GROUP: u8 = 52;
const EMBER_GROUP: u8 = 53;
const BURNING_ENEMY_GROUP: u8 = 54;
const FLAMES: [(Vec2, f32); 8] = [
    (Vec2::ZERO, 1.20),
    (Vec2::new(-0.31, -0.10), 0.92),
    (Vec2::new(0.30, 0.22), 0.85),
    (Vec2::new(0.06, -0.39), 0.78),
    (Vec2::new(-0.57, 0.41), 0.76),
    (Vec2::new(0.68, -0.17), 0.72),
    (Vec2::new(0.04, 0.68), 0.78),
    (Vec2::new(-0.59, -0.46), 0.68),
];

pub(super) fn draw(p: &mut Painter, art: &Art, fx: &Fx) {
    let age = fx.age;
    let progress = age / fx.life;
    let radius = FIRE_TRAP_RADIUS;
    let fuel = 1. - ease(progress, 0.57, 1.);
    let ignition = ease(age, 0., 0.045) * (1. - ease(age, 0.07, 0.24));
    // Sample the same motion from the effect's age after a pause or save reload.
    let mut random = fastrand::Rng::with_seed(fx.id);
    let layout = Vec2::from_angle(random.f32() * TAU);

    p.image(
        SCORCH_GROUP,
        fx.id,
        &art.dirt,
        radius * Vec2::new(2.26, 2.12),
        fx.pos,
        1.65,
        layout.to_angle(),
        Color::srgba(
            0.16,
            0.10,
            0.08,
            ease(age, 0.10, 0.52) * (1. - ease(progress, 0.85, 1.)),
        ),
    );
    p.image(
        IGNITION_GROUP,
        fx.id,
        &art.glow,
        radius * Vec2::new(1.34, 1.10) * (0.65 + age.min(0.27) * 2.),
        fx.pos,
        1.70,
        0.,
        Color::srgba(1., 0.63, 0.22, ignition * 0.78),
    );

    for (index, (position, strength)) in FLAMES.into_iter().enumerate() {
        let distance = position.length();
        let local = age - distance * 0.34;
        let phase = random.f32();
        let frame_rate = 23. + random.f32() * 9.;
        let lean = random.f32() * 0.36 - 0.18;
        let lit = ease(local, 0., 0.14);
        let burn = lit * (fuel * (1. - distance * (1. - fuel) * 0.65));
        if burn <= 0. {
            continue;
        }

        let flicker = 0.94 + 0.06 * (age * 21. + phase * TAU).sin();
        let base = fx.pos + position.rotate(layout) * radius;
        let size = radius
            * Vec2::new(0.73, 1.02)
            * strength
            * Vec2::new(0.68 + 0.32 * burn, 0.48 + 0.52 * burn)
            * flicker;
        let id = fx.id * FLAMES.len() as u64 + index as u64;
        p.image(
            GLOW_GROUP,
            id,
            &art.glow,
            size * Vec2::new(1.77, 1.12),
            base,
            1.74,
            lean,
            Color::srgba(1., 0.43, 0.12, burn * flicker * 0.44),
        );
        let frame = (((local * frame_rate) + phase * FLAME_FRAMES as f32) as usize) % FLAME_FRAMES;
        p.sprite(
            FLAME_GROUP,
            id,
            Sprite {
                image: art.trap_fire.clone(),
                rect: Some(atlas_frame(frame)),
                custom_size: Some(size),
                color: Color::WHITE.with_alpha(burn.sqrt()),
                flip_x: index % 2 == 1,
                ..default()
            },
            base + Vec2::new(0., size.y * 0.36),
            3.24 + enemy_depth(base.y),
            lean,
        );
    }

    for index in 0..8 {
        let angle = random.f32() * TAU;
        let base = fx.pos + Vec2::from_angle(angle) * radius * (0.12 + random.f32() * 0.54);
        let start = 0.13 + index as f32 * 0.08 + random.f32() * 0.18;
        let duration = 1.05 + random.f32() * 0.50;
        let offset = Vec2::new(25. + random.f32() * 31., 36. + random.f32() * 30.);
        let local = age - start;
        if local < 0. {
            continue;
        }
        let rise = (local / duration).fract();
        let emitted = (age - rise * duration) / fx.life;
        let opacity = ease(rise, 0., 0.20)
            * (1. - ease(rise, 0.28, 1.))
            * (1. - ease(emitted, 0.60, 0.85))
            * (1. - ease(progress, 0.86, 1.));
        p.sprite(
            SMOKE_GROUP,
            fx.id * 8 + index,
            Sprite {
                image: art.trap_fire.clone(),
                rect: Some(atlas_frame(FLAME_FRAMES + index as usize % SMOKE_VARIANTS)),
                custom_size: Some(Vec2::splat(35. + rise * 60.)),
                color: Color::WHITE.with_alpha(opacity * 0.76),
                ..default()
            },
            base + Vec2::Y * 15. + offset * rise,
            3.52 + index as f32 * 0.001,
            angle * 0.2 + rise * 0.45,
        );
    }

    for index in 0..24 {
        let direction = Vec2::from_angle(random.f32() * TAU);
        let base = fx.pos + direction * radius * random.f32() * 0.67;
        let start = 0.02 + random.f32() * if index < 14 { 0.25 } else { 0.85 };
        let duration = 0.43 + random.f32() * 0.54;
        let interval = duration + 0.11 + random.f32() * 0.41;
        let drift = Vec2::new(13. + random.f32() * 20., 21. + random.f32() * 40.);
        let width = 1.6 + random.f32() * 2.1;
        let local = age - start;
        if local < 0. {
            continue;
        }
        let travel = local.rem_euclid(interval) / duration;
        let emitted = (age - travel * duration) / fx.life;
        if travel >= 1. || emitted >= 0.90 {
            continue;
        }
        let burst = 1. - ease(emitted, 0.04, 0.17);
        let pos = base + drift * travel + direction * (12. + burst * 40.) * travel.sqrt();
        let heat = 1. - travel;
        let alpha = ease(travel, 0., 0.10)
            * heat
            * (1. - ease(emitted, 0.72, 0.90))
            * (1. - ease(progress, 0.91, 1.));
        p.image(
            EMBER_GROUP,
            fx.id * 24 + index,
            &art.glow,
            Vec2::new(1. + burst + heat * 0.62, 1.) * width,
            pos,
            3.56,
            (drift + direction * (12. + burst * 40.)).to_angle(),
            Color::srgba(1., 0.35 + heat * 0.56, 0.11 + heat * 0.49, alpha),
        );
    }
}

pub(super) fn draw_burning_enemy(
    p: &mut Painter,
    art: &Art,
    enemy: &Enemy,
    pos: Vec2,
    z: f32,
    time: f32,
) {
    let strength = ease(enemy.burn, 0., 0.80);
    let size = enemy.size();
    for (index, side) in [-1., 0.2, 0.85].into_iter().enumerate() {
        let rise =
            (time * (2.1 + side * 0.25) + enemy.id as f32 * 0.17 + side * 0.5).rem_euclid(1.);
        let offset = Vec2::new(side * (0.12 + rise * 0.16), 0.07 + rise * 0.35) * size;
        let heat = 1. - rise;
        let alpha = strength * ease(rise, 0., 0.14) * heat;
        p.image(
            BURNING_ENEMY_GROUP,
            enemy.id * 3 + index as u64,
            &art.glow,
            Vec2::splat(1.7 + 4.1 * heat),
            pos + offset,
            z + 0.02,
            0.,
            Color::srgba(1., 0.41 + heat * 0.36, 0.14 + heat * 0.34, alpha),
        );
    }
}

pub(super) fn atlas_frame(frame: usize) -> Rect {
    rect(FLAME_CELL.x, FLAME_CELL.y, ATLAS_COLUMNS, frame)
}

fn ease(value: f32, start: f32, end: f32) -> f32 {
    let t = ((value - start) / (end - start)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

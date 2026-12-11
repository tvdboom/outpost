use std::{f32::consts::FRAC_PI_2, ops::Range};

use bevy::prelude::*;

use super::{
    Painter,
    trap_fire::{FLAME_FRAMES, atlas_frame},
};
use crate::{
    combat::{Fx, Shot},
    ui::assets::Art,
};

const JET_GLOW: u8 = 68;
const JET_FLAME: u8 = 69;
const JET_EMBER: u8 = 70;
const IMPACT_FLAME: u8 = 71;
const IMPACT_GLOW: u8 = 72;
const MAX_SEGMENTS: u64 = 32;
const EMBERS: u64 = 8;

pub(super) fn draw_shot(p: &mut Painter, art: &Art, shot: &Shot) {
    let front = (shot.elapsed / shot.duration).clamp(0., 1.);
    draw_stream(
        p,
        art,
        shot.id,
        [shot.start, shot.end],
        0. ..front,
        shot.elapsed,
        1.,
    );
}

pub(super) fn draw_impact(p: &mut Painter, art: &Art, fx: &Fx, start: Vec2, travel: f32) {
    let cooling = (fx.age / fx.life).clamp(0., 1.);
    let heat = 1. - cooling;
    // The last flame moves toward the impact point as the nozzle shuts off.
    draw_stream(
        p,
        art,
        fx.id,
        [start, fx.pos],
        cooling.powi(2)..1.,
        travel + fx.age,
        1. - cooling.powi(2),
    );

    let spread = fx.size.max(30.);
    p.image(
        IMPACT_GLOW,
        fx.id,
        &art.glow,
        spread * Vec2::new(1.05, 0.8) * (1. + cooling * 0.45),
        fx.pos,
        9.08,
        fx.facing.to_angle(),
        Color::srgba(1., 0.42, 0.08, heat * 0.85),
    );

    for (index, side) in [-1_f32, -0.5, 0., 0.5, 1.].into_iter().enumerate() {
        let heading = (fx.facing * (0.8 - side.abs() * 0.45) + fx.facing.perp() * side)
            .normalize_or(fx.facing);
        let offset = heading * (3. + spread * 0.36 * cooling) + Vec2::Y * cooling * 8.;
        let size = spread * Vec2::new(0.39, 0.57) * (0.7 + cooling * 0.55);
        let frame = (fx.age * 44.) as usize + index * 5;
        p.sprite(
            IMPACT_FLAME,
            fx.id * 5 + index as u64,
            flame(art, size, frame, index % 2 == 0, heat * 0.91),
            fx.pos + offset,
            9.23 + index as f32 * 0.001,
            heading.to_angle() - FRAC_PI_2,
        );
    }
}

fn draw_stream(
    p: &mut Painter,
    art: &Art,
    id: u64,
    [start, end]: [Vec2; 2],
    burning: Range<f32>,
    age: f32,
    heat: f32,
) {
    let delta = end - start;
    let length = delta.length();
    if length <= f32::EPSILON || burning.is_empty() {
        return;
    }

    let direction = delta / length;
    let across = direction.perp();
    let angle = direction.to_angle();
    let segments = ((length / 17.).ceil() as u64).clamp(1, MAX_SEGMENTS);
    let step = 1. / segments as f32;
    let spread = (16. + length * 0.075).min(47.);
    let first = (burning.start * segments as f32).floor() as u64;
    let last = (burning.end * segments as f32).ceil() as u64;
    for index in first..last {
        let from = (index as f32 * step).max(burning.start);
        let to = ((index + 1) as f32 * step).min(burning.end);
        let along = (from + to) * 0.5;
        let fullness = ((to - from) / step).clamp(0., 1.);
        let roll = along * length * 0.13 - age * 74.;
        let width = 10. + spread * along.sqrt();
        let offset = across * roll.sin() * width * along * 0.20;
        let pos = start.lerp(end, along) + offset;
        let stretch = 18. + (to - from) * length * 2.45;
        let intensity = heat * fullness.sqrt();
        let segment_id = id * MAX_SEGMENTS + index;

        p.image(
            JET_GLOW,
            segment_id,
            &art.glow,
            Vec2::new(stretch * 1.65, width * 1.85),
            pos,
            9.06,
            angle,
            Color::srgba(1., 0.38, 0.075, intensity * 0.72),
        );
        let frame = (age * (41. + (index % 3) as f32 * 4.)) as usize + index as usize * 7;
        let size = Vec2::new(width * (1.18 + 0.15 * roll.cos()), stretch);
        p.sprite(
            JET_FLAME,
            segment_id,
            flame(art, size, frame, index % 2 == 0, intensity * 0.97),
            pos + direction * stretch * 0.10,
            9.16 - index as f32 * 0.001,
            angle - FRAC_PI_2 + roll.cos() * along * 0.27,
        );
    }

    for index in 0..EMBERS {
        let phase = index as f32 * 0.618 + (id % 17) as f32 * 0.09;
        let along = (age * (3.9 + (index % 3) as f32 * 1.1) + phase).fract();
        if !burning.contains(&along) {
            continue;
        }
        let side = (phase * 8.3).sin();
        let pos = start.lerp(end, along) + across * side * along * (spread * 0.74 + 8.);
        p.image(
            JET_EMBER,
            id * EMBERS + index,
            &art.glow,
            Vec2::new(10. - along * 4., 3.),
            pos,
            9.25,
            angle + side * along * 0.36,
            Color::srgba(1., 0.68, 0.24, heat * (0.55 + along * 0.4)),
        );
    }
}

fn flame(art: &Art, size: Vec2, frame: usize, flip_x: bool, opacity: f32) -> Sprite {
    Sprite {
        image: art.trap_fire.clone(),
        rect: Some(atlas_frame(frame % FLAME_FRAMES)),
        custom_size: Some(size),
        color: Color::WHITE.with_alpha(opacity),
        flip_x,
        ..default()
    }
}

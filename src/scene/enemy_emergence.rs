use bevy::prelude::*;

use crate::{
    assets::{Art, UnitArt},
    battle::{EMERGE_TIME, EMERGENCE_GROUND_OFFSET, Enemy, Fx},
};

use super::{Painter, enemy_depth, lighting, north_angle, rect};

// The final cel is also the first cel of the normal walk cycle.
const FRAMES: usize = 36;

pub(super) fn draw(
    p: &mut Painter,
    art: &Art,
    unit: &UnitArt,
    enemy: &Enemy,
    time: f32,
    light: f32,
) {
    let size = enemy.size();
    let progress = (time / EMERGE_TIME).clamp(0., 1.);
    let angle = north_angle(enemy.facing);
    let opening = enemy.pos - enemy.facing * size * EMERGENCE_GROUND_OFFSET;
    let opened = ease(progress, 0.02, 0.40);
    draw_ground(p, art, enemy.id, opening, size, angle, opened, 1., light);

    let standing = ease(progress, 0.44, 0.93);
    let z = 3.2 + enemy_depth(enemy.pos.y);
    p.image(
        8,
        enemy.id,
        &art.shadow,
        Vec2::new(0.45, 0.32).lerp(Vec2::new(0.61, 0.49), standing) * size,
        opening.lerp(enemy.pos, standing) - Vec2::new(3., 5.),
        z - 0.2,
        angle,
        Color::srgba(0., 0., 0., 0.57 * standing),
    );
    if let Some(image) = &unit.emergence {
        let frame = ((progress * FRAMES as f32) as usize).min(FRAMES - 1);
        p.sprite(
            9,
            enemy.id,
            Sprite {
                image: image.clone(),
                rect: Some(rect(256, 256, 6, frame)),
                custom_size: Some(Vec2::splat(size)),
                color: lighting(light, 0.79, 1.),
                ..default()
            },
            enemy.pos,
            z,
            angle,
        );
    }

    for (index, (start, reach, turn)) in [(0.06, -0.07, -0.44), (0.43, 0.16, 0.58)]
        .into_iter()
        .enumerate()
    {
        let dust = (progress - start) / 0.37;
        if (0. ..1.).contains(&dust) {
            p.image(
                44,
                enemy.id * 2 + index as u64,
                &art.dirt,
                Vec2::new(0.46, 0.34) * size * (0.8 + dust * 0.57),
                opening + enemy.facing * size * reach * dust,
                z + 0.025,
                angle + turn * dust,
                lighting(
                    light,
                    0.81,
                    ease(dust, 0., 0.16) * (1. - dust).powi(2) * 0.45,
                ),
            );
        }
    }
}

pub(super) fn draw_settling_ground(p: &mut Painter, art: &Art, fx: &Fx, light: f32) {
    draw_ground(
        p,
        art,
        fx.id,
        fx.pos,
        fx.size,
        north_angle(fx.facing),
        1.,
        1. - ease(fx.age / fx.life, 0.15, 1.),
        light,
    );
}

pub(super) fn draw_ground(
    p: &mut Painter,
    art: &Art,
    id: u64,
    pos: Vec2,
    size: f32,
    angle: f32,
    opened: f32,
    opacity: f32,
    light: f32,
) {
    p.image(
        43,
        id,
        &art.disturbed_ground,
        Vec2::new(0.58 + opened * 0.16, 0.15 + opened * 0.26) * size,
        pos,
        0.47,
        angle,
        lighting(light, 0.71, opacity * opened.sqrt()),
    );
}

fn ease(value: f32, start: f32, end: f32) -> f32 {
    let t = ((value - start) / (end - start)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

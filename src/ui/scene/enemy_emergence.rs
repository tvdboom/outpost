use bevy::prelude::*;

use crate::{
    combat::{Enemy, Fx, moat_clearance},
    hive::animation::{
        BROOD_BREAKS_SURFACE, GROUND_COLUMNS, GROUND_FRAMES, GROUND_HEIGHT, GROUND_WIDTH,
    },
    ui::assets::Art,
    utils::math::smoothstep,
};

use super::{Painter, enemy_depth, lighting, north_angle, rect};

struct Opening {
    id: u64,
    pos: Vec2,
    size: f32,
    angle: f32,
}

pub(super) fn draw_surface(
    p: &mut Painter,
    art: &Art,
    enemy: &Enemy,
    progress: f32,
    light: f32,
    moat: bool,
) {
    let opening = enemy.emergence_pos();
    if moat_clearance(moat, opening).is_some() {
        return;
    }
    let size = enemy.size();
    let angle = north_angle(enemy.facing);
    let across = enemy.facing.perp();
    draw_ground(
        p,
        art,
        Opening {
            id: enemy.id,
            pos: opening,
            size,
            angle,
        },
        progress,
        light,
    );

    let side = if opening.x.to_bits() & 1 == 0 {
        1.
    } else {
        -1.
    };
    let top = 3.45 + enemy_depth(enemy.pos.y);
    for (index, (start, lateral, forward)) in [
        (0.22, -0.22, -0.10),
        (0.39, 0.54, 0.04),
        (0.52, -0.62, -0.19),
    ]
    .into_iter()
    .enumerate()
    {
        let t = (progress - start) / 0.48;
        if (0. ..1.).contains(&t) {
            let drift = (across * lateral * side + enemy.facing * forward) * size;
            p.image(
                44,
                enemy.id * 3 + index as u64,
                &art.dirt,
                Vec2::new(0.47, 0.37) * size * (0.63 + 0.92 * t),
                opening + drift * ease(t, 0., 1.),
                top + 0.04,
                angle + lateral * side * t,
                Color::srgba(
                    0.66 + 0.30 * light,
                    0.60 + 0.29 * light,
                    0.49 + 0.25 * light,
                    ease(t, 0., 0.24) * (1. - t).powi(2) * 0.88,
                ),
            );
        }
    }

    let mut rng = fastrand::Rng::with_seed(enemy.id);
    const CLOD_COUNT: u64 = 14;
    for index in 0..CLOD_COUNT {
        let t = (progress - (BROOD_BREAKS_SURFACE + (index / 5) as f32 * 0.12 + rng.f32() * 0.09))
            / (0.17 + rng.f32() * 0.20);
        let spread = (0.29 + rng.f32() * 0.49) * if index % 2 == 0 { side } else { -side };
        let reach = (rng.f32() - 0.67) * 0.67;
        let lift = 0.09 + rng.f32() * 0.21;
        let width = (0.041 + rng.f32() * 0.065) * size;
        let spin = (rng.f32() - 0.5) * 7.;
        if !(0. ..1.).contains(&t) {
            continue;
        }
        let drift = across * spread + enemy.facing * reach;
        let ground = opening + drift * size * (0.2 + 0.8 * t);
        let height = 4. * t * (1. - t) * lift * size;
        let opacity = 1. - ease(t, 0.72, 1.);
        p.sprite(
            45,
            enemy.id * CLOD_COUNT + index,
            Sprite {
                image: art.emergence_clods.clone(),
                rect: Some(rect(32, 32, 4, index as usize % 4)),
                custom_size: Some(Vec2::splat(width)),
                color: lighting(light, 0.72, opacity),
                ..default()
            },
            ground + Vec2::Y * height,
            top,
            angle + spin * t,
        );
    }
}

pub(super) fn draw_mark(p: &mut Painter, art: &Art, fx: &Fx, light: f32) {
    draw_ground(
        p,
        art,
        Opening {
            id: fx.id,
            pos: fx.pos,
            size: fx.size,
            angle: north_angle(fx.facing),
        },
        1.,
        light,
    );
}

fn draw_ground(p: &mut Painter, art: &Art, opening: Opening, progress: f32, light: f32) {
    let frame = ((progress * GROUND_FRAMES as f32) as usize).min(GROUND_FRAMES as usize - 1);
    p.sprite(
        43,
        opening.id,
        Sprite {
            image: art.disturbed_ground.clone(),
            rect: Some(rect(GROUND_WIDTH, GROUND_HEIGHT, GROUND_COLUMNS, frame)),
            custom_size: Some(Vec2::new(1.46, 1.26) * opening.size),
            color: lighting(light, 0.83, 1.),
            flip_x: (opening.pos.x.to_bits() ^ opening.pos.y.to_bits()) & 4 == 0,
            ..default()
        },
        opening.pos,
        0.47,
        opening.angle,
    );
}

fn ease(value: f32, start: f32, end: f32) -> f32 {
    smoothstep((value - start) / (end - start))
}

use bevy::prelude::*;

use crate::{
    assets::Art,
    battle::{Battle, Guard, Job, Phase},
};

use super::{Painter, lighting, north_angle, rect};

pub(super) fn draw(p: &mut Painter, art: &Art, battle: &Battle, controlled: bool) {
    let uniforms = lighting(battle.light, 0.88, 1.);
    if battle.phase == Phase::Day {
        for id in 0..battle.assigned(Job::Soldiers) as usize {
            draw_guard(p, art, id, Guard::muster(id), uniforms, false);
        }
    } else {
        for (id, &guard) in battle.guards.iter().enumerate() {
            draw_guard(p, art, id, guard, uniforms, controlled && id == 0);
        }
    }
}

fn draw_guard(p: &mut Painter, art: &Art, id: usize, guard: Guard, color: Color, controlled: bool) {
    let id = id as u64;
    let depth = 5.2 - guard.pos.y * 0.0001;
    let angle = north_angle(guard.facing);
    p.image(
        41,
        id,
        &art.shadow,
        Vec2::new(25., 34.),
        guard.pos - Vec2::new(1.5, 2.),
        depth - 0.15,
        angle,
        Color::srgba(0., 0., 0., 0.63),
    );
    if controlled {
        p.solid(
            43,
            id,
            Color::srgb(0.94, 0.73, 0.36),
            Vec2::new(17., 2.5),
            guard.pos - 26. * Vec2::Y,
            depth - 0.05,
        );
    }
    p.sprite(
        42,
        id,
        Sprite {
            image: art.guard.clone(),
            rect: Some(rect(128, 128, 4, guard.frame())),
            custom_size: Some(Vec2::splat(52.)),
            color,
            ..default()
        },
        guard.pos,
        depth,
        angle,
    );
}

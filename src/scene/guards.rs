use bevy::prelude::*;

use crate::{
    assets::Art,
    battle::{Battle, Guard, GuardWeapon, Phase},
    fort::{ARMORY_DOORS, ARMORY_TEXTURE_SIZE, armory_door_point},
};

use super::{Painter, lighting, north_angle, rect};

const ARMORY_INTERIOR_DEPTH: f32 = 1.05;
const ARMORY_EXIT_DEPTH: f32 = 1.10;
const ARMORY_FACADE_DEPTH: f32 = 1.12;

pub(super) fn draw_open_armory(p: &mut Painter, art: &Handle<Image>, tint: Color, opening: f32) {
    const ARMORY: u8 = 73;
    let position = |rect: Rect| armory_door_point(rect.center());
    let size = |rect: Rect| (armory_door_point(rect.max) - armory_door_point(rect.min)).abs();
    p.solid(
        ARMORY,
        0,
        Color::srgb(0.055, 0.046, 0.035).mix(&tint, 0.025),
        size(ARMORY_DOORS),
        position(ARMORY_DOORS),
        ARMORY_INTERIOR_DEPTH,
    );

    let Rect { min, max } = ARMORY_DOORS;
    let Vec2 {
        x: width,
        y: height,
    } = ARMORY_TEXTURE_SIZE;
    // The roof and jambs hide the parts of a departing soldier outside the opening.
    let mut draw_section = |id, source: Rect, shift, depth| {
        p.sprite(
            ARMORY,
            id,
            Sprite {
                image: art.clone(),
                rect: Some(source),
                custom_size: Some(size(source)),
                color: tint,
                ..default()
            },
            position(source) + Vec2::X * shift,
            depth,
            0.,
        );
    };
    for (id, section) in [
        Rect::new(0., 0., width, min.y),
        Rect::new(0., min.y, min.x, height),
        Rect::new(max.x, min.y, width, height),
    ]
    .into_iter()
    .enumerate()
    {
        draw_section(id as u64 + 1, section, 0., ARMORY_FACADE_DEPTH);
    }
    draw_section(
        4,
        Rect::new(min.x, max.y, max.x, height),
        0.,
        ARMORY_INTERIOR_DEPTH,
    );

    let middle = ARMORY_DOORS.center().x;
    let slide = ARMORY_DOORS.width() * 0.5 * opening * 0.93;
    for (id, (left, right, shift)) in [
        (ARMORY_DOORS.min.x + slide, middle, -slide),
        (middle, ARMORY_DOORS.max.x - slide, slide),
    ]
    .into_iter()
    .enumerate()
    {
        draw_section(
            id as u64 + 5,
            Rect::new(left, min.y, right, max.y),
            shift * size(ARMORY_DOORS).x / ARMORY_DOORS.width(),
            ARMORY_FACADE_DEPTH,
        );
    }
}

pub(super) fn draw(p: &mut Painter, art: &Art, battle: &Battle) {
    if battle.phase == Phase::Day {
        return;
    }
    let uniforms = lighting(battle.light, 0.88, 1.);
    for (id, &guard) in battle.guards.iter().enumerate() {
        draw_guard(p, art, id, guard, uniforms, battle.guard_on_watchtower(id));
    }
}

fn draw_guard(p: &mut Painter, art: &Art, id: usize, guard: Guard, color: Color, tower: bool) {
    let id = id as u64;
    let layer = if guard.leaving_armory() {
        if guard.walk_phase().is_none() {
            return;
        }
        ARMORY_EXIT_DEPTH
    } else if tower {
        6.1
    } else {
        5.2
    };
    let depth = layer - guard.pos.y * 0.0001;
    let scale = if tower { 43. } else { 52. };
    let angle = north_angle(guard.facing);
    // Foreshorten the sprite along its facing so the shoulders read from overhead.
    let size = Vec2::new(1.24, 0.76) * scale;
    let sway = guard.walk_phase().map_or(0., |phase| {
        -(phase * std::f32::consts::TAU).sin() * scale * 0.025
    });
    let right = Vec2::new(guard.facing.y, -guard.facing.x);
    let body_pos = guard.pos + guard.facing * (scale * 0.075) + right * sway;
    p.image(
        41,
        id,
        &art.shadow,
        Vec2::new(28., 27.),
        guard.pos - Vec2::new(1.5, 2.),
        depth - 0.15,
        angle,
        Color::srgba(0., 0., 0., 0.63),
    );
    p.sprite(
        42,
        id,
        Sprite {
            image: match (guard.marine, guard.weapon) {
                (false, GuardWeapon::Rifle) => &art.guard,
                (false, GuardWeapon::Bazooka) => &art.bazooka_guard,
                (true, GuardWeapon::Rifle) => &art.rifle_marine,
                (true, GuardWeapon::Bazooka) => &art.bazooka_marine,
            }
            .clone(),
            rect: Some(rect(128, 128, 4, guard.frame())),
            custom_size: Some(size),
            color,
            ..default()
        },
        body_pos,
        depth,
        angle,
    );
    let health = guard.health_fraction();
    if health < 1. {
        let bar = guard.pos + Vec2::Y * 26.;
        let width = 25.;
        p.solid(
            74,
            id,
            Color::srgba(0.07, 0.07, 0.065, 0.92),
            Vec2::new(width + 2., 5.),
            bar,
            12.,
        );
        p.solid(
            75,
            id,
            Color::srgb_u8(134, 196, 130),
            Vec2::new(width * health, 3.),
            bar + Vec2::X * (width * (health - 1.) * 0.5),
            12.1,
        );
    }
}

use bevy::prelude::*;

use super::{Painter, north_angle};
use crate::{
    assets::Art,
    battle::{Battle, MOAT_INNER, MOAT_OUTER, Material, WALL_TILE_WIDTH},
    fort::{ExpeditionLaunch, GATE_POS, JEEP_POS, JEEP_SIZE},
};

const GATE_GROUP: u8 = 66;
const DEPARTURE_GROUP: u8 = 67;
const GATE_SLIDE_FRACTION: f32 = 0.92;

pub(super) fn gate(
    p: &mut Painter,
    art: &Art,
    material: Material,
    center: Vec2,
    texture_size: Vec2,
    opening: f32,
    tint: Color,
) {
    let post = match material {
        Material::Wood => &art.post,
        Material::Stone => &art.stone_post,
        Material::Metal => &art.metal_post,
    };
    let leaf = WALL_TILE_WIDTH * 0.5;
    for (index, side) in [-1., 1.].into_iter().enumerate() {
        let id = (index as u64) * 3;
        let left = index as f32 * texture_size.x * 0.5;
        p.sprite(
            GATE_GROUP,
            id,
            Sprite {
                image: art.gate.clone(),
                rect: Some(Rect::from_corners(
                    Vec2::new(left, 0.),
                    Vec2::new(left + texture_size.x * 0.5, texture_size.y),
                )),
                custom_size: Some(Vec2::new(leaf + 0.2, 28.)),
                color: tint,
                ..default()
            },
            center + Vec2::new(side * leaf * (0.5 + opening * GATE_SLIDE_FRACTION), 0.),
            3.92,
            0.,
        );
        let pillar = center + Vec2::X * side * (leaf + 0.5);
        p.image(
            GATE_GROUP,
            id + 1,
            post,
            Vec2::new(20., 37.),
            pillar,
            4.35,
            0.,
            tint,
        );
        p.image(
            GATE_GROUP,
            id + 2,
            &art.glow,
            Vec2::splat(22.),
            pillar + Vec2::new(0., -7.),
            4.36,
            0.,
            Color::srgba(1., 0.6, 0.25, 0.28 + opening * 0.38),
        );
    }
}

pub(super) fn approach(p: &mut Painter, art: &Art, battle: &Battle, tint: Color) {
    p.image(
        GATE_GROUP,
        6,
        &art.dirt,
        Vec2::new(66., 282.),
        GATE_POS - Vec2::Y * 90.,
        -17.5,
        0.,
        tint.with_alpha(0.52),
    );
    if battle.moat {
        let length = MOAT_OUTER - MOAT_INNER + 23.;
        let center = Vec2::new(GATE_POS.x, -(MOAT_INNER + MOAT_OUTER) * 0.5);
        let shade = tint.to_srgba().red;
        p.solid(
            GATE_GROUP,
            7,
            Color::srgb(0.21 * shade, 0.14 * shade, 0.097 * shade),
            Vec2::new(56., length + 4.),
            center,
            -15.9,
        );
        for plank in 0..12 {
            let grain = (0.32 + (plank as f32 * 2.7).sin() * 0.06) * shade;
            p.solid(
                GATE_GROUP,
                8 + plank,
                Color::srgb(grain, grain * 0.78, grain * 0.58),
                Vec2::new(53., length / 12. - 0.8),
                center + Vec2::Y * length * ((plank as f32 + 0.5) / 12. - 0.5),
                -15.8,
            );
        }
    }
}

pub(super) fn draw(p: &mut Painter, art: &Art, expedition: &ExpeditionLaunch, tint: Color) {
    let time = expedition.elapsed;
    if expedition.jeep {
        let pos = jeep_position(time);
        let motion = jeep_position(time + 0.025) - jeep_position(time - 0.025);
        let angle = north_angle(motion.try_normalize().unwrap_or(Vec2::NEG_Y));
        let alpha = (1. - (time - 3.45) / 0.75).clamp(0., 1.);
        let jitter = Vec2::X * (time * 37.).sin() * 0.65;
        for trail in 0..7 {
            let age = trail as f32 * 0.075;
            if time - age < 0.48 {
                continue;
            }
            p.image(
                DEPARTURE_GROUP,
                trail,
                &art.dirt,
                Vec2::new(27. + age * 38., 21. + age * 25.),
                jeep_position(time - age) + Vec2::new((trail as f32 * 2.8).sin() * 6., 23.),
                3.2,
                angle,
                Color::srgba(0.78, 0.67, 0.48, (0.43 - age * 0.71) * alpha),
            );
        }
        p.image(
            DEPARTURE_GROUP,
            7,
            &art.shadow,
            JEEP_SIZE * 1.15,
            pos + Vec2::new(3., -6.),
            3.3,
            angle,
            Color::srgba(0.08, 0.06, 0.04, alpha * 0.85),
        );
        p.image(
            DEPARTURE_GROUP,
            8,
            &art.jeep.idle,
            JEEP_SIZE,
            pos + jitter,
            3.5,
            angle,
            tint.with_alpha(alpha),
        );
        let forward = Vec2::from_angle(angle).rotate(Vec2::Y);
        for (index, offset) in [-9., 9.].into_iter().enumerate() {
            p.image(
                DEPARTURE_GROUP,
                9 + index as u64,
                &art.glow,
                Vec2::new(25., 49.),
                pos + forward * 39. + forward.perp() * offset,
                3.4,
                angle,
                Color::srgba(1., 0.85, 0.54, alpha * 0.29),
            );
        }
    } else {
        for scout in 0..expedition.route.spec().crew {
            let offset = if scout % 2 == 0 { -9. } else { 9. };
            let age = time - (scout / 2) as f32 * 0.19 - (scout % 2) as f32 * 0.08;
            let crossed = ((age - 0.45) / 2.9).clamp(0., 1.);
            let step = (age.max(0.) * 20.).sin();
            let pos = Vec2::new(
                GATE_POS.x + offset + step * 0.9,
                -161. - 364. * crossed + step * 1.2,
            );
            let alpha = (age * 5.).clamp(0., 1.) * (1. - (crossed - 0.83) / 0.17).clamp(0., 1.);
            p.image(
                DEPARTURE_GROUP,
                u64::from(scout),
                &art.expedition_scout,
                Vec2::new(12., 25. + step * 1.5),
                pos,
                3.5,
                std::f32::consts::PI + step * 0.08,
                tint.with_alpha(alpha),
            );
        }
    }
}

fn jeep_position(time: f32) -> Vec2 {
    let turn = ((time - 0.48) / 0.99).clamp(0., 1.);
    let ease = turn * turn * (3. - 2. * turn);
    let road = ((time - 1.47) / 2.73).clamp(0., 1.);
    let exit = Vec2::new(GATE_POS.x, -205.);
    Vec2::new(JEEP_POS.x.lerp(exit.x, ease), JEEP_POS.y.lerp(exit.y, turn))
        - Vec2::Y * (road * (0.53 + 0.47 * road)) * 365.
}

#[cfg(test)]
#[test]
fn jeep_fits_through_both_gates_during_the_departure() {
    use crate::{
        battle::FENCE,
        expeditions::Route,
        fort::{FENCE_GATE_CLOSE, FENCE_GATE_HALF_GAP, FORT_GATE_CLOSE},
    };

    let mut launch = ExpeditionLaunch {
        route: Route::Scout,
        dawn: 2,
        jeep: true,
        elapsed: 0.,
    };
    assert_eq!(jeep_position(0.), JEEP_POS);
    assert_eq!(launch.gate_open(FORT_GATE_CLOSE), 0.);
    for (gate_y, close_at, half_gap) in [
        (
            GATE_POS.y,
            FORT_GATE_CLOSE,
            WALL_TILE_WIDTH * 0.5 * GATE_SLIDE_FRACTION,
        ),
        (-FENCE, FENCE_GATE_CLOSE, FENCE_GATE_HALF_GAP),
    ] {
        let mut crossed = false;
        for frame in 0..273 {
            launch.elapsed = frame as f32 / 60.;
            let jeep = jeep_position(launch.elapsed);
            if (jeep.y - gate_y).abs() <= JEEP_SIZE.y / 2. {
                crossed = true;
                let gap = half_gap * launch.gate_open(close_at);
                assert!((jeep.x - GATE_POS.x).abs() + JEEP_SIZE.x * 0.5 <= gap);
            }
        }
        assert!(crossed);
        assert_eq!(launch.gate_open(close_at), 0.);
    }
}

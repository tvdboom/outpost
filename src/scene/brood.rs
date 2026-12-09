use bevy::prelude::*;

use super::{
    Painter, attack_pose,
    enemy_death::{corpse_opacity, smooth},
    enemy_depth, enemy_emergence, enemy_water, leap_pose, lighting, north_angle, rect,
};
use crate::{
    assets::{Art, BroodMotion},
    battle::{
        Battle, DeathOrigin, EMERGE_TIME, EMERGENCE_GROUND_OFFSET, Enemy, EnemyState, HIT_TIME,
        moat_clearance,
    },
    hive::Trait,
};

const CELL: u32 = 128;
const EMERGENCE_DUST_GROUP: u8 = 68;
const DEATH_ANIMATION: f32 = 0.94;

pub(super) fn draw(
    painter: &mut Painter,
    art: &Art,
    battle: &Battle,
    enemy: &Enemy,
    index: usize,
    map_scale: f32,
    hovered: bool,
) {
    let size = enemy.size();
    let airborne = enemy.kind.flies();
    let light = if battle.searchlight_clarity(enemy.pos).is_some() {
        1.
    } else {
        battle.light
    };
    let angle = north_angle(enemy.facing);
    let mut position = enemy.pos;
    // The cels include room for extended legs, wings and scattered limbs.
    let mut dimensions = Vec2::splat(size * 1.22 * 1.40);
    let mut opacity = 1.;
    let flight_height = size * 0.30;
    let mut height = if airborne { flight_height } else { 0. };
    let water = moat_clearance(battle.moat, enemy.pos);
    let wading = water.filter(|_| {
        !airborne
            && !matches!(
                enemy.state,
                EnemyState::Leap(_) | EnemyState::Emerging(_) | EnemyState::Dead(_)
            )
    });
    let mut ground_shadow = 0.52;
    let mut mirror = false;
    let (motion, progress) = match enemy.state {
        EnemyState::Advance
        | EnemyState::Breach { .. }
        | EnemyState::Assault { attack: None, .. } => {
            let motion = if airborne {
                height += size * 0.035 * (enemy.stride * std::f32::consts::TAU).cos();
                BroodMotion::Fly
            } else if wading.is_some() {
                BroodMotion::Swim
            } else if enemy.slow <= 0.
                && (enemy.haste || enemy.kind.spec().speed * enemy.adaptations.speed() >= 92.)
            {
                BroodMotion::Run
            } else {
                BroodMotion::Walk
            };
            (motion, enemy.stride)
        }
        EnemyState::Attack { time, .. }
        | EnemyState::Assault {
            attack: Some(time), ..
        } => {
            let progress = time / enemy.kind.spec().interval;
            let (_, offset, scale) = attack_pose(enemy, time);
            dimensions *= scale;
            position += offset;
            if airborne {
                let contact = (progress - 0.48).abs();
                height *= (contact
                    * if enemy.kind.ability() == Trait::Dive {
                        2.8
                    } else {
                        3.8
                    })
                .clamp(0.06, 1.);
            }
            (BroodMotion::Attack, progress)
        }
        EnemyState::Leap(leap) => {
            let (_, offset, scale) = leap_pose(enemy, leap);
            height += offset.y;
            dimensions *= scale;
            (BroodMotion::Leap, leap.progress)
        }
        EnemyState::Emerging(time) => {
            let progress = (time / EMERGE_TIME).clamp(0., 1.);
            let exposed = ((progress - 0.12) / 0.88).clamp(0., 1.);
            let opening = enemy.pos - enemy.facing * size * EMERGENCE_GROUND_OFFSET;
            enemy_emergence::draw_ground(
                painter,
                art,
                enemy.id,
                opening,
                size,
                angle,
                smooth(progress / 0.38),
                1.,
                light,
            );
            opacity = smooth(exposed * 14.);
            ground_shadow *= exposed * exposed;
            for (puff, start, side) in [(0, 0.05, 0.9), (1, 0.27, -1.), (2, 0.53, 0.45)] {
                let dust = (progress - start) / 0.40;
                if (0. ..1.).contains(&dust) {
                    painter.image(
                        EMERGENCE_DUST_GROUP,
                        enemy.id * 3 + puff,
                        &art.dirt,
                        Vec2::new(0.48, 0.34) * size * (0.7 + dust * 0.7),
                        opening
                            + (enemy.facing.perp() * side - enemy.facing * 0.22)
                                * size
                                * dust
                                * 0.46,
                        3.39 + enemy_depth(enemy.pos.y),
                        angle + side * dust,
                        lighting(light, 0.72, smooth(dust / 0.17) * (1. - dust) * 0.67),
                    );
                }
            }
            (BroodMotion::Emerge, exposed)
        }
        EnemyState::Dead(time) => {
            let fall = (time / 0.28).clamp(0., 1.);
            if let DeathOrigin::Leap(leap) = enemy.death_origin {
                height = leap_pose(enemy, leap).1.y;
            }
            height *= 1. - fall * fall;
            opacity = corpse_opacity(time, enemy.corpse_lifetime());
            ground_shadow *= 1. - fall * 0.45;
            mirror = enemy.id % 2 == 0;
            (BroodMotion::Die, time / DEATH_ANIMATION)
        }
    };

    let ground_z = 3.3 + enemy_depth(enemy.pos.y);
    if enemy.available()
        && matches!(
            enemy.kind.ability(),
            Trait::Guard | Trait::Rally | Trait::Queen
        )
    {
        let pulse = (battle.total_time * 2.8).sin() * 0.5 + 0.5;
        let color = match enemy.kind.ability() {
            Trait::Guard => Color::srgba(0.48, 0.59, 0.45, 0.13 + pulse * 0.08),
            Trait::Queen => Color::srgba(0.56, 0.23, 0.19, 0.18 + pulse * 0.10),
            _ => Color::srgba(0.60, 0.47, 0.25, 0.13 + pulse * 0.08),
        };
        painter.image(
            8,
            enemy.id * 2 + 1,
            &art.glow,
            Vec2::splat(177. + pulse * 18.),
            enemy.pos,
            2.9,
            0.,
            color,
        );
    }
    let tint = if enemy.damage_flash > 0. {
        Color::srgba(
            1.,
            0.85 - enemy.damage_flash / HIT_TIME * 0.25,
            0.77,
            opacity,
        )
    } else {
        lighting(light, 0.85, opacity)
    };
    let layer = if airborne && height > 5. {
        10.1
    } else {
        ground_z
    };
    let frames = motion.frames();
    let frame = ((progress * frames as f32) as usize).min(frames - 1);
    let sprite = Sprite {
        image: art.brood_motions[motion as usize].clone(),
        rect: Some(rect(CELL, CELL, frames as u32, index * frames + frame)),
        custom_size: Some(dimensions),
        color: tint,
        flip_x: mirror,
        ..default()
    };

    match (enemy.state, water, wading) {
        (EnemyState::Dead(time), Some(clearance), _) if height <= 0. => {
            let fall_time = if airborne || matches!(enemy.death_origin, DeathOrigin::Leap(_)) {
                0.28
            } else {
                0.
            };
            enemy_water::draw_brood_sinking(
                painter,
                art,
                enemy,
                sprite,
                time - fall_time,
                clearance,
                light,
            );
        }
        (_, _, Some(clearance)) => {
            enemy_water::draw_wading(
                painter, art, enemy, sprite, position, layer, angle, clearance, light,
            );
        }
        _ => {
            painter.image(
                8,
                enemy.id * 2,
                &art.shadow,
                Vec2::new(0.78, 0.66) * size,
                enemy.pos - Vec2::new(5., 5.),
                ground_z - 0.14,
                angle,
                Color::srgba(0., 0., 0., ground_shadow * opacity / (1. + height * 0.014)),
            );
            painter.sprite(
                9,
                enemy.id,
                sprite,
                position + Vec2::Y * height,
                layer,
                angle,
            );
        }
    }

    painter.enemy_health(
        enemy,
        position + Vec2::Y * (height + size * 0.46 + 4.),
        map_scale,
        hovered,
    );
}

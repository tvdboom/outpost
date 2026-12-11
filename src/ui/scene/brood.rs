use bevy::prelude::*;

use super::{
    Painter, enemy_depth, enemy_emergence, enemy_water, leap_pose, lighting, north_angle, rect,
    trap_fire,
};
use crate::utils::math::smoothstep;
use crate::{
    combat::{
        Battle, DeathOrigin, EMERGE_TIME, Enemy, EnemyBurrow, EnemyState, FENCE, FencePanel,
        HIT_TIME, Kind, moat_clearance,
    },
    hive::{
        Trait,
        animation::{ATTACK_IMPACT, AttackPhase, BROOD_BREAKS_SURFACE, BroodMotion},
    },
    ui::assets::Art,
};

const CELL: u32 = BroodMotion::CELL;
const DEATH_ANIMATION: f32 = 0.94;
const CORPSE_FADE_TIME: f32 = 1.15;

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
    let mut angle = north_angle(enemy.facing);
    let mut position = enemy.pos;
    // The cels include room for extended legs, wings and scattered limbs.
    let mut dimensions = Vec2::splat(size * 1.22 * 1.40);
    let mut opacity = 1.;
    let flight_height = size * 0.30;
    let mut height = if airborne { flight_height } else { 0. };
    let water = match enemy.state {
        EnemyState::Dead(_) => enemy.death_water_clearance(battle.moat),
        _ => moat_clearance(battle.moat, enemy.pos),
    };
    let wading = water.filter(|_| {
        !airborne
            && !matches!(
                enemy.state,
                EnemyState::Leap(_) | EnemyState::Dead(_) | EnemyState::Burrowing(_)
            )
    });
    let mut ground_shadow = 0.52;
    let mut shadow_position = enemy.pos;
    let mut mirror = false;
    let mut over_fence = false;
    let (motion, progress) = match enemy.state {
        EnemyState::Advance
        | EnemyState::Breach { .. }
        | EnemyState::Assault { attack: None, .. } => {
            if enemy.oversteps_barriers()
                && battle.fence.has_standing_panels()
                && battle
                    .fence
                    .panel_integrity(FencePanel::at_contact(enemy.pos))
                    > 0.
            {
                let crossing = 1. - (enemy.pos.abs().max_element() - FENCE).abs() / (size * 0.29);
                height += smoothstep(crossing) * 13.;
                over_fence = crossing > 0.35;
            }
            let motion = if airborne {
                height += size * 0.035 * (enemy.stride * std::f32::consts::TAU).cos();
                BroodMotion::Fly
            } else if wading.is_some() {
                BroodMotion::Swim
            } else if enemy.slow <= 0.
                && (enemy.haste
                    || enemy.kind.spec().speed * enemy.adaptations.speed(enemy.kind) >= 92.)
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
            let progress = (time / enemy.kind.spec().interval).clamp(0., 1.);
            if airborne {
                let (advance, lift, bank) = flight_strike(enemy.kind, progress);
                let offset = enemy.facing * (size * advance);
                position += offset;
                shadow_position += offset;
                height += size * lift;
                angle += if enemy.id.is_multiple_of(2) {
                    bank
                } else {
                    -bank
                };
            } else if enemy.kind == Kind::WoodAnt {
                let (offset, scale) = bark_ripper_bite(enemy, progress);
                position += offset;
                dimensions *= scale;
            }
            (BroodMotion::Attack, progress)
        }
        EnemyState::Leap(leap) => {
            let (offset, scale) = leap_pose(enemy, leap);
            height += offset.y;
            dimensions *= scale;
            (BroodMotion::Leap, leap.progress)
        }
        EnemyState::Emerging(time) => {
            let progress = (time / EMERGE_TIME).clamp(0., 1.);
            enemy_emergence::draw_surface(painter, art, enemy, progress, light, battle.moat);
            let standing = smoothstep((progress - BROOD_BREAKS_SURFACE) / 0.60);
            if airborne {
                height = (flight_height + size * 0.035) * smoothstep((progress - 0.62) / 0.38);
            }
            ground_shadow *= standing;
            shadow_position = enemy.emergence_pos().lerp(enemy.pos, standing);
            (BroodMotion::Emerge, progress)
        }
        EnemyState::Burrowing(burrow) => {
            let dive = (burrow.progress / EnemyBurrow::DIVE_END).min(1.);
            let rise = 1. - dive * (1. - BROOD_BREAKS_SURFACE);
            if dive < 1. {
                enemy_emergence::draw_surface(painter, art, enemy, rise, light, battle.moat);
            }
            ground_shadow *= 1. - smoothstep(dive);
            (BroodMotion::Emerge, rise)
        }
        EnemyState::Dead(time) => {
            let fall = (time / 0.28).clamp(0., 1.);
            if let DeathOrigin::Leap(leap) = enemy.death_origin {
                height = leap_pose(enemy, leap).0.y;
            }
            height *= 1. - fall * fall;
            opacity = smoothstep((enemy.corpse_lifetime() - time) / CORPSE_FADE_TIME);
            ground_shadow *= 1. - fall * 0.45;
            mirror = enemy.id.is_multiple_of(2);
            (BroodMotion::Die, time / DEATH_ANIMATION)
        }
    };

    let ground_z = 3.3 + enemy_depth(enemy.pos.y);
    if enemy.available()
        && let Some(radius) = enemy.aura_radius()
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
            Vec2::splat(radius * (1.07 + pulse * 0.11)),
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
    let layer = if airborne && (height > 5. || motion == BroodMotion::Attack) {
        10.1
    } else if over_fence {
        3.88 + enemy_depth(enemy.pos.y)
    } else {
        ground_z
    };
    let frames = motion.frames() as usize;
    let frame = if motion == BroodMotion::Attack {
        (progress * (frames - 1) as f32).round() as usize
    } else {
        ((progress * frames as f32) as usize).min(frames - 1)
    };
    let sprite = Sprite {
        image: art.brood_motions[motion as usize].clone(),
        rect: Some(rect(CELL, CELL, motion.columns(), index * frames + frame)),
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
                shadow_position - Vec2::new(5., 5.),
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

    if enemy.available() && enemy.burn > 0. {
        trap_fire::draw_burning_enemy(
            painter,
            art,
            enemy,
            position + Vec2::Y * height,
            layer,
            battle.total_time,
        );
    }

    painter.enemy_health(
        enemy,
        position + Vec2::Y * (height + size * 0.46 + 4.),
        map_scale,
        hovered,
    );
}

fn flight_strike(kind: Kind, progress: f32) -> (f32, f32, f32) {
    let AttackPhase {
        load,
        strike,
        recoil,
    } = AttackPhase::at(progress, ATTACK_IMPACT);
    // Forward travel, height above the cruising plane, and roll projected into the view.
    match kind {
        Kind::FireWasp => (
            0.32 * strike - 0.10 * load - 0.055 * recoil,
            0.065 * load - 0.19 * strike + 0.070 * recoil,
            0.055 * load - 0.045 * recoil,
        ),
        Kind::DiveDragonfly => (
            0.36 * strike - 0.135 * load - 0.080 * recoil,
            0.200 * load - 0.27 * strike + 0.105 * recoil,
            0.055 * strike - 0.075 * recoil,
        ),
        Kind::LanternMoth => (
            0.26 * strike - 0.075 * load - 0.045 * recoil,
            0.120 * load - 0.215 * strike + 0.045 * recoil,
            0.17 * load + 0.09 * strike - 0.13 * recoil,
        ),
        _ => (0., 0., 0.),
    }
}

fn bark_ripper_bite(enemy: &Enemy, progress: f32) -> (Vec2, Vec2) {
    let brace = ATTACK_IMPACT * 0.65;
    let lean = if progress < brace {
        -smoothstep(progress / brace)
    } else if progress < ATTACK_IMPACT {
        2. * ((progress - brace) / (ATTACK_IMPACT - brace)).powi(2) - 1.
    } else {
        1. - smoothstep((progress - ATTACK_IMPACT) / (1. - ATTACK_IMPACT))
    };
    let stretch = lean * 0.12;
    let offset = enemy.facing * (enemy.size() * 0.26 * stretch);
    let scale = Vec2::new(1. - 0.22 * stretch, 1. + stretch);
    (offset, scale)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flying_brood_pull_back_before_contact_and_recover_to_hover() {
        for kind in Kind::HIVE.into_iter().filter(|kind| kind.flies()) {
            assert_eq!(flight_strike(kind, 0.), (0., 0., 0.), "{kind:?}");
            assert_eq!(flight_strike(kind, 1.), (0., 0., 0.), "{kind:?}");
            let (windup, rise, _) = flight_strike(kind, ATTACK_IMPACT * 0.67);
            assert!(windup < 0. && rise > 0., "{kind:?}");
            let (lunge, dip, _) = flight_strike(kind, ATTACK_IMPACT);
            assert!(lunge > 0.2 && (-0.30..-0.15).contains(&dip), "{kind:?}");
            let (pull_out, climb, _) = flight_strike(kind, ATTACK_IMPACT + 0.205);
            assert!(pull_out < 0. && climb > 0., "{kind:?}");
        }
    }
}

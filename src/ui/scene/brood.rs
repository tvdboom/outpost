use bevy::{asset::RenderAssetUsages, image::ImageLoaderSettings, prelude::*};

use super::{
    Painter, brood_abilities::web, enemy_depth, enemy_emergence, enemy_water, leap_pose, lighting,
    north_angle, rect, trap_fire,
};
use crate::utils::{math::smoothstep, paths::image_path};
use crate::{
    combat::{
        Battle, DAWN_CORPSE_FADE_TIME, DeathOrigin, EMERGE_TIME, Enemy, EnemyBurrow, EnemyState,
        FENCE, FencePanel, HIT_TIME, Kind, moat_clearance,
    },
    hive::{
        Trait,
        animation::{
            ATTACK_IMPACT, AttackPhase, BROOD_BREAKS_SURFACE, BroodDetailSheet, BroodMotion,
            FLIGHT_LIFTOFF, flying_brood_rise,
        },
    },
    ui::assets::Art,
};

const DEATH_ANIMATION: f32 = 0.94;
const CORPSE_FADE_TIME: f32 = 1.15;
// The cels include room for extended legs, wings and scattered limbs.
const SPRITE_SCALE: f32 = 1.22 * 1.40;

#[derive(Default)]
pub(super) struct DetailSheets(
    [Option<[Handle<Image>; BroodDetailSheet::ALL.len()]>; Kind::HIVE.len()],
);

type ReadySheets = [Option<Handle<Image>>; BroodDetailSheet::ALL.len()];

impl DetailSheets {
    pub(super) fn clear(&mut self) {
        self.0.fill(None);
    }

    pub(super) fn ready(
        &mut self,
        server: &AssetServer,
        enemies: &[Enemy],
        pixels_per_world_unit: f32,
    ) -> [ReadySheets; Kind::HIVE.len()] {
        let mut sizes = [0_f32; Kind::HIVE.len()];
        for enemy in enemies {
            let size = &mut sizes[enemy.kind.brood_index()];
            *size = size.max(enemy.size());
        }
        std::array::from_fn(|index| {
            let sheets = &mut self.0[index];
            let screen_size = sizes[index] * SPRITE_SCALE * pixels_per_world_unit;
            if screen_size == 0. {
                *sheets = None;
            } else if screen_size >= BroodMotion::CELL as f32 * 0.90 {
                // Load before a strike or leap can stretch the sprite past its base resolution.
                sheets.get_or_insert_with(|| {
                    BroodDetailSheet::ALL.map(|sheet| {
                        server
                            .load_builder()
                            .with_settings(|settings: &mut ImageLoaderSettings| {
                                settings.asset_usage = RenderAssetUsages::RENDER_WORLD;
                            })
                            .load(image_path(format!("art/hive/{}", sheet.name(index))))
                    })
                });
            }
            let Some(sheets) = sheets else {
                return [const { None }; BroodDetailSheet::ALL.len()];
            };
            sheets
                .each_ref()
                .map(|sheet| server.is_loaded(sheet).then(|| sheet.clone()))
        })
    }
}

pub(super) fn visible_position(enemy: &Enemy) -> Vec2 {
    match enemy.state {
        EnemyState::Burrowing(burrow)
            if enemy.kind == Kind::SlateCentipede && burrow.progress >= EnemyBurrow::DIVE_END =>
        {
            burrow.landing
        }
        _ => enemy.pos,
    }
}

pub(super) fn draw(
    painter: &mut Painter,
    art: &Art,
    battle: &Battle,
    enemy: &Enemy,
    detail: &ReadySheets,
    map_scale: f32,
    hovered: bool,
) {
    let size = enemy.size();
    let airborne = enemy.kind.flies();
    let light = if battle
        .searchlight_clarity(visible_position(enemy))
        .is_some()
    {
        1.
    } else {
        battle.light
    };
    let mut angle = north_angle(enemy.facing) - enemy.flight_bank() * 0.44;
    let mut position = enemy.pos;
    let mut dimensions = Vec2::splat(size * SPRITE_SCALE);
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
    let mut head_crop = 0.;
    let web_attack = enemy.web_attack();
    let (motion, progress) = match enemy.state {
        EnemyState::Assault { .. } if web_attack.is_some() => {
            let (progress, shift, lift) = web::spider_pose(web_attack.unwrap());
            position += enemy.facing * (size * shift);
            height += size * lift;
            (BroodMotion::Attack, progress)
        }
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
                let (launch_height, launch_roll) = enemy.passenger_launch_pose();
                height += launch_height;
                angle += launch_roll;
                dimensions.x *= 1. - enemy.flight_bank().abs() * 0.18;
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
            let rise = if airborne {
                let takeoff = ((progress - FLIGHT_LIFTOFF) / (1. - FLIGHT_LIFTOFF)).clamp(0., 1.);
                let bob = size * 0.035 * (takeoff * std::f32::consts::TAU).cos();
                height = (flight_height + bob) * smoothstep(takeoff);
                flying_brood_rise(progress)
            } else {
                progress
            };
            let opening =
                enemy_emergence::draw_surface(painter, art, enemy, rise, light, battle.moat);
            let standing = smoothstep((rise - BROOD_BREAKS_SURFACE) / 0.60);
            position += (opening - enemy.emergence_pos()) * (1. - standing);
            ground_shadow *= standing;
            shadow_position = opening.lerp(enemy.pos, standing);
            if enemy.kind == Kind::SlateCentipede {
                let climb =
                    ((rise - BROOD_BREAKS_SURFACE) / (1. - BROOD_BREAKS_SURFACE)).clamp(0., 1.);
                let strain = (climb * std::f32::consts::PI).sin();
                let ripple = (climb * std::f32::consts::TAU * 1.5).sin() * strain;
                position += enemy.facing * size * 0.09 * strain;
                dimensions.x *= 1. - strain * 0.12;
                height += size * 0.04 * strain;
                angle += ripple * 0.09;
            }
            (BroodMotion::Emerge, progress)
        }
        EnemyState::Burrowing(burrow) if enemy.kind == Kind::SlateCentipede => {
            if burrow.progress >= EnemyBurrow::DIVE_END {
                enemy_emergence::draw_tunnel_exit(painter, art, enemy, burrow, light, battle.moat);
                return;
            }
            let dive = burrow.progress / EnemyBurrow::DIVE_END;
            let opening = enemy.burrow_entry();
            let fit = enemy_emergence::draw_surface_at(
                painter,
                art,
                enemy,
                opening,
                dive,
                light,
                battle.moat,
            );
            let brace = smoothstep(dive / 0.27);
            head_crop = smoothstep((dive - 0.16) / 0.84);
            position += (fit - opening) * head_crop;
            position += enemy.facing * dimensions.y * (0.09 * brace + 0.26 * head_crop);
            dimensions.x *= 1. - 0.22 * head_crop;
            shadow_position = position;
            ground_shadow *= 1. - head_crop;
            angle += 0.09 * (dive * std::f32::consts::TAU).sin();
            (BroodMotion::Run, (enemy.stride + dive * 0.7).fract())
        }
        EnemyState::Burrowing(burrow) => {
            let dive = (burrow.progress / EnemyBurrow::DIVE_END).min(1.);
            let rise = 1. - dive * (1. - BROOD_BREAKS_SURFACE);
            if dive < 1. {
                let opening =
                    enemy_emergence::draw_surface(painter, art, enemy, rise, light, battle.moat);
                let sinking = smoothstep(dive);
                position += (opening - enemy.emergence_pos()) * sinking;
                shadow_position = enemy.pos.lerp(opening, sinking);
                ground_shadow *= 1. - sinking;
            } else {
                ground_shadow = 0.;
            }
            (BroodMotion::Emerge, rise)
        }
        EnemyState::Dead(time) => {
            let fall = (time / 0.28).clamp(0., 1.);
            if let DeathOrigin::Leap(leap) = enemy.death_origin {
                height = leap_pose(enemy, leap).0.y;
            }
            height *= 1. - fall * fall;
            let dawn_age = battle.dawn_corpse_age.unwrap_or(0.);
            let age_before_fade = time - dawn_age;
            opacity = smoothstep((enemy.corpse_lifetime() - age_before_fade) / CORPSE_FADE_TIME)
                * (1. - smoothstep(dawn_age / DAWN_CORPSE_FADE_TIME));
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
    let index = enemy.kind.brood_index();
    let cell = BroodDetailSheet::cell(index);
    let detailed_sprite =
        BroodDetailSheet::ALL
            .into_iter()
            .zip(detail)
            .find_map(|(layout, sheet)| {
                let offset = layout.offset(motion, index, airborne)?;
                Some((
                    sheet.as_ref()?,
                    rect(cell, cell, BroodDetailSheet::COLUMNS, offset + frame),
                ))
            });
    let (image, mut texture_rect) = detailed_sprite.unwrap_or_else(|| {
        let cell = BroodMotion::CELL;
        (
            &art.brood_motions[motion as usize],
            rect(cell, cell, motion.columns(), index * frames + frame),
        )
    });
    if head_crop > 0. {
        texture_rect.min.y += texture_rect.height() * head_crop;
        dimensions.y *= 1. - head_crop;
    }
    let sprite = Sprite {
        image: image.clone(),
        rect: Some(texture_rect),
        custom_size: Some(dimensions),
        color: tint,
        flip_x: mirror,
        ..default()
    };

    let shell = if enemy.available() {
        enemy.shell_extension()
    } else {
        0.
    };
    let body_depth = match (enemy.state, water, wading) {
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
            )
        }
        (_, _, Some(clearance)) => enemy_water::draw_wading(
            painter, art, enemy, sprite, position, layer, angle, clearance, light,
        ),
        _ => {
            let body_depth = painter.brood_body(
                enemy,
                sprite,
                position + Vec2::Y * height,
                layer + smoothstep(shell) * 0.12,
                angle,
            );
            painter.image(
                8,
                enemy.id * 2,
                &art.shadow,
                Vec2::new(0.78, 0.66) * size,
                shadow_position - Vec2::new(5., 5.),
                ground_z.min(body_depth) - 0.14,
                angle,
                Color::srgba(0., 0., 0., ground_shadow * opacity / (1. + height * 0.014)),
            );
            body_depth
        }
    };

    if shell > 0. {
        super::brood_abilities::bastion_shell(
            painter,
            art,
            enemy,
            position + Vec2::Y * height,
            body_depth,
            angle,
            tint,
        );
    }

    if let Some(attack) = web_attack {
        let jaws = enemy.web_mouth() + (position - enemy.pos) + Vec2::Y * height;
        web::draw(painter, art, battle, enemy, attack, jaws);
    }

    if airborne && height > 5. && enemy.available() {
        super::brood_abilities::bank_trail(
            painter,
            art,
            enemy,
            position + Vec2::Y * height,
            body_depth,
        );
        let fly = BroodMotion::Fly;
        for (index, offset) in [-0.28, 0., 0.28]
            .into_iter()
            .take(enemy.passenger_count() as usize)
            .enumerate()
        {
            let frame = (enemy.stride * fly.frames() as f32) as usize;
            let source = Kind::FireWasp.brood_index() * fly.frames() as usize + frame;
            let cell = BroodMotion::CELL;
            painter.sprite(
                82,
                enemy.id * 3 + index as u64,
                Sprite {
                    image: art.brood_motions[fly as usize].clone(),
                    rect: Some(rect(cell, cell, fly.columns(), source)),
                    custom_size: Some(Vec2::splat(size * 0.49)),
                    color: tint,
                    ..default()
                },
                position + (Vec2::Y * height + enemy.facing.perp() * size * offset)
                    - enemy.facing * size * (0.32 - offset.abs() * 0.26),
                body_depth - 0.04,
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
            body_depth,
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
            0.10 * strike - 0.14 * load - 0.11 * recoil,
            0.19 * load + 0.045 * strike + 0.09 * recoil,
            0.09 * load - 0.08 * recoil,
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
        Kind::Flintwing => (
            0.28 * strike - 0.09 * load - 0.07 * recoil,
            0.140 * load - 0.22 * strike + 0.080 * recoil,
            0.07 * load - 0.06 * recoil,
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
    fn every_brood_has_detailed_frames_for_its_map_animations() {
        for kind in Kind::HIVE {
            let index = kind.brood_index();
            let cell = BroodDetailSheet::cell(index);
            assert!(cell > BroodMotion::CELL);
            for sheet in BroodDetailSheet::ALL {
                let frames: u32 = sheet
                    .motions(index, kind.flies())
                    .iter()
                    .map(|m| m.frames())
                    .sum();
                assert!(
                    frames.div_ceil(BroodDetailSheet::COLUMNS) * cell <= 4096,
                    "{kind:?}"
                );
            }
            assert_eq!(
                BroodDetailSheet::Travel
                    .offset(BroodMotion::Leap, index, kind.flies())
                    .is_some(),
                kind.ability() == Trait::Leap
            );
        }
    }

    #[test]
    fn flying_brood_wind_up_and_recover_for_their_own_attacks() {
        for kind in Kind::HIVE.into_iter().filter(|kind| kind.flies()) {
            assert_eq!(flight_strike(kind, 0.), (0., 0., 0.), "{kind:?}");
            assert_eq!(flight_strike(kind, 1.), (0., 0., 0.), "{kind:?}");
            let (windup, rise, _) = flight_strike(kind, ATTACK_IMPACT * 0.67);
            assert!(windup < 0. && rise > 0., "{kind:?}");
            let (lunge, dip, _) = flight_strike(kind, ATTACK_IMPACT);
            if kind == Kind::FireWasp {
                assert!(
                    lunge > 0. && dip > 0.,
                    "the cinder lance fires while hovering"
                );
            } else {
                assert!(lunge > 0.2 && (-0.30..-0.15).contains(&dip), "{kind:?}");
            }
            let (pull_out, climb, _) = flight_strike(kind, ATTACK_IMPACT + 0.205);
            assert!(pull_out < 0. && climb > 0., "{kind:?}");
        }
    }
}

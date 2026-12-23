use bevy::prelude::*;

use super::{Art, Painter, rect, smoothstep};
use crate::{
    combat::{BloomStage, Enemy, Fx, FxKind},
    hive::Culture,
};

pub(super) mod web;

const ABILITY_EFFECTS: u8 = 85;
const CULTURE_SPORES: u8 = 90;

pub(super) fn spores(
    painter: &mut Painter,
    art: &Art,
    enemy: &Enemy,
    stage: BloomStage,
    time: f32,
) {
    let (tint, seeds) = match stage {
        BloomStage::Spores => (Color::srgb(0.52, 0.84, 1.), 1),
        BloomStage::Hatch(_) => (Color::srgb(1., 0.7, 0.22), 2),
        BloomStage::Acid => (Color::srgb(0.69, 1., 0.24), 3),
    };
    let phase = time * 3. + (enemy.id % 37) as f32;
    let pos = enemy.pos + Vec2::Y * (6. + phase.sin() * 2.);
    painter.image(
        CULTURE_SPORES,
        enemy.id * 4,
        &art.glow,
        Vec2::splat(35. + phase.sin() * 6.),
        pos,
        8.44,
        0.,
        tint.with_alpha(0.70),
    );
    for i in 0..seeds {
        let offset =
            Vec2::from_angle(phase * 0.4 + std::f32::consts::TAU * i as f32 / seeds as f32)
                * if seeds == 1 { 0. } else { 5. };
        painter.image(
            CULTURE_SPORES,
            enemy.id * 4 + i + 1,
            &art.glow,
            Vec2::new(9., 14.),
            pos + offset,
            8.45,
            offset.x * 0.09,
            tint,
        );
    }
}

pub(super) fn bastion_shell(
    painter: &mut Painter,
    art: &Art,
    enemy: &Enemy,
    body: Vec2,
    depth: f32,
    angle: f32,
    tint: Color,
) {
    let heading = Vec2::from_angle(angle);
    let gait = enemy.stride * std::f32::consts::TAU;
    // The rear plates tuck under the front plates when the shell folds.
    let plates = [
        (
            Vec2::new(11., 0.),
            Vec2::new(36., -18.),
            Vec2::new(44., 51.),
            0.78,
        ),
        (
            Vec2::new(10., -11.),
            Vec2::new(37., -37.),
            Vec2::new(47., 53.),
            0.39,
        ),
        (
            Vec2::new(8., -18.),
            Vec2::new(29., -56.),
            Vec2::new(40., 51.),
            0.14,
        ),
    ];
    for (index, (folded, extended, size, sweep)) in plates.into_iter().enumerate() {
        let delay = index as f32 * 0.16;
        let open = smoothstep((enemy.shell_extension() - delay) / (1. - delay));
        if open <= 0. {
            continue;
        }
        for (side_index, side) in [-1., 1.].into_iter().enumerate() {
            let flex = (gait - index as f32 * 0.6 + side).sin() * open;
            let flare = (open * std::f32::consts::PI).sin();
            let local = (folded.lerp(extended, open) + Vec2::new(flex + flare * 5., flex * 1.4))
                * Vec2::new(side, 1.);
            let center = body + heading.rotate(local);
            let rotation = angle + side * (open * sweep + flare * 0.22 + flex * 0.035);
            let id = enemy.id * 6 + (index * 2 + side_index) as u64;
            // A moving contact shadow on the escorts makes the canopy's height legible.
            if open > 0.25 {
                painter.image(
                    91,
                    id,
                    &art.shadow,
                    size * 1.22,
                    center - Vec2::Y * 4.,
                    depth - 0.055,
                    rotation,
                    Color::BLACK.with_alpha(0.55 * open),
                );
            }
            painter.sprite(
                80,
                id,
                Sprite {
                    image: art.bastion_plates.clone(),
                    rect: Some(rect(128, 128, 3, index)),
                    custom_size: Some(size * Vec2::new(0.35 + open * 0.65, 0.66 + open * 0.34)),
                    color: tint.with_alpha(tint.alpha() * smoothstep(open * 5.)),
                    flip_x: side < 0.,
                    ..default()
                },
                center,
                depth - 0.015 - index as f32 * 0.013,
                rotation,
            );
        }
    }
}

pub(super) fn draw(painter: &mut Painter, art: &Art, fx: &Fx, t: f32) {
    match fx.kind {
        FxKind::NeedleVolley => needle_volley(painter, art, fx, t),
        FxKind::NeedleSuppression => needle_impact(painter, art, fx, t),
        FxKind::Spit | FxKind::AcidLob | FxKind::EtchingSpit => liquid(painter, art, fx, t),
        FxKind::ShellImpact => deflect(painter, art, fx, t),
        FxKind::Corrosion => corrosion(painter, art, fx, t),
        FxKind::SporeCloud | FxKind::CulturePulse(_) => culture(painter, art, fx, t),
        FxKind::ScaleCloud => scale_cloud(painter, art, fx, t),
        FxKind::TunnelPassage { entry } => tunnel(painter, art, fx, entry, t),
        _ => unreachable!("only brood ability effects use this renderer"),
    }
}

fn culture(painter: &mut Painter, art: &Art, fx: &Fx, t: f32) {
    let cloud = matches!(fx.kind, FxKind::SporeCloud);
    let color = match fx.kind {
        FxKind::SporeCloud => Color::srgb(0.48, 0.82, 1.),
        FxKind::CulturePulse(Culture::Pact) => Color::srgb(1., 0.26, 0.16),
        FxKind::CulturePulse(Culture::Molt) => Color::srgb(0.42, 1., 0.64),
        FxKind::CulturePulse(Culture::Rush) => Color::srgb(0.85, 0.62, 1.),
        _ => Color::srgb(1., 0.75, 0.32),
    };
    let fade = smoothstep((1. - t) * if cloud { 6. } else { 1.2 });
    let radius = fx.size * if cloud { smoothstep(t * 14.) } else { t.sqrt() };
    painter.image(
        ABILITY_EFFECTS,
        fx.id * 16,
        &art.glow,
        Vec2::splat(radius * 2.6),
        fx.pos,
        3.06,
        0.,
        color.with_alpha(fade * 0.39),
    );
    for i in 1..=12 {
        let angle = std::f32::consts::TAU * i as f32 / 12. + t * 1.4;
        let dir = Vec2::from_angle(angle);
        let point = fx.pos + dir * radius * (0.95 + 0.05 * (angle * 4. + t * 12.).cos());
        painter.image(
            ABILITY_EFFECTS,
            fx.id * 16 + i,
            &art.glow,
            if cloud {
                Vec2::new(18., 64.)
            } else {
                Vec2::new(17., 6.)
            },
            point,
            8.48,
            angle,
            color.with_alpha(fade * if cloud { 0.46 } else { 1. }),
        );
    }
}

pub(super) fn bank_trail(
    painter: &mut Painter,
    art: &Art,
    enemy: &Enemy,
    position: Vec2,
    depth: f32,
) {
    let bank = enemy.flight_bank();
    let intensity = smoothstep((bank.abs() - 0.18) / 0.82);
    if intensity <= 0. {
        return;
    }
    let size = enemy.size();
    let tangent = enemy.facing.perp();
    let sweep = enemy.facing + tangent * bank * 0.88;
    for (index, side) in [-1., 1.].into_iter().enumerate() {
        let trailing = 0.56 + side * bank * 0.12;
        painter.image(
            81,
            enemy.id * 2 + index as u64,
            &art.glow,
            Vec2::new(size * (0.90 + intensity * 0.48), size * 0.073),
            position - sweep * (size * trailing) + tangent * (side * size * 0.23),
            depth - 0.1,
            (sweep - tangent * side * 0.09).to_angle(),
            Color::srgba(0.66, 0.87, 0.96, intensity * 0.76),
        );
    }
}

fn needle_volley(painter: &mut Painter, art: &Art, fx: &Fx, t: f32) {
    let tangent = fx.facing.perp();
    let source = fx.pos - fx.facing * fx.size + Vec2::Y * 12.;
    for (index, side) in [0., -1., 1.].into_iter().enumerate() {
        let progress = ((t - index as f32 * 0.075) / (1. - index as f32 * 0.075)).clamp(0., 1.);
        if progress == 0. {
            continue;
        }
        // Draw the shaft along the last part of the fan-shaped trajectory.
        let path = |t: f32| {
            source.lerp(fx.pos + tangent * side * 3., t)
                + tangent * (side * 13. * (t * std::f32::consts::PI).sin())
        };
        let tip = path(progress);
        let tail = path((progress - (22. - 2. * index as f32) / fx.size.max(1.)).max(0.));
        let length = tip.distance(tail);
        let angle = (tip - tail).to_angle();
        let fade = 1. - progress * 0.2;
        painter.image(
            ABILITY_EFFECTS,
            fx.id * 16 + index as u64,
            &art.glow,
            Vec2::new(length * 1.7, 7.),
            tail.lerp(tip, 0.58),
            9.18,
            angle,
            Color::srgba(0.95, 0.62, 0.35, fade * 0.88),
        );
        painter.sprite(
            ABILITY_EFFECTS,
            fx.id * 16 + 4 + index as u64,
            Sprite::from_color(Color::srgba(1., 0.88, 0.63, fade), Vec2::new(length, 1.5)),
            tail.midpoint(tip),
            9.19,
            angle,
        );
    }
}

fn needle_impact(painter: &mut Painter, art: &Art, fx: &Fx, t: f32) {
    let tangent = fx.facing.perp();
    for (index, side) in [-1., 0., 1.].into_iter().enumerate() {
        let direction = (fx.facing + tangent * side * 0.8).normalize();
        painter.image(
            ABILITY_EFFECTS,
            fx.id * 16 + index as u64,
            &art.glow,
            Vec2::new(14., 3.),
            fx.pos + direction * fx.size * t,
            9.19,
            direction.to_angle(),
            Color::srgba(1., 0.75, 0.38, (1. - t) * 0.94),
        );
    }
}

fn liquid_path(fx: &Fx, t: f32) -> Vec2 {
    let rise = match fx.kind {
        FxKind::Spit => 0.045,
        FxKind::EtchingSpit => 0.30,
        _ => 0.25,
    };
    fx.pos - fx.facing * fx.size * (1. - t)
        + Vec2::Y * (4. * t * (1. - t) * fx.size.min(170.) * rise)
}

fn liquid(p: &mut Painter, art: &Art, fx: &Fx, t: f32) {
    let jet = matches!(fx.kind, FxKind::Spit);
    let color = match fx.kind {
        FxKind::Spit => Color::srgb(0.67, 0.90, 0.23),
        FxKind::AcidLob => Color::srgb(1., 0.72, 0.20),
        _ => Color::srgb(0.42, 0.97, 0.21),
    };
    let sheen = color.mix(&Color::WHITE, 0.59);
    let id = fx.id * 16;
    if fx.age >= fx.life {
        let age = (fx.age - fx.life) / Fx::SPLASH_TIME;
        let fade = 1. - smoothstep(age);
        p.image(
            ABILITY_EFFECTS,
            id,
            &art.glow,
            Vec2::splat(37. + 24. * age),
            fx.pos,
            9.15,
            0.,
            color.with_alpha(fade * 0.75),
        );
        for i in 0..9 {
            let dir = fx
                .facing
                .rotate(Vec2::from_angle(i as f32 * 2.4 + (fx.id % 7) as f32));
            let velocity = dir * (12. + (i % 4) as f32 * 5.) + Vec2::Y * 11.;
            let pos = fx.pos + velocity * age - Vec2::Y * 18. * age * age;
            p.image(
                ABILITY_EFFECTS,
                id + 1 + i,
                &art.shadow,
                Vec2::new(9., 4.) * (1. - 0.6 * age),
                pos,
                9.16,
                (velocity - Vec2::Y * 36. * age).to_angle(),
                if i % 3 == 0 { sheen } else { color }.with_alpha(fade),
            );
        }
        return;
    }

    // Sample the trajectory backwards. The jet stretches between samples,
    // while the heavy lob sheds individual beads along its arc.
    let tip = liquid_path(fx, t);
    let diameter = if jet { 10. } else { 15. };
    let direction = (tip - liquid_path(fx, t - 0.02)).normalize_or(fx.facing);
    p.image(
        ABILITY_EFFECTS,
        id,
        &art.glow,
        Vec2::splat(diameter * 2.1),
        tip,
        9.13,
        0.,
        color.with_alpha(0.62),
    );
    p.image(
        ABILITY_EFFECTS,
        id + 1,
        &art.shadow,
        Vec2::new(1.3, 1.) * diameter,
        tip,
        9.15,
        direction.to_angle(),
        color,
    );
    p.image(
        ABILITY_EFFECTS,
        id + 2,
        &art.shadow,
        Vec2::new(0.62, 0.31) * diameter,
        tip + Vec2::Y * diameter * 0.12,
        9.16,
        direction.to_angle(),
        sheen,
    );
    for i in 0..6 {
        let delay = if jet { 0.061 } else { 0.079 };
        let at = t - i as f32 * delay;
        if at <= 0. {
            break;
        }
        let front = liquid_path(fx, at);
        let back = liquid_path(fx, (at - delay).max(0.));
        let width = diameter * (0.76 - i as f32 * 0.105);
        let length = if jet {
            front.distance(back) * 1.9 + width
        } else {
            width * 1.25
        };
        p.image(
            ABILITY_EFFECTS,
            id + 3 + i,
            &art.shadow,
            Vec2::new(length, width),
            front.midpoint(back),
            9.14,
            (front - back).to_angle(),
            color.with_alpha(0.96 - i as f32 * 0.09),
        );
        if jet {
            let spread = if i % 2 == 0 { -1. } else { 1. };
            let offset = fx.facing.perp()
                * spread
                * (4. + i as f32 * 1.3)
                * (at * std::f32::consts::PI).sin();
            p.image(
                ABILITY_EFFECTS,
                id + 9 + i,
                &art.shadow,
                Vec2::new(6., 2.8),
                back + offset,
                9.15,
                fx.facing.to_angle() + spread * 0.22,
                sheen,
            );
        }
    }
}

fn deflect(p: &mut Painter, art: &Art, fx: &Fx, t: f32) {
    let fade = (1. - t).powi(2);
    let id = fx.id * 16;
    p.image(
        ABILITY_EFFECTS,
        id,
        &art.glow,
        Vec2::new(17. + t * 26., fx.size),
        fx.pos,
        9.1,
        fx.facing.to_angle(),
        Color::srgba(1., 0.76, 0.36, fade),
    );
    for i in 0..7 {
        let dir = fx.facing.rotate(Vec2::from_angle(i as f32 * 0.45 - 1.35));
        let distance = fx.size * (0.25 + 0.08 * (i % 3) as f32) * t.sqrt();
        p.image(
            ABILITY_EFFECTS,
            id + 1 + i,
            &art.shadow,
            Vec2::new(13. - t * 9., 2.3),
            fx.pos + dir * distance - Vec2::Y * 9. * t * t,
            9.12,
            dir.to_angle(),
            Color::srgba(1., 0.87, 0.56, 1. - t),
        );
    }
}

fn corrosion(painter: &mut Painter, art: &Art, fx: &Fx, t: f32) {
    let tangent = fx.facing.perp();
    let remaining = 1. - t;
    for (index, offset) in [-1., -0.5, 0., 0.5, 1.].into_iter().enumerate() {
        let spread = smoothstep(t * 11.) * fx.size * 0.5;
        let pos = fx.pos + tangent * (offset * spread) + fx.facing * (offset * offset * 6.);
        painter.image(
            ABILITY_EFFECTS,
            fx.id * 16 + index as u64,
            &art.glow,
            Vec2::splat(19. - 7. * offset.abs()),
            pos,
            8.53,
            0.,
            Color::srgba(0.44, 0.73, 0.15, remaining * 0.63),
        );
        let bubble = (t * 6. + index as f32 * 0.31).fract();
        painter.image(
            ABILITY_EFFECTS,
            fx.id * 16 + 5 + index as u64,
            &art.glow,
            Vec2::splat(2. + bubble * 6.),
            pos + Vec2::Y * bubble * 14.,
            8.54,
            0.,
            Color::srgba(0.81, 1., 0.38, (1. - bubble) * remaining * 0.9),
        );
    }
}

fn scale_cloud(painter: &mut Painter, art: &Art, fx: &Fx, t: f32) {
    let center = fx.pos + fx.facing * (t * 18.) + Vec2::Y * 10.;
    painter.image(
        ABILITY_EFFECTS,
        fx.id * 16,
        &art.dirt,
        Vec2::new(1.05, 0.68) * fx.size * (0.35 + smoothstep(t * 3.) * 0.82),
        center,
        9.20,
        fx.facing.to_angle() + t * 0.8,
        Color::srgba(0.65, 0.62, 0.80, (1. - t) * smoothstep(t * 12.) * 0.85),
    );
    for index in 1..=12 {
        let phase = index as f32 * 2.4 + t * (2.5 + (index % 3) as f32);
        let spread = fx.size * (0.08 + t.sqrt() * (0.18 + (index % 4) as f32 * 0.075));
        let offset =
            fx.facing * (phase.cos() * spread) + fx.facing.perp() * (phase.sin() * spread * 0.69);
        let glint = 0.35 + 0.65 * (phase * 2.9).sin().abs();
        painter.sprite(
            ABILITY_EFFECTS,
            fx.id * 16 + index,
            Sprite::from_color(
                Color::srgba(0.82, 0.80, 0.97, (1. - t) * glint * 0.89),
                Vec2::new(5. + (index % 3) as f32, 2.),
            ),
            center + offset,
            9.21,
            phase,
        );
    }
}

fn tunnel(painter: &mut Painter, art: &Art, fx: &Fx, entry: Vec2, t: f32) {
    let stretch = fx.pos - entry;
    let direction = stretch.normalize_or(Vec2::Y);
    for index in 0..8 {
        let along = index as f32 / 7.;
        let age = (t - along * 0.76) / 0.27;
        if !(0. ..1.).contains(&age) {
            continue;
        }
        let exit = index == 7;
        let span = fx.size * if exit { 1.32 } else { 0.6 };
        let color = Color::srgba(0.95, 0.83, 0.63, (1. - age) * 0.92);
        painter.image(
            ABILITY_EFFECTS,
            fx.id * 16 + index,
            &art.dirt,
            Vec2::new(0.82, 1.04) * span * (0.6 + age * 0.8),
            entry + stretch * along + Vec2::Y * if exit { 15. * age } else { 0. },
            if exit { 4.15 } else { 3.35 },
            direction.to_angle() + index as f32 * 0.54,
            color,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        combat::Battle,
        hive::Side,
        ui::{
            interface::Interface,
            scene::{DrawCache, draw_world, fog},
        },
    };
    use bevy::asset::{AssetApp, AssetPlugin};
    use bevy_kira_audio::AudioSource;

    #[test]
    fn spray_and_lobs_hit_their_target_at_different_heights_in_flight() {
        let target = Vec2::new(109., 45.);
        let peak = |kind| {
            let fx = Fx {
                id: 1,
                kind,
                pos: target,
                facing: Vec2::X,
                age: 0.,
                life: 0.2,
                size: 100.,
            };
            assert_eq!(liquid_path(&fx, 0.), target - Vec2::X * fx.size);
            assert_eq!(liquid_path(&fx, 1.), target);
            liquid_path(&fx, 0.5).y - target.y
        };
        let spit = peak(FxKind::Spit);
        assert!(spit > 0.);
        assert!(peak(FxKind::AcidLob) > spit * 4.);
        assert!(peak(FxKind::EtchingSpit) > spit * 4.);
    }

    #[test]
    fn ability_particles_move_or_spread_on_the_battlefield() {
        let mut battle = Battle::siege(Side::Hive);
        let effects = [
            FxKind::Spit,
            FxKind::AcidLob,
            FxKind::ShellImpact,
            FxKind::NeedleVolley,
            FxKind::NeedleSuppression,
            FxKind::EtchingSpit,
            FxKind::Corrosion,
            FxKind::ScaleCloud,
            FxKind::SporeCloud,
            FxKind::CulturePulse(Culture::Molt),
            FxKind::TunnelPassage {
                entry: Vec2::new(0., 400.),
            },
        ];
        battle.effects = effects
            .into_iter()
            .enumerate()
            .map(|(index, kind)| Fx {
                id: index as u64,
                kind,
                pos: Vec2::new(index as f32 * 31., 100.),
                facing: Vec2::NEG_Y,
                age: 0.27,
                life: 1.,
                size: 72.,
            })
            .collect();
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<AudioSource>()
            .init_resource::<DrawCache>()
            .init_resource::<fog::Fog>()
            .init_resource::<Interface>()
            .insert_resource(battle)
            .add_systems(Update, draw_world);
        let art = Art::load(app.world().resource::<AssetServer>(), false);
        app.insert_resource(art);
        app.world_mut().spawn(Window::default());
        let poses = |app: &App, id: u64| {
            let world = app.world();
            let entities = &world.resource::<DrawCache>().entities;
            (0..16)
                .filter_map(|index| {
                    let entity = entities.get(&(ABILITY_EFFECTS, id * 16 + index))?;
                    let position = world.get::<Transform>(*entity)?.translation;
                    let size = world.get::<Sprite>(*entity)?.custom_size?;
                    Some((index, position, size))
                })
                .collect::<Vec<_>>()
        };
        app.update();
        let before = (0..effects.len())
            .map(|index| poses(&app, index as u64))
            .collect::<Vec<_>>();
        for fx in &mut app.world_mut().resource_mut::<Battle>().effects {
            fx.age = 0.62;
        }
        app.update();
        for (index, first) in before.into_iter().enumerate() {
            let second = poses(&app, index as u64);
            assert!(!first.is_empty() && !second.is_empty(), "ability {index}");
            assert_ne!(first, second, "ability {index}");
        }
    }
}

use bevy::prelude::*;

use super::super::{Art, Painter, smoothstep};
use crate::{
    combat::{Battle, Enemy, WebAttack},
    hive::animation::ATTACK_IMPACT,
};

const MESH: u8 = 87;
const BINDINGS: u8 = 88;
const GLINT: u8 = 89;
const NET_DEPTH: f32 = 6.38;
const SPOKES: usize = 7;
const RINGS: [f32; 5] = [0.24, 0.41, 0.58, 0.77, 1.];

pub(in crate::ui::scene) fn spider_pose(web: WebAttack) -> (f32, f32, f32) {
    let t = web.time;
    let windup = smoothstep(t / WebAttack::RELEASE);
    let cast = smoothstep((t - WebAttack::RELEASE) / (WebAttack::CATCH - WebAttack::RELEASE));
    let brace = smoothstep((t - WebAttack::CATCH) / (WebAttack::REEL - WebAttack::CATCH));
    let bite = smoothstep((t - (WebAttack::BITE - 0.16)) / 0.16);
    let settle = smoothstep((t - WebAttack::BITE) / (WebAttack::END - WebAttack::BITE));
    let progress = 0.29 * windup + 0.23 * cast - 0.21 * brace
        + (ATTACK_IMPACT - 0.31) * bite
        + (1. - ATTACK_IMPACT) * settle;
    let load = windup * (1. - cast);
    let shot = cast * (1. - brace);
    let chomp = bite * (1. - settle);
    let shift = -0.06 * load + 0.06 * shot - 0.035 * web.pull() * (1. - bite) + 0.045 * chomp;
    (progress, shift, 0.032 * load + 0.020 * shot)
}

pub(in crate::ui::scene) fn struggle(web: WebAttack, pos: Vec2) -> f32 {
    (web.time * 29. + pos.x * 0.03 + pos.y * 0.02).sin() * (0.32 - 0.18 * web.pull())
}

pub(in crate::ui::scene) fn victim_lift(web: WebAttack) -> Vec2 {
    Vec2::Y * (web.pull() * std::f32::consts::PI).sin() * 9.
}

pub(in crate::ui::scene) fn victim_scale(web: WebAttack) -> f32 {
    1. - 0.83 * smoothstep((web.pull() - 0.71) / 0.29)
}

pub(in crate::ui::scene) fn draw(
    p: &mut Painter,
    art: &Art,
    battle: &Battle,
    enemy: &Enemy,
    web: WebAttack,
    jaws: Vec2,
) {
    if web.time < WebAttack::RELEASE {
        return;
    }
    let flight =
        ((web.time - WebAttack::RELEASE) / (WebAttack::CATCH - WebAttack::RELEASE)).clamp(0., 1.);
    let open = 1. - (1. - flight).powi(2);
    let pull = web.pull();
    if web.time < WebAttack::BITE {
        draw_mesh(p, enemy, web, jaws, open, pull);
        for (index, guard) in battle.guards.iter().enumerate() {
            if guard.webbed_by() == Some(enemy.id) {
                let center = guard.pos + victim_lift(web);
                let axis = guard
                    .facing
                    .rotate(Vec2::from_angle(struggle(web, guard.pos)));
                bind_soldier(p, index as u64, jaws, center, axis, web);
            }
        }
    }

    let cast_flash = smoothstep(flight * 8.) * (1. - flight).powi(2);
    let snap = (web.time - WebAttack::BITE) / 0.23;
    if cast_flash > 0. {
        p.image(
            GLINT,
            enemy.id * 8,
            &art.glow,
            Vec2::new(28., 12.) * cast_flash,
            jaws + enemy.facing * 6.,
            NET_DEPTH + 0.02,
            enemy.facing.to_angle(),
            Color::srgba(0.85, 0.96, 1., 0.72 * cast_flash),
        );
    }
    if (0. ..1.).contains(&snap) {
        for (index, angle) in [-1.6_f32, -0.96, -0.55, 0., 0.55, 0.96, 1.6]
            .into_iter()
            .enumerate()
        {
            let direction = enemy.facing.rotate(Vec2::from_angle(angle));
            let position = jaws + direction * (8. + (12. + angle.abs() * 12.) * snap.sqrt());
            p.sprite(
                GLINT,
                enemy.id * 8 + index as u64 + 1,
                Sprite::from_color(
                    Color::srgba(0.92, 0.98, 1., (1. - snap).powi(2)),
                    Vec2::new(7. + 8. * snap, 1.8),
                ),
                position,
                NET_DEPTH + 0.02,
                direction.to_angle() + snap * angle,
            );
        }
    }
}

fn draw_mesh(p: &mut Painter, enemy: &Enemy, web: WebAttack, jaws: Vec2, open: f32, pull: f32) {
    let reach = WebAttack::reach(enemy.size());
    let mouth = enemy.web_mouth();
    let front = (1. - pull) * open;
    let flare = smoothstep(open) * (1. - pull).powf(1.25);
    let tangent = enemy.facing.perp();
    let point = |ring: f32, side: f32| {
        let depth = ring * (reach - enemy.size() * 0.28 + 9. - 14. * side * side);
        let width = ring * (web.half_width(reach) + 10.);
        mouth
            + (jaws - mouth) * (1. - ring * front)
            + enemy.facing * (depth * front)
            + tangent * (side * width * flare)
    };
    let mut strand = 0;
    let opacity = smoothstep(open * 5.) * (1. - 0.72 * pull);
    for spoke in 0..SPOKES {
        let side = 2. * spoke as f32 / (SPOKES - 1) as f32 - 1.;
        let tip = point(1., side);
        silk(
            p,
            MESH,
            enemy.id * 256 + strand,
            jaws,
            tip,
            1.65,
            opacity * 0.85,
        );
        strand += 1;

        if spoke + 1 < SPOKES {
            let next = side + 2. / (SPOKES - 1) as f32;
            for ring in RINGS {
                // Every cross-thread sags toward the mouth between its anchors.
                let joint = point(ring - 0.027, (side + next) * 0.5);
                for (from, to) in [(point(ring, side), joint), (joint, point(ring, next))] {
                    silk(p, MESH, enemy.id * 256 + strand, from, to, 1.4, opacity);
                    strand += 1;
                }
            }
        }
    }
}

fn bind_soldier(p: &mut Painter, id: u64, jaws: Vec2, center: Vec2, axis: Vec2, web: WebAttack) {
    let alpha = 0.35 + 0.65 * smoothstep((web.time - WebAttack::CATCH) / 0.075);
    let width = victim_scale(web) * 11.;
    let across = axis.perp();
    let front = center + axis * (width * 0.7);
    let back = center - axis * (width * 0.7);
    silk(p, BINDINGS, id * 16, jaws, back, 1.7, alpha);
    for (index, (a, b)) in [
        (front - across * width, front + across * width * 0.85),
        (back - across * width * 0.9, back + across * width),
        (back - across * width * 0.9, front + across * width * 0.85),
        (front - across * width, back + across * width),
    ]
    .into_iter()
    .enumerate()
    {
        silk(p, BINDINGS, id * 16 + index as u64 + 1, a, b, 1.9, alpha);
    }
}

fn silk(p: &mut Painter, group: u8, id: u64, a: Vec2, b: Vec2, width: f32, alpha: f32) {
    let delta = b - a;
    let length = delta.length();
    if length <= 0.2 || alpha <= 0. {
        return;
    }
    let position = a.midpoint(b);
    let angle = delta.to_angle();
    p.sprite(
        group,
        id * 2,
        Sprite::from_color(
            Color::srgba(0.12, 0.18, 0.22, alpha * 0.48),
            Vec2::new(length + 1., width + 2.4),
        ),
        position - Vec2::Y * 0.8,
        NET_DEPTH,
        angle,
    );
    p.sprite(
        group,
        id * 2 + 1,
        Sprite::from_color(
            Color::srgba(0.80, 0.89, 0.94, alpha * 0.82),
            Vec2::new(length + 0.9, width),
        ),
        position,
        NET_DEPTH + 0.01,
        angle,
    );
}

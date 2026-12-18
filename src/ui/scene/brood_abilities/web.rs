use bevy::prelude::*;

use super::super::{Art, Painter, smoothstep};
use crate::{
    combat::{Battle, Enemy, Guard, WebAttack},
    hive::animation::{ATTACK_IMPACT, AttackPhase, BroodMotion},
};

const MESH: u8 = 87;
const BINDINGS: u8 = 88;
const GLINT: u8 = 89;
const NET_DEPTH: f32 = 6.38;
const SPOKES: usize = 6;
const RINGS: [f32; 4] = [0.28, 0.49, 0.73, 1.];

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

// The mouth in the painted attack advances independently of the body.
// Sample the same cel as the sprite, including the second windup while reeling.
pub(in crate::ui::scene) fn jaw_reach(progress: f32) -> f32 {
    let last = (BroodMotion::Attack.frames() - 1) as f32;
    let phase = AttackPhase::at((progress * last).round() / last, ATTACK_IMPACT);
    0.205 - 0.063 * phase.load + 0.146 * phase.strike - 0.032 * phase.recoil
}

pub(in crate::ui::scene) struct Victim {
    pub center: Vec2,
    pub rotation: f32,
    pub scale: f32,
}

// Keep the bindings and the soldier together. Short threads tighten first.
pub(in crate::ui::scene) fn victim(enemy: &Enemy, guard: Guard, web: WebAttack) -> Victim {
    let mouth = enemy.web_mouth();
    let anchor = guard.web_anchor().unwrap_or(guard.pos);
    let offset = anchor - mouth;
    let lag = (offset.length() / WebAttack::reach(enemy.size())).min(1.);
    let t = (web.time - WebAttack::REEL) / (WebAttack::BITE - WebAttack::REEL);
    let pull = smoothstep((t - 0.15 * lag) / 0.80);
    let lift = (pull * std::f32::consts::PI).sin();
    let side = enemy.facing.perp();
    let swing = (offset.dot(side) * 0.075).tanh() * 8.;
    let kick = (web.time * 24. + anchor.x * 0.12 + anchor.y * 0.09).sin();
    // Draw them under the waiting fangs before the jaws spring forward.
    let contact = enemy.pos + enemy.facing * (enemy.size() * jaw_reach(0.31));
    Victim {
        center: anchor.lerp(contact, pull) + (Vec2::Y * 10. + side * swing) * lift,
        rotation: kick * (0.32 - 0.21 * pull) + swing * 0.08 * lift,
        scale: 1. - smoothstep((t - 0.73 - lag * 0.10) / 0.17),
    }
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
        if pull < 0.8 {
            draw_mesh(p, enemy, web, jaws, open, pull);
        }
        for (index, guard) in battle.guards.iter().enumerate() {
            if guard.webbed_by() == Some(enemy.id) {
                let pose = victim(enemy, *guard, web);
                let axis = guard.facing.rotate(Vec2::from_angle(pose.rotation));
                bind_soldier(p, index as u64, jaws, pose, axis, web);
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
    let opacity = smoothstep(open * 3.)
        * (1. - smoothstep(pull / 0.8))
        * (1. - 0.52 * smoothstep((web.time - WebAttack::CATCH) / 0.14));
    for spoke in 0..SPOKES {
        let side = 2. * spoke as f32 / (SPOKES - 1) as f32 - 1.;
        let tip = point(1., side);
        silk(
            p,
            MESH,
            enemy.id * 256 + strand,
            jaws,
            tip,
            1.05,
            opacity * 0.74,
        );
        strand += 1;

        if spoke + 1 < SPOKES {
            let next = side + 2. / (SPOKES - 1) as f32;
            for ring in RINGS {
                // Every cross-thread sags toward the mouth between its anchors.
                let joint = point(ring * 0.94, (side + next) * 0.5);
                for (from, to) in [(point(ring, side), joint), (joint, point(ring, next))] {
                    silk(
                        p,
                        MESH,
                        enemy.id * 256 + strand,
                        from,
                        to,
                        0.80,
                        opacity * 0.78,
                    );
                    strand += 1;
                }
            }
        }
    }
}

fn bind_soldier(p: &mut Painter, id: u64, jaws: Vec2, pose: Victim, axis: Vec2, web: WebAttack) {
    let alpha = smoothstep((web.time - WebAttack::CATCH) / 0.09) * pose.scale;
    let width = pose.scale * 6.8;
    let center = pose.center;
    let across = axis.perp();
    let front = center + axis * (width * 0.7);
    let back = center - axis * (width * 0.7);
    silk(p, BINDINGS, id * 16, jaws, back, 0.95, alpha * 0.64);
    for (index, (a, b)) in [
        (back - across * width, front + across * width),
        (back + across * width, front - across * width),
    ]
    .into_iter()
    .enumerate()
    {
        silk(
            p,
            BINDINGS,
            id * 16 + index as u64 + 1,
            a,
            b,
            0.85,
            alpha * 0.50,
        );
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
            Color::srgba(0.07, 0.10, 0.12, alpha * 0.42),
            Vec2::new(length + 0.4, width + 0.85),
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

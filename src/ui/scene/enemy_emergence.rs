use bevy::prelude::*;

use crate::{
    combat::{Enemy, EnemyBurrow, Fx, MOAT_INNER, MOAT_OUTER, moat_clearance},
    hive::animation::{
        BROOD_BREAKS_SURFACE, GROUND_COLUMNS, GROUND_FRAMES, GROUND_HEIGHT, GROUND_VARIANTS,
        GROUND_WIDTH,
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
    variant: usize,
    mirror: bool,
}

impl Opening {
    fn on_ground(id: u64, origin: Vec2, size: f32, facing: Vec2, moat: bool) -> Option<Self> {
        if moat_clearance(moat, origin).is_some() {
            return None;
        }
        // The live opening and its lingering effect share coordinates across saves and replay.
        let seed = (u64::from(origin.x.to_bits()) << 32) | u64::from(origin.y.to_bits());
        let mut rng = fastrand::Rng::with_seed(seed);
        let angle = north_angle(facing);
        let mut opening = Self {
            id,
            pos: origin,
            size,
            angle,
            variant: rng.u32(..GROUND_VARIANTS as u32) as usize,
            mirror: rng.bool(),
        };
        if moat {
            opening.fit_bank();
        }
        Some(opening)
    }

    fn fit_bank(&mut self) {
        // Bound the visible soil across the whole animation, including the first mound.
        let axis = Vec2::from_angle(self.angle);
        let half = (axis.abs() * 0.65 + axis.perp().abs() * 0.61) * self.size;
        let edge = self.pos.abs();
        if edge.max_element() < MOAT_INNER {
            let room = Vec2::splat(MOAT_INNER) - edge;
            let scale = ((room + self.size * 0.16) / half)
                .min_element()
                .clamp(0.72, 1.);
            let limit = Vec2::splat(MOAT_INNER) - half * scale;
            self.pos = self.pos.clamp(-limit, limit);
            self.size *= scale;
        } else {
            let room = edge - Vec2::splat(MOAT_OUTER);
            let budget = (room + self.size * 0.16) / half;
            let scale = budget.max_element().clamp(0.72, 1.);
            let offset = (half * scale - room).max(Vec2::ZERO);
            if offset.x <= offset.y {
                self.pos.x += offset.x.copysign(self.pos.x);
            } else {
                self.pos.y += offset.y.copysign(self.pos.y);
            }
            self.size *= scale;
        }
    }
}

pub(super) fn draw_surface(
    p: &mut Painter,
    art: &Art,
    enemy: &Enemy,
    progress: f32,
    light: f32,
    moat: bool,
) -> Vec2 {
    draw_surface_at(p, art, enemy, enemy.emergence_pos(), progress, light, moat)
}

pub(super) fn draw_surface_at(
    p: &mut Painter,
    art: &Art,
    enemy: &Enemy,
    origin: Vec2,
    progress: f32,
    light: f32,
    moat: bool,
) -> Vec2 {
    let Some(opening) = Opening::on_ground(enemy.id, origin, enemy.size(), enemy.facing, moat)
    else {
        return origin;
    };
    let Opening {
        pos, size, angle, ..
    } = opening;
    let across = enemy.facing.perp();
    draw_ground(p, art, opening, progress, light);

    let side = if origin.x.to_bits() & 1 == 0 { 1. } else { -1. };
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
                pos + drift * ease(t, 0., 1.),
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
        let ground = pos + drift * size * (0.2 + 0.8 * t);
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
    pos
}

pub(super) fn draw_tunnel_exit(
    p: &mut Painter,
    art: &Art,
    enemy: &Enemy,
    burrow: EnemyBurrow,
    light: f32,
    moat: bool,
) {
    let facing = -burrow.landing.normalize();
    let origin = burrow.landing - facing * enemy.size() * 0.23;
    let progress = ease(burrow.progress, EnemyBurrow::DIVE_END, 1.) * EnemyBurrow::EXIT_PREVIEW;
    if let Some(opening) = Opening::on_ground(enemy.id, origin, enemy.size(), facing, moat) {
        draw_ground(p, art, opening, progress, light);
    }
}

pub(super) fn draw_mark(p: &mut Painter, art: &Art, fx: &Fx, light: f32, moat: bool) {
    if let Some(opening) = Opening::on_ground(fx.id, fx.pos, fx.size, fx.facing, moat) {
        draw_ground(p, art, opening, 1., light);
    }
}

fn draw_ground(p: &mut Painter, art: &Art, opening: Opening, progress: f32, light: f32) {
    let frames = GROUND_FRAMES as usize;
    let frame = ((progress * frames as f32) as usize).min(frames - 1);
    p.sprite(
        43,
        opening.id,
        Sprite {
            image: art.disturbed_ground.clone(),
            rect: Some(rect(
                GROUND_WIDTH,
                GROUND_HEIGHT,
                GROUND_COLUMNS,
                opening.variant * frames + frame,
            )),
            custom_size: Some(Vec2::new(1.46, 1.26) * opening.size),
            color: lighting(light, 0.83, 1.),
            flip_x: opening.mirror,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn openings_fit_on_both_moat_banks() {
        let size = 136.;
        for facing in [Vec2::Y, Vec2::new(-1., 1.).normalize()] {
            for (origin, inside) in [
                (Vec2::new(MOAT_INNER - 15., 0.), true),
                (Vec2::splat(MOAT_INNER - 10.), true),
                (Vec2::new(0., -MOAT_OUTER - 4.), false),
                (Vec2::splat(MOAT_OUTER + 8.), false),
            ] {
                let opening = Opening::on_ground(1, origin, size, facing, true).unwrap();
                for x in [-0.65, 0.65] {
                    for y in [-0.61, 0.61] {
                        let corner = opening.pos
                            + Vec2::from_angle(opening.angle)
                                .rotate(Vec2::new(x, y) * opening.size);
                        let edge = corner.abs().max_element();
                        assert!(if inside {
                            edge <= MOAT_INNER + 0.001
                        } else {
                            edge >= MOAT_OUTER - 0.001
                        });
                    }
                }
                let mark = Opening::on_ground(2, origin, size, facing, true).unwrap();
                assert_eq!((opening.pos, opening.size), (mark.pos, mark.size));
                assert_eq!(
                    (opening.variant, opening.mirror),
                    (mark.variant, mark.mirror)
                );
            }
        }
        let water = Vec2::X * (MOAT_INNER + MOAT_OUTER) * 0.5;
        assert!(Opening::on_ground(1, water, size, Vec2::Y, true).is_none());
        assert_eq!(
            Opening::on_ground(1, water, size, Vec2::Y, false)
                .unwrap()
                .pos,
            water
        );
    }
}

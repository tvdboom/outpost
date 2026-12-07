use bevy::prelude::*;

use super::{Painter, expedition, north_angle};
use crate::{
    assets::Art,
    battle::{
        Battle, Fx, Material, WALL_COLLAPSE_TIME, WALL_RECOIL_TIME, WALL_TILE_WIDTH, WallTile,
    },
    fort::GATE_POS,
};

const DEPTH: f32 = 24.;
const PIECES: usize = 7;
const WALL_DIRT_GROUP: u8 = 35;
const WALL_SCAR_GROUP: u8 = 36;

pub(super) struct WallArt<'a> {
    image: &'a Handle<Image>,
    dimensions: Vec2,
    gate_dimensions: Vec2,
    material: Material,
}

impl<'a> WallArt<'a> {
    pub fn new(art: &'a Art, images: &Assets<Image>, material: Material) -> Self {
        let image = match material {
            Material::Wood => &art.wall,
            Material::Stone => &art.stone,
            Material::Metal => &art.metal,
        };
        Self {
            image,
            dimensions: images.get(image).map_or(Vec2::ONE, Image::size_f32),
            gate_dimensions: images.get(&art.gate).map_or(Vec2::ONE, Image::size_f32),
            material,
        }
    }

    pub fn draw(&self, p: &mut Painter, art: &Art, battle: &Battle, tint: Color, gate_open: f32) {
        for tile in WallTile::all() {
            let id = tile.index() as u64;
            let section = battle.wall_section(tile);
            let damage = 1. - section.integrity;
            let center = tile.center();
            let gate = center == GATE_POS;
            let outward = tile.outward();
            let angle = north_angle(outward);
            if section.integrity <= 0.62 {
                let rubble = 1. - section.collapse / WALL_COLLAPSE_TIME;
                p.image(
                    WALL_DIRT_GROUP,
                    id,
                    &art.dirt,
                    Vec2::new(73., 49.),
                    center,
                    1.1,
                    angle,
                    Color::srgba(0.35, 0.26, 0.19, 0.45 + 0.4 * rubble),
                );
            }
            let debris = if section.integrity == 0. {
                1. - section.collapse / WALL_COLLAPSE_TIME * 0.3
            } else {
                (damage - 0.24).max(0.) * 0.92
            };
            if debris > 0. {
                self.rubble(p, tile, tint, debris);
            }
            if section.open() {
                continue;
            }

            let hit = section.recoil / WALL_RECOIL_TIME;
            let bounce = hit * (hit * 7.6).sin();
            let center = center - outward * (hit * 3.2 + bounce * 1.5);
            let angle = angle + bounce * 0.07;
            let tint = tint.to_srgba();
            let shade = 1. - damage * 0.32;
            let flashed = Color::srgba(
                (tint.red * shade + hit * 0.27).min(1.),
                (tint.green * shade + hit * 0.16).min(1.),
                tint.blue * shade + hit * 0.06,
                1.,
            );
            if gate && section.integrity > 0. {
                expedition::gate(
                    p,
                    art,
                    self.material,
                    center,
                    self.gate_dimensions,
                    gate_open,
                    flashed,
                );
            } else if section.integrity > 0.72 {
                p.image(
                    1,
                    id * PIECES as u64,
                    self.image,
                    Vec2::new(WALL_TILE_WIDTH + 0.8, DEPTH),
                    center,
                    4.,
                    angle,
                    flashed,
                );
            } else {
                let progress = if section.integrity == 0. {
                    1. - section.collapse / WALL_COLLAPSE_TIME
                } else {
                    0.
                };
                let rotation = Vec2::from_angle(angle);
                let width = WALL_TILE_WIDTH / PIECES as f32;
                for piece in 0..PIECES {
                    let variation = noise(id, piece as u64);
                    let along = (piece as f32 + 0.5) * width - WALL_TILE_WIDTH * 0.5;
                    let broken = (along - section.scar).abs() < 12.;
                    let fall = (progress * 1.26 - variation * 0.24).clamp(0., 1.);
                    let lean = if broken {
                        (1. - section.integrity) * (variation - 0.5)
                    } else {
                        0.
                    };
                    if section.integrity > 0.
                        && section.integrity < 0.28
                        && (along - section.scar).abs() < 4.7
                    {
                        continue;
                    }
                    let offset = Vec2::new(
                        along + (variation - 0.5) * 47. * fall,
                        lean * 14. + (variation * 19. - 38.) * fall,
                    );
                    let bounds = Rect::from_corners(
                        Vec2::new(piece as f32 / PIECES as f32, 0.),
                        Vec2::new((piece + 1) as f32 / PIECES as f32, 1.),
                    );
                    p.sprite(
                        1,
                        id * PIECES as u64 + piece as u64,
                        self.fragment(
                            bounds,
                            Vec2::new(width + 0.2 - lean.abs() * 2., DEPTH * (1. - fall * 0.47)),
                            flashed.with_alpha(1. - ((fall - 0.65) / 0.35).clamp(0., 1.)),
                        ),
                        center + rotation.rotate(offset),
                        4. + piece as f32 * 0.001,
                        angle + lean + fall * (variation - 0.4) * 3.5,
                    );
                }
            }
            if section.integrity > 0. && damage > 0. {
                self.scars(p, id, center, angle, section.scar, damage);
            }
        }
    }

    fn scars(&self, p: &mut Painter, id: u64, center: Vec2, angle: f32, scar: f32, damage: f32) {
        let rotation = Vec2::from_angle(angle);
        let mirror = if id.is_multiple_of(2) { 1. } else { -1. };
        let edges = [
            ((-9., 10.), (-3., 4.)),
            ((-3., 4.), (-5., 0.)),
            ((-5., 0.), (2., -4.)),
            ((2., -4.), (0., -11.)),
            ((-3., 4.), (5., 5.)),
            ((5., 5.), (12., 1.)),
            ((12., 1.), (16., 3.)),
            ((2., -4.), (10., -7.)),
        ];
        let count = if damage > 0.58 {
            8
        } else if damage > 0.30 {
            6
        } else {
            4
        };
        let (_, lip) = self.palette();
        let width = 1.6 + damage * 2.7;
        for (index, ((ax, ay), (bx, by))) in edges.into_iter().take(count).enumerate() {
            let local = |x: f32, y| Vec2::new((scar + x * mirror).clamp(-31., 31.), y);
            let start = local(ax, ay);
            let end = local(bx, by);
            let delta = end - start;
            let pos = center + rotation.rotate((start + end) / 2.);
            let key = id * 16 + index as u64 * 2;
            p.sprite(
                WALL_SCAR_GROUP,
                key,
                Sprite::from_color(
                    lip.with_alpha(0.88),
                    Vec2::new(delta.length() + width * 0.7, width + 0.65),
                ),
                pos + rotation.rotate(Vec2::new(0.8, -1.05)),
                4.10,
                angle + delta.to_angle(),
            );
            p.sprite(
                WALL_SCAR_GROUP,
                key + 1,
                Sprite::from_color(
                    Color::srgba(0.075, 0.052, 0.041, 0.95),
                    Vec2::new(delta.length() + width * 0.7, width),
                ),
                pos,
                4.11,
                angle + delta.to_angle(),
            );
        }
    }

    fn rubble(&self, p: &mut Painter, tile: WallTile, tint: Color, amount: f32) {
        let id = tile.index() as u64;
        for piece in 0..8 {
            let opacity = (amount * 8. - piece as f32).clamp(0., 1.);
            if opacity == 0. {
                break;
            }
            let roll = noise(id, piece);
            let side = if piece < 5 { 1. } else { -1. };
            let along = (roll - 0.5) * 63.;
            let depth = side * (17. + noise(id, piece + 8) * 24.);
            let pos = tile.center() + tile.tangent() * along + tile.outward() * depth;
            let size = self.chip_size(4.5 + roll * 6.5);
            p.sprite(
                28,
                id * 8 + piece,
                self.chip(roll, size, tint.with_alpha(opacity)),
                pos,
                2.25,
                north_angle(tile.outward()) + roll * 5.,
            );
        }
    }

    pub fn impact(&self, p: &mut Painter, art: &Art, fx: &Fx, collapse: bool, tint: Color) {
        let t = (fx.age / fx.life).clamp(0., 1.);
        let fade = (1. - t) * (1. - t);
        let (dust, edge) = self.palette();
        let tangent = Vec2::new(fx.facing.y, -fx.facing.x);
        let angle = north_angle(fx.facing);
        for puff in 0..if collapse { 5 } else { 2 } {
            let roll = noise(fx.id, puff);
            let across = (puff as f32 - if collapse { 2. } else { 0.5 }) * fx.size * 0.29;
            p.image(
                29,
                fx.id * 8 + puff,
                &art.dirt,
                Vec2::splat(fx.size * (0.53 + 0.28 * roll + t * 1.2)),
                fx.pos + tangent * across * (0.6 + t) - fx.facing * t * (7. + roll * 24.),
                6.4 + roll * 0.1,
                angle + roll * 6. + t,
                dust.with_alpha(fade * (0.42 + roll * 0.29)),
            );
        }
        for chip in 0..if collapse { 17 } else { 7 } {
            let roll = noise(fx.id, chip + 10);
            let scatter = noise(fx.id, chip + 31);
            let drift = t * (2. - t);
            let pos = fx.pos
                + tangent * (roll - 0.5) * fx.size * (0.33 + drift * 2.4)
                + fx.facing * (scatter - 0.58) * fx.size * drift * 1.6;
            let size = self.chip_size((2.3 + scatter * 4.9) * (1. - t * 0.3));
            let rotation = angle + roll * 7. + drift * (scatter - 0.45) * 8.;
            let spark = self.material == Material::Metal && chip % 3 == 0;
            let sprite = if spark {
                Sprite::from_color(edge.with_alpha(fade), Vec2::new(size.x * 1.8, 1.35))
            } else {
                self.chip(roll, size, tint.with_alpha((1. - t * t).clamp(0., 1.)))
            };
            p.sprite(30, fx.id * 32 + chip, sprite, pos, 6.65, rotation);
        }
    }

    fn chip_size(&self, length: f32) -> Vec2 {
        match self.material {
            Material::Wood => Vec2::new(length * 0.38, length * 1.36),
            Material::Stone => Vec2::new(length, length * 0.76),
            Material::Metal => Vec2::new(length * 1.15, length * 0.51),
        }
    }

    fn chip(&self, variant: f32, size: Vec2, tint: Color) -> Sprite {
        let start = Vec2::new(0.04 + variant * 0.75, 0.14 + variant * 0.39);
        self.fragment(
            Rect::from_corners(start, start + Vec2::new(0.12, 0.31)),
            size,
            tint,
        )
    }

    fn fragment(&self, bounds: Rect, size: Vec2, color: Color) -> Sprite {
        Sprite {
            image: self.image.clone(),
            rect: Some(Rect::from_corners(
                bounds.min * self.dimensions,
                bounds.max * self.dimensions,
            )),
            custom_size: Some(size),
            color,
            ..default()
        }
    }

    fn palette(&self) -> (Color, Color) {
        match self.material {
            Material::Wood => (Color::srgb(0.85, 0.65, 0.43), Color::srgb(0.78, 0.55, 0.32)),
            Material::Stone => (Color::srgb(0.80, 0.77, 0.68), Color::srgb(0.72, 0.69, 0.59)),
            Material::Metal => (Color::srgb(0.65, 0.59, 0.52), Color::srgb(1., 0.74, 0.40)),
        }
    }
}

fn noise(seed: u64, index: u64) -> f32 {
    let bits = (seed.wrapping_mul(47) + index + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    ((bits ^ (bits >> 19)) >> 48) as f32 / 65_535.
}

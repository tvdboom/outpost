use bevy::prelude::*;

use super::{Painter, expedition, north_angle, rect, wall_fracture::Fractures};
use crate::{
    combat::{
        Battle, FORT, Fx, Material, WALL_COLLAPSE_TIME, WALL_DEPTH, WALL_RECOIL_TIME, WALL_SIDES,
        WALL_TILE_WIDTH, WallSection, WallTile,
    },
    outposts::fort::GATE_POS,
    ui::assets::Art,
};

pub(super) const DEPTH: f32 = WALL_DEPTH;
const WALL_DIRT_GROUP: u8 = 35;
const CORNER_LAMP_GROUP: u8 = 3;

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

    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &self,
        p: &mut Painter,
        art: &Art,
        battle: &Battle,
        images: &mut Assets<Image>,
        fractures: &mut Fractures,
        tint: Color,
        gate_open: f32,
    ) {
        for tile in WallTile::all() {
            let id = tile.index() as u64;
            let section = battle.wall_section(tile);
            let damage = 1. - section.integrity;
            let center = tile.center();
            let gate = center == GATE_POS;
            let outward = tile.outward();
            let base_angle = north_angle(outward);
            if damage > 0.42 {
                let debris = ((damage - 0.42) / 0.58).clamp(0., 1.);
                p.image(
                    WALL_DIRT_GROUP,
                    id,
                    &art.dirt,
                    Vec2::new(WALL_TILE_WIDTH, 57.),
                    center + outward * 5.,
                    1.1,
                    base_angle,
                    Color::srgba(0.35, 0.26, 0.19, debris * 0.78),
                );
                self.rubble(p, tile, tint, debris);
            }
            if section.open() {
                fractures.clear(id);
                continue;
            }

            let hit = section.recoil / WALL_RECOIL_TIME;
            let bounce = hit * (hit * 7.6).sin();
            let center = center - outward * (hit * 2.4 + bounce * 1.1);
            let wobble = bounce * 0.05;
            let tint = tint.to_srgba();
            let shade = 1. - damage * 0.21;
            let flashed = Color::srgba(
                (tint.red * shade + hit * 0.20).min(1.),
                (tint.green * shade + hit * 0.13).min(1.),
                tint.blue * shade + hit * 0.06,
                1.,
            );
            let mut ends = tile
                .neighbors()
                .map(|neighbor| battle.wall_section(neighbor).open());
            if gate {
                // Gate leaves use the opposite horizontal axis from the south wall.
                ends.reverse();
            }
            let (source, dimensions, angle, scar, material) = if gate {
                (
                    &art.gate,
                    self.gate_dimensions,
                    wobble,
                    -section.scar,
                    Material::Wood,
                )
            } else {
                (
                    self.image,
                    self.dimensions,
                    base_angle + wobble,
                    section.scar,
                    self.material,
                )
            };
            let texture = fractures.texture(
                images,
                source,
                material,
                id,
                WallSection { scar, ..section },
                ends,
            );
            if section.integrity == 0. {
                let progress = 1. - section.collapse / WALL_COLLAPSE_TIME;
                let drift = progress * (2. - progress);
                let turn = Vec2::from_angle(angle);
                let split = (0.5 + scar / WALL_TILE_WIDTH).clamp(0.3, 0.7);
                for (piece, (start, end, side)) in
                    [(0., split, -1.), (split, 1., 1.)].into_iter().enumerate()
                {
                    let width = end - start;
                    let along = (start + width * 0.5 - 0.5) * WALL_TILE_WIDTH;
                    let pos = center + turn.rotate(Vec2::X * (along + side * 11. * drift))
                        - outward * (16. * drift);
                    p.sprite(
                        1,
                        id * 2 + piece as u64,
                        Sprite {
                            image: texture.clone(),
                            rect: Some(Rect::new(
                                start * dimensions.x,
                                0.,
                                end * dimensions.x,
                                dimensions.y,
                            )),
                            custom_size: Some(
                                Vec2::new(WALL_TILE_WIDTH * width, DEPTH) * (1. - progress * 0.32),
                            ),
                            color: flashed.with_alpha(1. - progress * progress),
                            ..default()
                        },
                        pos,
                        4.,
                        angle + side * 0.59 * drift,
                    );
                }
            } else if gate {
                expedition::gate(
                    p,
                    art,
                    self.material,
                    center,
                    (&texture, dimensions),
                    gate_open,
                    flashed,
                );
            } else {
                let tangent = tile.tangent();
                let trim = |toward: Vec2| {
                    let end = FORT - WALL_TILE_WIDTH * 0.5;
                    if self.material != Material::Wood && tile.center().dot(toward) >= end {
                        let corner = (outward + toward) * FORT;
                        if miter_intact(battle, tile, WallTile::at(toward, corner)) {
                            return DEPTH * 0.5;
                        }
                    }
                    0.
                };
                let start = trim(-tangent);
                let end = trim(tangent);
                let size = Vec2::new(WALL_TILE_WIDTH + 0.8 - start - end, DEPTH);
                p.sprite(
                    1,
                    id * 2,
                    Sprite {
                        image: texture,
                        rect: Some(Rect::new(
                            start / WALL_TILE_WIDTH * dimensions.x,
                            0.,
                            (1. - end / WALL_TILE_WIDTH) * dimensions.x,
                            dimensions.y,
                        )),
                        custom_size: Some(size),
                        color: flashed,
                        ..default()
                    },
                    center + tangent * ((start - end) * 0.5),
                    4.,
                    angle,
                );
            }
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
            let along = (roll - 0.5) * WALL_TILE_WIDTH;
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

    pub fn corners(&self, p: &mut Painter, art: &Art, battle: &Battle, tint: Color) {
        let image = match self.material {
            Material::Wood => &art.post,
            Material::Stone => &art.stone_corner,
            Material::Metal => &art.metal_corner,
        };
        for (index, outward) in WALL_SIDES.into_iter().enumerate() {
            let adjacent = Vec2::new(outward.y, -outward.x);
            let pos = (outward + adjacent) * FORT;
            let a = WallTile::at(outward, pos);
            let b = WallTile::at(adjacent, pos);
            if battle.wall_section(a).open() && battle.wall_section(b).open() {
                continue;
            }
            if self.material == Material::Wood || miter_intact(battle, a, b) {
                let integrity = battle
                    .wall_section(a)
                    .integrity
                    .min(battle.wall_section(b).integrity);
                let shade = if self.material == Material::Wood {
                    1.
                } else {
                    1. - (1. - integrity) * 0.32
                };
                let c = tint.to_srgba();
                p.image(
                    2,
                    index as u64,
                    image,
                    Vec2::splat(DEPTH),
                    pos,
                    4.4,
                    north_angle(outward),
                    Color::srgba(c.red * shade, c.green * shade, c.blue * shade, c.alpha),
                );
            }
            let diagonal = (outward + adjacent).normalize();
            draw_corner_lamp(p, art, index as u64, pos, diagonal, tint, 1. - battle.light);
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

fn draw_corner_lamp(
    p: &mut Painter,
    art: &Art,
    index: u64,
    corner: Vec2,
    outward: Vec2,
    tint: Color,
    power: f32,
) {
    let angle = north_angle(outward);
    let id = index * 3;
    let center = corner - outward * 7.;
    let lens = center - outward * 4.;
    let sprite = |frame, color| Sprite {
        image: art.corner_lamp.clone(),
        rect: Some(rect(96, 144, 2, frame)),
        custom_size: Some(Vec2::new(17., 24.)),
        color,
        ..default()
    };
    p.sprite(CORNER_LAMP_GROUP, id, sprite(0, tint), center, 4.7, angle);
    if power > 0. {
        p.image(
            CORNER_LAMP_GROUP,
            id + 1,
            &art.glow,
            Vec2::new(83., 69.),
            lens - outward * 4.,
            4.6,
            angle,
            Color::srgba(1., 0.77, 0.52, power * 0.15),
        );
        p.sprite(
            CORNER_LAMP_GROUP,
            id + 2,
            sprite(1, Color::srgba(0.94, 0.87, 0.73, power * 0.57)),
            center,
            4.71,
            angle,
        );
    }
}

fn miter_intact(battle: &Battle, a: WallTile, b: WallTile) -> bool {
    battle.wall_section(a).integrity > 0.72 && battle.wall_section(b).integrity > 0.72
}

pub(super) fn noise(seed: u64, index: u64) -> f32 {
    let bits = (seed.wrapping_mul(47) + index + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    ((bits ^ (bits >> 19)) >> 48) as f32 / 65_535.
}

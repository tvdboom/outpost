use std::collections::HashMap;

use bevy::{prelude::*, render::render_resource::TextureFormat};

use super::wall::{DEPTH, noise};
use crate::{
    combat::{Battle, FORT, Material, WALL_TILE_WIDTH, WallSection, WallTile},
    ui::assets::Art,
};

pub(super) const APRON_SIZE: f32 = FORT * 2. + 44.;

#[derive(Default)]
pub(crate) struct Fractures {
    walls: HashMap<u64, FracturedTile>,
    fences: HashMap<(AssetId<Image>, [bool; 2]), Handle<Image>>,
    apron: Option<FracturedApron>,
}

struct FracturedTile {
    source: AssetId<Image>,
    material: Material,
    scar: f32,
    stage: u8,
    ends: [bool; 2],
    texture: Handle<Image>,
}

struct FracturedApron {
    source: AssetId<Image>,
    openings: [bool; WallTile::COUNT],
    texture: Handle<Image>,
}

impl Fractures {
    pub(super) fn texture(
        &mut self,
        images: &mut Assets<Image>,
        source: &Handle<Image>,
        material: Material,
        id: u64,
        section: WallSection,
        ends: [bool; 2],
    ) -> Handle<Image> {
        let stage = ((0.93 - section.integrity).max(0.) * 7.5).ceil() as u8;
        if stage == 0 && ends == [false; 2] {
            self.walls.remove(&id);
            return source.clone();
        }
        if let Some(tile) = self.walls.get(&id)
            && tile.source == source.id()
            && tile.material == material
            && tile.scar == section.scar
            && tile.stage == stage
            && tile.ends == ends
        {
            return tile.texture.clone();
        }

        let Some(source_image) = images.get(source) else {
            return source.clone();
        };
        let image = if stage == 0 {
            rgba_copy(source_image)
        } else {
            fracture(
                source_image,
                material,
                id,
                section.scar,
                f32::from(stage) / 7.,
            )
        };
        let Some(mut image) = image else {
            return source.clone();
        };
        cut_ends(&mut image, ends, EndProfile::wall(material));
        let texture = images.add(image);
        self.walls.insert(
            id,
            FracturedTile {
                source: source.id(),
                material,
                scar: section.scar,
                stage,
                ends,
                texture: texture.clone(),
            },
        );
        texture
    }

    pub(super) fn clear(&mut self, id: u64) {
        self.walls.remove(&id);
    }

    pub(super) fn fence_texture(
        &mut self,
        images: &mut Assets<Image>,
        art: &Art,
        ends: [bool; 2],
        reinforcement: bool,
    ) -> Handle<Image> {
        let (source, profile) = if reinforcement {
            (&art.metal, EndProfile::wall(Material::Metal))
        } else {
            (&art.fence, EndProfile::WIRE)
        };
        if ends == [false; 2] {
            return source.clone();
        }
        let key = (source.id(), ends);
        if let Some(texture) = self.fences.get(&key) {
            return texture.clone();
        }
        let Some(mut image) = images.get(source).and_then(rgba_copy) else {
            return source.clone();
        };
        cut_ends(&mut image, ends, profile);
        let texture = images.add(image);
        self.fences.insert(key, texture.clone());
        texture
    }

    pub(super) fn apron_texture(
        &mut self,
        images: &mut Assets<Image>,
        source: &Handle<Image>,
        battle: &Battle,
    ) -> Handle<Image> {
        let mut openings = [false; WallTile::COUNT];
        for tile in WallTile::all() {
            openings[tile.index()] = battle.wall_section(tile).open();
        }
        if !openings.contains(&true) {
            self.apron = None;
            return source.clone();
        }
        if let Some(apron) = &self.apron
            && apron.source == source.id()
            && apron.openings == openings
        {
            return apron.texture.clone();
        }
        let Some(image) = images
            .get(source)
            .and_then(|image| breach_apron(image, &openings))
        else {
            return source.clone();
        };
        let texture = images.add(image);
        self.apron = Some(FracturedApron {
            source: source.id(),
            openings,
            texture: texture.clone(),
        });
        texture
    }
}

fn rgba_copy(source: &Image) -> Option<Image> {
    (matches!(
        source.texture_descriptor.format,
        TextureFormat::Rgba8UnormSrgb | TextureFormat::Rgba8Unorm
    ) && source.data.is_some())
    .then(|| source.clone())
}

#[derive(Clone, Copy)]
pub(super) struct EndProfile {
    cut: [f32; 11],
    edge: [u8; 3],
}

impl EndProfile {
    pub(super) const WIRE: Self = Self {
        cut: [
            0.09, 0.19, 0.12, 0.22, 0.18, 0.23, 0.12, 0.18, 0.08, 0.17, 0.12,
        ],
        edge: [126, 128, 113],
    };

    fn wall(material: Material) -> Self {
        let (cut, edge) = match material {
            Material::Wood => (
                [
                    0.19, 0.055, 0.15, 0.08, 0.24, 0.16, 0.21, 0.08, 0.18, 0.10, 0.20,
                ],
                [157, 118, 79],
            ),
            Material::Stone => (
                [
                    0.18, 0.17, 0.08, 0.08, 0.18, 0.22, 0.18, 0.12, 0.12, 0.19, 0.17,
                ],
                [131, 127, 110],
            ),
            Material::Metal => (
                [
                    0.16, 0.077, 0.13, 0.10, 0.21, 0.20, 0.17, 0.08, 0.16, 0.14, 0.19,
                ],
                [149, 143, 125],
            ),
        };
        Self { cut, edge }
    }

    pub(super) fn inset(self, side: usize, y: f32) -> f32 {
        let row = if side == 0 { y } else { 1. - y };
        let sample = row * (self.cut.len() - 1) as f32;
        let lo = (sample as usize).min(self.cut.len() - 2);
        self.cut[lo].lerp(self.cut[lo + 1], sample - lo as f32)
    }
}

fn cut_ends(image: &mut Image, ends: [bool; 2], profile: EndProfile) {
    let width = image.width() as usize;
    let height = image.height() as usize;
    let pixels = image.data.as_mut().unwrap();
    for (side, broken) in ends.into_iter().enumerate() {
        if !broken {
            continue;
        }
        for row in 0..height {
            let cut = profile.inset(side, (row as f32 + 0.5) / height as f32) * width as f32;
            let edge_width = width as f32 * 0.034;
            for offset in 0..((cut + edge_width).ceil() as usize).min(width) {
                let column = if side == 0 {
                    offset
                } else {
                    width - 1 - offset
                };
                let pixel = &mut pixels[(row * width + column) * 4..][..4];
                let distance = offset as f32 + 0.5 - cut;
                pixel[3] = (f32::from(pixel[3]) * (distance + 0.5).clamp(0., 1.)) as u8;
                let exposed = (1. - distance.max(0.) / edge_width).clamp(0., 1.) * 0.55;
                for (channel, edge_color) in pixel.iter_mut().zip(profile.edge) {
                    *channel = f32::from(*channel).lerp(f32::from(edge_color), exposed) as u8;
                }
            }
        }
    }
}

fn breach_apron(source: &Image, openings: &[bool; WallTile::COUNT]) -> Option<Image> {
    let mut image = rgba_copy(source)?;
    let width = image.width() as usize;
    let height = image.height() as usize;
    let pixels = image.data.as_mut()?;
    // The concrete art includes a continuous border underneath the wall sprites.
    let (rgba, _) = pixels.as_chunks_mut::<4>();
    for (index, pixel) in rgba.iter_mut().enumerate() {
        let pos = Vec2::new(
            (index % width) as f32 / width as f32 - 0.5,
            0.5 - (index / width) as f32 / height as f32,
        ) * APRON_SIZE;
        let depth = pos.abs().max_element() - FORT;
        if depth < -17. || pixel[3] == 0 {
            continue;
        }
        let tile = WallTile::at_position(pos);
        let along = (pos - tile.center()).dot(tile.tangent());
        let edge = if along < 0. { 0 } else { 1 };
        let fade = if openings[tile.index()] {
            1.
        } else if openings[tile.neighbors()[edge].index()] {
            // Carry the break beneath the chipped end of the standing wall.
            let from_joint = WALL_TILE_WIDTH * 0.5 - along.abs();
            ((20. - from_joint) / 5.).clamp(0., 1.)
        } else {
            continue;
        };
        let chips = 2.6 * (pos.dot(Vec2::new(0.42, 0.37))).sin()
            + 1.4 * (pos.dot(Vec2::new(0.91, -0.76))).sin();
        let distance = depth + 11. + chips;
        pixel[3] = (f32::from(pixel[3]) * (1. - (distance * 0.7 + 0.5).clamp(0., 1.) * fade)) as u8;
    }
    Some(image)
}

fn fracture(source: &Image, material: Material, id: u64, scar: f32, damage: f32) -> Option<Image> {
    let mut image = rgba_copy(source)?;
    let width = image.width() as usize;
    let height = image.height() as usize;
    let pixels = image.data.as_mut()?;
    let span = 5. + damage * 16.;
    let limit = WALL_TILE_WIDTH * 0.5 - span - 1.;
    let center = scar.clamp(-limit, limit);
    let mirror = if id.is_multiple_of(2) { 1. } else { -1. };
    let (profile, edge): ([f32; 11], [u8; 3]) = match material {
        Material::Wood => (
            [0., 0.10, 0.69, 0.52, 1., 0.84, 0.96, 0.47, 0.55, 0.09, 0.],
            [168, 126, 85],
        ),
        Material::Stone => (
            [0., 0.21, 0.38, 0.72, 0.68, 0.89, 1., 0.71, 0.31, 0.25, 0.],
            [147, 143, 126],
        ),
        Material::Metal => (
            [0., 0.05, 0.24, 0.35, 0.87, 0.74, 1., 0.39, 0.20, 0.12, 0.],
            [163, 159, 147],
        ),
    };
    let depth = 4. + 26. * damage;
    let lower_span = 2. + damage * 5.;
    let lower_center = center + mirror * span * (0.50 + noise(id, 16) * 0.26);
    let edge_width = 1.0 + damage * 1.1;
    for column in 0..width {
        let x = ((column as f32 + 0.5) / width as f32 - 0.5) * WALL_TILE_WIDTH;
        let position = (x - center) * mirror / span;
        let sample = ((position + 1.) * 5.).clamp(0., 10.);
        let left = (sample as usize).min(profile.len() - 2);
        let top = depth * profile[left].lerp(profile[left + 1], sample - left as f32);
        let lower_cut = (1. - ((x - lower_center) / lower_span).abs()).max(0.);
        // Keep a narrow strip connecting the two sides until the section collapses.
        let bottom = ((damage - 0.28).max(0.) * 14. * lower_cut).min(DEPTH - top - 1.7);
        if top + bottom < 0.01 {
            continue;
        }
        for row in 0..height {
            let y = (row as f32 + 0.5) * DEPTH / height as f32;
            let mut distance = DEPTH;
            if top > 0.01 {
                distance = y - top;
            }
            if bottom > 0.01 {
                distance = distance.min(DEPTH - y - bottom);
            }
            let pixel = &mut pixels[(row * width + column) * 4..][..4];
            let coverage = (distance * 1.8 + 0.5).clamp(0., 1.);
            pixel[3] = (f32::from(pixel[3]) * coverage) as u8;
            if distance > -0.3 && distance < edge_width {
                let exposed = (1. - distance.max(0.) / edge_width) * 0.76;
                for (channel, edge_color) in pixel.iter_mut().zip(edge) {
                    *channel = f32::from(*channel).lerp(f32::from(edge_color), exposed) as u8;
                }
            }
        }
    }
    Some(image)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::render::render_resource::{Extent3d, TextureDimension};

    fn opaque_image(width: u32, height: u32) -> Image {
        Image::new(
            Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            vec![255; (width * height * 4) as usize],
            TextureFormat::Rgba8UnormSrgb,
            default(),
        )
    }

    #[test]
    fn a_critical_section_loses_its_silhouette_but_keeps_a_connection() {
        let source = opaque_image(160, 72);
        let pixel_count = 160 * 72;
        for material in [Material::Wood, Material::Stone, Material::Metal] {
            let light = fracture(&source, material, 0, 0., 1. / 7.).unwrap();
            let critical = fracture(&source, material, 0, 0., 1.).unwrap();
            let count = |image: &Image| {
                let (pixels, _) = image.data.as_ref().unwrap().as_chunks::<4>();
                pixels.iter().filter(|pixel| pixel[3] == 0).count()
            };
            assert!(count(&light) > 0);
            assert!(count(&critical) > pixel_count / 6);
            let critical = critical.data.unwrap();
            for x in 0..160 {
                assert!((0..72).any(|y| critical[(y * 160 + x) * 4 + 3] == 255));
            }
        }
    }

    #[test]
    fn exposed_wall_and_fence_ends_have_an_uneven_silhouette() {
        for profile in [EndProfile::wall(Material::Stone), EndProfile::WIRE] {
            let mut image = opaque_image(160, 72);
            cut_ends(&mut image, [true, false], profile);
            let pixels = image.data.unwrap();
            let first_opaque = |row: &[u8]| {
                let (pixels, _) = row.as_chunks::<4>();
                pixels.iter().position(|pixel| pixel[3] == 255)
            };
            let (rows, _) = pixels.as_chunks::<{ 160 * 4 }>();
            let mut rows = rows.iter();
            for row in rows.clone() {
                assert_eq!(row[3], 0);
                assert_eq!(row[160 * 4 - 1], 255);
            }
            assert_ne!(
                first_opaque(rows.clone().next().unwrap()),
                first_opaque(rows.next_back().unwrap())
            );
        }
    }

    #[test]
    fn apron_border_clears_across_contiguous_breaches() {
        let source = opaque_image(562, 562);
        let north = WallTile::at(Vec2::Y, Vec2::ZERO);
        let eastward = north.neighbors()[1];
        let mut openings = [false; WallTile::COUNT];
        openings[north.index()] = true;
        openings[eastward.index()] = true;
        let pixels = breach_apron(&source, &openings).unwrap().data.unwrap();
        let alpha = |pos: Vec2| {
            let uv = Vec2::splat(0.5) + pos * Vec2::new(1., -1.) / APRON_SIZE;
            let x = (uv.x * 562.) as usize;
            let y = (uv.y * 562.) as usize;
            pixels[(y * 562 + x) * 4 + 3]
        };
        assert_eq!(alpha(north.center()), 0);
        assert_eq!(alpha(north.center().lerp(eastward.center(), 0.5)), 0);
        let standing = north.neighbors()[0];
        let joint = standing.center().lerp(north.center(), 0.5);
        assert_eq!(alpha(joint - Vec2::X * 8.), 0);
        assert_eq!(alpha(standing.center()), 255);
        assert_eq!(alpha(north.center() - Vec2::Y * 20.), 255);
    }
}

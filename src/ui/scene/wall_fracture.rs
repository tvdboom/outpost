use std::collections::HashMap;

use bevy::{prelude::*, render::render_resource::TextureFormat};

use super::wall::{DEPTH, noise};
use crate::combat::{Material, WALL_TILE_WIDTH};

#[derive(Default)]
pub(crate) struct Fractures(HashMap<u64, FracturedTile>);

struct FracturedTile {
    source: AssetId<Image>,
    material: Material,
    scar: f32,
    stage: u8,
    texture: Handle<Image>,
}

impl Fractures {
    pub(super) fn texture(
        &mut self,
        images: &mut Assets<Image>,
        source: &Handle<Image>,
        material: Material,
        id: u64,
        scar: f32,
        integrity: f32,
    ) -> Handle<Image> {
        let stage = ((0.93 - integrity).max(0.) * 7.5).ceil() as u8;
        if stage == 0 {
            self.0.remove(&id);
            return source.clone();
        }
        if let Some(tile) = self.0.get(&id)
            && tile.source == source.id()
            && tile.material == material
            && tile.scar == scar
            && tile.stage == stage
        {
            return tile.texture.clone();
        }

        let Some(image) = images
            .get(source)
            .and_then(|image| fracture(image, material, id, scar, f32::from(stage) / 7.))
        else {
            return source.clone();
        };
        let texture = images.add(image);
        self.0.insert(
            id,
            FracturedTile {
                source: source.id(),
                material,
                scar,
                stage,
                texture: texture.clone(),
            },
        );
        texture
    }

    pub(super) fn clear(&mut self, id: u64) {
        self.0.remove(&id);
    }
}

fn fracture(source: &Image, material: Material, id: u64, scar: f32, damage: f32) -> Option<Image> {
    if !matches!(
        source.texture_descriptor.format,
        TextureFormat::Rgba8UnormSrgb | TextureFormat::Rgba8Unorm
    ) {
        return None;
    }
    let mut image = source.clone();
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

    #[test]
    fn a_critical_section_loses_its_silhouette_but_keeps_a_connection() {
        let pixel_count = 160 * 72;
        let source = Image::new(
            Extent3d {
                width: 160,
                height: 72,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            vec![255; pixel_count * 4],
            TextureFormat::Rgba8UnormSrgb,
            default(),
        );
        for material in [Material::Wood, Material::Stone, Material::Metal] {
            let light = fracture(&source, material, 0, 0., 1. / 7.).unwrap();
            let critical = fracture(&source, material, 0, 0., 1.).unwrap();
            let count = |image: &Image| {
                image
                    .data
                    .as_ref()
                    .unwrap()
                    .chunks_exact(4)
                    .filter(|pixel| pixel[3] == 0)
                    .count()
            };
            assert!(count(&light) > 0);
            assert!(count(&critical) > pixel_count / 6);
            let critical = critical.data.unwrap();
            for x in 0..160 {
                assert!((0..72).any(|y| critical[(y * 160 + x) * 4 + 3] == 255));
            }
        }
    }
}

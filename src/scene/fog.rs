use bevy::{
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

use super::Painter;
use crate::battle::{Battle, FIELD, LAND_HALF, Searchlight};

const MASK_SIZE: usize = 512;
const MASK_EXTENT: f32 = 1.025;
const LIT_EXTENT: f32 = FIELD + 100.;
const FOG_GROUP: u8 = 31;
const FOG_Z: f32 = 32.;

#[derive(Resource)]
pub(crate) struct Fog {
    normal: Handle<Image>,
    illuminated: Handle<Image>,
    scaled_mask: Vec<u8>,
    scaled_extent: f32,
    beam_shapes: Vec<(Vec2, Vec2, f32)>,
}

impl FromWorld for Fog {
    fn from_world(world: &mut World) -> Self {
        let mut pixels = Vec::with_capacity(MASK_SIZE * MASK_SIZE * 4);
        for y in 0..MASK_SIZE {
            for x in 0..MASK_SIZE {
                let point = ((Vec2::new(x as f32, y as f32) + 0.5) * (2. / MASK_SIZE as f32) - 1.)
                    * MASK_EXTENT;
                let wisps = (point.x * 17. + (point.y * 11.).sin()).sin() * (point.y * 9.).cos();
                let clear = 0.62 + 0.05 * wisps;
                let t = ((point.length() - clear) / (1. - clear)).clamp(0., 1.);
                let alpha = t * t * (3. - 2. * t);
                pixels.extend_from_slice(&[255, 255, 255, (255. * alpha).round() as u8]);
            }
        }
        let texture = |pixels| {
            Image::new(
                Extent3d {
                    width: MASK_SIZE as u32,
                    height: MASK_SIZE as u32,
                    depth_or_array_layers: 1,
                },
                TextureDimension::D2,
                pixels,
                TextureFormat::Rgba8UnormSrgb,
                default(),
            )
        };
        let mut images = world.resource_mut::<Assets<Image>>();
        Self {
            normal: images.add(texture(pixels)),
            illuminated: images.add(texture(vec![255; MASK_SIZE * MASK_SIZE * 4])),
            scaled_mask: vec![255; MASK_SIZE * MASK_SIZE * 4],
            scaled_extent: 0.,
            beam_shapes: Vec::new(),
        }
    }
}

impl Fog {
    pub(super) fn draw(
        &mut self,
        painter: &mut Painter,
        battle: &Battle,
        images: &mut Assets<Image>,
    ) {
        let daylight = battle.light;
        let extent = (battle.sight_range() + 180. * daylight) * MASK_EXTENT;
        let beams: Vec<_> = battle.searchlights().filter(|light| light.active).collect();
        let (image, extent) = if beams.is_empty() {
            (&self.normal, extent)
        } else {
            self.reveal_beams(images, extent.round(), &beams);
            (&self.illuminated, LIT_EXTENT)
        };
        let color = Color::srgba(
            0.065 + 0.075 * daylight,
            0.088 + 0.082 * daylight,
            0.091 + 0.069 * daylight,
            0.98 - 0.02 * daylight,
        );
        painter.image(
            FOG_GROUP,
            0,
            image,
            Vec2::splat(2. * extent),
            Vec2::ZERO,
            FOG_Z,
            0.,
            color,
        );

        // Continue the fog beyond the mask out to the edge of the wilderness.
        let outer = LAND_HALF - extent;
        let center = extent + 0.5 * outer;
        for (index, (position, size)) in [
            (Vec2::X * center, Vec2::new(outer, 2. * extent)),
            (Vec2::NEG_X * center, Vec2::new(outer, 2. * extent)),
            (Vec2::Y * center, Vec2::new(2. * LAND_HALF, outer)),
            (Vec2::NEG_Y * center, Vec2::new(2. * LAND_HALF, outer)),
        ]
        .into_iter()
        .enumerate()
        {
            painter.solid(FOG_GROUP, index as u64 + 1, color, size, position, FOG_Z);
        }
    }

    fn reveal_beams(&mut self, images: &mut Assets<Image>, extent: f32, beams: &[Searchlight]) {
        let shapes: Vec<_> = beams
            .iter()
            .map(|light| (light.position(), light.aim, light.range()))
            .collect();
        let rescale = extent != self.scaled_extent;
        if !rescale && shapes == self.beam_shapes {
            return;
        }
        if rescale {
            let original = images.get(&self.normal).unwrap().data.as_ref().unwrap();
            let source: Vec<_> = (0..MASK_SIZE)
                .map(|i| {
                    let center = MASK_SIZE as f32 * 0.5;
                    let coord = (i as f32 + 0.5 - center) * LIT_EXTENT / extent + center;
                    (0. ..MASK_SIZE as f32)
                        .contains(&coord)
                        .then_some(coord as usize)
                })
                .collect();
            for (y, row) in self.scaled_mask.chunks_exact_mut(MASK_SIZE * 4).enumerate() {
                for (x, pixel) in row.chunks_exact_mut(4).enumerate() {
                    pixel[3] = match (source[x], source[y]) {
                        (Some(sx), Some(sy)) => original[(sy * MASK_SIZE + sx) * 4 + 3],
                        _ => 255,
                    };
                }
            }
            self.scaled_extent = extent;
        }
        let mut illuminated = images.get_mut(&self.illuminated).unwrap();
        let pixels = illuminated.data.as_mut().unwrap();
        pixels.copy_from_slice(&self.scaled_mask);
        let step = 2. * LIT_EXTENT / MASK_SIZE as f32;
        let texel = |world: f32| ((world + LIT_EXTENT) / step).clamp(0., MASK_SIZE as f32) as usize;
        for &beam in beams {
            let origin = beam.position();
            let tip = origin + beam.aim * beam.range();
            // Bound the cone by a rectangle along the beam so we only touch nearby texels.
            let edge = beam.aim.perp().abs() * (beam.range() * 0.31);
            let lo = origin.min(tip) - edge;
            let hi = origin.max(tip) + edge;
            for y in texel(-hi.y)..(texel(-lo.y) + 1).min(MASK_SIZE) {
                for x in texel(lo.x)..(texel(hi.x) + 1).min(MASK_SIZE) {
                    let alpha = &mut pixels[(y * MASK_SIZE + x) * 4 + 3];
                    let point = Vec2::new(x as f32 + 0.5, -(y as f32 + 0.5)) * step
                        + Vec2::new(-LIT_EXTENT, LIT_EXTENT);
                    if *alpha > 24 && beam.covers(point) {
                        *alpha = 24;
                    }
                }
            }
        }
        self.beam_shapes = shapes;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battle::{SearchlightUpgrade, WallEquipment};

    #[test]
    fn a_searchlight_clears_fog_in_its_cone_beyond_normal_sight() {
        let mut world = World::new();
        world.init_resource::<Assets<Image>>();
        let mut fog = Fog::from_world(&mut world);
        let mut images = world.resource_mut::<Assets<Image>>();
        let mut battle = Battle::new("Test".into(), true);
        let tile = WallEquipment::tiles().next().unwrap();
        assert!(battle.place_wall_equipment(WallEquipment::Searchlight, tile));
        assert!(battle.upgrade_searchlight(tile, SearchlightUpgrade::Range));
        battle.start_night();
        battle.tick(0.16);
        battle.enemies[0].pos = tile.center() + Vec2::Y * 710.;
        battle.tick(0.05);

        let beam = battle.searchlights().next().unwrap();
        let target = battle.enemies[0].pos;
        assert!(beam.covers(target));
        fog.reveal_beams(&mut images, battle.sight_range() * MASK_EXTENT, &[beam]);
        let mask = images.get(&fog.illuminated).unwrap().data.as_ref().unwrap();
        let alpha = |point: Vec2| {
            let texel = (Vec2::new(point.x, -point.y) + Vec2::splat(LIT_EXTENT))
                * (MASK_SIZE as f32 / (2. * LIT_EXTENT));
            mask[(texel.y as usize * MASK_SIZE + texel.x as usize) * 4 + 3]
        };
        assert_eq!(alpha(target), 24);
        assert_eq!(alpha(Vec2::new(target.x, -target.y)), 255);
    }
}

use bevy::{
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

use super::Painter;
use crate::{
    combat::{Battle, FIELD, LAND_HALF, Searchlight, SightArea},
    hive::Side,
};

const MASK_SIZE: usize = 512;
const MASK_EXTENT: f32 = 1.025;
const WATCHTOWER_FADE_START: f32 = 0.88;
const SEARCHLIGHT_EXTENT: f32 = FIELD + 200.;
const SEARCHLIGHT_MIN_ALPHA: u8 = 24;
const SEARCHLIGHT_FADE_START: f32 = 0.92;
const SEARCHLIGHT_FADE_END: f32 = 1.12;
pub(super) const FOG_GROUP: u8 = 31;
pub(super) const FOG_Z: f32 = 32.;

fn fog_sight(battle: &Battle) -> SightArea {
    let mut sight = battle.sight_area();
    sight.radius += 180. * battle.light;
    sight
}

fn beam_extent(beam: Searchlight) -> f32 {
    beam.position().abs().max_element() + beam.range() * SEARCHLIGHT_FADE_END
}

pub(super) fn pan_extent(battle: &Battle) -> f32 {
    let base = FIELD + 75.;
    if battle.local_side == Side::Hive {
        return base;
    }
    // Include installed lights so tracking a new target does not move the camera boundary.
    battle.searchlights().map(beam_extent).fold(
        base.max(fog_sight(battle).farthest() * MASK_EXTENT),
        f32::max,
    )
}

pub(super) fn south_edge(battle: &Battle) -> Option<f32> {
    if battle.local_side == Side::Hive {
        return None;
    }
    let sight = fog_sight(battle);
    let ambient = (sight.radius + sight.extension_at(Vec2::NEG_Y).y) * MASK_EXTENT;
    let visible_distance = battle
        .searchlights()
        .filter(|light| light.active)
        .map(|light| light.range() - light.position().y)
        .fold(ambient, f32::max);
    Some(-visible_distance)
}

#[derive(Resource)]
pub(crate) struct Fog {
    normal: Handle<Image>,
    illuminated: Handle<Image>,
    scaled_mask: Vec<u8>,
    scaled_sight: Option<(SightArea, f32)>,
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
            scaled_sight: None,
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
        if battle.local_side == Side::Hive {
            return;
        }
        let daylight = battle.light;
        let mut sight = fog_sight(battle);
        let beams: Vec<_> = battle.searchlights().filter(|light| light.active).collect();
        let (image, extent) = if beams.is_empty() && sight.max_extension() == 0. {
            (&self.normal, sight.radius * MASK_EXTENT)
        } else {
            sight.radius = sight.radius.round();
            let extent = self.compose_mask(images, sight, &beams);
            (&self.illuminated, extent)
        };
        let color = Color::srgba(
            0.065 + 0.075 * daylight,
            0.088 + 0.082 * daylight,
            0.091 + 0.069 * daylight,
            0.98_f32.lerp(0.24, daylight * daylight),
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

    fn compose_mask(
        &mut self,
        images: &mut Assets<Image>,
        sight: SightArea,
        beams: &[Searchlight],
    ) -> f32 {
        let shapes: Vec<_> = beams
            .iter()
            .map(|light| (light.position(), light.aim, light.range()))
            .collect();
        let extent = beams.iter().copied().map(beam_extent).fold(
            SEARCHLIGHT_EXTENT.max(sight.farthest() * MASK_EXTENT),
            f32::max,
        );
        let step = 2. * extent / MASK_SIZE as f32;
        let rescale = self.scaled_sight != Some((sight, extent));
        if !rescale && shapes == self.beam_shapes {
            return extent;
        }
        if rescale {
            let original = images.get(&self.normal).unwrap().data.as_ref().unwrap();
            let sample = |normalized: f32| {
                let coord = (normalized / MASK_EXTENT + 1.) * (MASK_SIZE as f32 * 0.5);
                (0. ..MASK_SIZE as f32)
                    .contains(&coord)
                    .then_some(coord as usize)
            };
            let (columns, rows): (Vec<_>, Vec<_>) = (0..MASK_SIZE)
                .map(|i| {
                    let offset = (i as f32 + 0.5) * step - extent;
                    let point = sight.normalized(Vec2::new(offset, -offset));
                    ((point.x, sample(point.x)), (point.y, sample(-point.y)))
                })
                .unzip();
            let (mask_rows, _) = self.scaled_mask.as_chunks_mut::<{ MASK_SIZE * 4 }>();
            for ((y, sy), row) in rows.into_iter().zip(mask_rows) {
                let (pixels, _) = row.as_chunks_mut::<4>();
                for (&(x, sx), pixel) in columns.iter().zip(pixels) {
                    pixel[3] = match (sx, sy) {
                        (Some(sx), Some(sy)) => {
                            let ambient = original[(sy * MASK_SIZE + sx) * 4 + 3];
                            let axis = sight.extension_at(Vec2::new(x, y)).cmpgt(Vec2::ZERO);
                            watchtower_alpha(
                                Vec2::new(x, y),
                                Vec2::select(axis, Vec2::ONE, Vec2::ZERO),
                                ambient,
                            )
                        }
                        _ => 255,
                    };
                }
            }
            self.scaled_sight = Some((sight, extent));
        }
        let mut illuminated = images.get_mut(&self.illuminated).unwrap();
        let pixels = illuminated.data.as_mut().unwrap();
        pixels.copy_from_slice(&self.scaled_mask);
        let texel = |world: f32| ((world + extent) / step).clamp(0., MASK_SIZE as f32) as usize;
        for &beam in beams {
            let origin = beam.position();
            let range = beam.range();
            // Keep enemies visible at the beam's reach and blend the fog around the tip.
            let fade_range = range * SEARCHLIGHT_FADE_END;
            let tip = origin + beam.aim * fade_range;
            // Bound the cone by a rectangle along the beam so we only touch nearby texels.
            let edge = beam.aim.perp().abs() * (fade_range * 0.31);
            let lo = origin.min(tip) - edge;
            let hi = origin.max(tip) + edge;
            for y in texel(-hi.y)..(texel(-lo.y) + 1).min(MASK_SIZE) {
                for x in texel(lo.x)..(texel(hi.x) + 1).min(MASK_SIZE) {
                    let index = (y * MASK_SIZE + x) * 4 + 3;
                    let alpha = &mut pixels[index];
                    if *alpha <= SEARCHLIGHT_MIN_ALPHA {
                        continue;
                    }
                    let point = Vec2::new(x as f32 + 0.5, -(y as f32 + 0.5)) * step
                        + Vec2::new(-extent, extent);
                    if beam.covers_within(point, fade_range) {
                        let distance = origin.distance(point) / range;
                        let fade = ((distance - SEARCHLIGHT_FADE_START)
                            / (SEARCHLIGHT_FADE_END - SEARCHLIGHT_FADE_START))
                            .clamp(0., 1.);
                        let fade = fade * fade * (3. - 2. * fade);
                        let clear = f32::from(SEARCHLIGHT_MIN_ALPHA);
                        let ambient = f32::from(self.scaled_mask[index]);
                        let lit = clear + (ambient - clear) * fade;
                        // Keep the strongest reveal when beams overlap.
                        *alpha = (*alpha).min(lit.round() as u8);
                    }
                }
            }
        }
        self.beam_shapes = shapes;
        extent
    }
}

fn watchtower_alpha(point: Vec2, axes: Vec2, ambient: u8) -> u8 {
    let facing = (point * axes).length_squared();
    if facing == 0. || ambient == 0 {
        return ambient;
    }
    let distance = point.length();
    let fade = ((distance - WATCHTOWER_FADE_START) / (1. - WATCHTOWER_FADE_START)).clamp(0., 1.);
    let tower_alpha = 255. * fade * fade * (3. - 2. * fade);
    // Keep the extended view clear ahead of the tower and blend it into the fog along the sides.
    let ambient = f32::from(ambient);
    let coverage = facing / point.length_squared();
    ambient.lerp(ambient.min(tower_alpha), coverage).round() as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{combat::WallEquipment, outposts::research::Research};

    fn alpha_at(mask: &Image, extent: f32, point: Vec2) -> u8 {
        let texel = (Vec2::new(point.x, -point.y) + Vec2::splat(extent))
            * (MASK_SIZE as f32 / (2. * extent));
        mask.data.as_ref().unwrap()[(texel.y as usize * MASK_SIZE + texel.x as usize) * 4 + 3]
    }

    #[test]
    fn a_watchtower_clears_the_night_fog_through_most_of_its_extra_range() {
        let mut world = World::new();
        world.init_resource::<Assets<Image>>();
        let mut fog = Fog::from_world(&mut world);
        let mut images = world.resource_mut::<Assets<Image>>();
        for direction in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
            let mut battle = Battle::new(true);
            battle.mark_researched(Research::GuardTowers);
            let tile = WallEquipment::tiles()
                .find(|tile| tile.outward() == direction)
                .unwrap();
            assert!(battle.place_wall_equipment(WallEquipment::Watchtower, tile));
            battle.start_night();

            let extent = fog.compose_mask(&mut images, battle.sight_area(), &[]);
            let mask = images.get(&fog.illuminated).unwrap();
            let in_range = direction * 800.;
            let near_edge = direction * 875.;
            let beyond = direction * 920.;
            assert!(battle.can_see(in_range));
            assert!(!battle.can_see(-in_range));
            assert!(!battle.can_see(beyond));
            assert!(alpha_at(mask, extent, in_range) < 85, "{direction:?}");
            assert!((170..255).contains(&alpha_at(mask, extent, near_edge)));
            assert_eq!(alpha_at(mask, extent, beyond), 255);
            assert_eq!(alpha_at(mask, extent, -in_range), 255);
            assert_eq!(alpha_at(mask, extent, in_range.perp()), 255);
        }
    }

    #[test]
    fn searchlight_clears_the_fog_at_its_targeting_limit() {
        let mut world = World::new();
        world.init_resource::<Assets<Image>>();
        let mut fog = Fog::from_world(&mut world);
        let mut images = world.resource_mut::<Assets<Image>>();
        let mut battle = Battle::new(true);
        use crate::combat::EnemyState;
        let tile = WallEquipment::tiles().next().unwrap();
        battle.research_points = 10;
        battle.scrap = 300;
        battle.mark_researched(Research::SearchlightDesign);
        assert!(battle.place_wall_equipment(WallEquipment::Searchlight, tile));
        let light = battle.searchlights().next().unwrap();
        let target = light.position() + tile.outward() * (light.range() * 0.99);
        battle.start_night();
        battle.tick(0.16);
        battle.enemies[0].pos = target;
        battle.enemies[0].state = EnemyState::Advance;
        assert!(!battle.can_see(target));
        battle.tick(0.01);

        let beam = battle.searchlights().next().unwrap();
        assert!(beam.covers(target));
        assert!(battle.can_see(target));
        let along_beam = |fraction| beam.position() + beam.aim * (beam.range() * fraction);
        let extent = fog.compose_mask(&mut images, battle.sight_area(), &[beam]);
        let mask = images.get(&fog.illuminated).unwrap();
        let middle = alpha_at(mask, extent, along_beam(0.7));
        let distant = alpha_at(mask, extent, target);
        let fade = alpha_at(mask, extent, along_beam(1.05));
        let beyond = along_beam(1.14);
        assert!(middle < distant && distant < 150);
        assert!(distant < fade && fade < 255);
        assert_eq!(alpha_at(mask, extent, beyond), 255);
        assert!(!battle.can_see(beyond));
        assert_eq!(alpha_at(mask, extent, Vec2::new(target.x, -target.y)), 255);
    }
}

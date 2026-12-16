//! Bake the knife stance, walk cycle and strike for both uniforms.

use std::path::Path;

use bevy::math::{Vec2, vec2};
use image::{Pixel, Rgba, RgbaImage, imageops};

use crate::{
    Options, Result,
    pixels::{FloatImage, ease, ellipse, polygon, sample, sprite},
    update,
};

const CELL: u32 = 128;
const SCALE: f32 = 3.;
const SIZE: u32 = CELL * SCALE as u32;

pub fn build(art: &Path, options: &Options) -> Result<bool> {
    let mut sheet = RgbaImage::new(8 * CELL, 6 * CELL);
    for (row, atlas) in ["soldier-patrol.png", "marine-rifle.png"]
        .iter()
        .enumerate()
    {
        let mut image = image::open(art.join(atlas))?.into_rgba32f();
        // The bilinear sampler expects premultiplied color at the silhouette.
        for Rgba([r, g, b, a]) in image.pixels_mut() {
            *r *= *a;
            *g *= *a;
            *b *= *a;
        }
        for i in 0..24 {
            let cell = pose(&image, row == 1, i);
            let cell = imageops::resize(&cell, CELL, CELL, imageops::FilterType::Triangle);
            imageops::overlay(
                &mut sheet,
                &cell,
                (i % 8) * 128,
                (row as i64 * 3 + i / 8) * 128,
            );
        }
    }
    update(&sheet, &art.join("infantry-knife.png"), options)
}

fn rotation(angle: f32) -> Vec2 {
    vec2(libm::cosf(angle), libm::sinf(angle))
}

fn pose(source: &FloatImage, marine: bool, index: i64) -> RgbaImage {
    // At 25 frames/s the seventh frame coincides with KnifeStrike::IMPACT.
    let frame = (index - 3).max(0) as f32;
    let ramp = |a, b| ease((frame - a) / (b - a));
    let load = ramp(0., 4.) - ramp(4., 7.);
    let strike = ramp(4., 7.) - ramp(8., 14.);
    let follow = ramp(8., 11.) - ramp(11., 19.);
    let step = ramp(1., 6.) - ramp(12., 19.);
    let walk = match index {
        1 => 1.,
        2 => -1.,
        _ => 0.,
    };
    let twist = 0.26 * load - 0.24 * strike - 0.16 * follow + 0.05 * walk;
    let translation = vec2(1.5 * load - 2. * follow, 3. * load - 9. * strike);
    let pivot = vec2(64., 60.);
    let shoulder = |x| pivot + translation + rotation(twist).rotate(vec2(x, -5.));
    let wrist = vec2(83., 49. + 3. * walk)
        .lerp(vec2(91., 65.), load)
        .lerp(vec2(72., 30.), strike)
        .lerp(vec2(58., 34.), follow);
    let elbow = vec2(85., 63. + 2. * walk)
        .lerp(vec2(83., 76.), load)
        .lerp(vec2(84., 41.), strike)
        .lerp(vec2(79., 39.), follow);
    let fist = vec2(53., 40. - 2. * walk)
        .lerp(vec2(57., 32.), load)
        .lerp(vec2(40., 51.), strike)
        .lerp(vec2(45., 48.), follow);
    let blade_angle = -0.24 + 1.12 * load - 0.09 * strike - 0.74 * follow;
    let mut cell = RgbaImage::new(SIZE, SIZE);
    arm(
        &mut cell,
        marine,
        shoulder(-12.),
        vec2(44., 55. + 8. * strike - 9. * load),
        fist,
    );
    arm(&mut cell, marine, shoulder(12.), elbow, wrist);

    // Keep the original kit, helmet and boots. The old gun and outstretched
    // hands are above the curved shoulder line in each patrol cel.
    let patrol = if index < 3 { index } else { 0 };
    for (x, y, dst) in cell.enumerate_pixels_mut() {
        let pos = (vec2(x as f32, y as f32) + 0.5) / SCALE;
        let lean = ease((100. - pos.y) / 39.);
        let mut uv = pivot + rotation(-twist * lean).rotate(pos - pivot - translation * lean);
        // Plant the lead foot ahead of the thrust and keep it there through the swing.
        let plant = step * ease((uv.y - 78.) / 20.);
        uv.x = 64. + (uv.x - 64.) / (1. + 0.22 * plant);
        uv.y += if uv.x < 64. { 6. * plant } else { -4. * plant };
        let offset = (uv.x - 64.).abs();
        let edge = (if marine { 40. } else { 42. }) + (offset * offset * 0.08).min(9.);
        if uv.y < edge {
            continue;
        }
        let mut color = sample(source, (uv.x + patrol as f32 * 128.) / 512., uv.y / 128.);
        for channel in &mut color[..3] {
            *channel *= 0.38 + 0.62 * ease((uv.y - edge) * 0.55);
        }
        dst.blend(&sprite(color, 1.));
    }
    glove(&mut cell, fist);
    knife(&mut cell, wrist, blade_angle);
    glove(&mut cell, wrist);
    cell
}

fn arm(cell: &mut RgbaImage, marine: bool, shoulder: Vec2, elbow: Vec2, wrist: Vec2) {
    let fabric = if marine {
        [67., 81., 96.]
    } else {
        [92., 79., 58.]
    };
    for (start, end, radius) in [(shoulder, elbow, 5.), (elbow, wrist, 4.3)] {
        let axis = end - start;
        let min = ((start.min(end) - radius) * SCALE).as_uvec2();
        let max = ((start.max(end) + radius) * SCALE).as_uvec2();
        for y in min.y..=max.y {
            for x in min.x..=max.x {
                let delta = vec2(x as f32, y as f32) / SCALE - start;
                let t = (delta.dot(axis) / axis.length_squared()).clamp(0., 1.);
                let normal = (delta - t * axis) / radius;
                let d = normal.length();
                if d > 1. {
                    continue;
                }
                let fold = libm::cosf(19. * t + normal.x * 2.8);
                let light = (1.1 - 0.46 * d - 0.22 * normal.x + 0.19 * fold)
                    * (0.25 + 0.75 * ease((1. - d) * 4.));
                let [r, g, b] = fabric.map(|v| (v * light) as u8);
                cell.put_pixel(x, y, Rgba([r, g, b, 255]));
            }
        }
    }
}

fn glove(cell: &mut RgbaImage, hand: Vec2) {
    let mut pad = |x, y, w, h, color| {
        let center = (hand + vec2(x, y)) * SCALE;
        ellipse(cell, center.x, center.y, w * SCALE, h * SCALE, Rgba(color));
    };
    pad(0., 0., 4.7, 5.4, [17, 15, 13, 255]);
    pad(-0.2, -0.5, 3.9, 4.3, [66, 54, 43, 255]);
    pad(0., 1., 3., 2.4, [40, 35, 29, 255]);
    for x in [-2., 0., 2.] {
        pad(x, -2., 0.8, 1.2, [114, 94, 72, 255]);
    }
}

fn knife(cell: &mut RgbaImage, wrist: Vec2, angle: f32) {
    let axis = rotation(angle);
    let mut facet = |points: &[[f32; 2]], color| {
        let points: Vec<_> = points
            .iter()
            .map(|&point| ((wrist + axis.rotate(point.into())) * SCALE).to_array())
            .collect();
        polygon(cell, &points, Rgba(color));
    };
    let dark = [18, 19, 20, 255];
    facet(&[[-2., 8.], [-2., -7.], [2., -7.], [2., 8.]], dark);
    facet(
        &[[-3., -6.], [-3., -18.], [0., -28.], [3., -19.], [3., -6.]],
        dark,
    );
    facet(
        &[[-2.2, -6.], [-2.2, -18.], [0., -27.], [2., -19.], [2., -6.]],
        [157, 181, 190, 255],
    );
    facet(
        &[[-2.2, -7.], [-2.2, -18.], [0., -27.], [0., -7.]],
        [249, 253, 244, 255],
    );
    facet(
        &[[0., -7.], [0., -20.], [1., -16.], [1., -7.]],
        [83, 102, 110, 255],
    );
    facet(&[[-5., -7.], [5., -7.], [4., -4.], [-4., -4.]], dark);
    facet(
        &[[-4., -6.5], [4., -6.5], [4., -5.5], [-4., -5.5]],
        [193, 159, 99, 255],
    );
}

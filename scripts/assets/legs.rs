use std::f32::consts::PI;

use image::Rgba;

use super::{
    animation::BroodMotion,
    pixels::{FloatImage, ease, sample},
    rigs::SegmentRig,
};

const RESOLUTION: u32 = BroodMotion::CELL * 2;

struct Limb {
    pixels: FloatImage,
    bounds: [u32; 4],
    hip: [f32; 2],
    side: f32,
    phase: f32,
}

pub struct Articulation {
    body: FloatImage,
    limbs: Vec<Limb>,
}

impl Articulation {
    pub fn new(tile: &FloatImage, rig: &SegmentRig) -> Self {
        let mut body = FloatImage::from_fn(RESOLUTION, RESOLUTION, |x, y| {
            Rgba(sample(tile, coordinate(x), coordinate(y)))
        });
        let mut limbs = Vec::new();
        for side in [-1., 1.] {
            for (index, &[hip, _, _]) in rig.legs.iter().enumerate() {
                limbs.push(Limb {
                    pixels: FloatImage::new(RESOLUTION, RESOLUTION),
                    bounds: [RESOLUTION, RESOLUTION, 0, 0],
                    hip: [0.5 + side * hip[0], hip[1]],
                    side,
                    phase: -0.91 * index as f32 + if side > 0. { PI } else { 0. },
                });
            }
        }
        for (x, y, color) in body.enumerate_pixels_mut() {
            let [u, v] = [coordinate(x), coordinate(y)];
            let reach = (u - 0.5).abs();
            if color.0[3] <= 0.001 || reach < 0.07 {
                continue;
            }
            let (index, path) = rig
                .legs
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| {
                    (v - leg_center(a, reach))
                        .abs()
                        .total_cmp(&(v - leg_center(b, reach)).abs())
                })
                .unwrap();
            let socket = path[0][0];
            let weight = ease((reach - socket) / 0.039);
            if weight == 0. {
                continue;
            }
            let limb = &mut limbs[index + if u < 0.5 { 0 } else { rig.legs.len() }];
            limb.pixels
                .put_pixel(x, y, Rgba(color.0.map(|c| c * weight)));
            let [left, top, right, bottom] = &mut limb.bounds;
            *left = (*left).min(x);
            *top = (*top).min(y);
            *right = (*right).max(x);
            *bottom = (*bottom).max(y);
            let keep = (1. - weight) / (1. - weight * color.0[3]).max(0.001);
            color.0 = color.0.map(|c| c * keep);
        }
        Self { body, limbs }
    }

    pub fn pose(&self, phase: f32, sweep: f32, lift: f32) -> FloatImage {
        let mut posed = self.body.clone();
        for leg in &self.limbs {
            let cycle = phase + leg.phase;
            let (sin, cos) = (leg.side * sweep * 3.2 * cycle.sin()).sin_cos();
            let curl = 1. - 2.3 * lift * cycle.cos().max(0.).powi(2);
            let [hx, hy] = leg.hip;
            let [left, top, right, bottom] = leg.bounds;
            // Allow room for the tip to swing beyond its rest bounds.
            let pad = (RESOLUTION as f32 * (0.02 + sweep + lift)).ceil() as u32;
            for y in top.saturating_sub(pad)..(bottom + pad + 1).min(RESOLUTION) {
                let dy = coordinate(y) - hy;
                for x in left.saturating_sub(pad)..(right + pad + 1).min(RESOLUTION) {
                    let dx = coordinate(x) - hx;
                    let fore = sample(
                        &leg.pixels,
                        hx + (dx * cos + dy * sin) / curl,
                        hy - dx * sin + dy * cos,
                    );
                    let back = &mut posed.get_pixel_mut(x, y).0;
                    for (dst, src) in back.iter_mut().zip(fore) {
                        *dst = src + *dst * (1. - fore[3]);
                    }
                }
            }
        }
        posed
    }
}

fn coordinate(pixel: u32) -> f32 {
    (pixel as f32 + 0.5) / RESOLUTION as f32
}

fn leg_center(&[hip, knee, toe]: &[[f32; 2]; 3], reach: f32) -> f32 {
    let (a, b) = if reach < knee[0] {
        (hip, knee)
    } else {
        (knee, toe)
    };
    let t = ((reach - a[0]) / (b[0] - a[0]).max(0.005)).clamp(0., 1.);
    a[1] + (b[1] - a[1]) * t
}

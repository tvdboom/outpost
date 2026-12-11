use std::f32::consts::{PI, TAU};

use image::{Rgba, imageops};

use super::{
    animation::BroodMotion,
    pixels::{FloatImage, ease, sample},
    rigs::{Gait, LegRig},
};

const RESOLUTION: u32 = BroodMotion::CELL * 2;
const PADDING: u32 = RESOLUTION / 8;
const POSE_SIZE: u32 = RESOLUTION + 2 * PADDING;

pub struct SteppingPose(FloatImage);

impl SteppingPose {
    pub fn sample(&self, x: f32, y: f32) -> [f32; 4] {
        let padded = |u| (u * RESOLUTION as f32 + PADDING as f32) / POSE_SIZE as f32;
        sample(&self.0, padded(x), padded(y))
    }
}

struct Limb {
    pixels: FloatImage,
    bounds: [u32; 4],
    hip: [f32; 2],
    knee: f32,
    toe: f32,
    slope: f32,
    side: f32,
    index: usize,
    phase: f32,
}

pub struct Articulation {
    body: FloatImage,
    limbs: Vec<Limb>,
    pub gait: Gait,
}

impl Articulation {
    pub fn new(tile: &FloatImage, rig: &LegRig) -> Self {
        let mut body = FloatImage::from_fn(RESOLUTION, RESOLUTION, |x, y| {
            Rgba(sample(tile, coordinate(x), coordinate(y)))
        });
        let mut limbs = Vec::new();
        for side in [-1., 1.] {
            for (index, path) in rig.legs.iter().enumerate() {
                let [hip, knee] = [path[0], path[1]];
                let toe = path[path.len() - 1];
                let slope = if rig.gait.ripples() {
                    0.
                } else {
                    ((toe[1] - hip[1]) / (toe[0] - hip[0]).max(0.10)).clamp(-1., 1.) * 0.62
                };
                let along = |joint: [f32; 2]| joint[0] - hip[0] + (joint[1] - hip[1]) * slope;
                let knee = along(knee).max(0.012);
                limbs.push(Limb {
                    pixels: FloatImage::new(RESOLUTION, RESOLUTION),
                    bounds: [RESOLUTION, RESOLUTION, 0, 0],
                    hip: [0.5 + side * hip[0], hip[1]],
                    knee,
                    toe: along(toe).max(knee + 0.02),
                    slope,
                    side,
                    index,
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
            let distance = |path: &[[f32; 2]]| {
                if rig.gait.ripples() {
                    (v - leg_center(path, reach)).abs()
                } else {
                    distance_to_leg(path, reach, v)
                }
            };
            let (index, path) = rig
                .legs
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| distance(a).total_cmp(&distance(b)))
                .unwrap();
            let limb = &mut limbs[index + if u < 0.5 { 0 } else { rig.legs.len() }];
            let from_hip = reach - path[0][0] + (v - path[0][1]) * limb.slope;
            let mut weight = ease(from_hip / 0.039);
            if rig.gait == Gait::Gravecoil && index == 0 {
                // Keep the large claws with the head where they sit inside the front feet.
                let claw_edge =
                    0.13 + 0.11 * ease((0.42 - v) / 0.10) - 0.026 * ease((0.18 - v) / 0.12);
                weight *= ease((reach - claw_edge) / 0.023);
            }
            if !rig.gait.ripples() {
                let near_body = 1. - ease((reach - 0.19) / 0.12);
                weight *= 1. - near_body * ease((distance(path) - 0.072) / 0.066);
            }
            if rig.gait == Gait::Scorpion {
                weight *= ease((v - 0.392) / 0.042);
            }
            if weight == 0. {
                continue;
            }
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
        Self {
            body,
            limbs,
            gait: rig.gait,
        }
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

    pub fn stepping(&self, phase: f32, stride: f32, lift: f32, exposed: f32) -> SteppingPose {
        let mut posed = FloatImage::new(POSE_SIZE, POSE_SIZE);
        imageops::replace(
            &mut posed,
            &self.body,
            i64::from(PADDING),
            i64::from(PADDING),
        );
        let coordinate = |pixel| (pixel as f32 + 0.5 - PADDING as f32) / RESOLUTION as f32;
        const STANCE: f32 = 0.60;
        for leg in &self.limbs {
            let delay = if self.gait.ripples() {
                leg.index as f32 * 0.145
            } else {
                (leg.index % 2) as f32 * 0.5
            };
            let cycle = (phase / TAU - delay + if leg.side > 0. { 0.5 } else { 0. }).rem_euclid(1.);
            let swing = ((cycle - STANCE) / (1. - STANCE)).max(0.);
            // Advance quickly in the air, then let the toe travel back at a constant
            // rate relative to the body while it is planted on the ground.
            let travel = if cycle < STANCE {
                2. * cycle / STANCE - 1.
            } else {
                1. - 2. * ease(swing)
            };
            let raised = (PI * swing).sin();
            let [hx, hy] = leg.hip;
            let deployed = ease((exposed - hy + 0.13) / 0.23);
            let folded = 1. - deployed;
            let reach = (leg.toe / 0.15).clamp(0.33, 1.);
            let forward = travel * stride * reach * deployed;
            let lift = raised * lift * reach * deployed;
            let knee_y = 0.42 * forward - 0.28 * lift + 0.025 * folded;
            let toe_y = forward - 0.40 * lift + 0.11 * folded * reach;
            let knee = (leg.knee * (1. - 0.38 * folded) - 0.13 * lift + leg.slope * knee_y)
                .max(leg.knee * 0.35);
            let toe = (leg.toe * (1. - 0.62 * folded) - 0.76 * lift + leg.slope * toe_y)
                .max(knee + (leg.toe - leg.knee) * 0.25);
            let [left, top, right, bottom] = leg.bounds;
            let pad = (RESOLUTION as f32 * (0.12 + stride)).ceil() as u32;
            let columns =
                (left + PADDING).saturating_sub(pad)..(right + PADDING + pad + 1).min(POSE_SIZE);
            let rows =
                (top + PADDING).saturating_sub(pad)..(bottom + PADDING + pad + 1).min(POSE_SIZE);
            for x in columns {
                let dx = (coordinate(x) - hx) * leg.side;
                for y in rows.clone() {
                    let dy = coordinate(y) - hy;
                    let along = dx + dy * leg.slope;
                    let (shift, shift_y) = if along <= knee {
                        let t = (along / knee).max(0.);
                        ((leg.knee - knee) * t, knee_y * t)
                    } else {
                        let t = ((along - knee) / (toe - knee)).min(1.);
                        (
                            (leg.knee - knee) * (1. - t) + (leg.toe - toe) * t,
                            knee_y + (toe_y - knee_y) * t,
                        )
                    };
                    let rest_x = dx + shift + leg.slope * shift_y;
                    let fore = sample(&leg.pixels, hx + rest_x * leg.side, coordinate(y) - shift_y);
                    let back = &mut posed.get_pixel_mut(x, y).0;
                    for (dst, src) in back.iter_mut().zip(fore) {
                        *dst = src + *dst * (1. - fore[3]);
                    }
                }
            }
        }
        SteppingPose(posed)
    }
}

fn coordinate(pixel: u32) -> f32 {
    (pixel as f32 + 0.5) / RESOLUTION as f32
}

fn leg_center(path: &[[f32; 2]], reach: f32) -> f32 {
    let [hip, knee, toe] = [path[0], path[1], path[path.len() - 1]];
    let (a, b) = if reach < knee[0] {
        (hip, knee)
    } else {
        (knee, toe)
    };
    let t = ((reach - a[0]) / (b[0] - a[0]).max(0.005)).clamp(0., 1.);
    a[1] + (b[1] - a[1]) * t
}

fn distance_to_leg(path: &[[f32; 2]], x: f32, y: f32) -> f32 {
    let distance = |[ax, ay]: [f32; 2], [bx, by]: [f32; 2]| {
        let [dx, dy] = [bx - ax, by - ay];
        let t = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy)).clamp(0., 1.);
        (x - ax - t * dx).hypot(y - ay - t * dy)
    };
    path.windows(2)
        .map(|pair| distance(pair[0], pair[1]))
        .fold(f32::INFINITY, f32::min)
}

use std::f32::consts::{PI, TAU};
use std::path::Path;

use image::{Pixel, Rgba, RgbaImage, imageops};

use crate::{
    Options, Result,
    animation::WORKER_WALK_FRAMES,
    pixels::{FloatImage, ease, sample, sprite},
    update,
};

const WIDTH: u32 = 144;
const HEIGHT: u32 = 128;
type Point = [f32; 2];

struct Pose {
    // The lower edge of the painted torso, where the old legs are cut away.
    underside: &'static [Point],
    // Hips, knees and toes of three far legs followed by three near legs.
    legs: [[Point; 3]; 6],
    forward: Point,
    antennae: [Point; 2],
    antenna_split_y: f32,
}

struct Body {
    torso: FloatImage,
    antennae: [FloatImage; 2],
}

#[rustfmt::skip]
const POSES: [Pose; 3] = [
    Pose {
        underside: &[[0., 80.], [22., 76.], [36., 69.], [50., 76.], [65., 80.], [76., 77.],
                      [91., 81.], [105., 78.], [113., 77.], [115., 100.], [144., 100.]],
        legs: [
            [[65., 71.], [39., 65.], [24., 92.]],
            [[78., 71.], [79., 75.], [73., 98.]],
            [[91., 71.], [106., 79.], [114., 94.]],
            [[66., 76.], [38., 74.], [21., 109.]],
            [[78., 77.], [60., 86.], [58., 115.]],
            [[89., 77.], [108., 82.], [124., 110.]],
        ],
        forward: [1., 0.],
        antennae: [[86., 62.], [101., 61.]],
        antenna_split_y: 38.,
    },
    Pose {
        underside: &[[0., 53.], [22., 45.], [34., 48.], [49., 61.], [58., 59.], [71., 72.],
                      [81., 72.], [89., 77.], [103., 95.], [144., 105.]],
        legs: [
            [[59., 56.], [35., 52.], [21., 81.]],
            [[73., 63.], [52., 64.], [40., 92.]],
            [[87., 72.], [116., 73.], [123., 101.]],
            [[59., 62.], [40., 70.], [25., 104.]],
            [[70., 69.], [61., 83.], [65., 115.]],
            [[81., 74.], [94., 86.], [112., 114.]],
        ],
        forward: [0.73, 0.59],
        antennae: [[82., 51.], [100., 57.]],
        antenna_split_y: 27.,
    },
    Pose {
        underside: &[[0., 80.], [25., 76.], [38., 69.], [51., 74.], [63., 79.], [74., 66.],
                      [87., 67.], [96., 70.], [109., 72.], [144., 75.]],
        legs: [
            [[62., 70.], [36., 63.], [22., 89.]],
            [[76., 65.], [60., 70.], [47., 96.]],
            [[85., 61.], [110., 63.], [122., 87.]],
            [[62., 75.], [36., 77.], [23., 110.]],
            [[71., 72.], [61., 87.], [62., 115.]],
            [[84., 68.], [106., 74.], [121., 102.]],
        ],
        forward: [0.78, -0.5],
        antennae: [[91., 47.], [100., 47.]],
        antenna_split_y: 37.,
    },
];

pub fn build(hive: &Path, options: &Options) -> Result<bool> {
    let source = image::load_from_memory(include_bytes!("colony-worker-poses.png"))?.into_rgba8();
    let mut sheet = RgbaImage::new(
        WIDTH * WORKER_WALK_FRAMES as u32,
        HEIGHT * POSES.len() as u32 * 2,
    );
    for (row, pose) in POSES.iter().enumerate() {
        let body = body(&source, row, pose);
        for working in [false, true] {
            let row = row + usize::from(working) * POSES.len();
            for frame in 0..WORKER_WALK_FRAMES {
                let phase = frame as f32 / WORKER_WALK_FRAMES as f32;
                let (reach, bob) = if working {
                    let reach = work_reach(phase);
                    (reach, 0.9 + 4.8 * reach)
                } else {
                    (0., 1.35 * (phase * 2. * TAU).cos())
                };
                let mut cell = RgbaImage::new(WIDTH, HEIGHT);
                let leg_pose = |cell: &mut RgbaImage, leg| {
                    if working {
                        tend_leg(cell, pose, leg, phase, bob);
                    } else {
                        draw_leg(cell, pose, leg, phase, bob);
                    }
                };
                for leg in 0..3 {
                    leg_pose(&mut cell, leg);
                }
                imageops::overlay(&mut cell, &body_pose(&body, pose, phase, bob, reach), 0, 0);
                for leg in 3..6 {
                    leg_pose(&mut cell, leg);
                }
                imageops::overlay(
                    &mut sheet,
                    &cell,
                    (frame as u32 * WIDTH).into(),
                    (row as u32 * HEIGHT).into(),
                );
            }
        }
    }
    update(&sheet, &hive.join("colony-wood-ant-walk.png"), options)
}

fn body(source: &RgbaImage, row: usize, pose: &Pose) -> Body {
    let edge = pose.underside;
    let mut torso = FloatImage::from_fn(WIDTH, HEIGHT, |x, y| {
        let x_pos = x as f32 + 0.5;
        let i = edge.partition_point(|p| p[0] < x_pos);
        let [a, b] = [edge[i - 1], edge[i]];
        let limit = a[1] + (b[1] - a[1]) * ((x_pos - a[0]) / (b[0] - a[0]));
        let [r, g, b, mut alpha] = source
            .get_pixel(x, row as u32 * HEIGHT + y)
            .0
            .map(|v| f32::from(v) / 255.);
        alpha *= ((limit - y as f32) / 2.).clamp(0., 1.);
        Rgba([r * alpha, g * alpha, b * alpha, alpha])
    });
    let mut antennae = std::array::from_fn(|_| FloatImage::new(WIDTH, HEIGHT));
    let [[left_x, _], [right_x, _]] = pose.antennae;
    let mid_x = (left_x + right_x) * 0.5;
    for (x, y, pixel) in torso.enumerate_pixels_mut() {
        // The feelers curve forward above the head. Split the source along
        // that curve so their independent sweeps can overlap without distortion.
        let split = mid_x + 0.7 * (pose.antenna_split_y - y as f32).max(0.);
        let side = usize::from(x as f32 > split);
        if (x as f32) >= left_x - 12. && (y as f32) < pose.antennae[side][1] - 2. {
            antennae[side].put_pixel(x, y, *pixel);
            *pixel = Rgba([0.; 4]);
        }
    }
    Body { torso, antennae }
}

fn body_pose(body: &Body, pose: &Pose, phase: f32, bob: f32, reach: f32) -> RgbaImage {
    let (left_sweep, left_bend) = (phase * TAU).sin_cos();
    let (right_sweep, right_bend) = (phase * TAU + 2.1).sin_cos();
    let motion = [
        [12. * left_sweep, left_bend],
        [10. * right_sweep, right_bend],
    ];
    RgbaImage::from_fn(WIDTH, HEIGHT, |x, y| {
        let x = x as f32 + 0.5;
        let lean = reach * ease((x - 55.) / 65.);
        let [x, y] = [x - 3.8 * lean, y as f32 + 0.5 - bob - 4.2 * lean];
        let mut color = sample(&body.torso, x / WIDTH as f32, y / HEIGHT as f32);
        for ((antenna, [_, root]), [sweep, bend]) in
            body.antennae.iter().zip(pose.antennae).zip(motion)
        {
            let flex = ((root - 2. - y) / 36.).clamp(0., 1.15).powi(2);
            let swept = sample(
                antenna,
                (x - (sweep + 4. * reach) * flex) / WIDTH as f32,
                (y - (2.7 * bend + 4. * reach) * flex * ease(y / 11.)) / HEIGHT as f32,
            );
            for (base, top) in color.iter_mut().zip(swept) {
                *base = top + *base * (1. - swept[3]);
            }
        }
        sprite(color, 1.)
    })
}

fn draw_leg(cell: &mut RgbaImage, pose: &Pose, leg: usize, phase: f32, bob: f32) {
    // Alternate tripods and stagger their rear, middle and front feet slightly.
    let far = leg < 3;
    let offset = (leg % 2) as f32 * 0.5 - (leg % 3) as f32 * 0.025;
    let cycle = (phase + offset).rem_euclid(1.);
    const SWING: f32 = 0.43;
    let swing = (cycle / SWING).min(1.);
    let lift = (swing * PI).sin().max(0.);
    let stance = ((cycle - SWING) / (1. - SWING)).max(0.);
    let sweep = -1. + 2. * (ease(swing) - stance);
    let [mut hip, mut knee, mut toe] = pose.legs[leg];
    let [dx, dy] = pose.forward;
    let reach = 18.;
    let step_height = if far { 13. } else { 11. };
    // The toe tracks back along the ground in stance and clears it during swing.
    hip[1] += bob;
    toe[0] += dx * reach * sweep;
    toe[1] += dy * reach * sweep - step_height * lift;
    let knee_sweep = 8. * sweep - 3. * lift;
    knee[0] += dx * knee_sweep;
    knee[1] += dy * knee_sweep - 7. * lift + 0.5 * bob;
    let ankle = [
        knee[0] + (toe[0] - knee[0]) * 0.72,
        knee[1] + (toe[1] - knee[1]) * 0.72 - 1.6,
    ];
    paint_leg(cell, [hip, knee, ankle, toe], far);
}

fn work_reach(phase: f32) -> f32 {
    (0.5 - 0.5 * (phase * TAU).cos()).powf(1.5)
}

fn tend_leg(cell: &mut RgbaImage, pose: &Pose, leg: usize, phase: f32, bob: f32) {
    let far = leg < 3;
    let [mut hip, mut knee, mut toe] = pose.legs[leg];
    hip[1] += bob;
    knee[1] += 0.43 * bob;
    if leg % 3 == 2 {
        let reach = work_reach(phase + if far { 0.19 } else { -0.07 });
        hip[0] += 2.7 * reach;
        knee[0] += 8. * reach;
        toe[0] = toe[0] * (1. - reach) + 137. * reach;
        toe[1] -= (toe[1] - hip[1] - 6.) * reach;
    }
    let ankle = [
        0.26 * knee[0] + 0.74 * toe[0],
        0.26 * knee[1] + 0.74 * toe[1],
    ];
    paint_leg(cell, [hip, knee, ankle, toe], far);
}

fn paint_leg(cell: &mut RgbaImage, [hip, knee, ankle, toe]: [Point; 4], far: bool) {
    let light = if far { 0.88 } else { 1. };
    segment(cell, hip, knee, [3.75, 2.8], light);
    segment(cell, knee, ankle, [2.65, 1.28], light);
    segment(cell, ankle, toe, [1.32, 0.55], light * 0.87);
}

fn segment(cell: &mut RgbaImage, from: Point, to: Point, radius: [f32; 2], light: f32) {
    let [dx, dy] = [to[0] - from[0], to[1] - from[1]];
    let length_sq = dx * dx + dy * dy;
    let inverse_length = length_sq.sqrt().recip();
    let pad = radius[0].max(radius[1]) + 1.;
    let x_range = (from[0].min(to[0]) - pad) as u32..(from[0].max(to[0]) + pad).ceil() as u32;
    let y_range = (from[1].min(to[1]) - pad) as u32..(from[1].max(to[1]) + pad).ceil() as u32;
    for y in y_range.take_while(|&y| y < HEIGHT) {
        for x in x_range.clone().take_while(|&x| x < WIDTH) {
            let [u, v] = [x as f32 + 0.5 - from[0], y as f32 + 0.5 - from[1]];
            let along = ((u * dx + v * dy) / length_sq).clamp(0., 1.);
            let width = radius[0] + (radius[1] - radius[0]) * along;
            let distance = (u - along * dx).hypot(v - along * dy);
            let coverage = (width + 0.55 - distance).clamp(0., 1.);
            if coverage > 0. {
                let edge = (dx * v - dy * u) * inverse_length / width;
                let glint = (1. - (edge + 0.36).abs()).max(0.).powi(2);
                let plates = (along * 13. + 0.8).sin().max(0.) * 0.14;
                let grain = ((x * 53 + y * 29) % 17) as f32 / 100.;
                let value = light * (0.54 + 0.65 * glint + plates + grain);
                let rgb = [133., 85., 57.].map(|c| (c * value) as u8);
                cell.get_pixel_mut(x, y).blend(&Rgba([
                    rgb[0],
                    rgb[1],
                    rgb[2],
                    (255. * coverage) as u8,
                ]));
            }
        }
    }
}

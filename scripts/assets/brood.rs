use std::{
    f32::consts::{PI, TAU},
    fmt::Write,
    fs,
    path::Path,
};

use image::{Rgba, RgbaImage, imageops};

use super::{
    Options, Result,
    animation::{
        ATTACK_IMPACT, AttackPhase, BROOD_BREAKS_SURFACE, BroodMotion as Motion, SPIT_RELEASE,
    },
    legs::Articulation,
    pixels::{FloatImage, ease, ellipse, polygon, sample, sprite},
    rigs::{AttackRig, RIGS, Rig},
    update,
};

const CELL: u32 = Motion::CELL;
const REVIEW_COLUMNS: u32 = 12;
const ATLAS_COLUMNS: u32 = 4;
const PORTRAIT: u32 = 224;
const LUMA: [f32; 3] = [0.26, 0.57, 0.17];

fn cell(motion: Motion, row: u32, frame: u32) -> (u32, u32) {
    let index = row * motion.frames() + frame;
    (
        index % motion.columns() * CELL,
        index / motion.columns() * CELL,
    )
}

pub fn build(art: &Path, options: &Options) -> Result<bool> {
    let atlas = image::open(art.join("brood-atlas.png"))?.into_rgba8();
    let tiles: Vec<_> = RIGS
        .iter()
        .enumerate()
        .map(|(index, rig)| source_tile(&atlas, index as u32, rig))
        .collect();
    let articulated: Vec<_> = tiles
        .iter()
        .zip(&RIGS)
        .map(|(tile, rig)| {
            rig.segments
                .as_ref()
                .map(|rig| Articulation::new(tile, rig))
        })
        .collect();
    let rows = RIGS.len() as u32;
    let mut portraits = RgbaImage::new(
        ATLAS_COLUMNS * PORTRAIT,
        rows.div_ceil(ATLAS_COLUMNS) * PORTRAIT,
    );
    for (row, tile) in tiles.iter().enumerate() {
        let source = RgbaImage::from_fn(tile.width(), tile.height(), |x, y| {
            sprite(tile.get_pixel(x, y).0, 1.)
        });
        let face = imageops::resize(&source, PORTRAIT, PORTRAIT, imageops::Lanczos3);
        imageops::replace(
            &mut portraits,
            &imageops::rotate180(&face),
            i64::from(row as u32 % ATLAS_COLUMNS * PORTRAIT),
            i64::from(row as u32 / ATLAS_COLUMNS * PORTRAIT),
        );
    }
    let mut current = update(&portraits, &art.join("brood-portraits.png"), options)?;
    let mut index = String::new();
    for motion in Motion::ALL {
        let frames = motion.frames();
        let columns = motion.columns();
        let mut sheet = RgbaImage::new(columns * CELL, (rows * frames).div_ceil(columns) * CELL);
        for (row, (tile, rig)) in tiles.iter().zip(&RIGS).enumerate() {
            let articulated = articulated[row].as_ref();
            let parts = if motion == Motion::Die {
                death_parts(tile, rig)
            } else {
                Vec::new()
            };
            let rest = (motion == Motion::Emerge).then(|| {
                let travel = if rig.wings.is_some() {
                    Motion::Fly
                } else if rig.fast {
                    Motion::Run
                } else {
                    Motion::Walk
                };
                motion_frame(tile, rig, articulated, travel, 0)
            });
            for frame in 0..frames {
                let cel = match motion {
                    Motion::Emerge => {
                        emerging_brood(tile, rig, articulated, frame, rest.as_ref().unwrap())
                    }
                    Motion::Die => death_frame(tile, rig, &parts, frame),
                    _ => motion_frame(tile, rig, articulated, motion, frame),
                };
                let (x, y) = cell(motion, row as u32, frame);
                imageops::replace(&mut sheet, &cel, i64::from(x), i64::from(y));
            }
        }
        let path = art.join(format!("brood-{}.png", motion.name()));
        current = update(&sheet, &path, options)? && current;
        if let Some(directory) = &options.review {
            review(directory, motion, &sheet, &mut index)?;
        }
        println!("{}: {rows} sequences, {frames} cels each", motion.name());
    }
    if let Some(directory) = &options.review {
        fs::write(
            directory.join("index.html"),
            format!(
                "<!doctype html><meta charset=utf-8><title>Outpost animation review</title>\
            <style>body{{background:#252c28;color:#e1eadc;font:16px sans-serif}}\
            img{{max-width:100%;height:auto}}</style><h1>Outpost animation review</h1>{index}"
            ),
        )?;
    }
    Ok(current)
}

fn luma(rgb: [f32; 3]) -> f32 {
    rgb.into_iter()
        .zip(LUMA)
        .map(|(c, weight)| c * weight)
        .sum()
}

fn source_tile(atlas: &RgbaImage, row: u32, rig: &Rig) -> FloatImage {
    let bounds = |offset| {
        (offset as f32 * atlas.width() as f32 / ATLAS_COLUMNS as f32).round_ties_even() as u32
    };
    let (left, top) = (bounds(row % ATLAS_COLUMNS), bounds(row / ATLAS_COLUMNS));
    let (width, height) = (
        bounds(row % ATLAS_COLUMNS + 1) - left,
        bounds(row / ATLAS_COLUMNS + 1) - top,
    );
    let (tint, [cx, cy], [rx, ry]) = rig.accent;
    let tint = tint.map(|c| c / luma(tint));
    let tile = FloatImage::from_fn(width, height, |x, y| {
        let (col, row_y) = if row < 16 && row != 11 {
            (width - 1 - x, height - 1 - y)
        } else {
            (x, y)
        };
        let [r, g, b, alpha] = atlas
            .get_pixel(left + col, top + row_y)
            .0
            .map(|c| f32::from(c) / 255.);
        let light = luma([r, g, b]);
        let base =
            std::array::from_fn(|i| (light + ([r, g, b][i] - light) * 0.34) * rig.palette[i]);
        let reach = ((x as f32 + 0.5) / width as f32 - 0.5).abs();
        let height = (y as f32 + 0.5) / height as f32;
        let distance = ((reach - cx) / rx).hypot((height - cy) / ry);
        let mask = ease((1. - distance) / 0.64) * 0.58;
        let light = luma(base);
        let contrast = 0.75 + 0.16 * ease((light - 0.12) / 0.48);
        let glow = rig.eyes.map_or(0., |[eye_x, eye_y]| {
            let dx = reach - eye_x;
            let distance = (dx / 0.013).powi(2) + ((height - eye_y + dx * 0.35) / 0.010).powi(2);
            0.32 * (-distance).exp() + 0.05 * (-distance * 0.15).exp()
        });
        let shade = |i: usize| {
            let color = (base[i] + (light * tint[i] - base[i]) * mask) * contrast;
            (color + glow * [1., 0.63, 0.35][i]).clamp(0., 1.) * alpha
        };
        Rgba([shade(0), shade(1), shade(2), alpha])
    });
    let slim = rig.segments.as_ref().map_or(0., |rig| rig.body_slim);
    if slim == 0. {
        return tile;
    }
    FloatImage::from_fn(width, height, |x, y| {
        let reach = (x as f32 + 0.5) / width as f32 - 0.5;
        let taper = 1. - ease((reach.abs() - 0.19) / 0.18);
        let x = 0.5 + reach * (1. + slim * taper);
        Rgba(sample(&tile, x, (y as f32 + 0.5) / height as f32))
    })
}

fn coordinate(pixel: u32) -> f32 {
    pixel as f32 / CELL as f32 * 1.40 - 0.20
}

fn pixel(value: f32) -> f32 {
    ((value + 0.20) * CELL as f32 / 1.40).round()
}

fn legs(rig: &Rig, x: f32, y: f32, phase: f32, sweep: f32, lift: f32) -> (f32, f32) {
    let side = if x < 0.5 { -1. } else { 1. };
    let extension = ease(((x - 0.5).abs() - rig.hips) / (0.38 - rig.hips));
    let (mut stride, mut swing, mut weights) = (0., 0., 0.12);
    if extension == 0. || sweep + lift == 0. {
        return (x, y);
    }
    let (band, delay) = if rig.segments.is_some() {
        (0.035, 1.12)
    } else {
        (0.066, PI)
    };
    for (pair, &[hip, toe]) in rig.legs.iter().enumerate() {
        let center = hip + (toe - hip) * extension;
        let weight = (-((y - center) / band).powi(2)).exp();
        let angle = phase + pair as f32 * delay + (side + 1.) * PI * 0.5;
        stride += weight * angle.sin();
        swing += weight * angle.cos().max(0.);
        weights += weight;
    }
    (
        x + side * lift * swing / weights * extension,
        y - sweep * stride / weights * extension,
    )
}

fn wings(rig: &Rig, x: f32, y: f32, phase: f32, strength: f32) -> (f32, f32) {
    let Some([fore, aft, root]) = rig.wings else {
        return (x, y);
    };
    let blade =
        ease(((x - 0.5).abs() - root) / 0.12) * ease((y - fore) / 0.08) * ease((aft - y) / 0.08);
    (
        0.5 + (x - 0.5) * (1. + strength * blade * (0.53 - 0.47 * phase.cos())),
        y - 0.048 * blade * phase.sin(),
    )
}

fn attack_wings([fore, aft, root]: [f32; 3], x: f32, y: f32, beat: f32, tuck: f32) -> (f32, f32) {
    let side = (x - 0.5).signum();
    let dx = (x - 0.5).abs() - root;
    let pivot = fore + 0.08;
    let dy = y - pivot;
    let blade = ease(dx / 0.13) * ease((y - fore + 0.04) / 0.11) * ease((aft - y + 0.04) / 0.11);
    let (stroke, spread) = beat.sin_cos();
    let sweep = blade * (0.13 * stroke * (1. - tuck) + 0.52 * tuck);
    let span = 1. - blade * (0.17 * (1. - spread) * (1. - tuck) + 0.22 * tuck);
    let (sin, cos) = sweep.sin_cos();
    (
        0.5 + side * (root + (dx * cos + dy * sin) / span),
        pivot - dx * sin + dy * cos,
    )
}

fn attack_frame(
    tile: &FloatImage,
    rig: &Rig,
    articulation: Option<&Articulation>,
    attack: AttackRig,
    progress: f32,
) -> RgbaImage {
    let release = if attack.spit {
        SPIT_RELEASE
    } else {
        ATTACK_IMPACT
    };
    let AttackPhase {
        load,
        strike,
        recoil,
    } = AttackPhase::at(progress, release);
    let head_travel = attack.thrust * strike - attack.draw_back * load - attack.recoil * recoil;
    let jaw_width = attack.gape * load - attack.clamp * strike;
    let abdomen_travel = attack.abdomen * (strike - load - 0.25 * recoil);
    let wing_tuck = attack.wing_tuck * strike;
    let beat = progress.fract() * TAU * 4.;
    let planted = articulation.map(|rig| {
        rig.pose(
            1.1 + attack.favor_side - load * 0.5 + strike * 0.9,
            0.024 * load + 0.046 * strike + 0.012 * recoil,
            0.035 * load + 0.021 * recoil,
        )
    });
    RgbaImage::from_fn(CELL, CELL, |col, row| {
        let (mut x, mut y) = (coordinate(col), coordinate(row));
        if let Some(hinge) = rig.wings {
            (x, y) = attack_wings(hinge, x, y, beat, wing_tuck);
        }

        let side = (x - 0.5).signum();
        let reach = (x - 0.5).abs();
        let extension = ease((reach - rig.hips) / (0.4 - rig.hips));
        let front = 1. - ease((y - rig.jaw - 0.06) / 0.55);
        let core = 1. - ease((reach - rig.hips * 0.62) / 0.27);
        let jaw = (-((y - rig.jaw) / 0.21).powi(2)).exp() * (1. - ease((reach - 0.42) / 0.23));
        let rear = ease((y - 0.44) / 0.38) * core;

        // The front pair reaches forward and inward while the rear feet carry the load.
        let [hip, toe] = rig.legs[0];
        let leading_leg = (-((y - hip - (toe - hip) * extension) / 0.13).powi(2)).exp() * extension;
        let grasp = attack.foreleg * leading_leg * (1. + attack.favor_side * side);
        x += side * (grasp * (0.38 * strike - 0.28 * load) - reach * jaw * jaw_width);
        x -= attack.favor_side * core * front * (0.043 * strike - 0.026 * load);
        y += head_travel * front * core
            + abdomen_travel * rear
            + grasp * (strike - 0.28 * load - 0.16 * recoil);
        sprite(sample(planted.as_ref().unwrap_or(tile), x, y), 1.)
    })
}

fn bark_ripper_bite(tile: &FloatImage, rig: &Rig, progress: f32) -> RgbaImage {
    let jaw_keys = [(0., 0.), (0.34, 1.), (0.48, -0.64), (0.62, -0.20), (1., 0.)];
    let open_jaw = jaw_keys
        .windows(2)
        .find_map(|keys| {
            let [(a, v), (b, w)] = [keys[0], keys[1]];
            (progress <= b).then(|| v + (w - v) * (progress - a) / (b - a))
        })
        .unwrap_or(0.);
    RgbaImage::from_fn(CELL, CELL, |col, row| {
        let (mut x, mut y) = (coordinate(col), coordinate(row));
        let bite = (-((y - rig.jaw) / 0.26).powi(2)).exp();
        let spread = ease((x - 0.5).abs() / 0.18);
        x -= (x - 0.5) * bite * (spread + 0.25) * open_jaw * 0.28;
        y = rig.jaw + (y - rig.jaw) * (1. - 0.25 * bite * open_jaw);
        let (x, y) = legs(
            rig,
            x,
            y,
            progress * PI,
            0.015 * rig.stride,
            0.034 * rig.stride,
        );
        sprite(sample(tile, x, y), 1.)
    })
}

fn motion_frame(
    tile: &FloatImage,
    rig: &Rig,
    articulation: Option<&Articulation>,
    motion: Motion,
    frame: u32,
) -> RgbaImage {
    let cycle = frame as f32 / motion.frames() as f32 * TAU;
    let progress = frame as f32 / (motion.frames() - 1) as f32;
    if motion == Motion::Attack {
        return match rig.attack {
            Some(attack) => attack_frame(tile, rig, articulation, attack, progress),
            None => bark_ripper_bite(tile, rig, progress),
        };
    }
    let tuck = (progress * PI).sin();
    let (phase, sweep, lift) = match motion {
        Motion::Walk if articulation.is_some() => (cycle, 0.096, 0.062),
        Motion::Walk => (cycle, 0.063, 0.040),
        Motion::Run => (cycle, 0.100, 0.061),
        Motion::Fly => (cycle, 0.024, 0.061),
        Motion::Swim => (cycle, 0.120, 0.055),
        Motion::Leap => (cycle, 0.064 * tuck, 0.024),
        Motion::Attack | Motion::Die | Motion::Emerge => {
            unreachable!("These motions have dedicated renderers")
        }
    };
    let (sweep, lift) = (sweep * rig.stride, lift * rig.stride);
    let posed = articulation.map(|rig| rig.pose(phase, sweep, lift));
    RgbaImage::from_fn(CELL, CELL, |col, row| {
        let (mut x, mut y) = (coordinate(col), coordinate(row));
        if posed.is_some() && matches!(motion, Motion::Walk | Motion::Run) {
            x -= 0.018 * (cycle - y * 7.).sin() * (y.clamp(0., 1.) * PI).sin();
        }
        match motion {
            Motion::Walk => y -= 0.009 * (cycle * 2.).sin(),
            Motion::Run => {
                y = 0.5 + (y - 0.5) * (1. - 0.05 * (cycle * 2.).cos()) - 0.011 * (cycle * 2.).sin();
            }
            Motion::Fly => {
                (x, y) = wings(rig, x, y, cycle, 1.35);
                y -= 0.021 * cycle.cos();
            }
            Motion::Swim => {
                x -= 0.046 * (cycle - y * 5.2).sin();
                y += 0.022 * (cycle * 2.).cos();
            }
            Motion::Leap => {
                x = 0.5 + (x - 0.5) * (1. + tuck * 0.42);
                y = 0.5 + (y - 0.5) * (1. - tuck * 0.22);
                (x, y) = wings(rig, x, y, cycle, tuck);
            }
            Motion::Attack | Motion::Die | Motion::Emerge => {
                unreachable!("These motions have dedicated renderers")
            }
        }
        sprite(
            sample_pose(tile, rig, posed.as_ref(), x, y, (phase, sweep, lift)),
            1.,
        )
    })
}

fn sample_pose(
    tile: &FloatImage,
    rig: &Rig,
    posed: Option<&FloatImage>,
    x: f32,
    y: f32,
    (phase, sweep, lift): (f32, f32, f32),
) -> [f32; 4] {
    if let Some(posed) = posed {
        sample(posed, x, y)
    } else {
        let (x, y) = legs(rig, x, y, phase, sweep, lift);
        sample(tile, x, y)
    }
}

fn emerging_brood(
    tile: &FloatImage,
    rig: &Rig,
    articulation: Option<&Articulation>,
    frame: u32,
    rest: &RgbaImage,
) -> RgbaImage {
    let last = Motion::Emerge.frames() - 1;
    if frame == last {
        return rest.clone();
    }
    let progress = frame as f32 / last as f32;
    if progress <= BROOD_BREAKS_SURFACE {
        return RgbaImage::new(CELL, CELL);
    }
    let probe = ease((progress - BROOD_BREAKS_SURFACE) / 0.22);
    let brace = ease((progress - 0.45) / 0.13);
    let pull = ease((progress - 0.50) / if articulation.is_some() { 0.47 } else { 0.39 });
    let clear = ease((progress - 0.69) / 0.31);
    let travel = 0.53 - 0.21 * probe + 0.030 * brace - 0.33 * pull - 0.02 * clear;
    let strain = (pull * PI).sin();
    let mouth = 0.11 + 0.14 * probe + 0.46 * ease((progress - 0.50) / 0.29);
    let blend = ease((progress - 0.92) / 0.08);
    let phase = (progress - BROOD_BREAKS_SURFACE) * TAU * 2.4;
    let sweep = (0.05 + 0.12 * strain) * (1. - clear);
    let lift = (0.06 + 0.10 * strain) * (1. - clear);
    let posed = articulation.map(|rig| rig.pose(phase, sweep, lift));
    RgbaImage::from_fn(CELL, CELL, |col, row| {
        let (cx, cy) = (coordinate(col), coordinate(row));
        let mut y = (cy - travel - 0.45) / (1. - 0.24 * (1. - clear)) + 0.45;
        let mut x = 0.5 + (cx - 0.5) * (1. + 0.58 * (1. - pull) + 0.10 * (1. - clear));
        x -= 0.035 * (progress * TAU * 1.6).sin() * (1. - clear) * (1. + strain);
        if articulation.is_some() {
            x -= 0.082 * (y * 7. - pull * TAU).sin() * strain * ease((y - 0.43) / 0.39);
        }
        (x, y) = wings(rig, x, y, progress * TAU * 3., 1.8 * (1. - clear));
        // The narrow opening occludes the body and legs until they rise past its lip.
        let lip = 0.69
            + 0.52 * ease((progress - 0.57) / 0.40)
            + 0.015 * ((cx - 0.5) * 23.).cos()
            + 0.009 * (cx * 56.).sin();
        let visibility = (1. - ease((cy - lip + 0.012) / 0.042))
            * ease((progress - BROOD_BREAKS_SURFACE) / 0.10)
            * (1. - ease(((cx - 0.5).abs() - mouth + 0.025) / 0.055));
        let mut color = sample_pose(tile, rig, posed.as_ref(), x, y, (phase, sweep, lift));
        for c in &mut color[..3] {
            *c *= (0.66 + 0.34 * ease((lip - cy) / 0.12)) * visibility;
        }
        color[3] *= visibility;
        let [r, g, b, alpha] = rest.get_pixel(col, row).0.map(|c| f32::from(c) / 255.);
        let rest = [r * alpha, g * alpha, b * alpha, alpha];
        sprite(
            std::array::from_fn(|i| color[i] * (1. - blend) + rest[i] * blend),
            1.,
        )
    })
}

struct Part {
    pixel: [f32; 2],
    side: f32,
    cut: FloatImage,
    piece: FloatImage,
}

fn death_parts(tile: &FloatImage, rig: &Rig) -> Vec<Part> {
    // Take the leg tip with the strongest coverage at the front and back.
    let body = FloatImage::from_fn(CELL, CELL, |x, y| {
        Rgba(sample(tile, coordinate(x), coordinate(y)))
    });
    [-1., 1.]
        .into_iter()
        .zip([rig.legs[0][1], rig.legs[rig.legs.len() - 1][1]])
        .filter_map(|(side, toe)| {
            let mut peak = 0.;
            let (mut cx, mut cy) = (0., 0.);
            for (x, y, texel) in body.enumerate_pixels() {
                let (x, y) = (coordinate(x), coordinate(y));
                let strip = (-((y - toe) / 0.08).powi(2)).exp();
                let coverage =
                    texel.0[3] * strip * ease(((x - 0.5) * side - rig.hips - 0.035) / 0.07);
                if coverage > peak {
                    (peak, cx, cy) = (coverage, x, y);
                }
            }
            let cut = FloatImage::from_fn(CELL, CELL, |col, row| {
                let (x, y) = (coordinate(col), coordinate(row));
                let distance = ((x - cx) / 0.105).hypot((y - cy) / 0.14);
                let mask = (1. - ease((distance - 0.70) / 0.30))
                    * ease(((x - 0.5) * side - rig.hips - 0.02) / 0.04);
                Rgba([mask; 4])
            });
            let piece = FloatImage::from_fn(CELL, CELL, |x, y| {
                Rgba(body.get_pixel(x, y).0.map(|c| c * cut.get_pixel(x, y).0[3]))
            });
            let (mut left, mut top, mut right, mut bottom) = (CELL, CELL, 0, 0);
            for (x, y, _) in piece
                .enumerate_pixels()
                .filter(|(_, _, rgba)| rgba.0[3] >= 0.5 / 255.)
            {
                (left, top, right, bottom) = (left.min(x), top.min(y), right.max(x), bottom.max(y));
            }
            (left <= right).then(|| Part {
                pixel: [cx, cy],
                side,
                cut,
                piece: imageops::crop_imm(&piece, left, top, right - left + 1, bottom - top + 1)
                    .to_image(),
            })
        })
        .collect()
}

fn death_frame(tile: &FloatImage, rig: &Rig, parts: &[Part], frame: u32) -> RgbaImage {
    let t = frame as f32 / (Motion::Die.frames() - 1) as f32;
    let collapse = ease(t / 0.49);
    let settle = ease((t - 0.53) / 0.47);
    let scatter = ease((t - 0.28) / 0.69);
    let kick = (t * TAU * 2.).sin() * (1. - collapse);
    let angle = (if rig.segments.is_some() {
        0.51
    } else {
        0.88 - rig.hips * 0.5
    }) * collapse
        + 0.10 * kick
        - 0.10 * settle;
    let (sin, cos) = angle.sin_cos();
    let body = RgbaImage::from_fn(CELL, CELL, |col, row| {
        let (cx, cy) = (coordinate(col), coordinate(row));
        let (x, y) = (cx - 0.5 - 0.08 * collapse, cy - 0.5 + 0.11 * collapse);
        let x1 = 0.5 + (x * cos - y * sin) / (0.98 + 0.08 * collapse);
        let y1 = 0.5 + (x * sin + y * cos) / (1. - 0.30 * collapse);
        let (x, y) = legs(
            rig,
            x1,
            y1,
            settle * TAU - 0.6,
            0.091 * (1. - settle),
            0.14 * collapse,
        );
        let remaining: f32 = parts
            .iter()
            .map(|part| {
                1. - sample(&part.cut, (x + 0.2) / 1.4, (y + 0.2) / 1.4)[3] * (scatter * 4.).min(1.)
            })
            .product();
        let edge = (0.70 - (cx - 0.5).abs()).min(0.70 - (cy - 0.5).abs());
        let border = ease((edge * CELL as f32 / 1.40 - 1.) / 2.);
        sprite(
            sample(tile, x, y),
            remaining * border * (1. - 0.10 * collapse),
        )
    });
    let mut layer = blood(rig, t);
    imageops::overlay(&mut layer, &body, 0, 0);
    if scatter > 0. {
        for part in parts {
            let (sin, cos) = (part.side * scatter * 137.).to_radians().sin_cos();
            let (width, height) = (part.piece.width() as f32, part.piece.height() as f32);
            let bounds_x = (cos.abs() * width + sin.abs() * height).ceil() as u32;
            let bounds_y = (sin.abs() * width + cos.abs() * height).ceil() as u32;
            let piece = RgbaImage::from_fn(bounds_x, bounds_y, |col, row| {
                let x = col as f32 + 0.5 - bounds_x as f32 * 0.5;
                let y = row as f32 + 0.5 - bounds_y as f32 * 0.5;
                sprite(
                    sample(
                        &part.piece,
                        0.5 + (x * cos - y * sin) / width,
                        0.5 + (x * sin + y * cos) / height,
                    ),
                    1.,
                )
            });
            let [cx, cy] = part.pixel;
            let center_x = cx + part.side * (0.014 + 0.105 * scatter);
            let center_y = cy + (0.10 * scatter - 0.12 * (scatter * PI).sin()) * part.side;
            let left = (pixel(center_x) as i64 - i64::from(bounds_x / 2))
                .max(1)
                .min(i64::from(CELL - 1) - i64::from(bounds_x));
            let top = (pixel(center_y) as i64 - i64::from(bounds_y / 2))
                .max(1)
                .min(i64::from(CELL - 1) - i64::from(bounds_y));
            imageops::overlay(&mut layer, &piece, left, top);
        }
    }
    layer
}

fn blood(rig: &Rig, progress: f32) -> RgbaImage {
    let mut layer = RgbaImage::new(CELL, CELL);
    if progress < 0.26 {
        return layer;
    }
    let spread = ease((progress - 0.26) / 0.66);
    let [r, g, b] = [62, 70, 53];
    for (scale, alpha) in [(1.08, 92), (1., 176), (0.77, 210)] {
        let points: [[f32; 2]; 32] = std::array::from_fn(|i| {
            let angle = i as f32 * TAU / 32.;
            let radius = (0.24 + spread * 0.76)
                * scale
                * (0.89 + 0.13 * (angle * 5. + rig.hips * 19.).sin() + 0.09 * (angle * 9.).cos());
            [
                pixel(0.51 + angle.cos() * radius * 0.34),
                pixel(0.54 + angle.sin() * radius * 0.24),
            ]
        });
        polygon(&mut layer, &points, Rgba([r, g, b, alpha]));
    }
    for i in 0..13 {
        let angle = i as f32 * 2.399 + rig.hips * 13.;
        let radius = spread * (0.24 + (i % 5) as f32 * 0.046);
        let x = pixel(0.51 + angle.cos() * radius);
        let y = pixel(0.54 + angle.sin() * radius * 0.75);
        let r1 = (0.011 + (i % 4) as f32 * 0.005) * (spread * 4.).min(1.);
        let r1 = r1 * CELL as f32 / 1.40;
        ellipse(
            &mut layer,
            x,
            y,
            r1,
            r1 * 0.70,
            Rgba([r, g, b, 155 + (i % 3) * 21]),
        );
    }
    layer
}

fn review(directory: &Path, motion: Motion, sheet: &RgbaImage, index: &mut String) -> Result<()> {
    const THUMB: u32 = 77;
    const ROWS: usize = 8;
    fs::create_dir_all(directory)?;
    write!(index, "<h2>{}</h2>", motion.name())?;
    for (group, rigs) in RIGS.chunks(ROWS).enumerate() {
        let names = rigs
            .iter()
            .map(|rig| rig.name)
            .collect::<Vec<_>>()
            .join(", ");
        for (part, start) in (0..motion.frames())
            .step_by(REVIEW_COLUMNS as usize)
            .enumerate()
        {
            let mut board = RgbaImage::from_pixel(
                THUMB * REVIEW_COLUMNS,
                THUMB * rigs.len() as u32,
                Rgba([37, 44, 40, 255]),
            );
            for row in 0..rigs.len() {
                for frame in 0..REVIEW_COLUMNS {
                    let (x, y) = cell(motion, (group * ROWS + row) as u32, start + frame);
                    let cel = imageops::crop_imm(sheet, x, y, CELL, CELL).to_image();
                    let thumb = imageops::resize(&cel, THUMB, THUMB, imageops::Lanczos3);
                    imageops::overlay(
                        &mut board,
                        &thumb,
                        i64::from(frame * THUMB),
                        i64::from(row as u32 * THUMB),
                    );
                }
            }
            let suffix = if motion.frames() > REVIEW_COLUMNS {
                format!("-part-{}", part + 1)
            } else {
                String::new()
            };
            let file = format!("{}-{}{suffix}.png", motion.name(), group + 1);
            board.save(directory.join(&file))?;
            write!(
                index,
                "<figure><figcaption>Frames {}–{} · {names}</figcaption><img src=\"{file}\" alt=\"{names}\"></figure>",
                start + 1,
                start + REVIEW_COLUMNS
            )?;
        }
    }
    Ok(())
}

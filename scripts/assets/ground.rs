use std::{f32::consts::TAU, path::Path};

use image::{RgbImage, RgbaImage, imageops};

use super::{
    Options, Result,
    animation::{
        BROOD_BREAKS_SURFACE, GROUND_COLUMNS, GROUND_FRAMES, GROUND_HEIGHT, GROUND_VARIANTS,
        GROUND_WIDTH,
    },
    pixels::{ease, sprite},
    update,
};

pub fn build(art: &Path, options: &Options) -> Result<bool> {
    let source = image::open(art.join("pit.png"))?.into_rgb8();
    let patch = imageops::crop_imm(&source, 98, 91, 158, 157).to_image();
    let excavation_current = update(
        &emergence(&patch),
        &art.join("disturbed-ground.png"),
        options,
    )?;
    let clods_current = update(&clods(&patch), &art.join("emergence-clods.png"), options)?;
    Ok(excavation_current && clods_current)
}

fn stage(t: f32, a: f32, b: f32) -> f32 {
    ease((t - a) / (b - a))
}

fn emergence(patch: &RgbImage) -> RgbaImage {
    let rows = (GROUND_FRAMES * GROUND_VARIANTS as u32).div_ceil(GROUND_COLUMNS);
    let mut sheet = RgbaImage::new(GROUND_COLUMNS * GROUND_WIDTH, rows * GROUND_HEIGHT);
    let texture = imageops::resize(patch, GROUND_WIDTH, GROUND_HEIGHT, imageops::CatmullRom);
    for index in 0..GROUND_FRAMES * GROUND_VARIANTS as u32 {
        let t = (index % GROUND_FRAMES) as f32 / (GROUND_FRAMES - 1) as f32;
        let relief = &CUTS[(index / GROUND_FRAMES) as usize];
        let mound = RgbaImage::from_fn(GROUND_WIDTH, GROUND_HEIGHT, |col, row| {
            let x = 2. * (col as f32 + 0.5) / GROUND_WIDTH as f32 - 1.;
            let y = 2. * (row as f32 + 0.5) / GROUND_HEIGHT as f32 - 1.;
            let soil = relief.at(t, x, y);
            let slope = relief.at(t, x - 0.016, y - 0.021).height - soil.height;
            let loose = soil.disturbed * stage(soil.height, 0.04, 0.62);
            let [r, g, b] = texture.get_pixel(col, row).0.map(|c| f32::from(c) / 255.);
            let shade = (0.94 + loose * 0.43 + slope * 2.9 - soil.opening * 0.58).max(0.23);
            let alpha = soil.disturbed;
            sprite(
                [
                    (r * shade + loose * 0.14) * alpha,
                    (g * shade + loose * 0.10) * alpha,
                    (b * shade + loose * 0.058) * alpha,
                    alpha,
                ],
                1.,
            )
        });
        imageops::replace(
            &mut sheet,
            &mound,
            i64::from(index % GROUND_COLUMNS * GROUND_WIDTH),
            i64::from(index / GROUND_COLUMNS * GROUND_HEIGHT),
        );
    }
    sheet
}

struct Relief {
    disturbed: f32,
    height: f32,
    opening: f32,
}

struct Cut {
    skew: f32,
    mouth: [f32; 2],
    spoil: [f32; 3],
    seam: f32,
}

const CUTS: [Cut; GROUND_VARIANTS] = [
    Cut {
        skew: 0.04,
        mouth: [0.35, 0.30],
        spoil: [1., 0.86, 0.64],
        seam: 0.,
    },
    Cut {
        skew: -0.37,
        mouth: [0.29, 0.44],
        spoil: [0.52, 1.18, 0.36],
        seam: 1.,
    },
    Cut {
        skew: 0.31,
        mouth: [0.46, 0.23],
        spoil: [1.12, 0.60, 0.22],
        seam: 2.,
    },
];

impl Cut {
    fn at(&self, t: f32, x: f32, y: f32) -> Relief {
        let arrival = stage(t, 0., 0.29);
        let rise = stage(t, 0.17, 0.40);
        let break_open = stage(t, BROOD_BREAKS_SURFACE + 0.08, 0.66);
        let settle = stage(t, 0.64, 1.);
        let grain = 0.035 * (x * 52. + y * 31. + self.seam * 1.9).sin()
            + 0.023 * (x * 91. - y * 41. - self.seam * 2.1).cos();
        let bump_y = 0.66 * (1. - arrival);
        let bump_x = 0.119 * (arrival * TAU * 1.4).sin() * (1. - arrival);
        let pulse = 0.86 + 0.14 * (arrival * TAU * 2.).cos();
        let bump = hill(x - bump_x, y - bump_y, 0.29, 0.24, grain) * pulse * (1. - rise) * 0.78;
        let wake = hill(x - bump_x * 0.66, y - bump_y - 0.16, 0.18, 0.20, grain)
            * (1. - rise)
            * arrival
            * 0.33;

        let x = x - y * self.skew;
        let dome = hill(
            x + 0.015,
            y - 0.025,
            0.34 + self.mouth[0] * 0.55,
            self.mouth[1] + 0.12,
            grain,
        ) * rise
            * (1. - break_open);
        let spoil = (hill(
            x - 0.34 + settle * 0.04,
            y - 0.015 - self.skew * 0.31,
            0.37,
            0.42,
            grain,
        ) * self.spoil[0]
            + hill(
                x + 0.32 - settle * 0.03,
                y + 0.055 + self.skew * 0.22,
                0.35,
                0.38,
                grain,
            ) * self.spoil[1]
            + hill(x + 0.07, y - 0.22, 0.40, 0.28, grain) * self.spoil[2])
            * break_open
            * (0.95 - settle * 0.26);
        let [width, depth] = self.mouth;
        let opening = hill(x + 0.035, y + 0.035, width, depth, grain) * break_open;
        let apron = hill(x - 0.028, y - 0.03, 0.77, 0.54, grain) * rise;
        let height = bump + wake + dome * 0.98 + spoil;
        let disturbed = stage(height * 0.7 + apron + opening, 0.012, 0.47);
        Relief {
            disturbed,
            height: height - opening * 0.54,
            opening,
        }
    }
}

fn hill(x: f32, y: f32, width: f32, depth: f32, grain: f32) -> f32 {
    let angle = y.atan2(x);
    let radius = (x / width).hypot(y / depth);
    let edge = 1. + 0.10 * (angle * 5. + 0.5).sin() + 0.06 * (angle * 9. - 0.3).cos() + grain;
    1. - stage(radius / edge, 0., 1.)
}

fn clods(patch: &RgbImage) -> RgbaImage {
    const CELL: u32 = 32;
    let mut rng = fastrand::Rng::with_seed(614);
    let texture = imageops::resize(patch, CELL, CELL, imageops::CatmullRom);
    let mut sheet = RgbaImage::new(CELL * 4, CELL);
    for column in 0..4 {
        let width = 8. + 5. * rng.f32();
        let height = 6. + 5. * rng.f32();
        let clod = RgbaImage::from_fn(CELL, CELL, |x, y| {
            let [dx, dy] = [(x as f32 - 16.) / width, (y as f32 - 16.) / height];
            let angle = dy.atan2(dx);
            let column = column as f32;
            let radius = dx.hypot(dy)
                / (1. + 0.14 * (angle * 5. + column).sin() + 0.14 * (angle * 3. - column).cos());
            let alpha = 1. - stage(radius, 0.91, 1.04);
            let tint = 0.81 - 0.38 * dy;
            let [r, g, b] = texture
                .get_pixel(x, y)
                .0
                .map(|c| f32::from(c) / 255. * (1. + column * 0.13));
            sprite(
                [
                    (r + tint * 0.23) * alpha,
                    (g + tint * 0.16) * alpha,
                    (b + tint * 0.08) * alpha,
                    alpha,
                ],
                1.,
            )
        });
        imageops::replace(&mut sheet, &clod, i64::from(column * CELL), 0);
    }
    sheet
}

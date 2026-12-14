//! Renders the small brood from a fixed, angled camera with articulated walk cycles.

use std::{f32::consts::TAU, path::Path};

use bevy::math::{Mat3, Vec3, vec3};
use image::{Rgba, RgbaImage};
use libm::{cosf, sincosf, sinf};

use crate::{
    Options, Result,
    animation::{
        COLONY_BROOD_FACINGS as FACINGS, COLONY_BROOD_FLOOR_TILT as TILT,
        COLONY_BROOD_FOOT_Y as FOOT_Y, COLONY_BROOD_FRAMES as FRAMES,
        COLONY_BROOD_HEIGHT as HEIGHT, COLONY_BROOD_ROWS_PER_KIND as ROWS,
        COLONY_BROOD_VIEWS_PER_ROW as VIEWS_PER_ROW, COLONY_BROOD_WIDTH as WIDTH, colony_brood_cel,
    },
    pixels::{byte, ease},
    update,
};

const AA: u32 = 2;
const SPECIES: [Species; 5] = [
    Species::WoodAnt,
    Species::SandSpider,
    Species::DustMite,
    Species::NeedleThrips,
    Species::MossWeevil,
];

#[derive(Clone, Copy)]
enum Species {
    WoodAnt,
    SandSpider,
    DustMite,
    NeedleThrips,
    MossWeevil,
}

#[derive(Clone, Copy)]
struct Shell {
    color: Vec3,
    ridges: f32,
    ribs: f32,
}

fn shell(r: u8, g: u8, b: u8) -> Shell {
    Shell {
        color: vec3(r.into(), g.into(), b.into()) / 255.,
        ridges: 0.,
        ribs: 0.,
    }
}

struct Part {
    center: Vec3,
    axes: Mat3,
    shell: Shell,
}

fn oval(parts: &mut Vec<Part>, center: Vec3, size: Vec3, shell: Shell) {
    parts.push(Part {
        center,
        axes: Mat3::from_diagonal(size),
        shell,
    });
}

// Each limb segment is a raised piece of shell with a rounded cross-section.
fn link(parts: &mut Vec<Part>, from: Vec3, to: Vec3, thickness: f32, shell: Shell) {
    let axis = (to - from).normalize();
    let across = axis.cross(Vec3::Z).normalize();
    parts.push(Part {
        center: from.lerp(to, 0.47),
        axes: Mat3::from_cols(
            axis * (from.distance(to) * 0.61),
            across * thickness,
            axis.cross(across) * thickness * 0.86,
        ),
        shell,
    });
}

fn model(species: Species, phase: f32) -> Vec<Part> {
    use Species::*;
    // The local X axis points forward. The lower surface of the stance toes is at Z=0.
    let (shell_color, leg, stride, hips, reach, knee, spread, lift) = match species {
        WoodAnt => (
            shell(112, 62, 33),
            shell(105, 57, 34),
            10.,
            4.0,
            29.,
            15.,
            22.,
            4.,
        ),
        SandSpider => (
            shell(84, 83, 91),
            shell(93, 73, 65),
            14.,
            6.7,
            37.,
            20.,
            29.,
            7.,
        ),
        DustMite => (
            shell(166, 118, 79),
            shell(111, 84, 68),
            7.,
            8.5,
            28.,
            10.,
            14.,
            3.,
        ),
        NeedleThrips => (
            shell(95, 73, 76),
            shell(122, 85, 67),
            9.,
            3.3,
            25.,
            11.,
            18.,
            5.,
        ),
        MossWeevil => (
            shell(113, 121, 61),
            shell(91, 94, 58),
            8.,
            7.5,
            29.,
            13.,
            19.,
            4.,
        ),
    };
    let legs: &[f32] = match species {
        SandSpider | DustMite => &[-12., -4., 4., 12.],
        _ => &[-10., 0., 10.],
    };
    let bob = cosf(phase * TAU * 2.)
        * if matches!(species, SandSpider) {
            0.9
        } else {
            0.6
        };
    let mut parts = Vec::new();
    let mut body =
        |x, y, z, rx, ry, rz, shell| oval(&mut parts, vec3(x, y, z + bob), vec3(rx, ry, rz), shell);
    match species {
        WoodAnt => {
            body(
                -15.,
                0.,
                16.,
                16.,
                10.,
                11.,
                Shell {
                    ribs: 3.,
                    ..shell_color
                },
            );
            body(1., 0., 12., 12., 6.7, 7., shell(81, 47, 34));
            body(14., 0., 13., 8.6, 8.5, 7., shell_color);
        }
        SandSpider => {
            body(
                -13.5,
                0.,
                16.,
                17.,
                12.,
                12.,
                Shell {
                    ribs: 4.,
                    ..shell_color
                },
            );
            body(6., 0., 12., 13., 11., 8.5, shell(75, 64, 67));
            for side in [-1., 1.] {
                body(15., side * 4.3, 16., 2.4, 2.2, 1.7, shell(135, 66, 34));
                body(12., side * 7., 16., 1.6, 1.4, 1.4, shell(103, 50, 29));
            }
        }
        DustMite => {
            body(-6., 0., 12., 22., 14., 9., shell(124, 81, 60));
            for plate in 0..4 {
                let i = plate as f32;
                body(
                    -18. + i * 7.,
                    0.,
                    13. + i * 0.6,
                    12. - i * 0.6,
                    12. + sinf(i * 1.3) * 2.4,
                    9. - i * 0.2,
                    shell_color,
                );
            }
            body(13., 0., 9., 11., 9., 6., shell(133, 87, 60));
            body(21., 0., 7., 5., 5., 4., shell(100, 66, 54));
        }
        NeedleThrips => {
            body(
                -14.,
                0.,
                10.,
                20.,
                6.7,
                6.,
                Shell {
                    ribs: 7.,
                    ..shell_color
                },
            );
            for side in [-1., 1.] {
                body(-9., side * 3.5, 14., 19., 3.1, 2.9, shell(122, 92, 82));
            }
            body(8., 0., 11., 11., 5.4, 6., shell_color);
            body(18., 0., 10., 6., 4.8, 4.6, leg);
        }
        MossWeevil => {
            body(-13., 0., 11., 18., 14., 8., shell(64, 66, 35));
            for side in [-1., 1.] {
                body(
                    -13.,
                    side * 4.5,
                    14.5,
                    18.5,
                    8.2,
                    11.,
                    Shell {
                        ridges: 6.,
                        ..shell_color
                    },
                );
            }
            body(9., 0., 12., 11., 10., 8., shell(104, 110, 63));
            body(21., 0., 10., 8., 5., 4., leg);
            body(27., 0., 8., 7.5, 2.9, 2.6, leg);
        }
    }

    for (side_index, side) in [-1., 1.].into_iter().enumerate() {
        for (index, &x) in legs.iter().enumerate() {
            // Alternating tripods or tetrapods, with each planted toe moving straight back.
            let cycle =
                (phase + ((index + side_index) % 2) as f32 * 0.5 + index as f32 * 0.035).fract();
            let swing = (cycle / 0.4).min(1.);
            let sweep = -0.5 + ease(swing) - ((cycle - 0.4) / 0.6).max(0.);
            let raise = sinf(swing * std::f32::consts::PI).max(0.) * lift;
            let fan = x / 12.;
            let splay = 1. - 0.18 * fan.abs();
            let root = vec3(x * 0.76, side * hips, 10. + bob);
            let joint = vec3(
                fan * reach * 0.66 + sweep * stride * 0.6,
                side * spread * splay * 0.80,
                knee + raise * 0.55,
            );
            let toe = vec3(
                fan * reach + sweep * stride,
                side * spread * splay,
                0.95 + raise,
            );
            let ankle = joint.lerp(toe, 0.76);
            let thickness = if matches!(species, NeedleThrips) {
                0.74
            } else {
                1.
            };
            link(&mut parts, root, joint, 2.1 * thickness, leg);
            link(&mut parts, joint, ankle, 1.46 * thickness, leg);
            link(&mut parts, ankle, toe, 0.88 * thickness, leg);
            oval(&mut parts, joint, Vec3::splat(1.47 * thickness), leg);
        }

        let part_motion = sinf(phase * TAU + side * 0.7);
        let feeler = match species {
            WoodAnt => [
                [17., 6., 17.],
                [22., 13., 27.],
                [32., 13., 27.],
                [36., 10., 22.],
            ],
            SandSpider => [[14., 5., 11.], [22., 9., 10.], [26., 9., 7.], [24., 6., 5.]],
            DustMite => [[17., 6., 9.], [22., 9., 10.], [26., 8., 6.], [26., 5., 3.]],
            NeedleThrips => [
                [19., 3., 12.],
                [26., 7., 17.],
                [32., 12., 19.],
                [38., 14., 17.],
            ],
            MossWeevil => [
                [24., 2., 11.],
                [25., 9., 16.],
                [31., 12., 16.],
                [34., 14., 13.],
            ],
        };
        let joints: [Vec3; 4] = std::array::from_fn(|i| {
            let [x, y, z] = feeler[i];
            vec3(x + i as f32 * part_motion, y * side, z + bob)
        });
        for (i, pair) in joints.windows(2).enumerate() {
            let thickness = if matches!(species, SandSpider | DustMite) {
                1.45
            } else {
                0.94
            };
            link(
                &mut parts,
                pair[0],
                pair[1],
                thickness - i as f32 * 0.21,
                leg,
            );
        }
        if matches!(species, WoodAnt) {
            let jaw = vec3(26., side * (6. + part_motion), 11. + bob);
            link(
                &mut parts,
                vec3(17., side * 4., 13. + bob),
                jaw,
                2.2,
                shell(131, 57, 34),
            );
            link(
                &mut parts,
                jaw,
                vec3(32., side * 2., 8. + bob),
                1.4,
                shell(103, 45, 28),
            );
        }
    }
    parts
}

struct Camera {
    down: Vec3,
    near: Vec3,
    light: Vec3,
    shine: Vec3,
}

impl Camera {
    fn new() -> Self {
        let rise = (1. - TILT * TILT).sqrt();
        let down = vec3(0., TILT, -rise);
        let near = vec3(0., rise, TILT);
        let light = vec3(-0.49, -0.36, 0.80).normalize();
        let shine = (light + near).normalize();
        Self {
            down,
            near,
            light,
            shine,
        }
    }
}

fn paint(part: &Part, rotation: Mat3, camera: &Camera, samples: &mut [(f32, Vec3)]) {
    let center = rotation * part.center;
    let axes = rotation * part.axes;
    let inverse = axes.inverse();
    let x = WIDTH as f32 * 0.5 + center.x;
    let y = FOOT_Y + center.dot(camera.down);
    let rx = (axes.transpose() * Vec3::X).length();
    let ry = (axes.transpose() * camera.down).length();
    let range = |center: f32, radius: f32, max| {
        ((center - radius) * AA as f32) as u32
            ..(((center + radius) * AA as f32).ceil() as u32).min(max * AA)
    };
    let ray = inverse * camera.near;
    let a = ray.length_squared();
    let depth = center.dot(camera.near);
    let scale = 1. / AA as f32;
    let normals = inverse.transpose();
    for row in range(y, ry, HEIGHT) {
        for col in range(x, rx, WIDTH) {
            let screen = vec3((col as f32 + 0.5) * scale - x, 0., 0.)
                + camera.down * ((row as f32 + 0.5) * scale - y);
            let origin = inverse * screen;
            let half_b = origin.dot(ray);
            let determinant = half_b * half_b + a * (1. - origin.length_squared());
            if determinant < 0. {
                continue;
            }
            let t = (determinant.sqrt() - half_b) / a;
            let sample = &mut samples[(row * WIDTH * AA + col) as usize];
            if depth + t > sample.0 {
                let hit = origin + t * ray;
                let normal = (normals * hit).normalize();
                *sample = (depth + t, shade(part.shell, hit, normal, camera));
            }
        }
    }
}

fn shade(shell: Shell, hit: Vec3, normal: Vec3, camera: &Camera) -> Vec3 {
    // Grain adheres to each body part as it turns. Grooves follow the length or
    // span of the shell depending on the species, catching light on their lips.
    let swirl = sinf(hit.dot(vec3(14., 23., -9.)));
    let mottling = sinf(hit.dot(vec3(19., 11., 15.)) + 2.8 * swirl)
        * sinf(hit.dot(vec3(9., -18., 23.)) - 1.9 * swirl);
    let pores = sinf(hit.dot(vec3(117., 61., 87.)) + 2. * mottling)
        * cosf(hit.dot(vec3(71., -137., 25.)) + 2. * swirl);
    let rib = sinf((hit.x + 0.18 * hit.y * hit.y) * shell.ribs * TAU);
    let ridge = sinf(hit.y * shell.ridges * TAU + hit.x * 0.9 + swirl * 0.15);
    let groove = rib.powi(10) * rib.signum() * 0.22
        + ridge.powi(8) * ridge.signum() * (shell.ridges * 0.043);
    let diffuse = 0.34 + 0.78 * normal.dot(camera.light).max(0.) + 0.12 * normal.z.max(0.);
    let highlight = normal.dot(camera.shine).max(0.);
    let gloss = highlight.powi(9) * (0.21 + 0.10 * mottling) + highlight.powi(28) * 0.08;
    shell.color * (diffuse + groove + 0.16 * mottling + 0.11 * pores) + gloss * vec3(1., 0.79, 0.57)
}

pub fn build(hive: &Path, options: &Options) -> Result<bool> {
    let mut sheet = RgbaImage::new(
        FRAMES * VIEWS_PER_ROW * WIDTH,
        SPECIES.len() as u32 * ROWS * HEIGHT,
    );
    let camera = Camera::new();
    let mut samples = vec![(f32::NEG_INFINITY, Vec3::ZERO); (WIDTH * HEIGHT * AA * AA) as usize];
    for (species, model_kind) in SPECIES.into_iter().enumerate() {
        for frame in 0..FRAMES {
            let parts = model(model_kind, frame as f32 / FRAMES as f32);
            for facing in 0..FACINGS {
                // Use the same trigonometry on each platform so silhouettes rasterize alike.
                let (sin, cos) = sincosf(facing as f32 / FACINGS as f32 * TAU);
                let rotation = Mat3::from_cols(vec3(cos, sin, 0.), vec3(-sin, cos, 0.), Vec3::Z);
                samples.fill((f32::NEG_INFINITY, Vec3::ZERO));
                for part in &parts {
                    paint(part, rotation, &camera, &mut samples);
                }
                let (left, top) = colony_brood_cel(species as u32, facing, frame);
                for y in 0..HEIGHT {
                    for x in 0..WIDTH {
                        let mut color = Vec3::ZERO;
                        let mut hits = 0;
                        for dy in 0..AA {
                            for dx in 0..AA {
                                let i = ((y * AA + dy) * WIDTH * AA + x * AA + dx) as usize;
                                let (depth, value) = samples[i];
                                if depth.is_finite() {
                                    color += value;
                                    hits += 1;
                                }
                            }
                        }
                        if hits > 0 {
                            let [r, g, b] = (color / hits as f32).to_array().map(byte);
                            sheet.put_pixel(
                                left + x,
                                top + y,
                                Rgba([r, g, b, byte(hits as f32 / (AA * AA) as f32)]),
                            );
                        }
                    }
                }
            }
        }
    }
    update(&sheet, &hive.join("colony-brood-walk.png"), options)
}

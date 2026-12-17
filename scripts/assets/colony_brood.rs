//! Renders the roaming brood from a fixed, angled camera with articulated walk cycles.

use std::{f32::consts::TAU, path::Path};

use bevy::math::{Mat3, Vec3, vec3};
use image::{Rgba, RgbaImage};
use libm::{cosf, sincosf, sinf};

use crate::{
    Options, Result,
    animation::{
        COLONY_BROOD_FACINGS as FACINGS, COLONY_BROOD_FLOOR_TILT as TILT,
        COLONY_BROOD_FOOT_Y as FOOT_Y, COLONY_BROOD_HEIGHT as HEIGHT, COLONY_BROOD_WIDTH as WIDTH,
        CROWN_STRIDE, ColonySheet, HEAVY_STRIDE, SWING_FRACTION,
    },
    brood::source_tile,
    pixels::{byte, ease},
    rigs::RIGS,
    update,
};

#[path = "colony_armor.rs"]
mod armor;

const AA: u32 = 3;
// Atlas order must match COLONY_BROOD_KINDS.
const SPECIES: [Species; 14] = [
    Species::WoodAnt,
    Species::SandSpider,
    Species::DustMite,
    Species::NeedleThrips,
    Species::MossWeevil,
    Species::StagBeetle,
    Species::VenomTick,
    Species::SpringCricket,
    Species::RootGrub,
    Species::RedScorpion,
    Species::BroodSpider,
    Species::RhinoBeetle,
    Species::Bombardier,
    Species::CrownTarantula,
];

#[derive(Clone, Copy)]
// Source tile numbers in the battle and portrait atlas (Kind::HIVE).
enum Species {
    WoodAnt = 0,
    SandSpider = 1,
    DustMite = 16,
    NeedleThrips = 17,
    MossWeevil = 18,
    StagBeetle = 2,
    VenomTick = 4,
    SpringCricket = 6,
    RootGrub = 5,
    RedScorpion = 7,
    BroodSpider = 9,
    RhinoBeetle = 8,
    Bombardier = 13,
    CrownTarantula = 15,
}

fn shell(r: u8, g: u8, b: u8) -> Vec3 {
    vec3(r.into(), g.into(), b.into()) / 255.
}

struct Part {
    center: Vec3,
    axes: Mat3,
    shell: Vec3,
}

fn oval(parts: &mut Vec<Part>, center: Vec3, size: Vec3, shell: Vec3) {
    parts.push(Part {
        center,
        axes: Mat3::from_diagonal(size),
        shell,
    });
}

// Each limb segment is a raised piece of shell with a rounded cross-section.
fn link(parts: &mut Vec<Part>, from: Vec3, to: Vec3, thickness: f32, shell: Vec3) {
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

fn body_bob(species: Species, phase: f32) -> f32 {
    cosf(phase * TAU * 2.)
        * match species {
            Species::SandSpider | Species::StagBeetle | Species::RedScorpion => 0.9,
            Species::SpringCricket => 1.8,
            Species::BroodSpider => 1.25,
            Species::RhinoBeetle => 1.15,
            Species::Bombardier => 0.8,
            Species::CrownTarantula => 1.55,
            Species::RootGrub => 0.,
            _ => 0.6,
        }
}

// A travelling bend runs along the Undermaw's plates, belly and hip sockets.
fn grub_bend(phase: f32, x: f32) -> Vec3 {
    let (sin, cos) = sincosf(phase * TAU - x * 0.14);
    vec3(0., 2.2 * sin, 1.1 * cos)
}

fn model(species: Species, phase: f32) -> (Vec<Part>, armor::Armor) {
    use Species::*;
    // The local X axis points forward. The lower surface of the stance toes is at Z=0.
    #[rustfmt::skip]
    let (leg, stride, hips, reach, knee, spread, lift) = match species {
        WoodAnt       => (shell(80, 57, 48), 12., 5., 35., 16., 28., 4.),
        SandSpider    => (shell(71, 66, 65), 14., 6., 33., 21., 31., 7.),
        DustMite      => (shell(72, 72, 57),  7., 9., 29., 11., 24., 3.),
        NeedleThrips  => (shell(87, 67, 67),  9., 3., 25., 11., 20., 5.),
        MossWeevil    => (shell(76, 80, 53), 10., 8., 33., 14., 23., 4.),
        StagBeetle    => (shell(73, 67, 58), 15., 11., 33., 17., 30., 5.),
        VenomTick     => (shell(60, 55, 52), 13., 9., 34., 16., 31., 5.),
        SpringCricket => (shell(75, 58, 52), 17., 5., 34., 17., 23., 7.),
        RootGrub      => (shell(94, 78, 64), 14., 9., 32., 12., 27., 4.),
        RedScorpion   => (shell(88, 55, 50), 20., 8., 26., 17., 31., 5.),
        BroodSpider   => (shell(87, 58, 56), 20., 10., 28., 25., 33., 8.),
        RhinoBeetle    => (shell(79, 74, 73), HEAVY_STRIDE, 14., 32., 19., 34., 6.),
        Bombardier     => (shell(91, 77, 59), HEAVY_STRIDE, 11., 27., 21., 34., 6.),
        CrownTarantula => (shell(88, 59, 61), CROWN_STRIDE, 10., 27., 28., 36., 10.),
    };
    let legs: &[f32] = match species {
        SandSpider | DustMite | VenomTick | RedScorpion | BroodSpider | Bombardier
        | CrownTarantula => &[-12., -4., 4., 12.],
        RootGrub => &[-12., -7.2, -2.4, 2.4, 7.2, 12.],
        _ => &[-10., 0., 10.],
    };
    let bob = body_bob(species, phase);
    let mut armor = armor::model(species, phase, bob);
    let mut parts = Vec::new();
    // Dark undersides sit behind the painted armor and join it to the hips.
    let mut body =
        |x, y, z, rx, ry, rz, shell| oval(&mut parts, vec3(x, y, z + bob), vec3(rx, ry, rz), shell);
    let chitin = shell(43, 35, 33);
    match species {
        WoodAnt => {
            body(-19., 0., 12., 11., 7., 6., shell(71, 42, 33));
            body(1., 0., 9., 13., 5., 5., chitin);
        }
        SandSpider => {
            body(-17., 0., 12., 12., 8., 7., chitin);
            body(-3., 0., 9., 9., 6., 4., chitin);
        }
        DustMite => {
            body(-4., 0., 8., 22., 14., 6., shell(81, 56, 43));
            body(20., 0., 6., 9., 7., 4., shell(90, 62, 46));
        }
        NeedleThrips => body(4., 0., 8., 23., 4., 4., chitin),
        MossWeevil => {
            body(-11., 0., 10., 17., 11., 7., shell(44, 44, 30));
            body(12., 0., 8., 8., 6., 4., shell(58, 58, 37));
        }
        StagBeetle => {
            body(-14., 0., 12., 17., 16., 9., chitin);
            body(0., 0., 10., 12., 10., 6., chitin);
            for side in [-1., 1.] {
                body(7., side * 9., 10., 7., 5., 4., chitin);
            }
        }
        VenomTick => {
            body(-17., 0., 12., 16., 20., 10., shell(60, 59, 44));
            body(1., 0., 9., 12., 8., 6., chitin);
        }
        SpringCricket => {
            body(-10., 0., 14., 14., 7., 7., chitin);
            body(6., 0., 10., 11., 5., 5., leg);
        }
        RootGrub => {
            for x in [-28., -19., -10., -1., 8., 17., 26.] {
                let bend = grub_bend(phase, x);
                body(x, bend.y, 8. + bend.z, 9., 10., 6., shell(64, 46, 39));
            }
        }
        RedScorpion => {
            body(-5., 0., 10., 17., 11., 6., chitin);
            body(9., 0., 9., 9., 7., 5., leg);
        }
        BroodSpider => {
            body(-15., 0., 15., 16., 16., 11., shell(56, 35, 38));
            body(3., 0., 12., 16., 10., 7., chitin);
        }
        RhinoBeetle => {
            body(-11., 0., 14., 23., 19., 11., shell(48, 44, 44));
            body(7., 0., 12., 12., 13., 8., chitin);
        }
        Bombardier => {
            body(-14., 0., 14., 18., 15., 11., shell(48, 37, 28));
            body(7., 0., 10., 13., 10., 7., chitin);
        }
        CrownTarantula => {
            body(-15., 0., 17., 14., 13., 11., shell(48, 29, 34));
            body(2., 0., 12., 14., 10., 7., shell(43, 26, 29));
        }
    }

    // Catchlights along the front of the visor are smaller than a texel in the portrait projection.
    let eyes = match species {
        WoodAnt => Some((11., 3.6, 14.)),
        SandSpider => Some((1., 3.6, 16.)),
        StagBeetle => Some((10., 3.8, 15.)),
        VenomTick => Some((11., 4.1, 15.)),
        SpringCricket => Some((15., 3.8, 15.)),
        RedScorpion => Some((13., 4., 14.)),
        BroodSpider => Some((14., 4.2, 16.)),
        RhinoBeetle => Some((17., 6.4, 16.)),
        Bombardier => Some((19., 4.1, 14.)),
        CrownTarantula => Some((17.5, 3.6, 16.5)),
        _ => None,
    };
    if let Some((x, y, z)) = eyes {
        for side in [-1., 1.] {
            if matches!(species, RhinoBeetle | Bombardier | CrownTarantula) {
                body(x - 2., y * side, z - 1., 3., 2.4, 2.2, chitin);
            }
            body(x, y * side, z, 1.6, 1.1, 1.2, shell(232, 123, 53));
            body(
                x - 2.,
                (y + 1.5) * side,
                z + 1.6,
                1.,
                0.9,
                0.9,
                shell(186, 85, 39),
            );
        }
    }

    for (side_index, side) in [-1., 1.].into_iter().enumerate() {
        for (index, &x) in legs.iter().enumerate() {
            // Alternating tripods or tetrapods, with each planted toe moving straight back.
            let delay = match species {
                VenomTick => index as f32 * 0.32 + side_index as f32 * 0.5,
                RootGrub => (5 - index) as f32 * 0.2 + side_index as f32 * 0.5,
                RedScorpion => index as f32 * 0.4 + side_index as f32 * 0.5,
                // A ripple from the rear feet steadies the Mortarback's barrels.
                Bombardier => index as f32 * 0.28 + side_index as f32 * 0.5,
                // The long forelegs reach down ahead of the other stance feet.
                CrownTarantula => [0., 0.46, 0.09, 0.62][index] + side_index as f32 * 0.5,
                _ => ((index + side_index) % 2) as f32 * 0.5 + index as f32 * 0.035,
            };
            let cycle = (phase + delay).fract();
            let swing = (cycle / SWING_FRACTION).min(1.);
            let stance = ((cycle - SWING_FRACTION) / (1. - SWING_FRACTION)).max(0.);
            let sweep = -0.5 + ease(swing) - stance;
            let raise = sinf(swing * std::f32::consts::PI).max(0.) * lift;
            let fan = x / 12.;
            let splay = 1. - 0.18 * fan.abs();
            let root = match species {
                RootGrub => vec3(x * 1.9, side * hips, 8.) + grub_bend(phase, x * 1.9),
                RhinoBeetle => vec3(x * 1.25, side * hips, 12. + bob),
                CrownTarantula => vec3(x, side * hips, 14. + bob),
                _ => vec3(x * 0.76, side * hips, 10. + bob),
            };
            if matches!(species, SpringCricket) && index == 0 {
                // Fold the high hind knee tightly on recovery, then extend the shin back.
                let knee = vec3(-12. + sweep * 13., side * 22., 30. + raise * 0.6);
                let heel = vec3(-32. + sweep * stride, side * 23., 2. + raise);
                link(&mut parts, root, knee, 3.8, leg);
                armor.hind_leg(side, knee, heel);
                link(&mut parts, heel, heel + vec3(9., side * 2., -1.), 1.2, leg);
                continue;
            }
            // Hooktail plants its feet behind the sweep of the pincers.
            let forward = match species {
                RedScorpion => fan * reach - 6.,
                _ => fan * reach,
            };
            let joint = vec3(
                forward * 0.66 + sweep * stride * 0.6,
                side * spread * splay * 0.80,
                knee + raise * 0.55,
            );
            let toe = vec3(
                forward + sweep * stride,
                side * spread * splay,
                0.95 + raise,
            );
            // The hooked feet turn back in under the shin at ground contact.
            let arch = match species {
                SandSpider | VenomTick => 5.,
                BroodSpider | CrownTarantula => 5.5,
                RhinoBeetle | Bombardier => 3.,
                RedScorpion => 4.,
                DustMite | WoodAnt => 3.,
                _ => 1.5,
            };
            let ankle = joint.lerp(toe, 0.68) + vec3(arch * fan * 0.6, side * arch, 0.);
            let thickness = match species {
                NeedleThrips => 0.74,
                SandSpider | DustMite => 1.35,
                StagBeetle => 1.55,
                RedScorpion => 1.32,
                BroodSpider => 1.48,
                RhinoBeetle => 2.25,
                Bombardier => 1.48,
                CrownTarantula => 1.58,
                VenomTick => 1.24,
                _ => 1.,
            };
            link(&mut parts, root, joint, 2.3 * thickness, leg);
            link(&mut parts, joint, ankle, 1.65 * thickness, leg);
            link(&mut parts, ankle, toe, thickness, leg);
            oval(&mut parts, joint, Vec3::splat(1.8 * thickness), leg);
            if matches!(species, RhinoBeetle) && index == 2 {
                armor.gauntlet(side, joint, toe);
            }
            if matches!(species, CrownTarantula | Bombardier) {
                armor.leg_plates(species, side, root, joint, ankle);
            }
            if matches!(species, BroodSpider) {
                let spur = joint + vec3(fan * 3., side * 4., 4.);
                link(&mut parts, joint, spur, 1.55, shell(121, 82, 71));
                let ridge = joint.lerp(ankle, 0.43);
                link(
                    &mut parts,
                    ridge,
                    ridge + vec3(fan, side * 3., 3.),
                    1.15,
                    leg,
                );
            }
        }

        let part_motion = sinf(phase * TAU + side * 0.7);
        #[rustfmt::skip]
        let feeler = match species {
            // The paired hooks on the ripper and ditchvault sweep back from the shell.
            WoodAnt => [[-13., 6., 18.], [-22., 14., 24.], [-34., 12., 21.], [-37., 20., 16.]],
            SandSpider => [[2., 2., 12.], [8., 7., 11.], [17., 6., 7.], [22., 3., 6.]],
            DustMite => [[21., 6., 9.], [27., 9., 10.], [33., 8., 6.], [37., 5., 4.]],
            NeedleThrips => [[26., 3., 11.], [32., 6., 15.], [37., 10., 17.], [41., 14., 13.]],
            MossWeevil => [[27., 2., 8.], [31., 8., 12.], [34., 13., 11.], [32., 17., 8.]],
            StagBeetle => [[7., 4., 12.], [13., 6., 10.], [18., 5., 7.], [21., 2., 6.]],
            VenomTick => [[10., 4., 12.], [17., 6., 10.], [24., 5., 7.], [28., 1., 5.]],
            SpringCricket => [[-7., 7., 18.], [-17., 13., 27.], [-31., 16., 31.], [-38., 25., 27.]],
            RootGrub | RhinoBeetle => continue,
            RedScorpion => [[12., 4., 11.], [17., 7., 10.], [21., 6., 7.], [23., 3., 6.]],
            BroodSpider => [[12., 5., 14.], [18., 6., 13.], [21., 4., 9.], [20., 2., 6.]],
            Bombardier => [[15., 4., 12.], [20., 6., 10.], [25., 5., 8.], [27., 2., 6.]],
            CrownTarantula => [[12., 4., 14.], [17., 6., 14.], [22., 4., 10.], [21., 2., 6.]],
        };
        let joints: [Vec3; 4] = std::array::from_fn(|i| {
            let [x, y, z] = feeler[i];
            vec3(x + i as f32 * part_motion, y * side, z + bob)
        });
        let thickness = match species {
            NeedleThrips | MossWeevil => 1.,
            WoodAnt | SpringCricket => 1.55,
            _ => 2.05,
        };
        for (i, pair) in joints.windows(2).enumerate() {
            link(
                &mut parts,
                pair[0],
                pair[1],
                thickness * (1. - i as f32 * 0.28),
                leg,
            );
        }
    }
    (parts, armor)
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

fn shade(shell: Vec3, hit: Vec3, normal: Vec3, camera: &Camera) -> Vec3 {
    // Narrow bands of reflected light around the articulations keep the feet
    // and knees distinct from one another on the dark ground.
    let swirl = sinf(hit.dot(vec3(14., 23., -9.)));
    let mottling = sinf(hit.dot(vec3(19., 11., 15.)) + 2.8 * swirl)
        * sinf(hit.dot(vec3(9., -18., 23.)) - 1.9 * swirl);
    let band = 1. - ease((hit.x.abs() - 0.66).abs() * 6.);
    let diffuse = 0.34 + 0.78 * normal.dot(camera.light).max(0.) + 0.12 * normal.z.max(0.);
    let highlight = normal.dot(camera.shine).max(0.);
    let gloss = highlight.powi(9) * (0.21 + 0.10 * mottling) + highlight.powi(28) * 0.08;
    shell * (diffuse + 0.27 * mottling) + (gloss + band * diffuse * 0.23) * vec3(1., 0.87, 0.68)
}

pub fn build(hive: &Path, options: &Options) -> Result<bool> {
    let atlas = image::open(hive.join("brood-atlas.png"))?.into_rgba8();
    let (regular, heavy) = SPECIES.split_at(ColonySheet::HEAVY.first);
    let regular = render(hive, &atlas, ColonySheet::REGULAR, regular, options)?;
    let heavy = render(hive, &atlas, ColonySheet::HEAVY, heavy, options)?;
    Ok(regular && heavy)
}

fn render(
    hive: &Path,
    atlas: &RgbaImage,
    layout: ColonySheet,
    kinds: &[Species],
    options: &Options,
) -> Result<bool> {
    let (width, height) = layout.dimensions(kinds.len());
    assert!(width <= 4096 && height <= 4096);
    let mut sheet = RgbaImage::new(width, height);
    // Resolve the same supersampled model at 3x3 or 2x2 samples per texel.
    let block = WIDTH * AA / layout.width;
    assert_eq!(layout.width * block, WIDTH * AA);
    assert_eq!(layout.height * block, HEIGHT * AA);
    let camera = Camera::new();
    let mut samples = vec![(f32::NEG_INFINITY, Vec3::ZERO); (WIDTH * HEIGHT * AA * AA) as usize];
    for (species, &model_kind) in kinds.iter().enumerate() {
        let tile = source_tile(atlas, model_kind as u32, &RIGS[model_kind as usize]);
        for frame in 0..layout.frames {
            let phase = frame as f32 / layout.frames as f32;
            let (parts, armor) = model(model_kind, phase);
            for facing in 0..FACINGS {
                // Use the same trigonometry on each platform so silhouettes rasterize alike.
                let (sin, cos) = sincosf(facing as f32 / FACINGS as f32 * TAU);
                let rotation = Mat3::from_cols(vec3(cos, sin, 0.), vec3(-sin, cos, 0.), Vec3::Z);
                samples.fill((f32::NEG_INFINITY, Vec3::ZERO));
                for part in &parts {
                    paint(part, rotation, &camera, &mut samples);
                }
                armor.paint(&tile, rotation, &camera, &mut samples);
                let (left, top) = layout.cel(layout.first + species, facing, frame);
                for y in 0..layout.height {
                    for x in 0..layout.width {
                        let mut color = Vec3::ZERO;
                        let mut hits = 0;
                        for dy in 0..block {
                            for dx in 0..block {
                                let i = ((y * block + dy) * WIDTH * AA + x * block + dx) as usize;
                                let (depth, value) = samples[i];
                                if depth.is_finite() {
                                    color += value;
                                    hits += 1;
                                }
                            }
                        }
                        if hits > 0 {
                            // Keep a transparent gutter around every pose for the atlas sampler.
                            if x == 0 || y == 0 || x + 1 == layout.width || y + 1 == layout.height {
                                return Err(format!(
                                    "{} touches the cel edge at facing {facing}, frame {frame}",
                                    RIGS[model_kind as usize].name
                                )
                                .into());
                            }
                            let [r, g, b] = (color / hits as f32).to_array().map(byte);
                            sheet.put_pixel(
                                left + x,
                                top + y,
                                Rgba([r, g, b, byte(hits as f32 / (block * block) as f32)]),
                            );
                        }
                    }
                }
            }
        }
    }
    update(&sheet, &hive.join(layout.name), options)
}

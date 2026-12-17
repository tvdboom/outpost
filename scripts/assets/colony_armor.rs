//! Raised carapaces, jaws and venom sacs textured from the corresponding battle art.

use bevy::math::{Mat3, Vec2, Vec3, vec2, vec3};
use libm::{sincosf, sinf};

use super::{AA, Camera, FOOT_Y, HEIGHT, Species, TAU, WIDTH, grub_bend};
use crate::pixels::{FloatImage, sample};

#[derive(Clone, Copy)]
struct Vertex {
    position: Vec3,
    uv: Vec2,
    light: f32,
}

pub(super) struct Armor {
    faces: Vec<[Vertex; 3]>,
    pivot: f32,
    scale: Vec2,
    bob: f32,
}

impl Armor {
    // Trace transverse sections in the 224px portrait, from tail to head.
    // Each row gives distance down the portrait, half-width, crest and rim heights.
    fn spine(&mut self, rows: &[[f32; 4]]) {
        self.strips(
            rows.iter().map(|&[v, w, top, rim]| [v, -w, w, top, rim]),
            1.,
            Vec3::ZERO,
        );
    }

    // Paired pieces use the inner and outer distances from the centerline.
    fn pair(&mut self, rows: &[[f32; 5]], spread: f32, roll: f32) {
        for side in [-1., 1.] {
            self.strips(
                rows.iter().copied(),
                side,
                vec3(0., spread * side, roll * side),
            );
        }
    }

    fn strips(&mut self, rows: impl Iterator<Item = [f32; 5]>, side: f32, offset: Vec3) {
        let origin = offset + vec3(-self.pivot * self.scale.x, 0., self.bob);
        let scale = self.scale;
        self.surface(rows, side, |v, u, z| {
            origin + vec3(v * scale.x, u * scale.y, z)
        });
    }

    // Ditchvault's long serrated blades fold with the hind legs. Orient the
    // painted broad side outwards and bow the cutting edge away from the foot.
    pub(super) fn hind_leg(&mut self, side: f32, knee: Vec3, heel: Vec3) {
        #[rustfmt::skip]
        let blade = [
            [49., 48., 49., 0., 0.], [59., 43., 59., 4., -1.],
            [76., 50., 70., 5., -2.], [98., 54., 84., 5., -2.],
            [119., 58., 84., 4., -1.], [142., 57., 83., 3., -1.],
            [164., 57., 77., 2., -1.], [188., 53., 65., 1., -0.5],
            [205., 48., 50., 0., 0.],
        ];
        let out = (heel - knee).cross(Vec3::NEG_Y).normalize();
        self.surface(blade.into_iter(), side, |v, u, z| {
            knee.lerp(heel, (v - 49.) / 156.) + out * ((u.abs() - 49.) * 0.28) + Vec3::Y * side * z
        });
    }

    #[rustfmt::skip]
    fn undermaw(&mut self, phase: f32) {
        // The ridges break at the dark seams between overlapping pale plates.
        let plates = [
            [28., 0., 10., 10.], [37., 11., 16., 8.], [43., 15., 15., 6.],
            [47., 17., 20., 6.], [53., 18., 17., 5.], [58., 20., 22., 6.],
            [64., 21., 18., 5.], [70., 23., 24., 6.], [76., 24., 19., 5.],
            [83., 25., 24., 6.], [90., 26., 20., 5.], [96., 27., 25., 6.],
            [106., 28., 22., 5.], [113., 26., 17., 5.], [121., 25., 20., 6.],
            [135., 23., 23., 6.], [147., 20., 22., 5.], [158., 18., 17., 5.],
            [166., 15., 12., 5.], [170., 0., 8., 8.],
        ];
        let rows = plates.into_iter().map(|[v, w, top, rim]| [v, -w, w, top, rim]);
        let scale = self.scale;
        let pivot = self.pivot;
        self.surface(rows, 1., |v, u, z| {
            let x = (v - pivot) * scale.x;
            vec3(x, u * scale.y, z) + grub_bend(phase, x)
        });
        // Roll the ring of teeth onto the sloping front of the head.
        let mouth = (-10..=10).map(|i| {
            let t = i as f32 * 0.1;
            let r = 20. * (1. - t * t).sqrt();
            [167. + 20. * t, -r, r, r * 0.12, 0.]
        });
        let center = vec3(30., 0., 11.5) + grub_bend(phase, 30.);
        let gape = 0.45 + 0.04 * sinf(phase * TAU);
        self.surface(mouth, 1., |v, u, z| {
            let down = v - 167.;
            center + vec3(0.27 * down + z, 0.52 * u, -gape * down + 0.5 * z)
        });
    }

    #[rustfmt::skip]
    fn hooktail(&mut self, phase: f32) {
        self.spine(&[
            [58., 0., 17., 17.], [72., 16., 22., 10.], [88., 24., 25., 8.],
            [108., 27., 24., 7.], [120., 21., 21., 7.], [138., 13., 15., 6.],
            [151., 0., 10., 10.],
        ]);
        // Curl the banded tail upwards, then forward over the back. Rotate
        // each cross section with the arc, including the two lateral barbs.
        let bob = self.bob;
        let flex = 4.45 + 0.18 * sinf(phase * TAU);
        let curl = |v: f32, u: f32, z: f32| {
            let t = 1. - v / 89.;
            let (sin, cos) = sincosf(t * flex - 0.38);
            let sweep = t * 5. * sinf(phase * TAU - t * 1.5);
            vec3(-17. - (16. + z) * sin, u * 0.36 + sweep, 27. + bob - (13. + z) * cos)
        };
        let tail = [
            [89., 16., 4.], [76., 17., 5.], [67., 14., 4.], [61., 15., 5.],
            [53., 11., 4.], [42., 11., 4.], [33., 9., 5.], [26., 6., 3.],
            [20., 3., 2.], [5., 0., 0.],
        ];
        // The inside of the curl faces the camera when approaching head-on.
        for depth in [1., -0.75] {
            let rows = tail.into_iter().map(|[v, w, h]| [v, -w, w, h * depth, 0.]);
            self.surface(rows, 1., curl);
        }
        for side in [-1., 1.] {
            self.surface([
                [37., 4., 7., 1., 1.], [31., 6., 26., 3., 0.], [26., 16., 39., 3., 0.],
                [19., 27., 35., 2., 0.], [10., 22., 27., 1., 0.], [1., 12., 13., 0., 0.],
            ].into_iter(), side, curl);

            // Lead with one pincer while the other folds against the body.
            let reach = sinf(phase * TAU + side * 0.95);
            let claw = |v: f32, u: f32, z: f32| {
                let t = (v - 120.) / 90.;
                vec3(6. + t * (29. + 3. * reach), u * 0.36 + side * t * 3. * reach,
                     z + bob + 2.4 * reach * t)
            };
            self.surface([
                [119., 16., 17., 12., 12.], [125., 14., 59., 16., 8.],
                [133., 38., 78., 20., 7.], [149., 54., 91., 21., 6.],
                [165., 67., 94., 17., 5.], [183., 70., 87., 14., 5.],
                [199., 64., 77., 12., 6.], [209., 53., 55., 10., 10.],
            ].into_iter(), side, claw);
            let pinch = 3. * sinf(phase * TAU + side * 0.95 - 0.8);
            self.surface([
                [142., 57., 58., 12., 12.], [155., 45., 68., 16., 7.],
                [166., 41., 49., 12., 6.], [187., 40., 41., 8., 8.],
            ].into_iter(), side, |v, u, z| {
                claw(v, u, z) + Vec3::Y * side * pinch * ((v - 142.) / 45.)
            });
        }
    }

    #[rustfmt::skip]
    fn hatchmother(&mut self, sway: f32) {
        self.spine(&[
            [5., 0., 28., 28.], [24., 20., 29., 15.], [47., 36., 26., 10.],
            [73., 38., 23., 9.], [87., 32., 25., 8.], [104., 23., 26., 8.],
            [122., 18., 22., 8.], [139., 12., 16., 6.], [146., 0., 10., 10.],
        ]);
        // Six spotted eggs ride in a rocking cradle between recurved spines.
        for side in [-1., 1.] {
            let roll = vec3(0., 1.3 * sway, side * 1.5 * sway);
            for (v, u, r, z) in [(42., 19., 11., 31.), (53., 30., 10., 28.), (65., 16., 12., 29.)] {
                let rings = (-6..=6).map(|i| {
                    let t = i as f32 / 6.;
                    let w = r * (1. - t * t).sqrt();
                    [v + r * t, u - w, u + w, z + w * 0.60, z - w * 0.16]
                });
                self.strips(rings, side, roll);
            }
        }
        self.pair(&[
            [5., 20., 21., 38., 38.], [14., 32., 37., 36., 32.],
            [37., 39., 46., 32., 24.], [62., 36., 51., 29., 16.],
            [79., 23., 54., 26., 14.], [96., 18., 40., 24., 10.],
            [113., 12., 14., 14., 14.],
        ], 0., sway * 1.5);
        self.pair(&[
            [128., 14., 15., 15., 15.], [141., 13., 32., 18., 7.],
            [155., 25., 38., 15., 6.], [171., 24., 33., 12., 5.],
            [184., 18., 19., 8., 8.],
        ], 1.5 * sway, 0.);
    }

    #[rustfmt::skip]
    fn iron_bastion(&mut self, phase: f32) {
        self.spine(&[
            [3., 0., 25., 25.], [19., 22., 31., 12.], [34., 42., 33., 12.],
            [39., 34., 30., 10.], [55., 36., 36., 10.], [73., 42., 35., 9.],
            [81., 39., 31., 9.], [89., 36., 34., 8.], [108., 34., 32., 7.],
            [126., 38., 28., 7.], [133., 28., 22., 7.], [149., 15., 17., 6.],
            [158., 0., 10., 10.],
        ]);
        // The two halves of the shield roll over the supporting tripod.
        let rock = sinf(phase * TAU);
        self.pair(&[
            [22., 51., 52., 32., 32.], [34., 48., 58., 32., 24.],
            [51., 40., 66., 34., 18.], [65., 36., 72., 31., 13.],
            [81., 32., 84., 28., 8.], [92., 35., 89., 24., 6.],
            [105., 58., 90., 18., 6.], [117., 91., 92., 8., 8.],
        ], 0., 2. * rock);
        // The horn pitches about the brow, with a slight lag after each footfall.
        let nod = sinf(phase * 2. * TAU - 0.6);
        let bob = self.bob;
        self.surface([
            [103., 0., 0., 31., 31.], [125., -10., 10., 30., 16.],
            [150., -10., 10., 25., 13.], [170., -7., 7., 22., 12.],
            [195., -4., 4., 23., 17.], [213., 0., 0., 27., 27.],
        ].into_iter(), 1., |v, u, z| {
            let t = (v - 103.) / 110.;
            vec3(42. * t, u * 0.5 + t * rock, z + bob + 3. * t * nod)
        });
    }

    #[rustfmt::skip]
    pub(super) fn gauntlet(&mut self, side: f32, knee: Vec3, toe: Vec3) {
        // The hooked front plates travel with the foot, independently of the shield.
        let forward = (toe - knee).cross(Vec3::Y).normalize();
        self.surface([
            [119., 56., 57., 0., 0.], [128., 49., 70., 5., -2.],
            [144., 48., 78., 7., -3.], [160., 52., 81., 5., -2.],
            [168., 53., 78., 6., -2.], [182., 51., 74., 5., -2.],
            [194., 54., 67., 3., -1.], [211., 44., 45., 0., 0.],
        ].into_iter(), side, |v, u, z| {
            let t = (v - 119.) / 92.;
            knee.lerp(toe, t) + forward * z + Vec3::Y * side * (u.abs() - 57.) * 0.39
        });
    }

    #[rustfmt::skip]
    pub(super) fn leg_plates(&mut self, species: Species, side: f32, hip: Vec3, knee: Vec3, ankle: Vec3) {
        // Wrap the ridged shell around the two moving bones. Flare each
        // cuff at the joint and leave the flexible ankle uncovered.
        let crown = matches!(species, Species::CrownTarantula);
        let v = if crown { 36. } else { 77. };
        for (start, end, radius) in [(hip, knee, 4.3), (knee, ankle, 3.3)] {
            let along = (end - start).normalize();
            let across = Vec3::Z.cross(along).normalize();
            let up = along.cross(across);
            let rows = [(0., 0.4), (0.18, 1.), (0.37, 1.15), (0.4, 0.81),
                        (0.68, 1.1), (0.72, 0.8), (0.9, 0.98), (1., 0.33)];
            let rings = rows.into_iter().map(|(t, r)| {
                [v + t * 48., -r * 11., r * 11., r * radius, -0.5]
            });
            self.surface(rings, side, |y, u, z| {
                start.lerp(end, (y - v) / 48.) + across * u * radius / 11. + up * z
            });
        }
        if crown {
            let blade = [
                [5., 34., 34., 0., 0.], [22., 31., 37., 1., -1.],
                [44., 27., 39., 2., -2.], [61., 23., 42., 3., -2.],
            ];
            self.surface(blade.into_iter(), side, |v, u, z| {
                let t = (61. - v) / 56.;
                knee + vec3((u.abs() - 33.) * 0.45 - t * 4., side * (t * 6. + z), t * 9.)
            });
        }
    }

    #[rustfmt::skip]
    fn mortarback(&mut self, phase: f32) {
        self.spine(&[
            [3., 0., 20., 20.], [14., 19., 29., 11.], [28., 31., 31., 9.],
            [39., 37., 28., 8.], [48., 39., 33., 8.], [68., 39., 29., 7.],
            [78., 38., 32., 7.], [95., 33., 27., 7.], [108., 30., 22., 6.],
            [118., 25., 26., 6.], [140., 22., 21., 6.], [156., 12., 14., 5.],
            [167., 0., 8., 8.],
        ]);
        let bob = self.bob;
        for side in [-1., 1.] {
            // Pivot both ribbed tubes at the rear. The open ends stay normal
            // to their barrels as they settle on alternating sides of the gait.
            let roll = sinf(phase * TAU + side * 0.85);
            let (sin, cos) = sincosf(0.42 + 0.13 * roll);
            let axis = vec3(cos, 0., sin);
            let up = vec3(-sin, 0., cos);
            let base = vec3(-30., side * 12., 22. + bob + roll);
            let barrel = [
                [15., 0., 0.], [20., 9., 5.], [28., 12., 6.],
                [34., 13., 7.], [37., 13., 6.], [43., 13., 7.],
                [46., 13., 6.], [51., 12., 7.], [56., 11., 6.],
            ];
            let rows = barrel.into_iter().map(|[v, r, h]| [v, 35. - r, 35. + r, h, 0.]);
            self.surface(rows, side, |v, u, z| {
                base + axis * (v - 15.) * 0.59 + Vec3::Y * (u - side * 35.) * 0.54 + up * z
            });
            let lip = (-9..=9).map(|i| {
                let t = i as f32 / 9.;
                let r = 11. * (1. - t * t).sqrt();
                [58. + 11. * t, 35. - r, 35. + r, 0., 0.]
            });
            self.surface(lip, side, |v, u, _| {
                base + axis * 24.3 + Vec3::Y * (u - side * 35.) * 0.54 + up * (58. - v) * 0.54
            });
        }
    }

    #[rustfmt::skip]
    fn crown_tarantula(&mut self, phase: f32) {
        self.spine(&[
            [13., 0., 26., 26.], [25., 17., 35., 15.], [45., 35., 36., 10.],
            [64., 39., 32., 9.], [79., 34., 31., 9.], [92., 29., 27., 8.],
            [101., 24., 28., 8.], [119., 21., 24., 7.], [132., 16., 19., 7.],
            [144., 10., 14., 6.], [150., 0., 10., 10.],
        ]);
        // Fan the crown out from the abdomen. The trailing spines rock with
        // the hips while the pedipalps probe alternately in front of the fangs.
        let rock = sinf(phase * TAU - 0.5);
        self.pair(&[
            [6., 34., 35., 40., 40.], [22., 31., 37., 37., 29.],
            [45., 27., 39., 33., 23.], [61., 17., 41., 31., 19.],
            [79., 16., 35., 25., 14.], [91., 22., 23., 16., 16.],
        ], 0., rock * 1.8);
        self.pair(&[
            [50., 76., 77., 32., 32.], [57., 55., 64., 31., 25.],
            [65., 41., 54., 28., 20.], [77., 26., 47., 26., 15.],
            [89., 18., 39., 22., 12.], [105., 19., 20., 13., 13.],
        ], 0., rock * 2.4);
        let bob = self.bob;
        for side in [-1., 1.] {
            let reach = sinf(phase * TAU + side * 1.27);
            self.surface([
                [116., 14., 15., 16., 16.], [126., 13., 28., 18., 9.],
                [143., 22., 37., 21., 11.], [157., 24., 36., 18., 9.],
                [181., 23., 31., 13., 6.], [195., 19., 24., 9., 5.],
                [202., 14., 15., 6., 6.],
            ].into_iter(), side, |v, u, z| {
                let t = (v - 116.) / 86.;
                vec3(8. + t * (26. + reach * 3.), u * 0.41 + side * t * reach * 2.,
                     z + bob + t * (2.5 + reach * 3.))
            });
        }
    }

    fn surface(
        &mut self,
        rows: impl Iterator<Item = [f32; 5]>,
        side: f32,
        position: impl Fn(f32, f32, f32) -> Vec3,
    ) {
        // Wrap the paint over a central keel and down the bevels, closing the
        // underside so that lifted claws stay solid when viewed from the side.
        #[rustfmt::skip]
        const PROFILE: [(f32, f32, f32); 9] = [
            (-1., 0., 0.63), (-0.88, 0.47, 0.98), (-0.55, 0.79, 1.16),
            (0., 1., 1.35), (0.55, 0.79, 1.16), (0.88, 0.47, 0.98),
            (1., 0., 0.63), (0., -0.44, 0.42), (-1., 0., 0.63),
        ];
        let mut last: Option<[Vertex; PROFILE.len()]> = None;
        for [v, inside, outside, crest, rim] in rows {
            let ring = PROFILE.map(|(t, height, light)| {
                let u = (inside + (outside - inside) * (0.5 + t * 0.5)) * side;
                // The shared source tile faces up, the portrait faces down.
                Vertex {
                    position: position(v, u, rim + height * (crest - rim)),
                    uv: vec2(0.5 - u / 224., 1. - v / 224.),
                    light,
                }
            });
            if let Some(previous) = last {
                for (a, b) in previous.windows(2).zip(ring.windows(2)) {
                    self.faces.push([a[0], a[1], b[0]]);
                    self.faces.push([a[1], b[1], b[0]]);
                }
            }
            last = Some(ring);
        }
    }

    pub(super) fn paint(
        &self,
        tile: &FloatImage,
        rotation: Mat3,
        camera: &Camera,
        samples: &mut [(f32, Vec3)],
    ) {
        let project = |vertex: Vertex| {
            let p = rotation * vertex.position;
            vec3(
                (WIDTH as f32 * 0.5 + p.x) * AA as f32,
                (FOOT_Y + p.dot(camera.down)) * AA as f32,
                p.dot(camera.near),
            )
        };
        // Rasterize into the same depth buffer as the walking legs. An
        // orthographic camera makes interpolation in screen space exact.
        for face in &self.faces {
            let [a, b, c] = face.map(project);
            let ab = (b - a).truncate();
            let ac = (c - a).truncate();
            let area = ab.perp_dot(ac);
            if area.abs() < 0.0001 {
                continue;
            }
            let min = a.min(b).min(c);
            let max = a.max(b).max(c).ceil();
            let [va, vb, vc] = *face;
            for row in min.y as u32..(max.y as u32).min(HEIGHT * AA) {
                for col in min.x as u32..(max.x as u32).min(WIDTH * AA) {
                    let delta = vec2(col as f32 + 0.5, row as f32 + 0.5) - a.truncate();
                    let v = delta.perp_dot(ac) / area;
                    let w = ab.perp_dot(delta) / area;
                    let u = 1. - v - w;
                    if u.min(v).min(w) < -0.00001 {
                        continue;
                    }
                    let depth = a.z * u + b.z * v + c.z * w;
                    let pixel = &mut samples[(row * WIDTH * AA + col) as usize];
                    if depth <= pixel.0 {
                        continue;
                    }
                    let uv = va.uv * u + vb.uv * v + vc.uv * w;
                    let [r, g, b, alpha] = sample(tile, uv.x, uv.y);
                    if alpha > 0.5 {
                        let light = va.light * u + vb.light * v + vc.light * w;
                        *pixel = (depth, vec3(r, g, b) * (light / alpha));
                    }
                }
            }
        }
    }
}

#[rustfmt::skip]
pub(super) fn model(species: Species, phase: f32, bob: f32) -> Armor {
    use Species::*;
    // Place the load-bearing legs below the thorax, leaving room for the
    // different lengths of snout, mandibles and trailing abdomen.
    let (pivot, length, width) = match species {
        WoodAnt => (113., 0.39, 0.36),
        SandSpider => (110., 0.36, 0.33),
        DustMite => (112., 0.37, 0.36),
        NeedleThrips => (109., 0.38, 0.39),
        MossWeevil => (112., 0.39, 0.37),
        StagBeetle => (104., 0.385, 0.34),
        VenomTick => (108., 0.36, 0.33),
        SpringCricket => (106., 0.38, 0.35),
        RootGrub => (108., 0.465, 0.48),
        RedScorpion => (109., 0.37, 0.36),
        BroodSpider => (107., 0.37, 0.39),
        RhinoBeetle => (103., 0.39, 0.38),
        Bombardier => (107., 0.36, 0.42),
        CrownTarantula => (95., 0.42, 0.44),
    };
    let mut armor = Armor {
        faces: Vec::new(),
        pivot,
        scale: vec2(length, width),
        bob,
    };
    let sway = sinf(phase * TAU);
    match species {
        RootGrub => armor.undermaw(phase),
        RedScorpion => armor.hooktail(phase),
        BroodSpider => armor.hatchmother(sway),
        RhinoBeetle => armor.iron_bastion(phase),
        Bombardier => armor.mortarback(phase),
        CrownTarantula => armor.crown_tarantula(phase),
        WoodAnt => {
            armor.spine(&[
                [33., 0., 16., 16.], [41., 17., 25., 11.], [59., 26., 28., 12.],
                [81., 23., 24., 9.], [91., 14., 18., 7.], [98., 13., 20., 10.],
                [111., 23., 23., 10.], [132., 20., 20., 8.], [148., 13., 15., 8.],
                [159., 0., 9., 9.],
            ]);
            armor.pair(&[
                [130., 14., 15., 13., 13.], [145., 14., 34., 17., 8.],
                [166., 28., 50., 15., 7.], [184., 29., 48., 12., 6.],
                [204., 23., 37., 10., 6.], [214., 19., 22., 9., 9.],
            ], 1.6 * sway, 0.);
        }
        SandSpider => {
            armor.spine(&[
                [13., 0., 29., 29.], [27., 14., 27., 11.], [47., 29., 30., 13.],
                [65., 32., 27., 10.], [82., 26., 24., 9.], [99., 22., 22., 7.],
                [113., 18., 18., 7.], [125., 9., 12., 5.], [128., 0., 9., 9.],
            ]);
            armor.pair(&[
                [105., 21., 23., 14., 14.], [119., 15., 37., 17., 7.],
                [143., 29., 42., 14., 6.], [159., 26., 36., 10., 5.],
                [171., 18., 20., 7., 7.],
            ], 1.2 * sway, 0.);
        }
        DustMite => {
            armor.spine(&[
                [38., 0., 14., 14.], [46., 24., 21., 10.], [71., 48., 25., 9.],
                [101., 55., 24., 7.], [138., 51., 20., 6.], [162., 34., 16., 6.],
                [176., 21., 14., 5.], [193., 14., 11., 4.], [202., 0., 7., 7.],
            ]);
        }
        NeedleThrips => {
            armor.spine(&[
                [8., 0., 14., 14.], [42., 7., 16., 8.], [84., 12., 17., 6.],
                [139., 12., 17., 7.], [157., 13., 16., 6.], [185., 8., 13., 5.],
                [194., 0., 9., 9.],
            ]);
            armor.pair(&[
                [31., 14., 15., 17., 17.], [63., 13., 25., 19., 12.],
                [101., 11., 25., 18., 10.], [147., 4., 13., 16., 10.],
                [153., 6., 7., 13., 13.],
            ], 0., sway);
        }
        MossWeevil => {
            armor.spine(&[
                [29., 0., 16., 16.], [40., 22., 23., 10.], [65., 36., 28., 10.],
                [99., 39., 27., 8.], [130., 31., 22., 8.], [136., 25., 18., 7.],
                [147., 25., 20., 7.], [162., 15., 15., 6.], [170., 6., 12., 5.],
                [206., 5., 8., 4.], [210., 0., 6., 6.],
            ]);
        }
        StagBeetle => {
            // A raised stack of chevrons flanked by independently rocking pauldrons.
            armor.spine(&[
                [12., 0., 30., 30.], [27., 19., 33., 15.], [48., 30., 34., 15.],
                [68., 24., 30., 12.], [87., 21., 27., 11.], [100., 21., 24., 8.],
                [116., 20., 22., 7.], [135., 14., 15., 6.], [146., 0., 9., 9.],
            ]);
            armor.pair(&[
                [18., 25., 26., 28., 28.], [34., 26., 48., 30., 17.],
                [55., 25., 61., 28., 13.], [73., 28., 63., 24., 9.],
                [93., 31., 60., 19., 8.], [98., 53., 54., 10., 10.],
            ], 0., sway);
            // The broad joint narrows into a serrated, inward-curving hook.
            armor.pair(&[
                [111., 20., 22., 14., 14.], [121., 20., 49., 19., 9.],
                [136., 28., 66., 21., 7.], [158., 31., 68., 18., 6.],
                [179., 30., 60., 14., 5.], [199., 21., 39., 11., 6.],
                [210., 8., 17., 11., 8.], [214., 4., 5., 12., 12.],
            ], 2. * sway, 0.);
        }
        VenomTick => {
            // Wrap each patch of veined skin over a separately pulsing sac.
            for (v, u, r, z) in [(34., 29., 23., 19.), (59., 60., 23., 18.),
                                  (77., 48., 20., 15.), (54., 25., 26., 22.)] {
                for side in [-1., 1.] {
                    let pulse = sinf(phase * TAU + side + v * 0.11);
                    let rings = (-5..=5).map(|i| {
                        let t = i as f32 / 5.;
                        let radius = r * (1. - t * t).sqrt();
                        [v + r * t, u - radius, u + radius, z + radius * 0.43, z]
                    });
                    armor.strips(rings, side, vec3(0., 0., pulse));
                }
            }
            armor.spine(&[
                [68., 0., 30., 30.], [83., 18., 28., 13.], [100., 25., 26., 10.],
                [118., 25., 22., 7.], [138., 18., 16., 6.], [153., 12., 10., 5.],
                [157., 0., 7., 7.],
            ]);
        }
        SpringCricket => {
            armor.spine(&[
                [35., 0., 26., 26.], [53., 17., 30., 15.], [75., 25., 31., 12.],
                [91., 17., 28., 12.], [119., 13., 24., 10.], [131., 20., 22., 8.],
                [148., 13., 17., 7.], [164., 0., 10., 10.],
            ]);
            armor.pair(&[
                [139., 12., 13., 14., 14.], [153., 9., 19., 15., 9.],
                [165., 18., 25., 13., 8.], [180., 19., 24., 11., 6.],
                [196., 16., 20., 9., 6.], [208., 12., 13., 6., 6.],
            ], sway, 0.);
        }
    }
    armor
}

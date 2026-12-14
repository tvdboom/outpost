use bevy_egui::egui::{Color32, Painter, Pos2, Shape, Stroke, Vec2, pos2, vec2};

use super::{Map, Stage, paths::ART_SIZE, smoothstep};

const WATER: Color32 = Color32::from_rgb(112, 177, 174);
const REFLECTION: Color32 = Color32::from_rgb(174, 218, 210);

struct Fall {
    start: Pos2,
    impact: Pos2,
    interval: f32,
    offset: f32,
}

impl Fall {
    const fn new([x, y]: [f32; 2], [to_x, to_y]: [f32; 2], interval: f32, offset: f32) -> Self {
        Self {
            start: pos2(x, y),
            impact: pos2(to_x, to_y),
            interval,
            offset,
        }
    }
}

struct Surface {
    center: Pos2,
    radius: f32,
    interval: f32,
    offset: f32,
}

impl Surface {
    const fn new([x, y]: [f32; 2], radius: f32, interval: f32, offset: f32) -> Self {
        Self {
            center: pos2(x, y),
            radius,
            interval,
            offset,
        }
    }
}

pub(super) struct Pools {
    basins: &'static [(Vec2, Vec2)],
    falls: &'static [Fall],
    surface: &'static [Surface],
}

// Each backdrop has its own ledge edges, spillway and basins in map-art coordinates.
const STARTER: Pools = Pools {
    basins: &[
        (vec2(140., 450.), vec2(30., 8.)),
        (vec2(187., 506.), vec2(45., 17.)),
    ],
    falls: &[
        Fall::new([103., 399.], [102., 449.], 2.71, 0.42),
        Fall::new([120., 388.], [126., 451.], 1.81, 1.08),
        Fall::new([147., 398.], [146., 450.], 2.28, 0.83),
        Fall::new([166., 457.], [169., 494.], 1.11, 0.06),
        Fall::new([173., 456.], [175., 495.], 1.28, 0.52),
    ],
    surface: &[
        Surface::new([125., 452.], 13., 3.04, 0.8),
        Surface::new([185., 508.], 40., 3.32, 1.15),
        Surface::new([207., 511.], 22., 4.13, 2.15),
    ],
};

const GROWING: Pools = Pools {
    basins: &[
        (vec2(113., 434.), vec2(43., 10.)),
        (vec2(208., 512.), vec2(111., 32.)),
    ],
    falls: &[
        Fall::new([73., 374.], [73., 448.], 2.79, 1.14),
        Fall::new([92., 369.], [91., 451.], 1.95, 0.39),
        Fall::new([101., 372.], [103., 451.], 1.64, 0.76),
        Fall::new([146., 387.], [145., 438.], 2.36, 1.23),
        Fall::new([166., 445.], [170., 479.], 0.89, 0.29),
        Fall::new([172., 447.], [175., 479.], 1.09, 0.04),
        Fall::new([137., 490.], [146., 516.], 1.21, 0.78),
    ],
    surface: &[
        Surface::new([117., 437.], 22., 2.89, 0.45),
        Surface::new([203., 506.], 69., 3.55, 1.04),
        Surface::new([252., 510.], 35., 4.03, 2.48),
        Surface::new([186., 524.], 28., 3.47, 2.03),
    ],
};

const EXPANDED: Pools = Pools {
    basins: &[
        (vec2(100., 459.), vec2(60., 14.)),
        (vec2(172., 542.), vec2(143., 42.)),
    ],
    falls: &[
        Fall::new([66., 356.], [65., 455.], 2.87, 0.58),
        Fall::new([77., 357.], [76., 457.], 2.23, 1.17),
        Fall::new([90., 359.], [91., 457.], 1.62, 0.19),
        Fall::new([101., 365.], [103., 457.], 1.96, 0.78),
        Fall::new([130., 484.], [137., 508.], 0.93, 0.02),
        Fall::new([138., 484.], [145., 509.], 0.86, 0.26),
        Fall::new([143., 485.], [149., 507.], 1.12, 0.57),
    ],
    surface: &[
        Surface::new([100., 459.], 32., 2.97, 0.78),
        Surface::new([182., 533.], 96., 3.68, 0.93),
        Surface::new([162., 545.], 58., 4.04, 2.16),
        Surface::new([240., 536.], 50., 3.29, 1.36),
    ],
};

pub(super) fn terrain_uv(uv: Pos2) -> Pos2 {
    // Use finer triangles around the pools so the painted highlights can ripple.
    let x = if uv.x < 0.4 {
        uv.x * 0.8
    } else {
        0.32 + (uv.x - 0.4) * (0.68 / 0.6)
    };
    let y = if uv.y < 0.34 {
        uv.y * (0.53 / 0.34)
    } else if uv.y < 0.84 {
        0.53 + (uv.y - 0.34) * 0.43
    } else {
        0.745 + (uv.y - 0.84) * (0.255 / 0.16)
    };
    pos2(x, y)
}

impl Pools {
    pub(super) fn for_stage(stage: Stage) -> &'static Self {
        match stage {
            Stage::Starter => &STARTER,
            Stage::Growing => &GROWING,
            Stage::Expanded | Stage::Mature => &EXPANDED,
        }
    }

    pub(super) fn sample(&self, uv: Pos2, time: f32) -> Pos2 {
        let point = uv.to_vec2() * ART_SIZE;
        // Move the existing reflections and fade the displacement before the rock rims.
        for &(center, radii) in self.basins {
            let delta = point - center;
            let edge = (delta / radii).length_sq();
            if edge < 1. {
                let falloff = smoothstep((1. - edge) / 0.62);
                let ring_distance = (delta * vec2(1., 2.7)).length();
                let ring = (ring_distance * 0.112 - time * 2.55).sin();
                let cross = (delta.x * 0.075 - delta.y * 0.19 + time * 1.65).sin();
                let shift = vec2(1.55 * cross + 0.75 * ring, 2.35 * ring + 0.5 * cross);
                return uv + shift * falloff / ART_SIZE;
            }
        }
        uv
    }

    pub(super) fn draw(
        &self,
        painter: &Painter,
        map: &Map,
        time: f32,
        opacity: f32,
        light: impl Fn(Pos2) -> f32,
    ) {
        let unit = map.rect.size() / ART_SIZE;
        let uv = |p: Pos2| (p.to_vec2() / ART_SIZE).to_pos2();
        let project = |p| map.position(uv(p));
        for surface in self.surface {
            let age = (time + surface.offset).rem_euclid(surface.interval);
            ripple(
                painter,
                project(surface.center),
                surface.radius,
                unit,
                age / (surface.interval * 0.83),
                opacity * light(uv(surface.center)) * 0.47,
            );
        }
        for fall in self.falls {
            let age = (time + fall.offset).rem_euclid(fall.interval);
            let distance = fall.impact.y - fall.start.y;
            let travel_time = (distance / 160.).sqrt();
            let alpha = opacity * light(uv(fall.impact));
            if age < travel_time {
                let progress = age / travel_time;
                let at = |t: f32| project(fall.start.lerp(fall.impact, t.max(0.).powi(2)));
                let tip = at(progress);
                let strength = alpha * smoothstep(progress * 5.);
                painter.line_segment(
                    [at(progress - 0.12), tip],
                    Stroke::new(1.6 * unit.x, WATER.gamma_multiply(strength * 0.6)),
                );
                painter.line_segment(
                    [at(progress - 0.046), tip],
                    Stroke::new(1.3 * unit.x, REFLECTION.gamma_multiply(strength * 0.88)),
                );
            } else {
                let impact_age = age - travel_time;
                ripple(
                    painter,
                    project(fall.impact),
                    6. + distance * 0.06,
                    unit,
                    impact_age / 0.72,
                    alpha * 0.68,
                );
            }
        }
    }
}

fn ripple(painter: &Painter, center: Pos2, radius: f32, unit: Vec2, age: f32, opacity: f32) {
    if age >= 1. {
        return;
    }
    let spread = radius * (0.12 + 0.88 * (1. - (1. - age).powi(2)));
    let radii = vec2(spread, spread * 0.26) * unit;
    let fade = opacity * smoothstep(age * 8.) * (1. - age).powi(2);
    // Break the ring into reflections that catch the light at different strengths.
    for (from, to, color, strength) in [
        (-2.85_f32, -0.5, WATER, 0.55),
        (0.12, 1.73, REFLECTION, 0.94),
        (2.03, 2.9, WATER, 0.72),
    ] {
        let points = (0..=12)
            .map(|step| {
                let angle = from + (to - from) * step as f32 / 12.;
                let (sin, cos) = angle.sin_cos();
                center + vec2(cos, sin) * radii
            })
            .collect();
        painter.add(Shape::line(
            points,
            Stroke::new(1.22 * unit.x, color.gamma_multiply(fade * strength)),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn painted_water_moves_inside_each_basin_and_leaves_the_rims_still() {
        let uv = |p: Vec2| (p / ART_SIZE).to_pos2();
        for stage in Stage::ALL {
            let pools = Pools::for_stage(stage);
            for &(center, radii) in pools.basins {
                let center = uv(center);
                assert!(
                    pools
                        .sample(center, 0.4)
                        .distance(pools.sample(center, 1.6))
                        > 0.0005
                );
                let rim = center + vec2(radii.x + 2., 0.) / ART_SIZE;
                assert_eq!(pools.sample(rim, 0.4), rim);
            }
        }
    }
}

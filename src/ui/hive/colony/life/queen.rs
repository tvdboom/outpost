use bevy_egui::egui::{
    self, Color32, Context, Id, Mesh, Painter, Pos2, Shape, Vec2, emath::Rot2, epaint::Vertex,
    load::SizedTexture, remap_clamp, vec2,
};

use super::{DROP_AT, Floor, Map, grid, project, scale, shadow, smoothstep};

const ART_SIZE: Vec2 = vec2(900., 450.);
const OUTLET: Vec2 = vec2(857.7, 401.4);

pub(super) fn animated_width(ctx: &Context, capacity: u32, unit: Vec2, time: f32) -> f32 {
    const STARTING_CAPACITY: u32 = 10;
    const FULL_SIZE_CAPACITY: u32 = 21;
    let growth = remap_clamp(
        capacity as f32,
        STARTING_CAPACITY as f32..=FULL_SIZE_CAPACITY as f32,
        0. ..=1.,
    );
    let duration = if capacity > STARTING_CAPACITY {
        0.7
    } else {
        0.
    };
    let growth =
        super::super::animate_value(ctx, Id::new("hive-queen-growth"), growth, duration, time);
    // The shell keeps its aspect ratio even when the map stretches. Leave
    // the rear passage visible above a fully grown queen on wide screens.
    let width_limit = 224. * (ART_SIZE.x / ART_SIZE.y) * unit.y / unit.x;
    174. + (width_limit.min(485.) - 174.) * growth
}

pub(super) struct Queen {
    feet: Pos2,
    art_unit: Vec2,
    pose: Pose,
}

impl Queen {
    pub(super) const MOUTH: Vec2 = vec2(110., 358.);

    pub(super) fn new(floor: &Floor, width: f32, unit: Vec2, time: f32, age: f32) -> Self {
        Self {
            // Grow around the rear feet so they stay planted near the nest.
            feet: floor.queen_anchor - vec2(width * 0.22, 0.),
            art_unit: vec2(1., unit.x / unit.y) * (width / ART_SIZE.x),
            pose: Pose::new(time, age),
        }
    }

    pub(super) fn landmark(&self, point: Vec2) -> Pos2 {
        self.feet + (point - vec2(ART_SIZE.x * 0.5, ART_SIZE.y)) * self.art_unit
    }

    pub(super) fn contact(&self, point: Vec2) -> Pos2 {
        self.landmark(self.pose.bend(point))
    }

    pub(super) fn receive_food(&mut self, reach: f32, bite: f32) {
        // Ease out of the idle gesture, lower the head and close on the
        // offered food. The worker follows this same animated jaw seam.
        let pose = &mut self.pose;
        let nod = -0.085 + 0.045 * bite;
        pose.head = Rot2::from_angle(egui::lerp(pose.head.angle()..=nod, reach));
        pose.head_shift = egui::lerp(pose.head_shift..=vec2(-10., 6.), reach);
        pose.jaw_closure = egui::lerp(pose.jaw_closure..=0.98 * bite, reach);
        // The feelers probe the offering, then flick apart as the jaws close.
        pose.far_antenna = pose.far_antenna * Rot2::from_angle(reach * (-0.08 + 0.14 * bite));
        pose.near_antenna = pose.near_antenna * Rot2::from_angle(reach * (0.12 - 0.18 * bite));
    }

    // Both sprites keep their aspect ratio on stretched maps.
    pub(super) fn mouth_offset(&self, offset: Vec2) -> Pos2 {
        self.contact(Self::MOUTH) + offset * (self.art_unit / self.art_unit.x)
    }

    pub(super) fn mesh(&self, map: &Map, texture: SizedTexture, opacity: f32) -> Mesh {
        let tint = Color32::from_rgb(224, 205, 185).gamma_multiply(opacity);
        grid(texture.id, [64, 36], |uv| {
            let point = art_point(uv);
            Vertex {
                pos: project(map, self.contact(point)),
                uv: (point / ART_SIZE).to_pos2(),
                color: tint,
            }
        })
    }

    pub(super) fn draw(&self, painter: &Painter, map: &Map, mesh: Mesh, opacity: f32) -> Pos2 {
        let size = ART_SIZE * self.art_unit * scale(map);
        shadow(
            painter,
            project(map, self.feet) - vec2(0.014, 0.09) * size,
            vec2(0.51, 0.22) * size,
            0.78 * opacity,
        );
        painter.add(Shape::mesh(mesh));
        project(map, self.contact(OUTLET))
    }
}

fn art_point(uv: Pos2) -> Vec2 {
    // Sample the mandible seam more closely so the edges can almost meet.
    let x = if uv.x < 0.25 {
        94. * (uv.x * 4.)
    } else if uv.x < 0.375 {
        94. + 32. * ((uv.x - 0.25) * 8.)
    } else if uv.x < 0.625 {
        126. + 120. * ((uv.x - 0.375) * 4.)
    } else {
        246. + 654. * ((uv.x - 0.625) / 0.375)
    };
    vec2(x, uv.y * ART_SIZE.y)
}

struct Pose {
    breath: f32,
    abdomen_breath: f32,
    egg_phase: f32,
    lay_age: f32,
    contraction: f32,
    head: Rot2,
    head_shift: Vec2,
    far_antenna: Rot2,
    near_antenna: Rot2,
    jaw_closure: f32,
}

impl Pose {
    fn new(time: f32, age: f32) -> Self {
        let breath = time * 1.19 + 0.11 * (time * 0.39).sin();
        let clock = (time + 0.6).rem_euclid(13.8);
        let inspect = gesture(clock - 0.8, 0.95, 0.65, 1.25);
        let lift = gesture(clock - 10., 0.85, 0.42, 0.94);
        let close = gesture(clock - 5.25, 0.72, 0.36, 1.08);
        Self {
            breath: breath.sin(),
            abdomen_breath: (breath - 0.5).sin(),
            egg_phase: breath - 1.1,
            lay_age: age - DROP_AT,
            contraction: smoothstep((age - (DROP_AT - 0.64)) / 0.64)
                * (1. - smoothstep((age - DROP_AT) / 0.74)),
            head: Rot2::from_angle(
                0.014 * (time * 0.87 + 0.3).sin() - 0.095 * inspect + 0.052 * lift,
            ),
            head_shift: vec2(5., 4.) * inspect - vec2(3., 3.) * lift,
            far_antenna: Rot2::from_angle(0.067 * (time * 1.41 + 0.32 * (time * 0.47).sin()).sin()),
            near_antenna: Rot2::from_angle(
                0.076 * (time * 1.08 + 1.2 + 0.4 * (time * 0.33).sin()).sin(),
            ),
            jaw_closure: 0.98 * close,
        }
    }

    fn bend(&self, point: Vec2) -> Vec2 {
        let Vec2 { x, y } = point;
        // The leg joints give slightly under the shell. The feet stay planted.
        let above_feet = smoothstep((392. - y) / 107.);
        let abdomen = smoothstep((x - 402.) / 240.);
        let tail = smoothstep((x - 690.) / 100.);
        let shell = abdomen * (above_feet + (1. - above_feet) * tail);
        let breathing = (point - vec2(554., 187.)) * vec2(0.027, 0.052);
        // A contraction travels from the base to the outlet just before release.
        // The front of the shell lifts first, with the feet still bearing weight.
        let wave = gesture(self.lay_age + 1.02 - 0.62 * abdomen, 0.36, 0.08, 0.52);
        let strain = self.contraction * shell * (0.62 + 0.38 * y / ART_SIZE.y);
        let mut offset = vec2(0., -3.2 * above_feet * self.breath)
            + breathing * (shell * self.abdomen_breath)
            + vec2(5., -10.) * (wave * above_feet * smoothstep((x - 250.) / 155.))
            + vec2(16.2, 29.25) * strain;

        if x < 298. {
            offset += self.face(point);
        }
        if (510. ..903.).contains(&x) && (95. ..359.).contains(&y) {
            // The softer, egg-filled part of the abdomen follows the shell with a delay.
            let membrane = falloff((point - vec2(706., 227.)) / vec2(196., 132.));
            let roll = (self.egg_phase - 0.009 * (x - 600.)).sin();
            offset += vec2(3.2, 4.8) * (membrane * roll) + vec2(6., 11.) * (membrane * wave);
        }
        point + offset
    }

    fn face(&self, point: Vec2) -> Vec2 {
        let Vec2 { x, y } = point;
        let head = smoothstep((392. - y) / 64.) * (1. - smoothstep((x - 164.) / 134.));
        // Bring the painted inner edges together while leaving the jaw hinges anchored.
        let seam = x - 110.;
        let lower_jaw = smoothstep((y - 305.) / 35.) * smoothstep((405. - y) / 31.);
        let breadth = 1. - smoothstep((seam.abs() - 16.) / 36.);
        let jaw = vec2(
            -seam.clamp(-16., 16.) * breadth * lower_jaw * self.jaw_closure,
            0.,
        );
        let turn = (around(self.head, point + jaw, vec2(222., 209.)) + self.head_shift) * head;

        // Follow the arches of the painted feelers so their tips can swing independently.
        let far_curve = 9. + 0.004 * (y - 322.).powi(2);
        let near_curve = 198. - 0.0058 * (y - 292.).powi(2);
        let reach = smoothstep((y - 206.) / 33.) * smoothstep((389. - y) / 34.);
        let feeler = |curve: f32| reach * (1. - smoothstep(((x - curve).abs() - 5.) / 25.));
        let far = around(self.far_antenna, point, vec2(97., 267.)) * feeler(far_curve);
        let near = around(self.near_antenna, point, vec2(128., 278.)) * feeler(near_curve);

        turn + jaw + far + near
    }
}

fn gesture(time: f32, attack: f32, hold: f32, release: f32) -> f32 {
    smoothstep(time / attack) * smoothstep((attack + hold + release - time) / release)
}

fn around(rotation: Rot2, point: Vec2, pivot: Vec2) -> Vec2 {
    let arm = point - pivot;
    rotation * arm - arm
}

fn falloff(local: Vec2) -> f32 {
    smoothstep(1. - local.length_sq())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feeding_opens_the_jaws_before_a_bite_even_during_an_idle_chomp() {
        let floor = super::super::Stage::Starter.floor();
        let gap = |reach, bite| {
            let mut queen = Queen::new(floor, 448., Vec2::ONE, 5.6, 0.);
            queen.receive_food(reach, bite);
            queen.contact(vec2(126., 352.)).x - queen.contact(vec2(94., 352.)).x
        };
        assert!(gap(0., 0.) < 1.);
        assert!(gap(1., 0.) > 14.);
        assert!(gap(1., 1.) < 1.);
    }

    #[test]
    fn jaw_gesture_brings_the_inner_edges_together_then_reopens() {
        let edges = |time| {
            let pose = Pose::new(time, 0.);
            pose.bend(vec2(126., 352.)).x - pose.bend(vec2(94., 352.)).x
        };
        assert!(edges(4.5) > 30.);
        assert!((0. ..1.).contains(&edges(5.6)));
        assert!(edges(7.5) > 30.);
    }
}

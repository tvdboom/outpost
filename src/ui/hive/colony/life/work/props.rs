use bevy_egui::egui::{Color32, Painter, Pos2, Rect, load::SizedTexture, pos2, vec2};

use super::{EGG_SIZE, Map, paint_egg, project, scale, shadow, smoothstep};

pub(in super::super) struct Cargo {
    spot: Pos2,
    grip: f32,
}

impl Cargo {
    pub(super) fn new(spot: Pos2, grip: f32) -> Self {
        Self { spot, grip }
    }

    pub(super) fn held() -> Self {
        Self::new(Pos2::ZERO, 1.)
    }

    pub(in super::super) fn paint(
        &self,
        painter: &Painter,
        map: &Map,
        egg: Option<SizedTexture>,
        (mouth, pitch, tunnel_scale): (Pos2, f32, f32),
        opacity: f32,
    ) {
        let unit = scale(map) * tunnel_scale;
        let ground = project(map, self.spot);
        let center = ground.lerp(mouth - vec2(0., 4.) * unit, self.grip)
            - vec2(0., 4. * (std::f32::consts::PI * self.grip).sin()) * unit;
        if self.grip < 1. {
            shadow(
                painter,
                ground + vec2(0., 7.) * unit,
                vec2(9., 4.) * unit,
                0.53 * opacity * (1. - self.grip),
            );
        }
        if let Some(egg) = egg {
            paint_egg(
                painter,
                egg,
                center,
                EGG_SIZE * unit,
                pitch * 0.15 * self.grip,
                opacity,
            );
        }
    }
}

pub(super) fn shell(
    painter: &Painter,
    map: &Map,
    egg: SizedTexture,
    at: Pos2,
    elapsed: f32,
    opacity: f32,
) {
    let fade = 1. - smoothstep((elapsed - 0.25) / 0.94);
    if fade <= 0. {
        return;
    }
    let split = smoothstep(elapsed / 0.31);
    let center = project(map, at);
    let size = EGG_SIZE * scale(map);
    for (side, u) in [(-1., 0.), (1., 0.5)] {
        let bounds = Rect::from_center_size(
            center + size * vec2(side * (0.25 + 0.24 * split), 0.26 * split),
            size * vec2(0.5, 1. - 0.48 * split),
        );
        let uv = Rect::from_min_max(pos2(u, 0.), pos2(u + 0.5, 1.));
        painter.image(
            egg.id,
            bounds,
            uv,
            Color32::WHITE.gamma_multiply(fade * opacity),
        );
    }
}

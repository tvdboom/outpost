use bevy_egui::egui::{
    self, Color32, Mesh, Painter, Pos2, Rect, Stroke, Vec2, epaint::Vertex, load::SizedTexture,
    pos2, vec2,
};

use super::{
    Map, Stage, UV, grid,
    paths::{ART_SIZE, Floor, Path},
};
use crate::{
    hive::{Hive, animation::WORKER_WALK_FRAMES},
    ui::interface::Interface,
    utils::math::smoothstep,
};

mod traffic;
mod work;

const DROP_AT: f32 = 1.53;
const LAND_AT: f32 = 2.13;
const TUNNEL_SHRINK: f32 = 32.;
const TUNNEL_FADE: f32 = 12.;

pub(super) fn draw(
    painter: &Painter,
    map: &Map,
    ui: &Interface,
    hive: &Hive,
    time: f32,
    opened: f32,
) {
    // Keep feet on the corresponding artwork throughout the map crossfade.
    let (stage, opacity) = if map.mix < 0.5 {
        (map.from, 1. - smoothstep(map.mix * 2.))
    } else {
        (map.to, smoothstep(map.mix * 2. - 1.))
    };
    let floor = stage.floor();
    let (laying_spot, age) = work::laying_egg(stage, time);
    let mut workers = Vec::new();
    if ui.hive_worker.is_some() {
        work::chambers(painter, map, &mut workers, stage, hive, time, opacity);
        traffic::workers(&mut workers, stage, hive, time);
        if ui.hive_fermentation.is_some() {
            work::fermentation(painter, map, &mut workers, stage, time, (opened, opacity));
        }
    }
    if let Some(egg) = ui.hive_egg {
        draw_nest(painter, map, floor.nest, opacity);
        work::brood(painter, map, egg, &mut workers, stage, time, opacity);
    }
    let roaming_brood = if ui.hive_brood.iter().any(Option::is_some) {
        traffic::brood(stage, hive, time)
    } else {
        Vec::new()
    };
    let mut residents: Vec<_> = workers
        .into_iter()
        .map(Resident::Worker)
        .chain(roaming_brood.into_iter().map(Resident::Brood))
        .collect();
    residents.sort_by(|a, b| a.depth().total_cmp(&b.depth()));
    let foreground = residents.partition_point(|resident| resident.depth() < floor.queen.y);
    let paint_residents = |residents: &[Resident]| {
        for resident in residents {
            match resident {
                Resident::Worker(worker) => {
                    if let Some(texture) = ui.hive_worker {
                        draw_worker(painter, map, texture, ui.hive_egg, worker, opacity);
                    }
                }
                Resident::Brood(brood) => brood.draw(painter, map, ui, opacity),
            }
        }
    };
    paint_residents(&residents[..foreground]);
    if let Some(queen) = ui.hive_queen {
        let outlet = draw_queen(painter, map, floor, queen, time, age, opacity);
        if let Some(egg) = ui.hive_egg {
            let laid_egg = (laying_spot, work::EGG_SIZE);
            draw_dropping_egg(painter, map, egg, outlet, laid_egg, age, opacity);
        }
    }
    paint_residents(&residents[foreground..]);
}

fn project(map: &Map, point: Pos2) -> Pos2 {
    map.position((point.to_vec2() / ART_SIZE).to_pos2())
}

fn scale(map: &Map) -> Vec2 {
    map.rect.size() / ART_SIZE
}

struct Worker {
    ground: Pos2,
    heading: Vec2,
    motion: Motion,
    tunnel_distance: f32,
    visibility: f32,
    size: f32,
    cargo: Option<work::Cargo>,
}

enum Resident {
    Worker(Worker),
    Brood(traffic::Brood),
}

impl Resident {
    fn depth(&self) -> f32 {
        match self {
            Self::Worker(worker) => worker.ground.y,
            Self::Brood(brood) => brood.ground().y,
        }
    }
}

enum Motion {
    Walk(f32),
    Work(f32),
}

fn tunnel_appearance(distance: f32) -> (f32, f32) {
    let scale = egui::lerp(0.28..=1., smoothstep(distance / TUNNEL_SHRINK));
    let opacity = smoothstep(distance / TUNNEL_FADE);
    (scale, opacity)
}

fn draw_worker(
    painter: &Painter,
    map: &Map,
    texture: SizedTexture,
    egg: Option<SizedTexture>,
    worker: &Worker,
    opacity: f32,
) {
    let (tunnel_scale, tunnel_opacity) = tunnel_appearance(worker.tunnel_distance);
    let alpha = worker.visibility * opacity * tunnel_opacity;
    if alpha <= 0. {
        return;
    }
    let feet = project(map, worker.ground);
    let perspective = egui::lerp(0.73..=1.12, worker.ground.y / ART_SIZE.y);
    let width = 46. * scale(map).x * worker.size * perspective * tunnel_scale;
    let rows = 6.;
    let columns = WORKER_WALK_FRAMES as f32;
    let height = width * (texture.size.y / rows) / (texture.size.x / columns);
    let vertical = worker.heading.x.abs() * 0.67;
    let row = if worker.heading.y > vertical {
        1.
    } else if worker.heading.y < -vertical {
        2.
    } else {
        0.
    };
    let (row, phase) = match worker.motion {
        Motion::Walk(distance) => (row, distance / (21. * worker.size.max(0.65))),
        Motion::Work(phase) => (row + 3., phase),
    };
    let frame = phase.rem_euclid(1.) * columns;
    let texel = vec2(0.5 / texture.size.x, 0.5 / texture.size.y);
    let left = frame.floor() / columns + texel.x;
    let right = (frame.floor() + 1.) / columns - texel.x;
    let (left, right) = if worker.heading.x < 0. {
        (right, left)
    } else {
        (left, right)
    };
    let uv = Rect::from_min_max(
        pos2(left, row / rows + texel.y),
        pos2(right, (row + 1.) / rows - texel.y),
    );
    let bounds = Rect::from_min_size(feet - vec2(width * 0.5, height * 0.76), vec2(width, height));
    shadow(
        painter,
        feet,
        vec2(width * 0.41, width * 0.14),
        alpha * 0.78,
    );
    painter.image(
        texture.id,
        bounds,
        uv,
        Color32::from_rgb(224, 192, 166).gamma_multiply(alpha),
    );
    if let Some(cargo) = &worker.cargo {
        let facing = if worker.heading.x < 0. { -1. } else { 1. };
        let (reach, lip) = match row as u8 % 3 {
            1 => (0.39, 0.74),
            2 => (0.43, 0.54),
            _ => (0.43, 0.64),
        };
        let pitch = (phase * std::f32::consts::TAU).cos();
        let mouth =
            bounds.center_top() + vec2(width * facing * reach, height * (lip + pitch * 0.023));
        cargo.paint(
            painter,
            map,
            egg,
            (mouth, facing * pitch, tunnel_scale),
            alpha,
        );
    }
}

fn draw_queen(
    painter: &Painter,
    map: &Map,
    floor: &Floor,
    queen: SizedTexture,
    time: f32,
    age: f32,
    opacity: f32,
) -> Pos2 {
    let feet = project(map, floor.queen);
    let width = floor.queen_width * scale(map).x;
    let height = width * queen.size.y / queen.size.x;
    let body = Rect::from_min_size(feet - vec2(width * 0.5, height), vec2(width, height));
    let contraction =
        smoothstep((age - (DROP_AT - 0.64)) / 0.64) * (1. - smoothstep((age - DROP_AT) / 0.74));
    let breathe = (time * 1.47).sin();
    let bend = |uv: Pos2| {
        let abdomen = smoothstep((uv.x - 0.47) / 0.47);
        let lift = (1. - uv.y).powi(2) * (0.009 + abdomen * 0.02) * breathe;
        let strain = abdomen * (0.62 + uv.y * 0.38) * contraction;
        body.lerp_inside(uv.to_vec2())
            + vec2(width * strain * 0.018, height * (strain * 0.065 - lift))
    };
    shadow(
        painter,
        feet - vec2(width * 0.014, height * 0.09),
        vec2(width * 0.51, height * 0.22),
        0.78 * opacity,
    );
    let mesh = grid(queen.id, [12, 8], |uv| Vertex {
        pos: bend(uv),
        uv,
        color: Color32::from_rgb(224, 205, 185).gamma_multiply(opacity),
    });
    painter.add(egui::Shape::mesh(mesh));
    bend(pos2(0.953, 0.892))
}

fn draw_nest(painter: &Painter, map: &Map, nest: Pos2, opacity: f32) {
    let center = project(map, nest);
    let unit = scale(map);
    shadow(
        painter,
        center + vec2(0., 4.) * unit,
        vec2(43., 25.) * unit,
        0.92 * opacity,
    );
    let mut mesh = Mesh::default();
    const SIDES: u32 = 34;
    let ring = |i: u32| {
        let (sin, cos) = (std::f32::consts::TAU * i as f32 / SIDES as f32).sin_cos();
        let edge = 1. + 0.055 * (i as f32 * 2.31).sin();
        vec2(40. * cos, 20. * sin) * edge
    };
    for (row, factor) in [0., 0.64, 0.83, 1.].into_iter().enumerate() {
        for i in 0..SIDES {
            let grain = ((i * 17 + row as u32 * 31) % 13) as u8;
            let color = match row {
                0 => Color32::from_rgb(43, 29, 21),
                1 => Color32::from_rgb(60 + grain, 40 + grain, 23 + grain),
                2 => Color32::from_rgb(95 + grain * 2, 66 + grain, 40 + grain),
                _ => Color32::TRANSPARENT,
            };
            mesh.colored_vertex(
                center + ring(i) * unit * factor,
                color.gamma_multiply(opacity),
            );
            if row > 0 {
                let prev = (row as u32 - 1) * SIDES;
                let next = (i + 1) % SIDES;
                mesh.add_triangle(prev + i, prev + i + SIDES, prev + next);
                mesh.add_triangle(prev + next, prev + i + SIDES, prev + next + SIDES);
            }
        }
    }
    painter.add(egui::Shape::mesh(mesh));
    // Short, broken strands around the scraped rim catch the chamber light.
    for i in 0..SIDES {
        let a = ring(i) * (0.74 + (i % 5) as f32 * 0.038);
        let b = ring((i + 1) % SIDES) * (0.74 + ((i + 2) % 5) as f32 * 0.038);
        let color = Color32::from_rgba_unmultiplied(167, 119, 65, 60 + (i % 4) as u8 * 19);
        painter.line_segment(
            [center + a * unit, center + b * unit],
            Stroke::new(unit.x * 0.85, color.gamma_multiply(opacity)),
        );
    }
}

fn paint_egg(
    painter: &Painter,
    egg: SizedTexture,
    center: Pos2,
    size: Vec2,
    tilt: f32,
    opacity: f32,
) {
    rotated_image(
        painter,
        egg.id,
        Rect::from_center_size(center, size),
        UV,
        tilt,
        Color32::WHITE.gamma_multiply(opacity),
    );
}

fn rotated_image(
    painter: &Painter,
    texture: egui::TextureId,
    bounds: Rect,
    uv: Rect,
    angle: f32,
    color: Color32,
) {
    let center = bounds.center();
    let rotation = egui::emath::Rot2::from_angle(angle);
    let mut mesh = Mesh::with_texture(texture);
    mesh.add_rect_with_uv(bounds, uv, color);
    for vertex in &mut mesh.vertices {
        vertex.pos = center + rotation * (vertex.pos - center);
    }
    painter.add(egui::Shape::mesh(mesh));
}

fn draw_dropping_egg(
    painter: &Painter,
    map: &Map,
    egg: SizedTexture,
    outlet: Pos2,
    (destination, size): (Pos2, Vec2),
    age: f32,
    opacity: f32,
) {
    if (DROP_AT..LAND_AT).contains(&age) {
        let size = size * scale(map);
        let destination = project(map, destination);
        let progress = (age - DROP_AT) / (LAND_AT - DROP_AT);
        let travel = destination - outlet;
        let center = outlet + travel * vec2(smoothstep(progress), progress * progress);
        shadow(
            painter,
            destination + vec2(0., size.y * 0.38),
            size * vec2(0.52, 0.25),
            opacity * progress * 0.55,
        );
        paint_egg(painter, egg, center, size, (1. - progress) * -0.75, opacity);
    }
}

fn shadow(painter: &Painter, center: Pos2, radius: Vec2, opacity: f32) {
    const SIDES: u32 = 12;
    let mut mesh = Mesh::default();
    mesh.colored_vertex(center, Color32::from_black_alpha((opacity * 215.) as u8));
    for side in 0..SIDES {
        let angle = std::f32::consts::TAU * side as f32 / SIDES as f32;
        mesh.colored_vertex(
            center + vec2(angle.cos(), angle.sin()) * radius,
            Color32::TRANSPARENT,
        );
        mesh.add_triangle(0, side + 1, (side + 1) % SIDES + 1);
    }
    painter.add(egui::Shape::mesh(mesh));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workers_keep_their_size_until_the_tunnel_entrance() {
        let (approach_scale, approach_opacity) = tunnel_appearance(40.);
        let (mouth_scale, mouth_opacity) = tunnel_appearance(16.);
        let (inside_scale, inside_opacity) = tunnel_appearance(6.);
        let (end_scale, end_opacity) = tunnel_appearance(0.);

        assert_eq!((approach_scale, approach_opacity), (1., 1.));
        assert!(mouth_scale < approach_scale);
        assert_eq!(mouth_opacity, 1.);
        assert!(end_scale < inside_scale && inside_scale < mouth_scale);
        assert!(end_opacity < inside_opacity && inside_opacity < mouth_opacity);
        assert_eq!(end_opacity, 0.);
    }

    #[test]
    fn laying_egg_is_drawn_for_the_fall_to_the_nest() {
        let ctx = egui::Context::default();
        let map = Map::new(Rect::from_min_size(Pos2::ZERO, ART_SIZE), 0.);
        let floor = Stage::Starter.floor();
        let egg = SizedTexture::new(egui::TextureId::User(1), [96., 114.]);
        let outlet = project(&map, floor.nest - vec2(23., 28.));
        let destination = (work::laying_egg(Stage::Starter, 0.).0, work::EGG_SIZE);
        let draws_egg = |age| {
            let mut output = ctx.run_ui(Default::default(), |view| {
                draw_dropping_egg(view.painter(), &map, egg, outlet, destination, age, 1.);
            });
            output.textures_delta.clear();
            output.shapes.iter().any(|shape| {
                matches!(&shape.shape, egui::Shape::Mesh(mesh) if mesh.texture_id == egg.id)
            })
        };
        assert!(!draws_egg(DROP_AT - 0.01));
        assert!(draws_egg(DROP_AT + 0.3));
        assert!(!draws_egg(LAND_AT));
    }

    #[test]
    fn mature_colony_draws_roaming_brood_from_the_motion_atlas() {
        let ctx = egui::Context::default();
        let vp = Rect::from_min_size(Pos2::ZERO, ART_SIZE);
        let hive = Hive::default();
        let id = egui::TextureId::User(11);
        let mut ui = Interface::default();
        ui.hive_brood[0] = Some(SizedTexture::new(id, [1536., 1216.]));
        let draws_brood = |stage: Stage| {
            let map = Map::new(vp, stage as usize as f32);
            let mut output = ctx.run_ui(Default::default(), |view| {
                draw(view.painter(), &map, &ui, &hive, 3.2, 0.);
            });
            output.textures_delta.clear();
            output.shapes.iter().any(
                |shape| matches!(&shape.shape, egui::Shape::Mesh(mesh) if mesh.texture_id == id),
            )
        };
        assert!(!draws_brood(Stage::Starter));
        assert!(draws_brood(Stage::Mature));
    }
}

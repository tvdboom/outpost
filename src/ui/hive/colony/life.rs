use bevy_egui::egui::{
    self, Color32, Mesh, Painter, Pos2, Rect, Stroke, Vec2, load::SizedTexture, pos2, vec2,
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

mod fermentation;
mod queen;
mod spacing;
mod traffic;
mod work;

const DROP_AT: f32 = 1.53;
const LAND_AT: f32 = 2.13;
// About three walking cycles from the entrance to the back of a passage.
const TUNNEL_SHRINK: f32 = 68.;
const TUNNEL_FADE: f32 = 34.;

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
    let queen_width =
        queen::animated_width(painter.ctx(), hive.daily_breeding_capacity(), scale(map));
    let (laying_spot, age) = work::laying_egg(stage, time);
    let mut queen = queen::Queen::new(floor, queen_width, scale(map), time, age);
    let mut workers = Vec::new();
    let mut residents = Vec::new();
    let mut add_workers = |workers: &mut Vec<Worker>, role: fn(usize) -> ResidentId| {
        residents.extend(
            workers
                .drain(..)
                .enumerate()
                .map(|(index, worker)| (role(index), Resident::Worker(worker))),
        );
    };
    let fermentation_visible = ui.hive_fermentation.is_some() && opened > 0.;
    if fermentation_visible {
        fermentation::surface(painter, map, time, opened);
        if let Some(egg) = ui.hive_egg {
            // The two shallow shelves above the main pool each hold one clutch.
            const SHELVES: [(Pos2, f32); Hive::EGG_LIMIT as usize] = [
                (pos2(528., 606.), -0.3),
                (pos2(544., 604.), 0.1),
                (pos2(560., 602.), 0.38),
                (pos2(494., 624.), -0.38),
                (pos2(510., 624.), 0.22),
                (pos2(526., 621.), 0.42),
            ];
            for (point, tilt) in SHELVES.into_iter().take(hive.stored_eggs() as usize) {
                work::bed_egg(painter, map, egg, point, tilt, opened);
            }
        }
    }
    if ui.hive_worker.is_some() {
        work::biomass_patch(painter, map, stage, opacity);
        work::chambers(&mut workers, stage, hive, time);
        add_workers(&mut workers, ResidentId::Researcher);
        work::foragers(&mut workers, stage, hive, time, &mut queen);
        add_workers(&mut workers, ResidentId::Forager);
        traffic::workers(&mut workers, stage, time);
        add_workers(&mut workers, ResidentId::Traveler);
        if fermentation_visible {
            work::fermentation(painter, map, &mut workers, stage, time, (opened, opacity));
            add_workers(&mut workers, ResidentId::Stirrer);
        }
    }
    let remaining = hive.assigned(crate::hive::WorkerRole::Queen) as usize;
    let (attendants, mut crew) = if let Some((sent_on, start)) = ui.scavenge_sent_at
        && let Some(trip) = hive.scavenging.filter(|trip| trip.sent_on == sent_on)
        && time - start < work::SCAVENGE_ANIMATION_SECS
    {
        let crew = trip.crew as usize;
        let attendants = work::attendants_during_departure(remaining, crew);
        (
            attendants,
            work::departing_scavengers(stage, attendants, crew, start, time, &queen),
        )
    } else {
        (remaining, Vec::new())
    };
    if let Some(egg) = ui.hive_egg {
        draw_nest(painter, map, floor.nest, opacity);
        work::brood(painter, map, egg, &mut crew, stage, time, opacity);
    }
    if ui.hive_worker.is_some() {
        residents.extend(
            crew.into_iter()
                .map(|(id, worker)| (id, Resident::Worker(worker))),
        );
        if ui.hive_queen.is_some() {
            for (slot, worker) in work::attendants(stage, attendants, time, &queen).enumerate() {
                residents.push((ResidentId::Attendant(slot), Resident::Worker(worker)));
            }
        }
    }
    if ui.hive_brood.is_some() {
        for (slot, brood) in traffic::brood(stage, hive, time).into_iter().enumerate() {
            residents.push((ResidentId::Brood(slot), Resident::Brood(brood)));
        }
    }
    spacing::arrange(
        painter.ctx(),
        &mut residents,
        map,
        stage,
        time,
        ui.hive_worker,
    );
    // The queen's feet can sit well below her jaws. Keep workers touching
    // her face in front of the sprite, including on the way back out.
    let depth = |(id, resident): &(ResidentId, Resident)| match id {
        ResidentId::Attendant(_) | ResidentId::Forager(_) => {
            resident.depth().max(floor.queen_anchor.y)
        }
        _ => resident.depth(),
    };
    residents.sort_by(|a, b| depth(a).total_cmp(&depth(b)));
    let foreground = residents.partition_point(|resident| depth(resident) < floor.queen_anchor.y);
    let paint_residents = |residents: &[(ResidentId, Resident)]| {
        for (_, resident) in residents {
            match resident {
                Resident::Worker(worker) => {
                    if let Some(texture) = ui.hive_worker {
                        draw_worker(painter, map, texture, ui.hive_egg, worker, opacity);
                    }
                }
                Resident::Brood(brood) => {
                    if let Some(texture) = ui.hive_brood {
                        brood.draw(painter, map, texture, opacity);
                    }
                }
            }
        }
    };
    paint_residents(&residents[..foreground]);
    if let Some(texture) = ui.hive_queen {
        let outlet = queen.draw(painter, map, texture, opacity);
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

fn floor_perspective(ground: Pos2) -> f32 {
    egui::lerp(0.73..=1.12, ground.y / ART_SIZE.y)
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

impl Worker {
    fn width(&self) -> f32 {
        46. * self.size * floor_perspective(self.ground)
    }

    fn sprite_bounds(&self, feet: Pos2, scale: f32, texture: SizedTexture) -> Rect {
        let width = self.width() * scale;
        let height = width * (texture.size.y / 6.) / (texture.size.x / WORKER_WALK_FRAMES as f32);
        Rect::from_min_size(feet - vec2(width * 0.5, height * 0.76), vec2(width, height))
    }
}

// Jobs have their own slots so changing assignments, hatching or sorting by
// depth cannot transfer one resident's movement to another.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum ResidentId {
    Researcher(usize),
    Forager(usize),
    Traveler(usize),
    Stirrer(usize),
    Attendant(usize),
    Courier(i32),
    Newborn(i32),
    Brood(usize),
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
    Feed(f32),
}

fn tunnel_appearance(distance: f32) -> (f32, f32) {
    let scale = egui::lerp(0.42..=1., smoothstep(distance / TUNNEL_SHRINK));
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
    let bounds = worker.sprite_bounds(feet, scale(map).x * tunnel_scale, texture);
    let width = bounds.width();
    let rows = 6.;
    let columns = WORKER_WALK_FRAMES as f32;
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
        Motion::Feed(reach) => (5., 0.5 * reach),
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
        cargo.paint(
            painter,
            map,
            egg,
            (bounds, row as u8, phase, facing),
            tunnel_scale,
            alpha,
        );
    }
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
    use crate::{
        combat::Kind,
        hive::{Evolution, Order, WorkerRole},
        ui::hive::Chamber,
    };

    #[test]
    fn colony_traffic_keeps_visible_bodies_apart_and_off_the_eggs_at_each_stage() {
        let residents = [
            SizedTexture::new(egui::TextureId::User(1), [2304., 768.]),
            brood_texture(egui::TextureId::User(2)),
        ];
        let mut ui = Interface::default();
        ui.hive_worker = Some(residents[0]);
        ui.hive_brood = Some(residents[1]);
        ui.hive_queen = Some(SizedTexture::new(egui::TextureId::User(4), [900., 450.]));
        ui.hive_egg = Some(SizedTexture::new(egui::TextureId::User(5), [96., 114.]));
        ui.hive_fermentation = Some(egui::TextureId::User(6));

        let mut hive = Hive::default();
        for _ in 0..10 {
            hive.apply_cheat(true);
        }
        hive.nests = 7;
        hive.grant_brood(6);
        for role in [WorkerRole::Evolution, WorkerRole::Biomass] {
            assert!(hive.apply(
                Order::Assign {
                    chamber: role as usize,
                    workers: 10,
                },
                false,
                0.,
            ));
        }

        for size in [ART_SIZE, vec2(390., 740.), vec2(1680., 800.)] {
            let ctx = egui::Context::default();
            let vp = Rect::from_min_size(Pos2::ZERO, size);
            for stage in Stage::ALL {
                let map = Map::new(vp, stage as usize as f32);
                let mut seen = [false; 2];
                for step in 0..240 {
                    let time = step as f32 / 30.;
                    let mut output = ctx.run_ui(Default::default(), |view| {
                        draw(view.painter(), &map, &ui, &hive, time, 1.);
                    });
                    output.textures_delta.clear();
                    let sprites: Vec<_> = output
                        .shapes
                        .iter()
                        .filter_map(|clipped| {
                            let egui::Shape::Mesh(mesh) = &clipped.shape else {
                                return None;
                            };
                            let index = residents
                                .iter()
                                .position(|texture| texture.id == mesh.texture_id)?;
                            let [a, b, c, _] = mesh.vertices.as_slice() else {
                                return None;
                            };
                            if a.color.a() < 220 {
                                return None;
                            }
                            seen[index] = true;
                            let extent = a.pos.distance(b.pos).max(a.pos.distance(c.pos));
                            let center = mesh.calc_bounds().center();
                            let delta = (center - project(&map, stage.floor().nest)) / scale(&map);
                            assert!(
                                delta.x.abs() > 44. || delta.y.abs() > 26.,
                                "{stage:?} at {time}s, body on eggs at {delta:?}"
                            );
                            Some((center, extent))
                        })
                        .collect();
                    if step >= 30 {
                        for (i, &(center, extent)) in sprites.iter().enumerate() {
                            for &(other, other_extent) in &sprites[i + 1..] {
                                let distance = center.distance(other);
                                assert!(
                                    distance >= 0.16 * (extent + other_extent),
                                    "{stage:?} at {time}s, {center:?} and {other:?}, {distance} / {}",
                                    extent + other_extent
                                );
                            }
                        }
                    }
                }
                assert!(seen.into_iter().all(|visible| visible), "{stage:?}");
            }
        }
    }

    #[test]
    fn evolution_assignments_paint_workers_on_the_pool_ledges() {
        let ctx = egui::Context::default();
        let vp = Rect::from_min_size(Pos2::ZERO, ART_SIZE);
        let texture = SizedTexture::new(egui::TextureId::User(10), [1536., 576.]);
        let mut ui = Interface::default();
        ui.hive_worker = Some(texture);
        for stage in Stage::ALL {
            let map = Map::new(vp, stage as usize as f32);
            let floor = stage.room_bounds(Chamber::Evolution).expand(0.025);
            let bounds = Rect::from_min_max(map.position(floor.min), map.position(floor.max));
            for workers in [1, 0, 10] {
                let mut hive = Hive::default();
                for _ in 0..3 {
                    hive.apply_cheat(false);
                }
                // The west ramp passes through the pool's bounding box.
                for (role, workers) in [(WorkerRole::Biomass, 0), (WorkerRole::Evolution, workers)]
                {
                    if hive.assigned(role) != workers {
                        assert!(hive.apply(
                            Order::Assign {
                                chamber: role as usize,
                                workers,
                            },
                            false,
                            0.,
                        ));
                    }
                }
                for time in [0., 2., 4., 6.] {
                    let mut output = ctx.run_ui(Default::default(), |view| {
                        draw(view.painter(), &map, &ui, &hive, time, 0.);
                    });
                    output.textures_delta.clear();
                    let visible = output.shapes.iter().filter(|clipped| {
                        matches!(&clipped.shape, egui::Shape::Mesh(mesh)
                            if mesh.texture_id == texture.id && bounds.contains(mesh.calc_bounds().center()))
                    });
                    assert_eq!(visible.count(), workers as usize, "{stage:?} at {time}");
                }
            }
        }
    }

    #[test]
    fn biomass_assignments_add_visible_ants_up_to_the_chamber_limit() {
        let vp = Rect::from_min_size(Pos2::ZERO, ART_SIZE);
        let mut ui = Interface::default();
        let texture = SizedTexture::new(egui::TextureId::User(10), [2304., 768.]);
        ui.hive_worker = Some(texture);
        let mut hive = Hive::default();
        for _ in 0..3 {
            hive.apply_cheat(false);
        }
        for stage in Stage::ALL {
            let map = Map::new(vp, stage as usize as f32);
            // Without the queen texture, unassigned attendants stay out of the count.
            let count = |hive: &Hive, time| {
                let mut output = egui::Context::default().run_ui(Default::default(), |view| {
                    draw(view.painter(), &map, &ui, hive, time, 0.);
                });
                output.textures_delta.clear();
                output
                    .shapes
                    .iter()
                    .filter(|clipped| {
                        matches!(&clipped.shape, egui::Shape::Mesh(mesh)
                        if mesh.texture_id == texture.id && vp.contains_rect(mesh.calc_bounds()))
                    })
                    .count()
            };
            for time in [0., 4., 8.5, 12.] {
                let mut baseline = 0;
                for assigned in [0, 1, 3, 10, 12] {
                    assert!(hive.apply(
                        Order::Assign {
                            chamber: WorkerRole::Biomass as usize,
                            workers: assigned
                        },
                        false,
                        0.,
                    ));
                    let visible = count(&hive, time);
                    if assigned == 0 {
                        baseline = visible;
                    }
                    assert_eq!(
                        visible,
                        baseline + assigned.min(10) as usize,
                        "{stage:?} at {time}"
                    );
                }
            }
        }
    }

    #[test]
    fn queen_grows_linearly_with_breeding_capacity_in_every_cavern() {
        let queen = SizedTexture::new(egui::TextureId::User(1), [900., 450.]);
        let mut ui = Interface::default();
        ui.hive_queen = Some(queen);
        for size in [ART_SIZE, vec2(390., 740.), vec2(1680., 800.)] {
            let ctx = egui::Context::default();
            let vp = Rect::from_min_size(Pos2::ZERO, size);
            let maps = Stage::ALL.map(|stage| Map::new(vp, stage as usize as f32));
            let starter = &maps[Stage::Starter as usize];
            let queen_width = |map: &Map, hive: &Hive, time| {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(vp),
                        time: Some(time),
                        ..Default::default()
                    },
                    |view| draw(view.painter(), map, &ui, hive, 0., 0.),
                );
                output.textures_delta.clear();
                let bounds = output
                    .shapes
                    .iter()
                    .find_map(|clipped| match &clipped.shape {
                        egui::Shape::Mesh(mesh) if mesh.texture_id == queen.id => {
                            Some(mesh.calc_bounds())
                        }
                        _ => None,
                    })
                    .unwrap();
                assert!(map.rect.contains_rect(bounds), "{size:?} at {time}");
                if matches!(map.from, Stage::Expanded | Stage::Mature) {
                    let shelf = project(map, pos2(550., 190.));
                    assert!(
                        bounds.top() > shelf.y,
                        "queen covers the rear shelf at {size:?}"
                    );
                }
                bounds.width() / scale(map).x
            };
            let mut hive = Hive::default();
            hive.apply_cheat(false);
            let base_width = queen_width(starter, &hive, 0.);
            for map in &maps {
                assert!((queen_width(map, &hive, 0.1) - base_width).abs() < 0.001);
            }

            let mut widths = [base_width; 4];
            for (index, project) in [
                Evolution::IncubationBeds,
                Evolution::NurseryExpansion,
                Evolution::DeepNurseries,
            ]
            .into_iter()
            .enumerate()
            {
                assert!(hive.apply(Order::Research(project), false, 0.));
                let time = 1. + 2. * index as f64;
                queen_width(starter, &hive, time);
                let growing_width = queen_width(starter, &hive, time + 0.3);
                let settled_width = queen_width(starter, &hive, time + 1.);
                assert!(widths[index] < growing_width && growing_width < settled_width);
                for map in &maps {
                    assert!((queen_width(map, &hive, time + 1.) - settled_width).abs() < 0.001);
                }
                widths[index + 1] = settled_width;
            }
            let [base, incubation, nursery, capped] = widths;
            let width_per_capacity = (capped - base) / 11.;
            assert!((incubation - base - 3. * width_per_capacity).abs() < 0.001);
            assert!((nursery - base - 7. * width_per_capacity).abs() < 0.001);

            hive.nests = 7;
            assert_eq!(queen_width(starter, &hive, 8.), capped);
            assert_eq!(queen_width(starter, &hive, 9.), capped);
            assert_eq!(queen_width(starter, &Hive::default(), 10.), base_width);
        }
    }

    #[test]
    fn tunnel_scale_eases_over_several_strides_before_fading() {
        let (approach_scale, approach_opacity) = tunnel_appearance(75.);
        let (mouth_scale, mouth_opacity) = tunnel_appearance(40.);
        let (inside_scale, inside_opacity) = tunnel_appearance(17.);
        let (end_scale, end_opacity) = tunnel_appearance(0.);

        assert_eq!((approach_scale, approach_opacity), (1., 1.));
        assert!(mouth_scale < approach_scale && mouth_scale > 0.7);
        assert_eq!(mouth_opacity, 1.);
        assert!(end_scale < inside_scale && inside_scale < mouth_scale);
        assert!((0.4..0.6).contains(&inside_opacity));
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

    fn brood_texture(id: egui::TextureId) -> SizedTexture {
        use crate::{
            hive::animation::{
                COLONY_BROOD_FRAMES, COLONY_BROOD_HEIGHT, COLONY_BROOD_ROWS_PER_KIND,
                COLONY_BROOD_VIEWS_PER_ROW, COLONY_BROOD_WIDTH,
            },
            ui::assets::COLONY_BROOD_KINDS,
        };
        SizedTexture::new(
            id,
            [
                (COLONY_BROOD_WIDTH * COLONY_BROOD_FRAMES * COLONY_BROOD_VIEWS_PER_ROW) as f32,
                (COLONY_BROOD_HEIGHT * COLONY_BROOD_ROWS_PER_KIND * COLONY_BROOD_KINDS.len() as u32)
                    as f32,
            ],
        )
    }

    #[test]
    fn starting_colony_animates_owned_brood_at_species_scale() {
        use crate::{
            hive::animation::{
                COLONY_BROOD_FRAMES, COLONY_BROOD_HEIGHT, COLONY_BROOD_ROWS_PER_KIND,
                COLONY_BROOD_VIEWS_PER_ROW, COLONY_BROOD_WIDTH,
            },
            ui::assets::COLONY_BROOD_KINDS,
        };

        let ctx = egui::Context::default();
        let vp = Rect::from_min_size(Pos2::ZERO, ART_SIZE);
        let map = Map::new(vp, Stage::Starter as usize as f32);
        let mut hive = Hive::default();
        let cell = vec2(COLONY_BROOD_WIDTH as f32, COLONY_BROOD_HEIGHT as f32);
        let texture = brood_texture(egui::TextureId::User(11));
        let mut ui = Interface::default();
        ui.hive_brood = Some(texture);
        let kinds = [
            Kind::SandSpider,
            Kind::DustMite,
            Kind::RootGrub,
            Kind::RedScorpion,
            Kind::BroodSpider,
        ];
        hive.apply_cheat(true);
        for kind in kinds {
            assert!(hive.apply(Order::AddBrood(hive.hatch_for_purchase(kind), 1), false, 0.));
        }

        let mut frames = kinds.map(|_| std::collections::BTreeSet::new());
        let mut facings = frames.clone();
        let mut largest = kinds.map(|_| 0_f32);
        let mut seen_together = false;
        for step in 0..100 {
            let mut output = ctx.run_ui(Default::default(), |view| {
                draw(view.painter(), &map, &ui, &hive, step as f32 * 0.2, 0.);
            });
            output.textures_delta.clear();
            let mut visible = kinds.map(|_| false);
            for shape in output.shapes {
                if let egui::Shape::Mesh(mesh) = shape.shape
                    && mesh.texture_id == texture.id
                {
                    let frame = mesh.vertices[0].uv.to_vec2() * texture.size / cell;
                    let row = frame.y as u32 / COLONY_BROOD_ROWS_PER_KIND;
                    let kind = kinds
                        .iter()
                        .position(|kind| *kind == COLONY_BROOD_KINDS[row as usize])
                        .expect("only owned brood should be visible");
                    visible[kind] = mesh.vertices[0].color.a() == 255;
                    frames[kind].insert(frame.x as u32 % COLONY_BROOD_FRAMES);
                    facings[kind].insert(
                        (frame.y as u32 % COLONY_BROOD_ROWS_PER_KIND) * COLONY_BROOD_VIEWS_PER_ROW
                            + frame.x as u32 / COLONY_BROOD_FRAMES,
                    );
                    let bounds = mesh.calc_bounds();
                    largest[kind] = largest[kind].max(bounds.width());
                }
            }
            seen_together |= visible.into_iter().all(|shown| shown);
        }
        assert!(seen_together);
        assert!(frames.iter().all(|frames| frames.len() > 1));
        assert!(facings.iter().all(|facings| facings.len() > 1));
        let [widow, gnawer, undermaw, hooktail, hatchmother] = largest;
        assert!(gnawer < widow * 0.5);
        assert!(hooktail.min(hatchmother) > undermaw * 1.3);
    }
}

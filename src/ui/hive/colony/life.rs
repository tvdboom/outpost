use bevy_egui::egui::{
    self, Color32, Mesh, Painter, Pos2, Rect, Stroke, Vec2, load::SizedTexture, pos2, vec2,
};

use super::{
    Map, Stage, UV, grid,
    paths::{ART_SIZE, Floor, Path},
};
use crate::{
    combat::EnemySize,
    hive::{Hive, WorkerRole, animation::WORKER_WALK_FRAMES},
    ui::interface::Interface,
    utils::math::smoothstep,
};

mod culture_pool;
mod queen;
mod spacing;
mod traffic;
mod work;

const DROP_AT: f32 = 1.53;
const LAND_AT: f32 = 2.13;
// About three walking cycles from the entrance to the back of a passage.
const TUNNEL_SHRINK: f32 = 68.;
// Extra travel time at each mouth, measured in reference pixels at full pace.
const TUNNEL_EXTRA: f32 = 32.;

// Integrate a smoothstep in speed from 36% deep inside to 100% on the floor.
// The distance and speed both match the straight path at the join.
fn tunnel_distance(travel: f32) -> f32 {
    let t = (travel / (TUNNEL_SHRINK + TUNNEL_EXTRA)).clamp(0., 1.);
    travel - TUNNEL_EXTRA * t * (2. - t * t * (2. - t))
}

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
    let queen_width = queen::animated_width(
        painter.ctx(),
        hive.daily_breeding_capacity(),
        scale(map),
        ui.hive_animation_time,
    );
    let (laying_spot, age) = work::laying_egg(stage, time);
    let mut queen = queen::Queen::new(floor, queen_width, scale(map), time, age);
    let mut workers = Vec::new();
    let mut residents = Vec::new();
    let add_workers =
        |residents: &mut Vec<_>, workers: &mut Vec<Worker>, role: fn(usize) -> ResidentId| {
            residents.extend(
                workers
                    .drain(..)
                    .enumerate()
                    .map(|(index, worker)| (role(index), Resident::Worker(worker))),
            );
        };
    let culture_pool_visible = ui.hive_culture_chamber.is_some() && opened > 0.;
    if culture_pool_visible {
        culture_pool::surface(painter, map, time, opened);
    }
    if ui.hive_worker.is_some() {
        work::biomass_patch(painter, map, stage, opacity);
        work::chambers(&mut workers, stage, hive, time);
        add_workers(&mut residents, &mut workers, ResidentId::Researcher);
        let mut foragers = Vec::new();
        work::foragers(&mut foragers, stage, hive, time, &mut queen);
        residents.extend(
            foragers
                .into_iter()
                .map(|(id, worker)| (id, Resident::Worker(worker))),
        );
        traffic::workers(&mut workers, stage, time);
        add_workers(&mut residents, &mut workers, ResidentId::Traveler);
        if culture_pool_visible {
            work::culture_chamber(painter, map, &mut workers, stage, time, (opened, opacity));
            add_workers(&mut residents, &mut workers, ResidentId::Stirrer);
        }
    }
    let remaining = hive.assigned(WorkerRole::Queen) as usize;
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
    if ui.hive_brood.is_some() || ui.hive_heavy.is_some() {
        for (slot, brood) in traffic::brood(stage, hive, time).into_iter().enumerate() {
            let texture = if brood.heavy() {
                ui.hive_heavy
            } else {
                ui.hive_brood
            };
            if let Some(texture) = texture {
                residents.push((ResidentId::Brood(slot), Resident::Brood(brood, texture)));
            }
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
    let depth = |resident: &(ResidentId, Resident)| queen_depth(resident, floor, &queen);
    residents.sort_by(|a, b| depth(a).total_cmp(&depth(b)));
    let foreground = residents.partition_point(|resident| depth(resident) < floor.queen_anchor.y);
    let queen_mesh = ui
        .hive_queen
        .map(|texture| queen.mesh(map, texture, opacity));
    let queen_bounds = queen_mesh.as_ref().map(Mesh::calc_bounds);
    let (order, foreground) =
        resident_paint_order(&residents, map, ui.hive_worker, foreground, queen_bounds);
    let paint_residents = |order: &[usize]| {
        for &index in order {
            let (id, resident) = &residents[index];
            match resident {
                Resident::Worker(worker) => {
                    if let Some(texture) = ui.hive_worker {
                        draw_worker(painter, map, texture, ui.hive_egg, worker, opacity);
                    }
                }
                Resident::Brood(brood, texture) => {
                    brood.draw(painter, map, *texture, opacity, *id, time)
                }
            }
        }
    };
    paint_residents(&order[..foreground]);
    if let Some(mesh) = queen_mesh {
        let outlet = queen.draw(painter, map, mesh, opacity);
        if let Some(egg) = ui.hive_egg {
            let laid_egg = (laying_spot, work::EGG_SIZE);
            draw_dropping_egg(painter, map, egg, outlet, laid_egg, age, opacity);
        }
    }
    paint_residents(&order[foreground..]);
}

fn queen_depth(
    (id, resident): &(ResidentId, Resident),
    floor: &Floor,
    queen: &queen::Queen,
) -> f32 {
    // Grooming and feeding workers approach the elevated front of the queen.
    // Workers farther up the west ramp still follow the ordinary ground depth.
    let beside_queen = match (id, resident) {
        (ResidentId::Attendant(_), Resident::Worker(worker))
            if worker.tunnel_distance.is_infinite() =>
        {
            true
        }
        (ResidentId::Attendant(_) | ResidentId::Forager(..), Resident::Worker(worker)) => {
            matches!(worker.motion, Motion::Feed(_))
                || worker.ground.y >= queen.landmark(queen::Queen::MOUTH).y
        }
        _ => false,
    };
    if beside_queen {
        resident.depth().max(floor.queen_anchor.y)
    } else {
        resident.depth()
    }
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
    Forager(WorkerRole, usize),
    Traveler(usize),
    Stirrer(usize),
    Attendant(usize),
    Courier(i32),
    Newborn(i32),
    Brood(usize),
}

enum Resident {
    Worker(Worker),
    Brood(traffic::Brood, SizedTexture),
}

impl Resident {
    fn size_class(&self) -> EnemySize {
        match self {
            Self::Worker(_) => EnemySize::Small,
            Self::Brood(brood, _) => brood.kind().size_class(false),
        }
    }

    fn depth(&self) -> f32 {
        match self {
            Self::Worker(worker) => worker.ground.y,
            Self::Brood(brood, _) => brood.ground().y,
        }
    }

    fn paint_bounds(&self, map: &Map, texture: Option<SizedTexture>) -> Rect {
        match self {
            Self::Worker(worker) => worker.sprite_bounds(
                project(map, worker.ground),
                scale(map).x * tunnel_scale(worker.tunnel_distance),
                texture.expect("workers are added only when their texture is loaded"),
            ),
            Self::Brood(brood, _) => brood.paint_bounds(map),
        }
    }
}

// Begin with the ground-depth order. When sprites can overlap, delay larger
// brood until after every smaller resident that can pass underneath them.
fn resident_paint_order(
    residents: &[(ResidentId, Resident)],
    map: &Map,
    worker_texture: Option<SizedTexture>,
    foreground: usize,
    queen_bounds: Option<Rect>,
) -> (Vec<usize>, usize) {
    let silhouettes: Vec<_> = residents
        .iter()
        .map(|(_, resident)| {
            (
                resident.size_class(),
                resident.paint_bounds(map, worker_texture),
            )
        })
        .collect();
    let mut order: Vec<_> = (0..residents.len()).collect();
    let mut ranks = order.clone();
    // Visit smaller residents first so their own ordering constraints are
    // included when assigning the rank of a larger creature.
    order.sort_by_key(|&i| silhouettes[i].0);
    for &i in &order {
        let (size, bounds) = silhouettes[i];
        for (j, &(other_size, other_bounds)) in silhouettes.iter().enumerate() {
            if other_size < size
                && !spacing::bodies_collide(size, other_size)
                && bounds.is_positive()
                && other_bounds.is_positive()
                && bounds.intersects(other_bounds)
            {
                ranks[i] = ranks[i].max(ranks[j]);
            }
        }
        // A smaller insect in front of the queen must never pull a rear
        // insect across her sprite as they pass one another.
        if i < foreground && queen_bounds.is_some_and(|queen| queen.intersects(bounds)) {
            ranks[i] = ranks[i].min(foreground - 1);
        }
    }
    order.sort_by_key(|&i| (ranks[i], silhouettes[i].0));
    let foreground = order.partition_point(|&i| ranks[i] < foreground);
    (order, foreground)
}

enum Motion {
    Walk(f32),
    Work(f32),
    Feed(f32),
}

fn tunnel_scale(distance: f32) -> f32 {
    // Recede to a point deep in the passage, then grow on the way out.
    smoothstep(distance / TUNNEL_SHRINK).sqrt()
}

fn tunnel_light(distance: f32, surface: Color32) -> Color32 {
    // The light falls away along the floor as the resident enters the cave.
    // Keep the sprite opaque so the legs and shell retain their silhouettes.
    Color32::from_rgb(112, 98, 86).lerp_to_gamma(surface, smoothstep(distance / TUNNEL_SHRINK))
}

fn draw_worker(
    painter: &Painter,
    map: &Map,
    texture: SizedTexture,
    egg: Option<SizedTexture>,
    worker: &Worker,
    opacity: f32,
) {
    let tunnel_scale = tunnel_scale(worker.tunnel_distance);
    let alpha = worker.visibility * opacity;
    if alpha <= 0. || tunnel_scale <= 0. {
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
        tunnel_light(worker.tunnel_distance, Color32::from_rgb(224, 192, 166))
            .gamma_multiply(alpha),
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
        let release = smoothstep(progress / 0.32);
        let center = outlet + travel * vec2(smoothstep(progress), progress * progress);
        shadow(
            painter,
            destination + vec2(0., size.y * 0.38),
            size * vec2(0.52, 0.25),
            opacity * progress * 0.55,
        );
        // Ease the egg out of the opening before it drops under gravity.
        let stretch = (progress * std::f32::consts::PI).sin();
        let size = size * vec2(1. - 0.09 * stretch, 1. + 0.10 * stretch) * (0.56 + 0.44 * release);
        paint_egg(
            painter,
            egg,
            center,
            size,
            (1. - progress) * -0.75,
            opacity * release,
        );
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
        hive::{
            Evolution, Order, WorkerRole,
            animation::{COLONY_BROOD_FACINGS, ColonySheet},
        },
        ui::{assets::COLONY_BROOD_KINDS, hive::Chamber},
    };

    #[test]
    fn foragers_on_the_upper_ramp_are_behind_the_queen_until_they_reach_her_face() {
        for stage in Stage::ALL {
            let floor = stage.floor();
            for width in [174., 320., 448.] {
                let queen = queen::Queen::new(floor, width, Vec2::ONE, 0., 0.);
                let mouth = queen.landmark(queen::Queen::MOUTH);
                let worker = |ground, motion, tunnel_distance| {
                    Resident::Worker(Worker {
                        ground,
                        heading: Vec2::X,
                        motion,
                        tunnel_distance,
                        visibility: 1.,
                        size: 1.,
                        cargo: None,
                    })
                };
                let upper = worker(mouth - vec2(20., 25.), Motion::Walk(0.), 100.);
                let feeding = worker(mouth, Motion::Feed(1.), 100.);
                let forager = ResidentId::Forager(WorkerRole::Biomass, 0);
                assert!(queen_depth(&(forager, upper), floor, &queen) < floor.queen_anchor.y);
                assert!(queen_depth(&(forager, feeding), floor, &queen) >= floor.queen_anchor.y);
                let departing = worker(mouth - vec2(20., 25.), Motion::Walk(50.), 100.);
                assert!(
                    queen_depth(&(ResidentId::Attendant(0), departing), floor, &queen)
                        < floor.queen_anchor.y
                );
            }
        }
    }

    #[test]
    fn dense_swarms_stay_on_the_dirt_after_passing_each_other() {
        let mut hive = Hive::default();
        for _ in 0..3 {
            hive.apply_cheat(false);
        }
        assert!(hive.apply(
            Order::Assign {
                chamber: WorkerRole::Evolution as usize,
                workers: 10
            },
            false,
            0.
        ));
        hive.grant_brood(20);
        let texture = brood_texture(egui::TextureId::User(2), ColonySheet::REGULAR);
        let worker = SizedTexture::new(egui::TextureId::User(1), [2304., 768.]);
        for stage in Stage::ALL {
            let ctx = egui::Context::default();
            let vp = Rect::from_min_size(Pos2::ZERO, ART_SIZE);
            let map = Map::new(vp, stage as usize as f32);
            let mut passed_below = false;
            for step in 0..1200 {
                let time = step as f32 * 0.05;
                let mut residents: Vec<_> = traffic::brood(stage, &hive, time)
                    .into_iter()
                    .enumerate()
                    .map(|(i, brood)| (ResidentId::Brood(i), Resident::Brood(brood, texture)))
                    .collect();
                let mut workers = Vec::new();
                work::chambers(&mut workers, stage, &hive, time);
                residents.extend(
                    workers
                        .into_iter()
                        .enumerate()
                        .map(|(i, worker)| (ResidentId::Researcher(i), Resident::Worker(worker))),
                );
                spacing::arrange(&ctx, &mut residents, &map, stage, time, Some(worker));
                for (id, resident) in residents {
                    let feet = match &resident {
                        Resident::Worker(worker) => worker.ground,
                        Resident::Brood(brood, _) => brood.ground(),
                    };
                    let gap = stage.floor().rock_clearance(feet);
                    assert!(gap >= 0., "{stage:?} {id:?} at {time}s, {feet:?}, {gap}");
                    if matches!(resident, Resident::Brood(brood, _) if brood.tunnel_distance().is_infinite())
                    {
                        assert!(gap >= 5. - 0.001, "{stage:?} at {time}s, {feet:?}, {gap}");
                        passed_below |= (320. ..350.).contains(&feet.x) && feet.y > 666.;
                    }
                }
            }
            assert!(passed_below, "{stage:?}");
        }
    }

    #[test]
    fn colony_traffic_keeps_similar_bodies_apart_and_off_the_eggs_at_each_stage() {
        let residents = [
            SizedTexture::new(egui::TextureId::User(1), [2304., 768.]),
            brood_texture(egui::TextureId::User(2), ColonySheet::REGULAR),
            brood_texture(egui::TextureId::User(3), ColonySheet::HEAVY),
        ];
        let mut ui = Interface::default();
        ui.hive_worker = Some(residents[0]);
        ui.hive_brood = Some(residents[1]);
        ui.hive_heavy = Some(residents[2]);
        ui.hive_queen = Some(SizedTexture::new(egui::TextureId::User(4), [900., 450.]));
        ui.hive_egg = Some(SizedTexture::new(egui::TextureId::User(5), [96., 114.]));
        ui.hive_culture_chamber = Some(egui::TextureId::User(6));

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

        let mut saw_underpass = false;
        for size in [ART_SIZE, vec2(390., 740.), vec2(1680., 800.)] {
            let ctx = egui::Context::default();
            let vp = Rect::from_min_size(Pos2::ZERO, size);
            for stage in Stage::ALL {
                let map = Map::new(vp, stage as usize as f32);
                let mut seen = residents.map(|_| false);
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
                            let bounds = mesh.calc_bounds();
                            let center = bounds.center();
                            let delta = (center - project(&map, stage.floor().nest)) / scale(&map);
                            assert!(
                                delta.x.abs() > 44. || delta.y.abs() > 26.,
                                "{stage:?} at {time}s, body on eggs at {delta:?}"
                            );
                            let size_class = if index == 0 {
                                EnemySize::Small
                            } else {
                                let sheet = if index == 1 {
                                    ColonySheet::REGULAR
                                } else {
                                    ColonySheet::HEAVY
                                };
                                let (_, block_height) = sheet.dimensions(1);
                                let row = sheet.first
                                    + (a.uv.y * residents[index].size.y / block_height as f32)
                                        as usize;
                                COLONY_BROOD_KINDS[row].size_class(false)
                            };
                            Some((bounds, extent, size_class))
                        })
                        .collect();
                    if step >= 30 {
                        for (i, &(bounds, extent, size)) in sprites.iter().enumerate() {
                            for &(other_bounds, other_extent, other_size) in &sprites[i + 1..] {
                                if !spacing::bodies_collide(size, other_size) {
                                    if bounds.intersects(other_bounds) {
                                        saw_underpass = true;
                                        assert!(
                                            size < other_size,
                                            "{stage:?} at {time}s: {size:?} over {other_size:?}"
                                        );
                                    }
                                    continue;
                                }
                                let center = bounds.center();
                                let other = other_bounds.center();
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
        assert!(saw_underpass);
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
                for (role, workers) in WorkerRole::FORAGERS
                    .into_iter()
                    .map(|role| (role, 0))
                    .chain([(WorkerRole::Evolution, workers)])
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
        // Isolate biomass from the crews that can be inside or outside the tunnel.
        for role in [WorkerRole::Resin, WorkerRole::Essence] {
            assert!(hive.apply(
                Order::Assign {
                    chamber: role as usize,
                    workers: 0
                },
                false,
                0.
            ));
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
            let mut queen_width = |map: &Map, hive: &Hive, time| {
                ui.hive_animation_time = time as f32;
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
    fn tunnel_scale_eases_over_several_strides_to_zero() {
        let approach_scale = tunnel_scale(75.);
        let mouth_scale = tunnel_scale(40.);
        let inside_scale = tunnel_scale(17.);
        let end_scale = tunnel_scale(0.);

        assert_eq!(approach_scale, 1.);
        assert!(mouth_scale < approach_scale && mouth_scale > 0.7);
        assert!(end_scale < inside_scale && inside_scale < mouth_scale);
        assert_eq!(end_scale, 0.);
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

    fn brood_texture(id: egui::TextureId, sheet: ColonySheet) -> SizedTexture {
        let count = if sheet.first == 0 {
            ColonySheet::HEAVY.first
        } else {
            COLONY_BROOD_KINDS.len() - sheet.first
        };
        let (width, height) = sheet.dimensions(count);
        SizedTexture::new(id, [width as f32, height as f32])
    }

    fn animated_sizes<const N: usize>(sheet: ColonySheet, kinds: [Kind; N]) -> [f32; N] {
        let ctx = egui::Context::default();
        let vp = Rect::from_min_size(Pos2::ZERO, ART_SIZE);
        let map = Map::new(vp, Stage::Starter as usize as f32);
        let mut hive = Hive::default();
        let cell = vec2(sheet.width as f32, sheet.height as f32);
        let texture = brood_texture(egui::TextureId::User(11), sheet);
        let mut ui = Interface::default();
        if sheet.first == 0 {
            ui.hive_brood = Some(texture);
        } else {
            ui.hive_heavy = Some(texture);
        }
        hive.apply_cheat(true);
        hive.nests = 7;
        for kind in kinds {
            assert!(hive.apply(Order::AddBrood(hive.hatch_for_purchase(kind), 1), false, 0.));
        }

        let mut frames = kinds.map(|_| std::collections::BTreeSet::new());
        let mut facings = frames.clone();
        let mut largest = kinds.map(|_| 0_f32);
        let mut seen_together = false;
        for step in 0..400 {
            let mut output = ctx.run_ui(Default::default(), |view| {
                draw(view.painter(), &map, &ui, &hive, step as f32 * 0.05, 0.);
            });
            output.textures_delta.clear();
            let mut visible = kinds.map(|_| false);
            for shape in output.shapes {
                if let egui::Shape::Mesh(mesh) = shape.shape
                    && mesh.texture_id == texture.id
                {
                    let frame = mesh.vertices[0].uv.to_vec2() * texture.size / cell;
                    assert!(mesh.vertices.iter().all(|v| UV.contains(v.uv)));
                    let index = frame.y as u32 * sheet.columns + frame.x as u32;
                    let row = sheet.first + (index / sheet.frames / COLONY_BROOD_FACINGS) as usize;
                    let kind = kinds
                        .iter()
                        .position(|kind| *kind == COLONY_BROOD_KINDS[row])
                        .expect("only owned brood should be visible");
                    visible[kind] = mesh.vertices[0].color.a() == 255;
                    frames[kind].insert(index % sheet.frames);
                    facings[kind].insert(index / sheet.frames % COLONY_BROOD_FACINGS);
                    let bounds = mesh.calc_bounds();
                    largest[kind] = largest[kind].max(bounds.width());
                }
            }
            seen_together |= visible.into_iter().all(|shown| shown);
        }
        assert!(seen_together);
        assert!(
            frames
                .iter()
                .all(|frames| frames.len() == sheet.frames as usize)
        );
        assert!(facings.iter().all(|facings| facings.len() > 1));
        largest
    }

    #[test]
    fn starting_colony_animates_owned_brood_at_species_scale() {
        let [widow, gnawer, undermaw, hooktail, hatchmother] = animated_sizes(
            ColonySheet::REGULAR,
            [
                Kind::SandSpider,
                Kind::DustMite,
                Kind::RootGrub,
                Kind::RedScorpion,
                Kind::BroodSpider,
            ],
        );
        let [bastion, mortarback, crown] = animated_sizes(
            ColonySheet::HEAVY,
            [Kind::RhinoBeetle, Kind::Bombardier, Kind::CrownTarantula],
        );
        assert!(gnawer < widow * 0.5);
        assert!(hooktail.min(hatchmother) > undermaw * 1.3);
        assert!(bastion.min(mortarback) > hatchmother * 1.2);
        assert!(crown > bastion.max(mortarback) * 1.3);
    }
}

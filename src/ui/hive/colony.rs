use bevy_egui::egui::{self, Color32, Id, Mesh, Pos2, Rect, epaint::Vertex, pos2, vec2};

use super::Chamber;
use crate::{
    combat::Phase,
    hive::{Evolution, Hive},
    ui::{
        assets::HIVE_COLONY_ART,
        hud::{day_panel_transform, map_tag},
        interface::Interface,
    },
    utils::math::smoothstep,
};

mod life;
mod paths;
mod water;

const UV: Rect = Rect::from_min_max(Pos2::ZERO, pos2(1., 1.));
const CULTURE_CHAMBER_FLOOR: Rect = Rect::from_min_max(pos2(0.37, 0.724), pos2(0.635, 0.91));
const TERRAIN_LIGHT: u8 = 222;
const HOVER_SHADOW: u8 = 170;
const HOVER_GLOW: Color32 = Color32::from_rgb_additive(134, 116, 92);

struct Room {
    center: Pos2,
    outline: &'static [Pos2],
}

// Room footprints follow the ledges and basin floors in the growing colony artwork.
#[rustfmt::skip]
#[allow(clippy::approx_constant)] // Hand-mapped texture coordinates.
const ROOMS: [Room; Chamber::ALL.len()] = [
    Room {
        center: pos2(0.207, 0.235),
        outline: &[
            pos2(0.024, 0.243), pos2(0.056, 0.169), pos2(0.124, 0.117), pos2(0.171, 0.085),
            pos2(0.227, 0.061), pos2(0.295, 0.096), pos2(0.331, 0.153), pos2(0.354, 0.202),
            pos2(0.343, 0.253), pos2(0.309, 0.3), pos2(0.25, 0.32), pos2(0.205, 0.354),
            pos2(0.144, 0.345), pos2(0.064, 0.31), pos2(0.026, 0.284),
        ],
    },
    Room {
        center: pos2(0.817, 0.213),
        outline: &[
            pos2(0.635, 0.17), pos2(0.667, 0.118), pos2(0.747, 0.065), pos2(0.829, 0.054),
            pos2(0.902, 0.088), pos2(0.962, 0.131), pos2(0.987, 0.177), pos2(0.981, 0.239),
            pos2(0.943, 0.273), pos2(0.87, 0.28), pos2(0.802, 0.271), pos2(0.735, 0.258),
            pos2(0.679, 0.234), pos2(0.639, 0.217),
        ],
    },
    Room {
        center: pos2(0.167, 0.645),
        outline: &[
            pos2(0.021, 0.49), pos2(0.077, 0.48), pos2(0.134, 0.518), pos2(0.183, 0.521),
            pos2(0.244, 0.546), pos2(0.288, 0.588), pos2(0.338, 0.634), pos2(0.324, 0.68),
            pos2(0.272, 0.714), pos2(0.216, 0.753), pos2(0.145, 0.769), pos2(0.077, 0.732),
            pos2(0.033, 0.675), pos2(0.011, 0.601),
        ],
    },
    Room {
        center: pos2(0.829, 0.665),
        outline: &[
            pos2(0.695, 0.603), pos2(0.771, 0.559), pos2(0.821, 0.54), pos2(0.864, 0.479),
            pos2(0.927, 0.448), pos2(0.973, 0.473), pos2(0.99, 0.539), pos2(0.962, 0.612),
            pos2(0.935, 0.683), pos2(0.89, 0.754), pos2(0.834, 0.793), pos2(0.755, 0.764),
            pos2(0.677, 0.716), pos2(0.653, 0.664),
        ],
    },
    Room {
        center: pos2(0.505, 0.829),
        outline: &[
            pos2(0.385, 0.79), pos2(0.418, 0.76), pos2(0.47, 0.748), pos2(0.514, 0.738),
            pos2(0.569, 0.756), pos2(0.617, 0.795), pos2(0.6, 0.857), pos2(0.551, 0.887),
            pos2(0.48, 0.894), pos2(0.422, 0.87), pos2(0.392, 0.835),
        ],
    },
    Room {
        center: pos2(0.501, 0.468),
        outline: &[
            pos2(0.293, 0.397), pos2(0.328, 0.351), pos2(0.385, 0.321), pos2(0.442, 0.289),
            pos2(0.506, 0.281), pos2(0.562, 0.294), pos2(0.614, 0.321), pos2(0.649, 0.366),
            pos2(0.695, 0.423), pos2(0.715, 0.477), pos2(0.68, 0.52), pos2(0.622, 0.548),
            pos2(0.558, 0.581), pos2(0.482, 0.598), pos2(0.425, 0.575), pos2(0.367, 0.542),
            pos2(0.31, 0.49), pos2(0.281, 0.444),
        ],
    },
];

impl Chamber {
    fn room(self) -> &'static Room {
        &ROOMS[self as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Starter,
    Growing,
    Expanded,
    Mature,
}

impl Stage {
    const ALL: [Self; HIVE_COLONY_ART.len()] =
        [Self::Starter, Self::Growing, Self::Expanded, Self::Mature];

    fn for_colony(night: u32, hive: &Hive) -> Self {
        let days = night.saturating_sub(1);
        let nests = hive.nests.saturating_sub(2).saturating_mul(3);
        let nursery = u32::from(hive.researched(Evolution::NurseryExpansion));
        match days.saturating_add(nests).saturating_add(nursery) {
            0..=2 => Self::Starter,
            3..=4 => Self::Growing,
            5..=7 => Self::Expanded,
            _ => Self::Mature,
        }
    }

    fn room_bounds(self, chamber: Chamber) -> Rect {
        let [min, max] = match (self, chamber) {
            (Self::Starter, Chamber::Scavenger) => [pos2(0.103, 0.088), pos2(0.29, 0.264)],
            (Self::Starter, Chamber::Hatchery) => [pos2(0.703, 0.09), pos2(0.895, 0.264)],
            (Self::Starter, Chamber::Evolution) => [pos2(0.08, 0.509), pos2(0.243, 0.71)],
            (Self::Starter, Chamber::Tunnels) => [pos2(0.751, 0.493), pos2(0.965, 0.715)],
            (Self::Starter, Chamber::Queen) => [pos2(0.369, 0.337), pos2(0.647, 0.557)],
            (Self::Expanded, _) => {
                let growing = Self::Growing.room_bounds(chamber);
                let mature = Self::Mature.room_bounds(chamber);
                return Rect::from_min_max(
                    growing.min.lerp(mature.min, 0.58),
                    growing.max.lerp(mature.max, 0.58),
                );
            }
            (Self::Mature, Chamber::Scavenger) => [pos2(0.009, 0.047), pos2(0.397, 0.373)],
            (Self::Mature, Chamber::Hatchery) => [pos2(0.593, 0.042), pos2(0.994, 0.303)],
            (Self::Mature, Chamber::Evolution) => [pos2(0.005, 0.449), pos2(0.373, 0.847)],
            (Self::Mature, Chamber::Tunnels) => [pos2(0.608, 0.41), pos2(0.993, 0.865)],
            (Self::Mature, Chamber::Queen) => [pos2(0.199, 0.252), pos2(0.772, 0.643)],
            _ => return Rect::from_points(chamber.room().outline),
        };
        Rect::from_min_max(min, max)
    }
}

struct Map {
    rect: Rect,
    from: Stage,
    to: Stage,
    mix: f32,
}

impl Map {
    fn new(vp: Rect, stage: f32) -> Self {
        let size = vec2(
            vp.width().min(vp.height() * 2.1),
            vp.height().min(vp.width() / 1.18),
        );
        Self {
            rect: Rect::from_center_size(vp.center(), size),
            from: Stage::ALL[stage.floor() as usize],
            to: Stage::ALL[stage.ceil() as usize],
            mix: stage.fract(),
        }
    }

    fn position(&self, uv: Pos2) -> Pos2 {
        self.rect.lerp_inside(uv.to_vec2())
    }

    fn room_bounds(&self, chamber: Chamber) -> Rect {
        let from = self.from.room_bounds(chamber);
        let to = self.to.room_bounds(chamber);
        Rect::from_min_max(
            from.min.lerp(to.min, self.mix),
            from.max.lerp(to.max, self.mix),
        )
    }

    fn room_outline(&self, chamber: Chamber) -> Vec<Pos2> {
        fit_outline(chamber, self.room_bounds(chamber))
            .into_iter()
            .map(|uv| self.position(uv))
            .collect()
    }

    fn room_center(&self, chamber: Chamber) -> Pos2 {
        let original = Rect::from_points(chamber.room().outline);
        let bias = (chamber.room().center - original.min) / original.size();
        let from = self.from.room_bounds(chamber).lerp_inside(bias);
        let to = self.to.room_bounds(chamber).lerp_inside(bias);
        self.position(from.lerp(to, self.mix))
    }
}

fn fit_outline(chamber: Chamber, bounds: Rect) -> Vec<Pos2> {
    let outline = chamber.room().outline;
    let original = Rect::from_points(outline);
    outline
        .iter()
        .map(|&point| bounds.lerp_inside((point - original.min) / original.size()))
        .collect()
}

#[derive(Clone, Copy)]
struct ValueAnimation {
    from: f32,
    target: f32,
    start: f32,
}

fn animate_value(ctx: &egui::Context, id: Id, target: f32, duration: f32, time: f32) -> f32 {
    // Keep scene transitions on the same clock as the resident poses.
    ctx.data_mut(|data| {
        let reset = ValueAnimation {
            from: target,
            target,
            start: f32::NEG_INFINITY,
        };
        let animation = data.get_temp_mut_or_insert_with(id, || reset);
        if duration == 0. || time < animation.start {
            *animation = reset;
            return target;
        }
        let value = egui::remap_clamp(
            time - animation.start,
            0. ..=duration,
            animation.from..=animation.target,
        );
        if animation.target != target {
            *animation = ValueAnimation {
                from: value,
                target,
                start: time,
            };
        }
        value
    })
}

pub(super) fn draw(ctx: &egui::Context, vp: Rect, ui: &mut Interface, hive: &Hive, night: u32) {
    let time = ui.hive_animation_time;
    let stage = Stage::for_colony(night, hive);
    // At dawn the whole colony is fading in with its new layout already in place.
    let growth_time = if ui.hive_dawn_active() { 0. } else { 1.2 };
    let phase = animate_value(
        ctx,
        Id::new("hive-cavern-growth"),
        stage as u8 as f32,
        growth_time,
        time,
    );
    let map = Map::new(vp, phase);
    let unlocked = hive.researched(Evolution::CultureChamber);
    if !unlocked && ui.hive_chamber == Some(Chamber::Culture) {
        ui.hive_chamber = None;
    }
    let opened = animate_value(
        ctx,
        Id::new("hive-culture-chamber-entrance"),
        if unlocked { 1. } else { 0. },
        if unlocked { 0.85 } else { 0. },
        time,
    );
    let hovered = if ui.gameplay_blocked() || ui.overview_open() {
        None
    } else {
        chamber_interaction(ctx, vp, &map, ui, unlocked && opened > 0.5)
    };
    let painter = ctx
        .layer_painter(egui::LayerId::background())
        .with_clip_rect(vp);
    painter.rect_filled(vp, 0, Color32::from_rgb(15, 13, 12));
    let first = ui.chamber_art[map.from as usize];
    let next = ui.chamber_art[map.to as usize];
    if let Some(texture) = first.or(next) {
        let stage = if first.is_some() { map.from } else { map.to };
        draw_terrain(&painter, &map, texture, stage, hovered, 1., time);
    }
    if map.mix > 0.
        && first.is_some()
        && let Some(texture) = next
    {
        draw_terrain(&painter, &map, texture, map.to, hovered, map.mix, time);
    }
    if let Some(texture) = ui.hive_cave_sides {
        draw_cave_sides(&painter, vp, map.rect, texture, hovered.is_some());
    }
    if opened > 0.
        && let Some(texture) = ui.hive_culture_chamber
    {
        draw_culture_chamber(&painter, &map, texture, opened, hovered);
    }
    life::draw(&painter, &map, ui, hive, time, opened);
    if let Some(chamber) = hovered {
        let scale = day_panel_transform(vp, Phase::Day, ui.touch_input).scaling;
        let mut anchor = map.position(map.room_bounds(chamber).center_bottom()) - vec2(0., 8.);
        let margin = (96. * scale).min(vp.width() * 0.5);
        anchor.x = anchor.x.clamp(vp.left() + margin, vp.right() - margin);
        map_tag(&painter, anchor, chamber.name(), chamber.icon(), 13., scale);
    }
    if first.or(next).is_some()
        || ui.hive_queen.is_some()
        || ui.hive_worker.is_some()
        || ui.hive_egg.is_some()
        || ui.hive_brood.is_some()
        || ui.hive_heavy.is_some()
        || (opened > 0. && ui.hive_culture_chamber.is_some())
    {
        ctx.request_repaint_after(std::time::Duration::from_millis(16));
    }
}

fn chamber_interaction(
    ctx: &egui::Context,
    vp: Rect,
    map: &Map,
    ui: &mut Interface,
    culture_chamber_open: bool,
) -> Option<Chamber> {
    let pointer = ctx.input(|input| input.pointer.hover_pos());
    let selected = ui.hive_chamber;
    let rooms: Vec<_> = Chamber::ALL
        .into_iter()
        .filter(|&chamber| culture_chamber_open || chamber != Chamber::Culture)
        .map(|chamber| (chamber, map.room_outline(chamber)))
        .collect();
    let chamber_at = |point| {
        rooms
            .iter()
            .filter(|(_, outline)| contains(outline, point))
            .map(|(chamber, _)| *chamber)
            .min_by(|&a, &b| {
                map.room_center(a)
                    .distance_sq(point)
                    .total_cmp(&map.room_center(b).distance_sq(point))
            })
    };
    let mut map_hovered = false;
    egui::Area::new(Id::new("hive-chamber-map"))
        .order(egui::Order::Background)
        .fixed_pos(vp.min)
        .constrain(false)
        .sense(egui::Sense::hover())
        .fade_in(false)
        .show(ctx, |view| {
            view.set_min_size(vp.size());
            let sense = if selected.is_none() {
                egui::Sense::click()
            } else {
                egui::Sense::hover()
            };
            for (chamber, outline) in &rooms {
                let bounds = Rect::from_points(outline);
                let response = view.interact(bounds, view.id().with(chamber), sense);
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::Button, true, chamber.name())
                });
                map_hovered |= response.hovered();
                if response.clicked() {
                    ui.hive_chamber = response
                        .interact_pointer_pos()
                        .map_or(Some(*chamber), chamber_at);
                }
            }
        });
    let hovered = pointer.filter(|_| map_hovered).and_then(chamber_at);
    if hovered.is_some() && selected.is_none() {
        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    hovered
}

fn contains(outline: &[Pos2], point: Pos2) -> bool {
    let mut inside = false;
    for (a, b) in outline.iter().zip(outline.iter().cycle().skip(1)) {
        if (a.y > point.y) != (b.y > point.y)
            && point.x < a.x + (b.x - a.x) * (point.y - a.y) / (b.y - a.y)
        {
            inside = !inside;
        }
    }
    inside
}

fn draw_cave_sides(
    painter: &egui::Painter,
    viewport: Rect,
    map: Rect,
    texture: egui::TextureId,
    shaded: bool,
) {
    let margin = (viewport.width() - map.width()) * 0.5;
    if margin <= 0. {
        return;
    }
    // Let wider windows reveal more rock. Feather the join into the painted map.
    let overlap = (map.height() * 0.1).min(margin);
    // Sample the outer portion of each half of the atlas to avoid its center seam.
    let texture_span = 0.42;
    let panel_width = (map.height() * 2. * texture_span).max(margin + overlap);
    let shade = if shaded { HOVER_SHADOW } else { TERRAIN_LIGHT };
    let tint = Color32::from_gray(shade);
    for (edge, outer, direction, inner_u) in [
        (map.left(), viewport.left(), -1., texture_span),
        (map.right(), viewport.right(), 1., 1. - texture_span),
    ] {
        let mesh = grid(texture, [9, 1], |point| {
            // Eight segments for the blend and one for the solid rock beyond the map.
            let blend = (point.x * 9. / 8.).min(1.);
            let x = if point.x == 1. {
                outer
            } else {
                edge - direction * overlap * (1. - blend)
            };
            let y = map.top() + point.y * map.height();
            let u = inner_u + (x - edge + direction * overlap) / panel_width * texture_span;
            Vertex {
                pos: pos2(x, y),
                uv: pos2(u, point.y),
                color: tint.gamma_multiply(smoothstep(blend)),
            }
        });
        painter.add(egui::Shape::mesh(mesh));
    }
}

fn draw_terrain(
    painter: &egui::Painter,
    map: &Map,
    texture: egui::TextureId,
    stage: Stage,
    highlight: Option<Chamber>,
    opacity: f32,
    time: f32,
) {
    let light = highlight.map(|room| {
        let bounds = stage.room_bounds(room);
        let outline = fit_outline(room, bounds);
        let feather = bounds.width().min(bounds.height()) * 0.24;
        move |uv| room_light(&outline, uv, feather)
    });
    let pools = water::Pools::for_stage(stage);
    let tint = Color32::from_gray(TERRAIN_LIGHT).gamma_multiply(opacity);
    let mesh = grid(texture, [60, 50], |point| {
        let uv = water::terrain_uv(point);
        Vertex {
            pos: map.position(uv),
            uv: pools.sample(uv, time),
            color: tint,
        }
    });
    paint_ground(
        painter,
        mesh,
        light.as_ref().map(|light_at| {
            move |pos: Pos2| light_at(((pos - map.rect.min) / map.rect.size()).to_pos2())
        }),
    );
    pools.draw(painter, map, time, opacity, |uv| {
        light
            .as_ref()
            .map_or(1., |light_at| egui::lerp(0.66..=1., light_at(uv)))
    });
}

fn room_light(outline: &[Pos2], point: Pos2, feather: f32) -> f32 {
    let edge = outline
        .iter()
        .zip(outline.iter().cycle().skip(1))
        .map(|(&a, &b)| {
            let segment = b - a;
            let along = (point - a).dot(segment) / segment.length_sq();
            point.distance(a + segment * along.clamp(0., 1.))
        })
        .fold(f32::INFINITY, f32::min);
    let signed_edge = if contains(outline, point) {
        edge
    } else {
        -edge
    };
    smoothstep(0.5 + signed_edge / (2. * feather))
}

fn draw_culture_chamber(
    painter: &egui::Painter,
    map: &Map,
    texture: egui::TextureId,
    opacity: f32,
    hovered: Option<Chamber>,
) {
    let ambient = match hovered {
        Some(_) => HOVER_SHADOW,
        None => TERRAIN_LIGHT,
    };
    let mesh = grid(texture, [14, 14], |uv| {
        let feather =
            smoothstep(uv.x.min(1. - uv.x) / 0.18) * smoothstep(uv.y.min(1. - uv.y) / 0.18);
        Vertex {
            pos: map.position(CULTURE_CHAMBER_FLOOR.lerp_inside(uv.to_vec2())),
            uv,
            color: Color32::from_gray(ambient).gamma_multiply(opacity * feather),
        }
    });
    paint_ground(
        painter,
        mesh,
        (hovered == Some(Chamber::Culture)).then_some(|_| 1.),
    );
}

fn paint_ground(painter: &egui::Painter, mut base: Mesh, light_at: Option<impl Fn(Pos2) -> f32>) {
    let glow = light_at.map(|light_at| {
        // Add light using the artwork itself, preserving the cave's texture and deep shadows.
        let mut glow = base.clone();
        for (ground, glow) in base.vertices.iter_mut().zip(&mut glow.vertices) {
            let light = light_at(ground.pos);
            let opacity = f32::from(ground.color.a()) / 255.;
            let shade = egui::lerp(f32::from(HOVER_SHADOW)..=255., light).round() as u8;
            ground.color = Color32::from_gray(shade).gamma_multiply(opacity);
            glow.color = HOVER_GLOW.gamma_multiply(opacity * light);
        }
        glow
    });
    painter.add(egui::Shape::mesh(base));
    if let Some(glow) = glow {
        painter.add(egui::Shape::mesh(glow));
    }
}

fn grid(
    texture: egui::TextureId,
    [cols, rows]: [u32; 2],
    mut vertex: impl FnMut(Pos2) -> Vertex,
) -> Mesh {
    let mut mesh = Mesh::with_texture(texture);
    mesh.vertices.reserve(((cols + 1) * (rows + 1)) as usize);
    mesh.indices.reserve((cols * rows * 6) as usize);
    for y in 0..=rows {
        for x in 0..=cols {
            mesh.vertices
                .push(vertex(pos2(x as f32 / cols as f32, y as f32 / rows as f32)));
            if x < cols && y < rows {
                let a = y * (cols + 1) + x;
                let below = a + cols + 1;
                mesh.add_triangle(a, a + 1, below);
                mesh.add_triangle(below, a + 1, below + 1);
            }
        }
    }
    mesh
}

#[cfg(test)]
pub(super) fn starting_room_center(vp: Rect, chamber: Chamber) -> Pos2 {
    Map::new(vp, 0.).room_center(chamber)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hive::Order;
    use egui::{Event, Modifiers, PointerButton, RawInput};

    #[test]
    fn cave_terrain_reaches_both_edges_of_an_ultrawide_view() {
        let cave = egui::TextureId::User(4);
        let mut ui = Interface::default();
        ui.hive_cave_sides = Some(cave);
        for width in [1778., 2526., 3556.] {
            let vp = Rect::from_min_size(pos2(11., 23.), vec2(width, 1000.));
            let mut output = egui::Context::default().run_ui(
                RawInput {
                    screen_rect: Some(vp),
                    ..Default::default()
                },
                |view| draw(view.ctx(), vp, &mut ui, &Hive::default(), 1),
            );
            output.textures_delta.clear();
            let sides: Vec<_> = output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    egui::Shape::Mesh(mesh) if mesh.texture_id == cave => Some(mesh),
                    _ => None,
                })
                .collect();
            if width < 2100. {
                assert!(sides.is_empty());
                continue;
            }
            assert_eq!(sides.len(), 2);
            for (mesh, x) in sides.into_iter().zip([vp.left(), vp.right()]) {
                for y in [vp.top(), vp.bottom()] {
                    assert!(
                        mesh.vertices
                            .iter()
                            .any(|vertex| { vertex.pos == pos2(x, y) && vertex.color.a() == 255 })
                    );
                }
            }
        }
    }

    #[test]
    fn research_reveals_the_culture_chamber_floor_and_enables_the_chamber() {
        let ctx = egui::Context::default();
        let vp = Rect::from_min_size(Pos2::ZERO, vec2(1300., 800.));
        let culture_chamber_art = egui::TextureId::User(3);
        let mut ui = Interface::default();
        ui.hive_culture_chamber = Some(culture_chamber_art);
        let mut hive = Hive::default();
        let pos = starting_room_center(vp, Chamber::Culture);
        let button = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let mut frame = |time, events, hive: &Hive| {
            ui.hive_animation_time = time as f32;
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(vp),
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |view| draw(view.ctx(), vp, &mut ui, hive, 1),
            );
            output.textures_delta.clear();
            let revealed = output.shapes.iter().any(|shape| {
                matches!(
                    &shape.shape, egui::Shape::Mesh(mesh) if mesh.texture_id == culture_chamber_art
                )
            });
            (revealed, ui.hive_chamber)
        };

        assert_eq!(frame(0., vec![], &hive), (false, None));
        frame(0.1, vec![Event::PointerMoved(pos), button(true)], &hive);
        assert_eq!(frame(0.2, vec![button(false)], &hive), (false, None));

        hive.dawn();
        hive.dawn();
        assert!(hive.apply(Order::Research(Evolution::EggStudies), false, 0.));
        assert!(hive.apply(Order::Research(Evolution::EssenceForaging), false, 0.));
        assert!(hive.apply(Order::Research(Evolution::CultureChamber), false, 0.));
        frame(0.3, vec![], &hive);
        assert_eq!(frame(1.3, vec![], &hive), (true, None));
        frame(1.4, vec![button(true)], &hive);
        assert_eq!(
            frame(1.5, vec![button(false)], &hive),
            (true, Some(Chamber::Culture))
        );
        // Loading a fresh campaign must hide the floor and close the old selection immediately.
        assert_eq!(frame(1.6, vec![], &Hive::default()), (false, None));
    }

    #[test]
    fn nights_and_legacy_nests_advance_the_colony_through_larger_chambers() {
        let hive = Hive::default();
        assert_eq!(Stage::for_colony(1, &hive), Stage::Starter);
        assert_eq!(Stage::for_colony(3, &hive), Stage::Starter);
        assert_eq!(Stage::for_colony(4, &hive), Stage::Growing);
        assert_eq!(Stage::for_colony(6, &hive), Stage::Expanded);
        assert_eq!(Stage::for_colony(9, &hive), Stage::Mature);
        let mut existing = Hive::default();
        for (nests, stage) in (3..).zip(Stage::ALL.into_iter().skip(1)) {
            existing.nests = nests;
            assert_eq!(Stage::for_colony(1, &existing), stage);
            assert_eq!(existing.breeding_capacity(), 10 + (nests - 2) * 3);
        }
        for chamber in Chamber::ALL
            .into_iter()
            .filter(|&chamber| chamber != Chamber::Culture)
        {
            let sizes = Stage::ALL.map(|stage| stage.room_bounds(chamber).area());
            assert!(
                sizes.windows(2).all(|pair| pair[0] < pair[1]),
                "{chamber:?}"
            );
        }
    }

    #[test]
    fn renderer_keeps_rooms_interactive_through_every_colony_stage() {
        let vp = Rect::from_min_size(Pos2::ZERO, vec2(2040., 1275.));
        let ctx = egui::Context::default();
        let hive = Hive::default();
        let textures = HIVE_COLONY_ART.map(|asset| {
            let index = HIVE_COLONY_ART
                .iter()
                .position(|&path| path == asset)
                .unwrap();
            egui::TextureId::User(index as u64 + 10)
        });
        let mut ui = Interface::default();
        ui.chamber_art = textures.map(Some);
        let mut frame = |time, night, events| {
            ui.hive_animation_time = time as f32;
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(vp),
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |view| draw(view.ctx(), vp, &mut ui, &hive, night),
            );
            output.textures_delta.clear();
            output.shapes
        };
        let label_rect = |shapes: &[egui::epaint::ClippedShape]| {
            shapes.iter().find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) if text.galley.text() == Chamber::Hatchery.name() => {
                    assert_eq!(text.galley.job.sections[0].format.font_id.size, 19.5);
                    Some(text.visual_bounding_rect())
                }
                _ => None,
            })
        };
        for (index, night) in [1, 4, 6, 9].into_iter().enumerate() {
            let time = (index * 2) as f64;
            frame(time, night, vec![]);
            // Egui hit-tests the previous frame's widget bounds. Settle the
            // artwork transition before sending the hover event.
            frame(time + 1.3, night, vec![]);
            let map = Map::new(vp, index as f32);
            let outline = map.room_outline(Chamber::Hatchery);
            let target = map.room_center(Chamber::Hatchery);
            let shapes = frame(time + 1.4, night, vec![Event::PointerMoved(target)]);
            assert!(shapes.iter().any(|shape| matches!(
                &shape.shape, egui::Shape::Mesh(mesh) if mesh.texture_id == textures[index]
                    && mesh.vertices.iter().any(|vertex| vertex.color.r() == HOVER_SHADOW)
                    && mesh.vertices.iter().any(|vertex| vertex.color.r() == 255)
            )));
            assert!(shapes.iter().any(|shape| matches!(
                &shape.shape, egui::Shape::Mesh(mesh) if mesh.texture_id == textures[index]
                    && mesh.vertices.iter().any(|vertex| vertex.color == HOVER_GLOW)
                    && mesh.vertices.iter().any(|vertex|
                        vertex.color.r() > 0 && !contains(&outline, vertex.pos))
            )));
            let has_outline = |shapes: &[egui::epaint::ClippedShape]| {
                shapes.iter().any(|shape| matches!(
                    &shape.shape, egui::Shape::Path(path) if path.closed && path.points == outline
                ))
            };
            assert!(!has_outline(&shapes));
            let label = label_rect(&shapes)
                .unwrap_or_else(|| panic!("Missing Hatchery hover on day {night}"));
            let bottom = map.position(map.room_bounds(Chamber::Hatchery).center_bottom());
            assert!(label.center().y < bottom.y);

            let moved = frame(
                time + 1.5,
                night,
                vec![Event::PointerMoved(target + vec2(0., 14.))],
            );
            assert_eq!(label_rect(&moved), Some(label));

            let outside = frame(time + 1.6, night, vec![Event::PointerMoved(map.rect.min)]);
            assert!(label_rect(&outside).is_none());
            assert!(!has_outline(&outside));
            assert!(outside.iter().any(|shape| matches!(
                &shape.shape, egui::Shape::Mesh(mesh) if mesh.texture_id == textures[index]
                    && mesh.vertices.iter().all(|vertex| vertex.color.r() == TERRAIN_LIGHT)
            )));
        }
    }
}

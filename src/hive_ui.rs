use bevy_egui::egui::{self, Align2, Color32, Id, Pos2, Rect, RichText, Vec2, pos2, vec2};

use crate::{
    battle::{Battle, Kind, Phase, orders::PlayerOrder},
    hive::{Approach, Evolution, Hatch, Hive, Order, Side, mutation_power},
    hud::{BUILDING_PANEL_WIDTH, Glyph, inspector_heading, inspector_panel, map_tag},
    interface::{
        ACCENT, INK, Interface, MUTED, action, brood_portrait_uv, cover, scrollbar_cursor,
        window_frame,
    },
    menu::{back_button_metrics, menu_action},
    mobile,
};

mod evolution;

#[derive(Default, PartialEq, Eq)]
pub(crate) enum Front {
    #[default]
    Menu,
    Sides,
    #[cfg(not(target_arch = "wasm32"))]
    Lobby,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum Chamber {
    #[default]
    Workers,
    Hatchery,
    Evolution,
    Tunnels,
    Fermentation,
}

impl Chamber {
    const ALL: [Self; 4] = [
        Self::Workers,
        Self::Hatchery,
        Self::Evolution,
        Self::Tunnels,
    ];

    fn name(self) -> &'static str {
        [
            "Foraging chamber",
            "Hatchery",
            "Evolution chamber",
            "Assault tunnels",
            "Fermentation chamber",
        ][self as usize]
    }

    fn icon(self) -> Glyph {
        match self {
            Self::Workers => Glyph::Biomass,
            Self::Hatchery => Glyph::Nest,
            Self::Evolution => Glyph::Essence,
            Self::Tunnels => Glyph::Crosshair,
            Self::Fermentation => Glyph::Resin,
        }
    }

    // Clockwise outlines in the 1536 × 1024 chamber artwork.
    #[rustfmt::skip]
    fn outline(self) -> &'static [[f32; 2]] {
        match self {
            Self::Workers => &[
                [48., 383.], [62., 313.], [108., 238.], [170., 188.], [245., 140.],
                [322., 137.], [420., 156.], [479., 187.], [510., 235.], [590., 258.],
                [645., 303.], [663., 363.], [719., 404.], [724., 488.], [637., 461.],
                [552., 432.], [450., 436.], [338., 469.], [247., 484.], [164., 471.], [103., 430.],
            ],
            Self::Hatchery => &[
                [800., 471.], [815., 392.], [849., 335.], [906., 280.], [962., 222.],
                [1041., 178.], [1162., 163.], [1279., 182.], [1390., 220.], [1469., 282.],
                [1496., 345.], [1447., 388.], [1388., 412.], [1339., 457.], [1260., 476.],
                [1168., 477.], [1071., 451.], [998., 447.], [909., 466.], [844., 487.],
            ],
            Self::Evolution => &[
                [28., 766.], [57., 695.], [89., 652.], [128., 609.], [155., 565.],
                [229., 533.], [337., 526.], [442., 548.], [538., 568.], [600., 619.],
                [649., 667.], [659., 739.], [633., 813.], [575., 869.], [488., 903.],
                [410., 923.], [329., 912.], [264., 877.], [197., 845.], [121., 846.], [58., 825.],
            ],
            Self::Tunnels => &[
                [806., 694.], [848., 633.], [927., 585.], [989., 549.], [1059., 514.],
                [1160., 509.], [1252., 527.], [1347., 575.], [1443., 585.], [1505., 628.],
                [1521., 690.], [1500., 790.], [1437., 837.], [1371., 837.], [1298., 851.],
                [1200., 883.], [1120., 899.], [1028., 885.], [942., 849.], [872., 796.], [828., 749.],
            ],
            Self::Fermentation => &[],
        }
    }
}

pub(crate) fn side_picker(ctx: &egui::Context, vp: Rect, ui: &mut Interface) -> Option<Side> {
    egui::Area::new(Id::new("pick-faction"))
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .fade_in(false)
        .show(ctx, |view| {
            let card_gap = 12.;
            let width = ((vp.width() - 48.) * 0.5).clamp(1., 305.);
            let (back_size, back_text) = back_button_metrics(vp);
            let (title_size, gap) = if mobile::compact(vp) {
                (26., 10.)
            } else {
                (36., 16.)
            };
            view.set_width(2. * width + card_gap);
            view.vertical_centered(|view| {
                view.spacing_mut().item_spacing = vec2(card_gap, 0.);
                let top = view.next_widget_position().y;
                view.heading(
                    RichText::new("Choose your side")
                        .size(title_size)
                        .strong()
                        .color(INK),
                );
                view.add_space(6.);
                let (rule, _) = view.allocate_exact_size(vec2(48., 2.), egui::Sense::hover());
                view.painter().rect_filled(rule, 1, ACCENT);
                view.add_space(gap);

                let header_height = view.next_widget_position().y - top;
                let card_height =
                    vp.height() - 2. * mobile::INSET - header_height - gap - back_size.y;
                let height = card_height.clamp(1., width * 1.36);
                let selected = view
                    .horizontal(|view| {
                        Side::ALL.into_iter().find(|&side| {
                            let (rect, response) =
                                view.allocate_exact_size(vec2(width, height), egui::Sense::click());
                            response.widget_info(|| {
                                egui::WidgetInfo::labeled(
                                    egui::WidgetType::Button,
                                    true,
                                    side.name(),
                                )
                            });
                            let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
                            let painter = view.painter();
                            painter.rect_filled(rect, 5, Color32::from_rgb(27, 35, 29));
                            cover(painter, rect, ui.side_art[side.index()], 1.);
                            let caption = Rect::from_min_max(
                                Pos2::new(rect.left(), rect.bottom() - 45.),
                                rect.max,
                            );
                            painter.rect_filled(caption, 0, Color32::from_black_alpha(198));
                            painter.text(
                                caption.center(),
                                Align2::CENTER_CENTER,
                                side.name(),
                                egui::FontId::proportional(26.),
                                INK,
                            );
                            painter.rect_stroke(
                                rect,
                                5,
                                egui::Stroke::new(
                                    1.5,
                                    if response.hovered() || response.has_focus() {
                                        ACCENT
                                    } else {
                                        MUTED
                                    },
                                ),
                                egui::StrokeKind::Inside,
                            );
                            response.clicked()
                        })
                    })
                    .inner;
                view.add_space(gap);
                if menu_action(view, "Back", true, false, back_size, back_text) {
                    ui.front = Front::Menu;
                }
                selected
            })
            .inner
        })
        .inner
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn lobby(ctx: &egui::Context, vp: Rect, ui: &mut Interface) -> Option<Side> {
    egui::Area::new(Id::new("lan-lobby"))
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .fade_in(false)
        .show(ctx, |view| {
            window_frame()
                .show(view, |view| {
                    let width = (vp.width() - 60.).clamp(225., 460.);
                    view.set_width(width);
                    view.heading("LAN Lobby");
                    view.separator();
                    if ui.lobby.busy() {
                        if ui.lobby.is_host {
                            view.horizontal(|view| {
                                view.label("Host address");
                                if view
                                    .button(&ui.lobby.address)
                                    .on_hover_text("Copy address")
                                    .clicked()
                                {
                                    view.ctx().copy_text(ui.lobby.address.clone());
                                }
                            });
                        } else {
                            view.label(format!("Host  {}", ui.lobby.address));
                        }
                        view.add_space(8.);
                        egui::Grid::new("lan-players")
                            .num_columns(3)
                            .striped(true)
                            .show(view, |view| {
                                for (host, side, present) in [
                                    (
                                        true,
                                        ui.lobby.host_side,
                                        ui.lobby.is_host || ui.lobby.connected,
                                    ),
                                    (false, ui.lobby.guest_side, ui.lobby.connected),
                                ] {
                                    view.strong(if host { "Host" } else { "Guest" });
                                    view.colored_label(
                                        if present { ACCENT } else { MUTED },
                                        if present { "Connected" } else { "Waiting" },
                                    );
                                    view.label(side.map_or("Choosing side", Side::name));
                                    view.end_row();
                                }
                            });
                        view.add_space(10.);
                        view.strong("Your side");
                        view.horizontal(|view| {
                            let my = if ui.lobby.is_host {
                                ui.lobby.host_side
                            } else {
                                ui.lobby.guest_side
                            };
                            let other = if ui.lobby.is_host {
                                ui.lobby.guest_side
                            } else {
                                ui.lobby.host_side
                            };
                            for side in Side::ALL {
                                if action(
                                    view,
                                    side.name(),
                                    (ui.lobby.is_host || ui.lobby.connected) && other != Some(side),
                                    my == Some(side),
                                    (width - 16.) * 0.5,
                                    40.,
                                    17.,
                                ) {
                                    ui.lobby.select(side);
                                }
                            }
                        });
                        view.add_space(12.);
                        if ui.lobby.is_host
                            && action(
                                view,
                                "Start Game",
                                ui.lobby.can_start(),
                                true,
                                width,
                                43.,
                                19.,
                            )
                        {
                            return ui.lobby.start();
                        }
                    } else {
                        if action(view, "Host Game", true, true, width, 43., 19.)
                            && let Err(error) = ui.lobby.host()
                        {
                            ui.lobby.error = Some(error.to_string());
                        }
                        view.add_space(8.);
                        view.label("Join by host IP address");
                        view.add(
                            egui::TextEdit::singleline(&mut ui.lobby.address)
                                .desired_width(width)
                                .hint_text("192.168.1.10"),
                        );
                        if action(
                            view,
                            "Join Game",
                            !ui.lobby.address.trim().is_empty(),
                            false,
                            width,
                            43.,
                            19.,
                        ) && let Err(error) = ui.lobby.join()
                        {
                            ui.lobby.error = Some(error.to_string());
                        }
                    }
                    if let Some(error) = &ui.lobby.error {
                        view.colored_label(Color32::LIGHT_RED, error);
                    }
                    view.add_space(8.);
                    if action(
                        view,
                        if ui.lobby.busy() {
                            "Leave Lobby"
                        } else {
                            "Back"
                        },
                        true,
                        false,
                        width,
                        39.,
                        17.,
                    ) {
                        if ui.lobby.busy() {
                            ui.lobby = Default::default();
                        } else {
                            ui.front = Front::Menu;
                        }
                    }
                    None
                })
                .inner
        })
        .inner
}

pub(crate) fn play(ctx: &egui::Context, vp: Rect, battle: &mut Battle, ui: &mut Interface) {
    let active = !ui.gameplay_blocked();
    let compact = mobile::compact(vp);
    let chamber_open = battle.phase == Phase::Day && active && ui.hive_chamber.is_some();
    if battle.phase == Phase::Day {
        let fermentation = battle
            .hive
            .as_ref()
            .is_some_and(|hive| hive.researched(Evolution::FermentationChamber));
        chamber_map(ctx, vp, ui, fermentation);
        if active && let Some(chamber) = ui.hive_chamber {
            let response = chamber_panel(ctx, vp, battle, ui, chamber);
            if chamber_open && response.clicked_elsewhere() {
                ui.hive_chamber = None;
            }
        }
    } else if battle.phase == Phase::Night && active {
        if ui.enemy_overview_open {
            crate::hud::draw_brood_overview(ctx, vp, battle, ui);
        } else {
            night_orders(ctx, battle);
            if !ctx.is_pointer_over_egui() {
                crate::hud::draw_enemy_details(ctx, battle, ui);
            }
        }
    }
    if !compact || !chamber_open {
        crate::hud::status::draw(ctx, vp, battle, ui);
    }
    if battle.phase == Phase::Day
        && active
        && (!compact || !chamber_open)
        && crate::hud::night_button(ctx, battle)
        && !chamber_open
    {
        ui.begin_night(battle);
    }
}

fn chamber_map(ctx: &egui::Context, vp: Rect, ui: &mut Interface, fermentation: bool) {
    let painter = ctx.layer_painter(egui::LayerId::background());
    let texture = ui.chamber_art.map(|(texture, _)| texture);
    painter.rect_filled(vp, 0, Color32::from_rgb(20, 23, 21));
    if let Some(texture) = texture {
        painter.image(
            texture,
            vp,
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            Color32::WHITE.gamma_multiply(0.78),
        );
    }
    if ui.gameplay_blocked() {
        return;
    }

    let pointer = ctx.input(|input| input.pointer.hover_pos());
    let selected = ui.hive_chamber;
    egui::Area::new(Id::new("hive-chamber-map"))
        .order(egui::Order::Background)
        .fixed_pos(vp.min)
        .constrain(false)
        .sense(egui::Sense::hover())
        .fade_in(false)
        .show(ctx, |view| {
            view.set_min_size(vp.size());
            for chamber in Chamber::ALL {
                let outline: Vec<_> = chamber
                    .outline()
                    .iter()
                    .map(|&[x, y]| vp.lerp_inside(vec2(x / 1536., y / 1024.)))
                    .collect();
                let bounds = Rect::from_points(&outline);
                let sense = if selected.is_none() {
                    egui::Sense::click()
                } else {
                    egui::Sense::hover()
                };
                let response = view.interact(bounds, view.id().with(chamber), sense);
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::Button, true, chamber.name())
                });
                let inside = |point| chamber_contains(&outline, point);
                let hovered =
                    selected.is_none() && response.hovered() && pointer.is_some_and(inside);
                let clicked =
                    response.clicked() && response.interact_pointer_pos().is_none_or(inside);
                if hovered {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    let label = bounds.center_bottom() - vec2(0., bounds.height() * 0.21);
                    map_tag(&painter, label, chamber.name(), chamber.icon(), 11.);
                }
                if (hovered || clicked || selected == Some(chamber))
                    && let Some(texture) = texture
                {
                    chamber_highlight(&painter, vp, texture, bounds.center(), &outline);
                }
                if clicked {
                    ui.hive_chamber = Some(chamber);
                }
            }
            if fermentation && selected.is_none() {
                let center = vp.lerp_inside(vec2(0.50, 0.515));
                let bounds = Rect::from_center_size(center, vec2(170., 38.));
                let button = egui::Button::new(Chamber::Fermentation.name())
                    .fill(crate::interface::PANEL)
                    .stroke(egui::Stroke::new(1., ACCENT));
                if view
                    .put(bounds, button)
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    ui.hive_chamber = Some(Chamber::Fermentation);
                }
            }
        });
}

fn chamber_contains(outline: &[Pos2], point: Pos2) -> bool {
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

fn chamber_highlight(
    painter: &egui::Painter,
    vp: Rect,
    texture: egui::TextureId,
    center: Pos2,
    outline: &[Pos2],
) {
    let mut mesh = egui::Mesh::with_texture(texture);
    let light = Color32::from_rgb(255, 246, 232);
    let vertex = |pos, color| egui::epaint::Vertex {
        pos,
        uv: ((pos - vp.min) / vp.size()).to_pos2(),
        color,
    };
    mesh.vertices.push(vertex(center, light));
    // Fade back into the idle art at the chamber walls.
    for &point in outline {
        mesh.vertices.push(vertex(center.lerp(point, 0.78), light));
        mesh.vertices.push(vertex(point, Color32::TRANSPARENT));
    }
    for index in 0..outline.len() as u32 {
        let inner = 1 + 2 * index;
        let next = 1 + 2 * ((index + 1) % outline.len() as u32);
        mesh.add_triangle(0, inner, next);
        mesh.add_triangle(inner, inner + 1, next);
        mesh.add_triangle(inner + 1, next + 1, next);
    }
    painter.add(egui::Shape::mesh(mesh));
}

fn chamber_panel(
    ctx: &egui::Context,
    vp: Rect,
    battle: &mut Battle,
    ui: &mut Interface,
    chamber: Chamber,
) -> egui::Response {
    let mut order = None;
    let hive = battle.hive.as_ref().unwrap();
    let response = inspector_panel(
        ctx,
        vp,
        Id::new("hive-chamber-panel"),
        BUILDING_PANEL_WIDTH,
        13,
        |view| {
            if inspector_heading(
                view,
                chamber.name(),
                chamber.icon(),
                ACCENT,
                mobile::compact(vp),
                false,
            ) {
                ui.hive_chamber = None;
            }
            view.spacing_mut().item_spacing = vec2(14., 7.);
            if chamber == Chamber::Evolution {
                order = evolution::draw(view, hive, &ui.evolution_textures);
                return;
            }
            let output = egui::ScrollArea::vertical()
                .id_salt(chamber)
                .max_height(view.available_height().max(0.))
                .auto_shrink([false, false])
                .show(view, |view| {
                    order = match chamber {
                        Chamber::Workers => foraging_controls(view, hive),
                        Chamber::Hatchery => hatchery_controls(view, battle, hive, ui),
                        Chamber::Evolution => unreachable!(),
                        Chamber::Fermentation => fermentation_controls(view, hive, ui),
                        Chamber::Tunnels => {
                            tunnel_controls(view, hive);
                            None
                        }
                    };
                });
            scrollbar_cursor(view, output);
        },
    );
    if let Some(order) = order {
        battle.issue(PlayerOrder::Hive(order));
    }
    response
}

fn foraging_controls(view: &mut egui::Ui, hive: &Hive) -> Option<Order> {
    let mut order = None;
    view.label(format!(
        "{} nests  ·  {} free workers",
        hive.nests,
        hive.free_workers()
    ));
    for (index, (name, income)) in Hive::RESOURCE_NAMES
        .into_iter()
        .zip(hive.income())
        .enumerate()
    {
        view.horizontal_wrapped(|view| {
            view.label(format!("{name}  +{income} at dawn"));
            let mut workers = hive.workers[index];
            let max = workers + hive.free_workers();
            if view
                .add(
                    egui::DragValue::new(&mut workers)
                        .range(0..=max)
                        .prefix("Workers "),
                )
                .changed()
            {
                order = Some(Order::Assign {
                    chamber: index,
                    workers,
                });
            }
        });
    }
    if action(
        view,
        "Grow nest · 22 Resin",
        hive.nests < 7 && hive.resources[1] >= 22,
        false,
        view.available_width().min(342.),
        36.,
        16.,
    ) {
        order = Some(Order::Expand);
    }
    order
}

fn fermentation_controls(view: &mut egui::Ui, hive: &Hive, ui: &Interface) -> Option<Order> {
    let mut order = None;
    view.horizontal_wrapped(|view| {
        if let Some(texture) = ui.evolution_textures[Evolution::FermentationChamber as usize] {
            view.add(
                egui::Image::new(texture)
                    .fit_to_exact_size(vec2(96., 96.))
                    .corner_radius(5),
            );
        }
        view.vertical(|view| {
            view.label("Ferment resin into biomass once per day.");
            let label = if hive.fermented_today {
                "Next batch at dawn".to_owned()
            } else {
                format!(
                    "Convert {} Resin into {} Biomass",
                    Hive::FERMENT_RESIN,
                    Hive::FERMENT_BIOMASS
                )
            };
            let response = view.add_enabled(hive.can_ferment(), egui::Button::new(label));
            if response.clicked() {
                order = Some(Order::Ferment);
            }
            if !hive.fermented_today && hive.resources[1] < Hive::FERMENT_RESIN {
                view.colored_label(MUTED, "Not enough Resin.");
            }
        });
    });
    order
}

fn hatchery_controls(
    view: &mut egui::Ui,
    battle: &Battle,
    hive: &Hive,
    ui: &mut Interface,
) -> Option<Order> {
    let mut order = None;
    let (wave, biomass) = hive.forecast();
    let planned = hive.planned_brood();
    let hatching: usize = wave.iter().map(|hatch| hatch.kind.hatch_count()).sum();
    view.strong(format!("Night {}  ·  {hatching} hatching", battle.night));
    view.label(format!(
        "{planned} / {} daily brood slots  ·  {biomass} Biomass at dusk",
        hive.capacity()
    ));
    view.small("Set daily hatches and their approaches. Groups use one slot and emerge together.");
    if wave.len() < planned {
        view.colored_label(
            Color32::LIGHT_RED,
            format!(
                "Biomass shortfall  ·  {} fewer hatches tonight",
                planned - wave.len()
            ),
        );
    }
    approach_options(view, &mut ui.hive_approach);
    let approach = ui.hive_approach;
    let button_size = if mobile::compact(view.ctx().content_rect()) {
        Vec2::splat(mobile::TAP_HEIGHT)
    } else {
        vec2(28., 26.)
    };
    let adaptations = hive.adaptations();
    let mut roster = Kind::HIVE;
    roster.sort_by_key(|kind| kind.difficulty_level());
    for kind in roster {
        let index = kind.brood_index().unwrap();
        let brood = kind.brood().unwrap();
        let level = hive.mutation_level(kind);
        let daily = hive.planned_kind(kind);
        let per_hatch = kind.hatch_count();
        let tonight = wave.iter().filter(|hatch| hatch.kind == kind).count() * per_hatch;
        let assigned = hive.planned_at(kind, approach);
        view.separator();
        view.push_id(index, |view| {
            view.horizontal_top(|view| {
                if let Some(texture) = ui.brood_texture {
                    view.add(
                        egui::Image::new((texture, vec2(54., 54.))).uv(brood_portrait_uv(index)),
                    );
                }
                view.vertical(|view| {
                    view.strong(format!("{}  ·  Level {level}", brood.name));
                    view.small(brood.ability.name());
                    if per_hatch > 1 {
                        view.small(format!("{per_hatch} per hatch"));
                    }
                    if let Some(project) = hive.unlock_requirement(kind) {
                        view.colored_label(MUTED, format!("Requires {}", project.spec().name));
                        return;
                    }
                    let boss = kind == Kind::CrownTarantula;
                    let health = battle.enemy_max_health(kind, boss) * adaptations.health();
                    let damage = kind.spec().damage
                        * battle.enemy_attack_power()
                        * adaptations.damage()
                        * if boss { 1.55 } else { 1. };
                    let current = mutation_power(level);
                    view.small(format!(
                        "{:.1} HP  ·  {:.1} damage per hit  ·  {:.1} m/s",
                        health * current,
                        damage * current,
                        crate::battle::world_to_meters(brood.speed * adaptations.speed()),
                    ));
                    view.small(format!(
                        "{daily} daily hatches  ·  {tonight} tonight  ·  {} Biomass per hatch",
                        brood.cost
                    ));
                    view.horizontal_wrapped(|view| {
                        let hatch = Hatch { kind, approach };
                        let direction = Approach::NAMES[approach as usize];
                        if view
                            .add_enabled(assigned > 0, egui::Button::new("−").min_size(button_size))
                            .on_hover_text(format!(
                                "Remove a hatch of {} via {direction} each day",
                                brood.name
                            ))
                            .clicked()
                        {
                            order = Some(Order::RemoveBrood(hatch));
                        }
                        view.label(format!("{direction}  {assigned}"));
                        if view
                            .add_enabled(
                                hive.can_add_brood(kind),
                                egui::Button::new("+").min_size(button_size),
                            )
                            .on_hover_text(format!(
                                "Add a hatch of {} via {direction} each day",
                                brood.name
                            ))
                            .clicked()
                        {
                            order = Some(Order::AddBrood(hatch));
                        }
                        if level < 5 {
                            let next = mutation_power(level + 1);
                            let label = format!(
                                "Upgrade to {} · {} Essence",
                                level + 1,
                                hive.mutation_price(kind)
                            );
                            if view
                                .add_enabled(
                                    hive.can_evolve(kind),
                                    egui::Button::new(label).min_size(button_size),
                                )
                                .on_hover_text(format!(
                                    "Health {:.1} → {:.1}  ·  Damage per hit {:.1} → {:.1}",
                                    health * current,
                                    health * next,
                                    damage * current,
                                    damage * next
                                ))
                                .clicked()
                            {
                                order = Some(Order::Evolve(kind));
                            }
                        }
                    });
                });
            });
        });
    }
    order
}

fn tunnel_controls(view: &mut egui::Ui, hive: &Hive) {
    let (wave, _) = hive.forecast();
    if wave.is_empty() {
        view.colored_label(
            MUTED,
            "No brood will emerge tonight. Set daily assignments in the Hatchery.",
        );
    }
    for approach in Approach::ALL {
        let mut brood = Kind::HIVE
            .into_iter()
            .filter_map(|kind| {
                let count = wave
                    .iter()
                    .filter(|hatch| hatch.kind == kind && hatch.approach == approach)
                    .count()
                    * kind.hatch_count();
                (count > 0).then(|| format!("{count} × {}", kind.spec().name))
            })
            .peekable();
        if brood.peek().is_some() {
            view.strong(Approach::NAMES[approach as usize]);
            view.label(brood.collect::<Vec<_>>().join("  ·  "));
        }
    }
    view.separator();
    view.small(
        "At night, redirect the next hatch, call it in early, or rally the swarm for five seconds.",
    );
}

fn approach_options(view: &mut egui::Ui, approach: &mut Approach) {
    view.horizontal_wrapped(|view| {
        view.label("Assign approach");
        for side in Approach::ALL {
            view.selectable_value(approach, side, Approach::NAMES[side as usize]);
        }
    });
}

fn night_orders(ctx: &egui::Context, battle: &mut Battle) {
    let hive = battle.hive.as_ref().unwrap();
    let mut order = None;
    egui::Area::new(Id::new("hive-night-orders"))
        .anchor(
            Align2::RIGHT_TOP,
            [-crate::controls::HUD_INSET, crate::hud::RIGHT_HUD_TOP],
        )
        .order(egui::Order::Foreground)
        .fade_in(false)
        .show(ctx, |view| {
            window_frame().inner_margin(9).show(view, |view| {
                view.set_width(184.);
                view.label(
                    RichText::new(format!("Hive orders  ·  {} left", hive.charges))
                        .size(14.)
                        .strong()
                        .color(INK),
                );
                view.separator();
                let count = |hatch: &Hatch| hatch.kind.hatch_count();
                let emerged: usize = hive.wave.iter().take(hive.spawned).map(count).sum();
                let total: usize = hive.wave.iter().map(count).sum();
                view.label(format!("{emerged} / {total} emerged"));
                let next_brood = hive.wave.get(hive.spawned);
                if let Some(hatch) = next_brood {
                    view.label(
                        RichText::new(format!(
                            "Next  {} × {}  ·  {}  ·  {:.0}s",
                            hatch.kind.hatch_count(),
                            hatch.kind.spec().name,
                            Approach::NAMES[hatch.approach as usize],
                            (hive.next_hatch - battle.time).max(0.).ceil()
                        ))
                        .color(MUTED),
                    );
                    view.horizontal_wrapped(|view| {
                        for side in Approach::ALL {
                            if view
                                .add_enabled(
                                    hive.charges > 0 && side != hatch.approach,
                                    egui::Button::new(Approach::NAMES[side as usize]),
                                )
                                .on_hover_text("Redirect the next brood")
                                .clicked()
                            {
                                order = Some(Order::Redirect(side));
                            }
                        }
                    });
                }
                view.horizontal(|view| {
                    if action(
                        view,
                        "Surge",
                        hive.charges > 0 && next_brood.is_some() && hive.next_hatch > battle.time,
                        false,
                        84.,
                        29.,
                        14.,
                    ) {
                        order = Some(Order::Surge);
                    }
                    if action(
                        view,
                        "Rally",
                        hive.charges > 0 && hive.rally_until <= battle.time,
                        false,
                        84.,
                        29.,
                        14.,
                    ) {
                        order = Some(Order::Rally);
                    }
                });
            });
        });
    if let Some(order) = order {
        battle.issue(PlayerOrder::Hive(order));
    }
}

pub(crate) fn result(ctx: &egui::Context, battle: &Battle, winner: Side) -> bool {
    egui::Area::new(Id::new("siege-result"))
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .order(egui::Order::Foreground)
        .fade_in(false)
        .show(ctx, |view| {
            window_frame()
                .show(view, |view| {
                    view.set_min_width(245.);
                    view.vertical_centered(|view| {
                        view.label(
                            RichText::new(if winner == battle.local_side {
                                "You won"
                            } else {
                                "You lost"
                            })
                            .size(34.)
                            .strong()
                            .color(INK),
                        );
                        let kills = if battle.local_side == Side::Hive {
                            battle.hive.as_ref().unwrap().soldier_kills
                        } else {
                            battle.kills
                        };
                        view.label(format!("Enemies killed  {kills}"));
                        view.label(format!(
                            "{}  {}",
                            if winner == Side::Outpost {
                                "Nights survived"
                            } else {
                                "Final night"
                            },
                            battle.night
                        ));
                        view.add_space(8.);
                        action(view, "Main Menu", true, true, 200., 40., 17.)
                    })
                    .inner
                })
                .inner
        })
        .inner
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Modifiers, PointerButton, RawInput};

    #[test]
    fn evolution_card_researches_a_project_at_desktop_and_phone_sizes() {
        for size in [vec2(1325., 808.), vec2(390., 740.)] {
            let ctx = egui::Context::default();
            let vp = Rect::from_min_size(Pos2::ZERO, size);
            let mut battle = Battle::siege(Side::Hive);
            let mut ui = Interface::default();
            ui.hive_chamber = Some(Chamber::Evolution);
            let project = Evolution::SpringTendons;
            let art = egui::TextureId::User(50);
            ui.evolution_textures[project as usize] =
                Some(egui::load::SizedTexture::new(art, [320., 320.]));

            let mut frame = |events| {
                let mut output = ctx.run_ui(
                    RawInput {
                        screen_rect: Some(vp),
                        events,
                        ..Default::default()
                    },
                    |view| play(view.ctx(), vp, &mut battle, &mut ui),
                );
                output.textures_delta.clear();
                let hive = battle.hive.as_ref().unwrap();
                (output, hive.researched(project), hive.resources)
            };
            let position = |output: &egui::FullOutput, label: &str| {
                output
                    .shapes
                    .iter()
                    .find_map(|clipped| match &clipped.shape {
                        egui::Shape::Text(text) if text.galley.text() == label => {
                            let rect = text.visual_bounding_rect();
                            clipped.clip_rect.contains_rect(rect).then_some(rect.center())
                        }
                        _ => None,
                    })
                    .unwrap_or_else(|| panic!("{label} is clipped at {size:?}"))
            };
            let button = |pos, pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            frame(vec![]);
            let (output, _, _) = frame(vec![]);
            let tab = position(&output, "Mutations");
            frame(vec![Event::PointerMoved(tab), button(tab, true)]);
            frame(vec![button(tab, false)]);
            let (output, researched, balances) = frame(vec![]);
            assert!(!researched);
            assert!(output.shapes.iter().any(|clipped| matches!(
                &clipped.shape, egui::Shape::Rect(rect) if rect.fill_texture_id() == art
            )), "Missing card artwork at {size:?}");
            let card = position(&output, project.spec().name);
            for attempt in 0..2 {
                frame(vec![Event::PointerMoved(card), button(card, true)]);
                let (_, researched, remaining) = frame(vec![button(card, false)]);
                assert!(researched, "attempt {attempt} at {size:?}");
                assert_eq!(
                    remaining,
                    [balances[0], balances[1] - project.spec().resin, balances[2] - project.spec().essence],
                );
            }
        }
    }

    #[test]
    fn hatchery_controls_update_the_night_forecast_and_monster_level() {
        for size in [vec2(1000., 800.), vec2(390., 740.)] {
            let ctx = egui::Context::default();
            let vp = Rect::from_min_size(Pos2::ZERO, size);
            let mut battle = Battle::siege(Side::Hive);
            let mut ui = Interface::default();
            ui.hive_chamber = Some(Chamber::Hatchery);
            let mut frame = |events| {
                let mut output = ctx.run_ui(
                    RawInput {
                        screen_rect: Some(vp),
                        events,
                        ..Default::default()
                    },
                    |view| {
                        chamber_panel(view.ctx(), vp, &mut battle, &mut ui, Chamber::Hatchery);
                    },
                );
                output.textures_delta.clear();
                let hive = battle.hive.as_ref().unwrap();
                (
                    output,
                    hive.planned_brood(),
                    hive.mutation_level(Kind::WoodAnt),
                )
            };
            let position = |output: &egui::FullOutput, label: &str| {
                output
                    .shapes
                    .iter()
                    .find_map(|clipped| match &clipped.shape {
                        egui::Shape::Text(text) if text.galley.text() == label => {
                            let rect = text.visual_bounding_rect();
                            clipped
                                .clip_rect
                                .intersect(vp)
                                .contains_rect(rect)
                                .then_some(rect.center())
                        }
                        _ => None,
                    })
                    .unwrap_or_else(|| panic!("{label} is clipped at {size:?}"))
            };
            let click = |pos, pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };

            frame(vec![]);
            let (output, _, _) = frame(vec![]);
            position(&output, "Night 1  ·  0 hatching");
            let plus = position(&output, "+");
            frame(vec![Event::PointerMoved(plus), click(plus, true)]);
            assert_eq!(frame(vec![click(plus, false)]).1, 1);
            let (output, _, _) = frame(vec![]);
            position(&output, "Night 1  ·  1 hatching");
            let upgrade = position(&output, "Upgrade to 2 · 5 Essence");
            frame(vec![Event::PointerMoved(upgrade), click(upgrade, true)]);
            assert_eq!(frame(vec![click(upgrade, false)]).2, 2);
        }
    }

    #[test]
    fn chambers_highlight_and_open_building_sized_panels_that_dismiss_on_outside_click() {
        for size in [vec2(1325., 808.), vec2(390., 740.)] {
            let ctx = egui::Context::default();
            let vp = Rect::from_min_size(Pos2::ZERO, size);
            let texture = egui::TextureId::User(1);
            let mut interface = Interface::default();
            interface.chamber_art = Some((texture, bevy::math::vec2(1536., 1024.)));
            let mut battle = Battle::siege(Side::Hive);
            let panel_id = Id::new("hive-chamber-panel");

            let mut frame = |events| {
                let mut output = ctx.run_ui(
                    RawInput {
                        screen_rect: Some(vp),
                        events,
                        ..Default::default()
                    },
                    |view| play(view.ctx(), vp, &mut battle, &mut interface),
                );
                output.textures_delta.clear();
                let names: Vec<_> = output
                    .shapes
                    .iter()
                    .filter_map(|clipped| match &clipped.shape {
                        egui::Shape::Text(text)
                            if Chamber::ALL
                                .iter()
                                .any(|chamber| text.galley.text() == chamber.name())
                                && text.galley.job.sections[0].format.font_id.size == 11. =>
                        {
                            Some(text.galley.text().to_owned())
                        }
                        _ => None,
                    })
                    .collect();
                let highlights = output
                    .shapes
                    .iter()
                    .filter(|clipped| {
                        matches!(&clipped.shape, egui::Shape::Mesh(mesh)
                            if mesh.texture_id == texture && mesh.vertices.len() > 4)
                    })
                    .count();
                (names, highlights, interface.hive_chamber)
            };

            frame(vec![]);
            assert_eq!(frame(vec![]), (vec![], 0, None));

            let click = |pos, pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            for (chamber, point) in Chamber::ALL.into_iter().zip([
                vec2(0.17, 0.26),
                vec2(0.81, 0.28),
                vec2(0.22, 0.77),
                vec2(0.77, 0.76),
            ]) {
                let pos = vp.lerp_inside(point);
                assert_eq!(
                    frame(vec![Event::PointerMoved(pos)]),
                    (vec![chamber.name().to_owned()], 1, None)
                );
                frame(vec![click(pos, true)]);
                assert_eq!(frame(vec![click(pos, false)]).2, Some(chamber));
                frame(vec![]);
                let panel = ctx.memory(|memory| memory.area_rect(panel_id)).unwrap();
                let expected = if mobile::compact(vp) {
                    size - vec2(24., 32.)
                } else {
                    vec2(BUILDING_PANEL_WIDTH, 600.)
                };
                assert!(
                    (panel.size() - expected).abs().max_elem() <= 2.,
                    "{panel:?}"
                );
                let inside = panel.right_bottom() - vec2(40., 25.);
                frame(vec![Event::PointerMoved(inside), click(inside, true)]);
                assert_eq!(frame(vec![click(inside, false)]).2, Some(chamber));

                let outside = vp.lerp_inside(vec2(0.01, 0.14));
                assert_eq!(
                    frame(vec![Event::PointerMoved(outside), click(outside, true)]),
                    (vec![], 1, Some(chamber))
                );
                assert_eq!(frame(vec![click(outside, false)]).2, None);
                frame(vec![]);
            }
        }
    }

    #[test]
    fn side_picker_keeps_heading_cards_and_back_in_view() {
        for (width, height) in [(862., 617.), (390., 740.), (300., 280.)] {
            let ctx = egui::Context::default();
            let vp = Rect::from_min_size(Pos2::ZERO, vec2(width, height));
            let mut interface = Interface::default();
            interface.front = Front::Sides;
            let mut frame = |events| {
                let mut output = ctx.run_ui(
                    RawInput {
                        screen_rect: Some(vp),
                        events,
                        ..Default::default()
                    },
                    |view| assert!(side_picker(view.ctx(), vp, &mut interface).is_none()),
                );
                output.textures_delta.clear();
                (output, interface.front == Front::Menu)
            };

            frame(vec![]);
            let (output, _) = frame(vec![]);
            let label_rect = |label| {
                output
                    .shapes
                    .iter()
                    .find_map(|clipped| match &clipped.shape {
                        egui::Shape::Text(text) if text.galley.text() == label => {
                            let rect = text.visual_bounding_rect();
                            clipped
                                .clip_rect
                                .intersect(vp)
                                .contains_rect(rect)
                                .then_some(rect)
                        }
                        _ => None,
                    })
                    .unwrap_or_else(|| panic!("{label} is clipped at {width} x {height}"))
            };
            for label in ["Choose your side", "Outpost", "Hive"] {
                label_rect(label);
            }
            let pos = label_rect("Back").center();
            assert!((pos.x - vp.center().x).abs() < 2.);
            let click = |pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            frame(vec![Event::PointerMoved(pos), click(true)]);
            assert!(frame(vec![click(false)]).1);
        }
    }
}

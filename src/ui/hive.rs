use bevy_egui::egui::{self, Align2, Color32, Id, Pos2, Rect, RichText, Vec2, vec2};

use crate::{
    combat::{Battle, Kind, Phase, orders::PlayerOrder},
    hive::{Approach, AssaultPhase, BarrierTactic, Evolution, Hive, Order, Side, WorkerRole},
    ui::{
        day::{FULL_PORTRAIT, WorkforceRows},
        hud::{
            BATTLE_BUTTON_SPACING, BUILDING_PANEL_WIDTH, Glyph, battle_command_button,
            battle_tooltip, day_panel_transform, dismiss_overview_on_outside_click, glyph_widget,
            inspector_bounds, inspector_heading, inspector_panel, report, status, weapons,
        },
        interface::{ACCENT, INK, Interface, MUTED, cover, scrollbar_cursor},
        menu::{back_button_metrics, menu_action},
        mobile,
    },
};

use super::hive_evolution;

mod assault;
mod colony;
mod culture_chamber;
mod hatchery;
mod scavenging;

const ACTION_TEXT_SIZE: f32 = 14.;
const NIGHT_SECTION_TITLE_SIZE: f32 = 16.;
const NIGHT_SEPARATOR_SPACING: f32 = 12.;
const NIGHT_WAVE_TEXT_SIZE: f32 = 16.;

fn brood_by_level() -> impl Iterator<Item = Kind> {
    let mut roster = Kind::HIVE;
    roster.sort_by_key(|kind| kind.difficulty_level());
    roster.into_iter()
}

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
    Scavenger,
    Hatchery,
    Evolution,
    Tunnels,
    Culture,
    Queen,
}

impl Chamber {
    const ALL: [Self; 6] = [
        Self::Scavenger,
        Self::Hatchery,
        Self::Evolution,
        Self::Tunnels,
        Self::Culture,
        Self::Queen,
    ];

    fn name(self) -> &'static str {
        [
            "Scavenger tunnels",
            "Hatchery",
            "Evolution chamber",
            "Assault tunnels",
            "Culture chamber",
            "Queen’s chamber",
        ][self as usize]
    }

    fn icon(self) -> Glyph {
        match self {
            Self::Scavenger => Glyph::Ant,
            Self::Hatchery => Glyph::BreedingCapacity,
            Self::Evolution => Glyph::Essence,
            Self::Tunnels => Glyph::Crosshair,
            Self::Culture => Glyph::CultureChamber,
            Self::Queen => Glyph::Nest,
        }
    }
}

fn side_card(
    view: &mut egui::Ui,
    side: Side,
    art: Option<(egui::TextureId, bevy::prelude::Vec2)>,
    size: Vec2,
    enabled: bool,
    selected: bool,
) -> egui::Response {
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, response) = view.allocate_exact_size(size, sense);
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, side.name()));
    let response = if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    };
    let painter = view.painter();
    painter.rect_filled(rect, 5, Color32::from_rgb(27, 35, 29));
    cover(painter, rect, art, if enabled { 1. } else { 0.35 });
    let caption_height = 45_f32.min(size.y * 0.45);
    let caption = Rect::from_min_max(
        Pos2::new(rect.left(), rect.bottom() - caption_height),
        rect.max,
    );
    painter.rect_filled(caption, 0, Color32::from_black_alpha(198));
    painter.text(
        caption.center(),
        Align2::CENTER_CENTER,
        side.name(),
        egui::FontId::proportional(26_f32.min(caption_height * 0.65)),
        if enabled { INK } else { MUTED },
    );
    painter.rect_stroke(
        rect,
        5,
        egui::Stroke::new(
            if selected { 3. } else { 1.5 },
            if selected || (enabled && (response.hovered() || response.has_focus())) {
                ACCENT
            } else {
                MUTED
            },
        ),
        egui::StrokeKind::Inside,
    );
    response
}

pub(crate) fn side_picker(
    ctx: &egui::Context,
    vp: Rect,
    ui: &mut Interface,
) -> (Option<Side>, Option<Side>) {
    if ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
        ui.front = Front::Menu;
        ui.hovered_side = None;
        return (None, None);
    }
    let pointer = ctx.input(|input| {
        if input.any_touches() {
            None
        } else {
            input.pointer.hover_pos()
        }
    });
    let mut hovered = None;
    let selected = egui::Area::new(Id::new("pick-faction"))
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
                            let response = side_card(
                                view,
                                side,
                                ui.side_art[side.index()],
                                vec2(width, height),
                                true,
                                false,
                            );
                            if response.hovered()
                                && pointer.is_some_and(|pos| response.rect.contains(pos))
                            {
                                hovered = Some(side);
                            }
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
        .inner;
    let previous = std::mem::replace(&mut ui.hovered_side, hovered);
    let entered = hovered.filter(|side| Some(*side) != previous);
    (selected, entered)
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn open_lobby(ui: &mut Interface) {
    ui.lobby = crate::platform::lan::Lobby::menu();
    ui.front = Front::Lobby;
}

#[cfg(not(target_arch = "wasm32"))]
fn back_from_lobby(ctx: &egui::Context, ui: &mut Interface) {
    ctx.data_mut(|data| data.remove::<f64>(Id::new("lan-waiting-dots")));
    if ui.lobby.busy() && (ui.lobby.is_host || ui.lobby.connected) && !ui.lobby.resuming() {
        open_lobby(ui);
    } else {
        ui.lobby = Default::default();
        ui.front = Front::Menu;
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn update_lobby_address(ctx: &egui::Context, lobby: &mut crate::platform::lan::Lobby) {
    use egui::{Event, Key};

    let original = lobby.address.clone();
    ctx.input_mut(|input| {
        let mut replace = false;
        input.events.retain(|event| {
            match event {
                Event::Text(text) | Event::Paste(text) => {
                    let text = text.trim();
                    if !text.is_empty()
                        && text
                            .chars()
                            .all(|c| c.is_ascii_hexdigit() || matches!(c, '.' | ':' | '[' | ']'))
                    {
                        if replace || matches!(event, Event::Paste(_)) {
                            lobby.address.clear();
                        }
                        lobby.address.push_str(text);
                    }
                    replace = false;
                }
                Event::Key {
                    key: Key::Backspace,
                    pressed: true,
                    ..
                } => {
                    lobby.address.pop();
                }
                Event::Key {
                    key: Key::A,
                    pressed: true,
                    modifiers,
                    ..
                } if modifiers.command => {
                    lobby.address.clear();
                }
                Event::Key {
                    key: Key::V,
                    pressed: true,
                    modifiers,
                    ..
                } if modifiers.command => {
                    replace = true;
                }
                _ => return true,
            }
            false
        });
    });
    if lobby.address != original {
        lobby.error = None;
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn lobby(ctx: &egui::Context, vp: Rect, ui: &mut Interface) -> Option<Side> {
    use crate::ui::menu::{navigation_gap, navigation_metrics};

    if ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
        back_from_lobby(ctx, ui);
        return None;
    }
    if ui.lobby.busy() && (ui.lobby.is_host || ui.lobby.connected) {
        return active_lobby(ctx, vp, ui);
    }
    if ui.lobby.busy() {
        let short = vp.height() < 430.;
        let margin = if short { mobile::INSET } else { 32. };
        let status_size = if short {
            20.
        } else if mobile::compact(vp) {
            26.
        } else {
            32.
        };
        egui::Area::new(Id::new("lan-connecting-status"))
            .anchor(Align2::RIGHT_TOP, vec2(-margin, margin))
            .fade_in(false)
            .show(ctx, |view| {
                view.set_max_width(vp.width() - 2. * margin);
                view.label(waiting_status(ctx, "Connecting to host", status_size));
            });
    } else {
        ctx.data_mut(|data| data.remove::<f64>(Id::new("lan-waiting-dots")));
        update_lobby_address(ctx, &mut ui.lobby);
    }
    let (size, text) = navigation_metrics(vp);
    let gap = navigation_gap(vp);
    egui::Area::new(Id::new("lan-lobby"))
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .fade_in(false)
        .show(ctx, |view| {
            view.set_width(size.x);
            view.set_max_height(vp.height() - 2. * mobile::INSET);
            egui::ScrollArea::vertical()
                .max_height(vp.height() - 2. * mobile::INSET)
                .show(view, |view| {
                    view.vertical_centered(|view| {
                        view.spacing_mut().item_spacing = vec2(gap, gap);
                        let lobby = &mut ui.lobby;
                        view.label(RichText::new(format!("IP: {}", lobby.address)).size(text + 9.))
                            .on_hover_text("Type the host IP address. Press Ctrl+A to clear it.");
                        if menu_action(view, "Host Game", lobby.can_host(), false, size, text)
                            && let Err(error) = lobby.host()
                        {
                            lobby.error = Some(error.to_string());
                        }
                        if menu_action(view, "Join Game", lobby.can_join(), false, size, text)
                            && let Err(error) = lobby.join()
                        {
                            lobby.report_join_failure(error);
                        }
                        if let Some(error) = &lobby.error {
                            view.colored_label(Color32::LIGHT_RED, error);
                        }
                        if menu_action(view, "Back", true, false, size, text) {
                            back_from_lobby(ctx, ui);
                        }
                    });
                });
        });
    None
}

#[cfg(not(target_arch = "wasm32"))]
fn waiting_status(ctx: &egui::Context, status: &str, size: f32) -> egui::text::LayoutJob {
    let time = ctx.input(|input| input.time);
    let start = ctx
        .data_mut(|data| *data.get_temp_mut_or_insert_with(Id::new("lan-waiting-dots"), || time));
    let elapsed = (time - start).max(0.);
    let interval = 0.45;
    let step = (elapsed / interval).floor();
    let count = step as usize % 3 + 1;
    ctx.request_repaint_after(std::time::Duration::from_secs_f64(
        ((step + 1.) * interval - elapsed).max(0.01),
    ));
    let format = egui::TextFormat {
        font_id: egui::FontId::proportional(size),
        color: INK,
        ..Default::default()
    };
    let mut job = egui::text::LayoutJob::default();
    job.append(status, 0., format.clone());
    job.append(&"..."[..count], 0., format.clone());
    // Reserve room for all three dots so the text does not shift as they animate.
    job.append(
        &"..."[count..],
        0.,
        egui::TextFormat {
            color: Color32::TRANSPARENT,
            ..format
        },
    );
    job
}

#[cfg(not(target_arch = "wasm32"))]
fn active_lobby(ctx: &egui::Context, vp: Rect, ui: &mut Interface) -> Option<Side> {
    let (size, text) = back_button_metrics(vp);
    let short = vp.height() < 430.;
    let margin = if short { mobile::INSET } else { 32. };
    let gap = if short { 6. } else { 20. };
    let width = vp.width() - 2. * margin;
    let lobby = &mut ui.lobby;
    let status_size = if short {
        20.
    } else if mobile::compact(vp) {
        26.
    } else {
        32.
    };
    let draw_address = |view: &mut egui::Ui| {
        let address =
            RichText::new(format!("IP: {}", lobby.address)).size(if short { 24. } else { 28. });
        if lobby.is_host {
            if view
                .add(egui::Label::new(address).sense(egui::Sense::click()))
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text("Copy host IP address")
                .clicked()
            {
                view.ctx().copy_text(lobby.address.clone());
            }
        } else {
            view.label(address);
        }
    };
    let draw_status = |view: &mut egui::Ui| {
        if lobby.connected {
            ctx.data_mut(|data| data.remove::<f64>(Id::new("lan-waiting-dots")));
            view.label(
                RichText::new("Opponent connected")
                    .size(status_size)
                    .strong()
                    .color(INK),
            );
        } else {
            view.label(waiting_status(
                ctx,
                "Waiting for opponent to connect",
                status_size,
            ));
        }
    };
    let header = if vp.width() >= 900. && !short {
        let address = egui::Area::new(Id::new("lan-lobby-address"))
            .anchor(Align2::LEFT_TOP, vec2(margin, margin))
            .fade_in(false)
            .show(ctx, |view| {
                view.set_max_width(width * 0.4 - gap);
                draw_address(view);
            });
        let status = egui::Area::new(Id::new("lan-lobby-status"))
            .anchor(Align2::RIGHT_TOP, vec2(-margin, margin))
            .fade_in(false)
            .show(ctx, |view| {
                view.set_max_width(width * 0.6);
                draw_status(view);
            });
        address.response.rect.union(status.response.rect)
    } else {
        egui::Area::new(Id::new("lan-lobby-header"))
            .anchor(Align2::CENTER_TOP, vec2(0., margin))
            .fade_in(false)
            .show(ctx, |view| {
                view.set_width(width.min(620.));
                view.vertical_centered(|view| {
                    view.spacing_mut().item_spacing.y = if short { 4. } else { 10. };
                    draw_address(view);
                    draw_status(view);
                });
            })
            .response
            .rect
    };

    let card_gap = 12.;
    let card_width = ((vp.width() - 48.) * 0.5)
        .min((width - card_gap) * 0.5)
        .clamp(1., 305.);
    let cards_width = 2. * card_width + card_gap;
    let button_width = if lobby.is_host {
        size.x.min((width - card_gap) * 0.5)
    } else {
        size.x
    };
    let button_size = vec2(button_width, size.y);
    let controls_width = if lobby.is_host {
        2. * button_width + card_gap
    } else {
        button_width
    };
    let show_cards = lobby.is_host || lobby.connected;
    let body_width = if show_cards {
        cards_width.max(controls_width)
    } else {
        controls_width
    };
    let top = header.bottom() + gap;
    let bottom = vp.bottom() - margin;
    let section_gap = if short { 5. } else { 16. };
    let title_size = if short {
        22.
    } else if mobile::compact(vp) {
        26.
    } else {
        36.
    };
    let (back, start) = egui::Area::new(Id::new("lan-lobby-factions"))
        .pivot(Align2::CENTER_CENTER)
        .fixed_pos(egui::pos2(vp.center().x, (top + bottom) * 0.5))
        .fade_in(false)
        .show(ctx, |view| {
            view.set_width(body_width);
            view.vertical_centered(|view| {
                view.spacing_mut().item_spacing = vec2(card_gap, 0.);
                if show_cards {
                    let (my, other) = if lobby.is_host {
                        (lobby.host_side, lobby.guest_side)
                    } else {
                        (lobby.guest_side, lobby.host_side)
                    };
                    let heading_top = view.next_widget_position().y;
                    view.heading(
                        RichText::new("Choose your side")
                            .size(title_size)
                            .strong()
                            .color(INK),
                    );
                    if !short {
                        view.add_space(6.);
                        let (rule, _) =
                            view.allocate_exact_size(vec2(48., 2.), egui::Sense::hover());
                        view.painter().rect_filled(rule, 1, ACCENT);
                    }
                    view.add_space(section_gap);
                    let heading_height = view.next_widget_position().y - heading_top;
                    let footer_height =
                        button_size.y + section_gap + if lobby.error.is_some() { 36. } else { 0. };
                    let card_height = (bottom - top - heading_height - footer_height)
                        .clamp(36., card_width * 1.36);
                    view.horizontal(|view| {
                        view.add_space((body_width - cards_width) * 0.5);
                        for side in Side::ALL {
                            if side_card(
                                view,
                                side,
                                ui.side_art[side.index()],
                                vec2(card_width, card_height),
                                other != Some(side),
                                my == Some(side),
                            )
                            .clicked()
                            {
                                lobby.select(side);
                            }
                        }
                    });
                    view.add_space(section_gap);
                }
                if let Some(error) = &lobby.error {
                    view.colored_label(Color32::LIGHT_RED, error);
                    view.add_space(section_gap);
                }
                view.horizontal(|view| {
                    view.add_space((body_width - controls_width) * 0.5);
                    let back = menu_action(view, "Back", true, false, button_size, text);
                    let start = lobby.is_host
                        && menu_action(
                            view,
                            if lobby.resuming() {
                                "Continue Game"
                            } else {
                                "Start Game"
                            },
                            lobby.can_start(),
                            false,
                            button_size,
                            text,
                        );
                    (back, start)
                })
                .inner
            })
            .inner
        })
        .inner;
    if back {
        back_from_lobby(ctx, ui);
    } else if start {
        return lobby.start();
    }
    None
}

pub(crate) fn play(ctx: &egui::Context, vp: Rect, battle: &mut Battle, ui: &mut Interface) {
    if ui.hive_dawn_fading_out() {
        return;
    }
    let active = !ui.gameplay_blocked();
    let compact = mobile::compact(vp);
    let day = battle.phase == Phase::Day;
    if !day {
        ui.night_report_open = false;
    }
    let overview_open = active && ui.overview_open();
    let chamber_open = day && active && ui.hive_chamber.is_some();
    let inspector_open = compact && (overview_open || chamber_open);
    if !active || overview_open || day {
        ui.mount_popover = None;
    }
    if day && let Some(hive) = &battle.hive {
        colony::draw(ctx, vp, ui, hive, battle.night);
    }
    let mut overview = None;
    if active {
        if ui.enemy_overview_open {
            overview = Some(weapons::overview(ctx, vp, ui, battle.phase));
        } else if ui.night_report_open {
            overview = Some(report::draw(ctx, vp, battle, ui));
        } else if day && let Some(chamber) = ui.hive_chamber {
            // Selecting a popup item can close the popup while the panel is being drawn.
            let click_pos = ctx.input(|input| {
                input
                    .pointer
                    .interact_pos()
                    .filter(|_| input.pointer.any_click())
            });
            let clicked_popup = click_pos
                .and_then(|pos| ctx.layer_id_at(pos))
                .is_some_and(|layer| egui::Popup::is_id_open(ctx, layer.id));
            let response = chamber_panel(ctx, vp, battle, ui, chamber);
            let transform = ctx
                .layer_transform_to_global(response.layer_id)
                .unwrap_or_default();
            if chamber_open
                && !clicked_popup
                && click_pos.is_some_and(|pos| !(transform * response.interact_rect).contains(pos))
            {
                ui.hive_chamber = None;
            }
        } else if battle.phase == Phase::Night {
            crate::ui::hud::battle_controls(ctx, battle, ui, None);
            crate::ui::hud::inspect_weapons(ctx, vp, battle, ui);
            crate::ui::hud::draw_enemy_details(ctx, battle, ui);
        }
    }
    if !inspector_open && let Some(action) = status::draw(ctx, vp, battle, ui) {
        action.apply(ctx, ui);
    } else if let Some(panel) = overview {
        dismiss_overview_on_outside_click(&panel, ui);
    }
    if day && active && crate::ui::hud::night_button(ctx, battle) {
        ui.begin_night(battle);
    }
    if day
        && active
        && !chamber_open
        && !overview_open
        && let Some(hive) = &battle.hive
    {
        scavenging::notices(ctx, hive, battle.night, ui);
    }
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
        inspector_bounds(vp, battle.phase),
        day_panel_transform(vp, battle.phase, ui.touch_input),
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
            if chamber == Chamber::Scavenger {
                order = scavenging::draw(view, hive, ui);
                return;
            }
            if chamber == Chamber::Evolution {
                order = hive_evolution::draw(view, hive, &ui.evolution_textures);
                return;
            }
            if chamber == Chamber::Hatchery {
                order = hatchery::draw(view, hive, ui.brood_texture, mobile::compact(vp));
                return;
            }
            if chamber == Chamber::Tunnels {
                order = assault::draw(view, battle, ui);
                return;
            }
            let output = egui::ScrollArea::vertical()
                .id_salt(chamber)
                .max_height(view.available_height().max(0.))
                .auto_shrink([false, false])
                .show(view, |view| match chamber {
                    Chamber::Culture => culture_chamber::draw(view, hive, ui),
                    _ => workforce_controls(view, hive, ui),
                });
            order = output.inner;
            scrollbar_cursor(view, output);
        },
    );
    if let Some(order) = order
        && battle.issue(PlayerOrder::Hive(order))
    {
        match order {
            Order::Scavenge(..) => {
                ui.scavenge_sent_at = Some((battle.night, ui.hive_animation_time));
                ui.dispatch_sound = Some(Side::Hive);
                ui.hive_chamber = None;
            }
            // Let the player see the southern pool open as soon as research finishes.
            Order::Research(Evolution::CultureChamber) => ui.hive_chamber = None,
            _ => {}
        }
    }
    response
}

fn workforce_controls(view: &mut egui::Ui, hive: &Hive, ui: &Interface) -> Option<Order> {
    let rows = WorkforceRows::new(view, WorkerRole::ALL.len(), view.available_height());
    let mut order = None;
    for role in WorkerRole::SPECIALISTS
        .into_iter()
        .chain([WorkerRole::Queen])
    {
        order = worker_row(view, &rows, hive, ui, role).or(order);
    }
    order
}

fn worker_row(
    view: &mut egui::Ui,
    rows: &WorkforceRows,
    hive: &Hive,
    ui: &Interface,
    role: WorkerRole,
) -> Option<Order> {
    let queen = matches!(role, WorkerRole::Queen);
    let count = hive.assigned(role);
    let income = hive.worker_production(role);
    let (name, icon, resource) = match role {
        WorkerRole::Biomass => ("Forage Biomass", Glyph::Biomass, "Biomass"),
        WorkerRole::Resin => ("Forage Resin", Glyph::Resin, "Resin"),
        WorkerRole::Essence => ("Forage Essence", Glyph::Essence, "Essence"),
        WorkerRole::Queen => (
            "Attend the queen",
            Glyph::Nest,
            if income == 1 { "worker" } else { "workers" },
        ),
        WorkerRole::Evolution => ("Sample the pools", Glyph::Research, "Evolution Points"),
    };
    let portrait = ui.hive_worker_portraits[role as usize].map(|texture| (texture, FULL_PORTRAIT));
    let mut order = None;
    rows.row(
        view,
        name,
        portrait,
        queen,
        [(
            icon,
            format!("+{income}"),
            format!("+{income} {resource} next day"),
        )],
        |view| {
            if queen {
                rows.fixed_count(
                    view,
                    count,
                    "Workers without a specialist assignment attend the queen.",
                );
            } else {
                let limit = hive.worker_limit(role);
                order = rows
                    .assign(
                        view,
                        name,
                        count,
                        limit,
                        if count < limit {
                            "Assign one available worker to this role"
                        } else {
                            "Release a worker from another role to reassign it"
                        },
                        "Release one worker from this role",
                    )
                    .map(|workers| Order::Assign {
                        chamber: role as usize,
                        workers,
                    });
            }
        },
    );
    order
}

pub(super) fn night_commands(view: &mut egui::Ui, battle: &mut Battle) {
    let Some(hive) = &battle.hive else { return };
    let active = hive.current_wave(battle.time);
    night_waves(view, hive, active);
    night_orders(view, battle, active);
}

fn night_orders(view: &mut egui::Ui, battle: &mut Battle, phase: AssaultPhase) {
    let Some(hive) = &battle.hive else { return };
    let mut order = None;
    let gap = 5.;
    view.spacing_mut().item_spacing = vec2(gap, BATTLE_BUTTON_SPACING);
    view.style_mut().interaction.selectable_labels = false;
    let width = view.available_width();
    if !hive.assault_schedule.is_empty() {
        view.add(egui::Separator::default().spacing(NIGHT_SEPARATOR_SPACING));
    }
    view.horizontal(|view| {
        view.label(
            RichText::new("Orders")
                .color(ACCENT)
                .size(NIGHT_SECTION_TITLE_SIZE),
        );
        view.with_layout(egui::Layout::right_to_left(egui::Align::Center), |view| {
            let used = Hive::NIGHT_ORDER_LIMIT.saturating_sub(hive.charges);
            let tally = view.label(
                RichText::new(format!("{used} / {}", Hive::NIGHT_ORDER_LIMIT))
                    .color(ACCENT)
                    .size(NIGHT_SECTION_TITLE_SIZE),
            );
            battle_tooltip(tally, "Orders used");
        });
    });
    view.add_space(4.);
    let pending = hive.pending_wave(phase);
    view.horizontal(|view| {
        let count = Approach::ALL.len() as f32;
        let button_width = (width - gap * (count - 1.)) / count;
        for side in Approach::ALL {
            let current = !pending.is_empty() && pending.iter().all(|hatch| hatch.approach == side);
            let direction = Approach::NAMES[side as usize];
            let help = format!(
                "Send all unhatched brood in this wave through {direction}.\nHive memory adds {}% damage here.",
                hive.memory_bonus(phase, side)
            );
            let response = battle_command_button(
                view,
                button_width,
                direction,
                None,
                hive.charges > 0 && !pending.is_empty() && !current,
                Some(current),
            );
            if battle_tooltip(response, help).clicked() {
                order = Some(Order::RedirectWave(phase, side));
            }
        }
    });
    view.horizontal(|view| {
        let rally_help = format!("Speed up the swarm for {} seconds.", hive.rally_duration());
        for (label, enabled, action, help) in [
            (
                "Release wave",
                hive.can_release_wave(phase, battle.time),
                Order::ReleaseWave(phase),
                "Release all remaining brood in this wave together.",
            ),
            (
                "Rally",
                hive.charges > 0 && hive.rally_until <= battle.time,
                Order::Rally,
                rally_help.as_str(),
            ),
        ] {
            let response =
                battle_command_button(view, (width - gap) * 0.5, label, None, enabled, None);
            if battle_tooltip(response, help).clicked() {
                order = Some(action);
            }
        }
    });
    view.add(egui::Separator::default().spacing(NIGHT_SEPARATOR_SPACING));
    view.label(
        RichText::new("Field barriers")
            .color(ACCENT)
            .size(NIGHT_SECTION_TITLE_SIZE),
    );
    view.add_space(4.);
    view.horizontal(|view| {
        for (tactic, label, help) in [
            (
                BarrierTactic::Detour,
                "Detour",
                "Take short routes around barriers. Attack if the way around is too long.",
            ),
            (
                BarrierTactic::Break,
                "Break",
                "Attack barriers that block the brood's path.",
            ),
        ] {
            let response = battle_command_button(
                view,
                (width - gap) * 0.5,
                label,
                Some(Glyph::BarrierTactic(tactic)),
                true,
                Some(hive.barrier_tactic == tactic),
            );
            if battle_tooltip(response, help).clicked() {
                order = Some(Order::BarrierTactic(tactic));
            }
        }
    });
    if hive.researched(Evolution::CultureChamber) {
        view.add(egui::Separator::default().spacing(NIGHT_SEPARATOR_SPACING));
        order = view
            .scope(|view| culture_chamber::night(view, battle, hive))
            .inner
            .or(order);
    }
    if let Some(order) = order {
        battle.issue(PlayerOrder::Hive(order));
    }
}

fn night_waves(view: &mut egui::Ui, hive: &Hive, active: AssaultPhase) {
    if hive.assault_schedule.is_empty() {
        return;
    }
    view.spacing_mut().item_spacing = vec2(5., 5.);
    view.style_mut().interaction.selectable_labels = false;
    view.add_space(3.);
    let mut total = [0; AssaultPhase::ALL.len()];
    let mut emerged = total;
    for (index, (hatch, planned)) in hive.wave.iter().zip(&hive.assault_schedule).enumerate() {
        let count = hive.hatch_size(hatch.kind);
        total[planned.phase as usize] += count;
        emerged[planned.phase as usize] += count * usize::from(index < hive.spawned);
    }
    for phase in AssaultPhase::ALL {
        let index = phase as usize;
        let current = phase == active;
        let color = if current { ACCENT } else { MUTED };
        let backdrop = current.then(|| view.painter().add(egui::Shape::Noop));
        let response = view
            .horizontal(|view| {
                glyph_widget(view, Glyph::AssaultPhase(phase), color, 19.);
                view.label(
                    RichText::new(phase.name())
                        .color(color)
                        .size(NIGHT_WAVE_TEXT_SIZE),
                );
                view.with_layout(egui::Layout::right_to_left(egui::Align::Center), |view| {
                    view.label(
                        RichText::new(format!("{}/{}", emerged[index], total[index]))
                            .color(color)
                            .size(NIGHT_WAVE_TEXT_SIZE),
                    );
                });
            })
            .response;
        if let Some(backdrop) = backdrop {
            view.painter().set(
                backdrop,
                egui::Shape::rect_filled(
                    response.rect.expand2(vec2(3., 1.)),
                    4.,
                    ACCENT.gamma_multiply(0.19),
                ),
            );
        }
        if total[index] > 0 {
            let settings = hive.wave_settings(phase);
            battle_tooltip(
                response,
                format!(
                    "Formation · {}\nTactic · {}",
                    settings.formation.name(),
                    settings.tactic.spec().name,
                ),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hive::Hatch;
    use egui::{Event, Modifiers, PointerButton, RawInput};

    #[test]
    fn cultures_can_be_prepared_and_triggered_from_both_battle_panels() {
        use crate::{combat::EnemyState, hive::Culture};

        for size in [vec2(1360., 850.), vec2(390., 844.)] {
            let ctx = egui::Context::default();
            let vp = Rect::from_min_size(Pos2::ZERO, size);
            let mut battle = Battle::siege(Side::Hive);
            let hive = battle.hive.as_mut().unwrap();
            hive.apply_cheat(false);
            for project in [
                Evolution::EggStudies,
                Evolution::EssenceForaging,
                Evolution::CultureChamber,
            ] {
                assert!(hive.apply(Order::Research(project), false, 0.));
            }
            let hatch = hive.hatch_for_purchase(Kind::WoodAnt);
            assert!(hive.apply(Order::AddBrood(hatch, 4), false, 0.));
            let mut ui = Interface::default();
            ui.hive_chamber = Some(Chamber::Culture);
            ui.touch_input = mobile::compact(vp);
            ui.battle_controls_open = ui.touch_input;
            ui.evolution_textures
                .fill(Some(egui::load::SizedTexture::new(
                    egui::TextureId::User(50),
                    [320., 320.],
                )));
            let mut frame = |battle: &mut Battle, events| {
                let mut output = ctx.run_ui(
                    RawInput {
                        screen_rect: Some(vp),
                        events,
                        ..Default::default()
                    },
                    |view| play(view.ctx(), vp, battle, &mut ui),
                );
                output.textures_delta.clear();
                output.shapes
            };
            let mut click = |battle: &mut Battle, label: &str| {
                for _ in 0..3 {
                    frame(battle, vec![]);
                }
                let shapes = frame(battle, vec![]);
                let pos = shapes
                    .iter()
                    .filter_map(|s| {
                        let egui::Shape::Text(t) = &s.shape else {
                            return None;
                        };
                        let r = t.visual_bounding_rect();
                        (t.galley.text() == label
                            && s.clip_rect.contains_rect(r)
                            && vp.contains_rect(r))
                        .then_some(r.center())
                    })
                    .min_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)))
                    .unwrap_or_else(|| panic!("{label} clipped at {size:?}"));
                let button = |pressed| Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                };
                frame(battle, vec![Event::PointerMoved(pos), button(true)]);
                frame(battle, vec![button(false)])
            };
            click(&mut battle, "Selected");
            assert_eq!(
                battle.hive.as_ref().unwrap().cultures.prepared,
                [Culture::Bloom, Culture::Molt]
            );
            click(&mut battle, "Unlock  ·  6 Essence");
            click(&mut battle, "Select");
            assert_eq!(
                battle.hive.as_ref().unwrap().cultures.prepared,
                [Culture::Molt, Culture::Acid]
            );
            click(&mut battle, "Select");
            assert_eq!(
                battle.hive.as_ref().unwrap().cultures.prepared,
                [Culture::Acid, Culture::Bloom]
            );
            battle.start_night();
            click(&mut battle, "Release wave");
            assert_eq!(battle.hive.as_ref().unwrap().next_hatch, battle.time);
            battle.tick(1.);
            let e = &mut battle.enemies[0];
            e.state = EnemyState::Dead(4.);
            e.life = 0.;
            click(&mut battle, "Corpse bloom");
            click(&mut battle, "Break");
            assert!(battle.hive.as_ref().unwrap().barrier_tactic == BarrierTactic::Break);
            click(&mut battle, "Detour");
            let wave_color = |shapes: &[egui::epaint::ClippedShape], phase: AssaultPhase| {
                shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        egui::Shape::Text(text) if text.galley.text() == phase.name() => {
                            Some(text.galley.job.sections[0].format.color)
                        }
                        _ => None,
                    })
                    .unwrap()
            };
            let shapes = click(&mut battle, "Main attack");
            assert_eq!(wave_color(&shapes, AssaultPhase::Opening), ACCENT);
            assert_eq!(wave_color(&shapes, AssaultPhase::Main), MUTED);
            let hive = battle.hive.as_ref().unwrap();
            let main = hive.pending_wave(AssaultPhase::Main);
            assert!(main.len() > 1);
            let previous_direction = main[0].approach;
            let direction = Approach::ALL
                .into_iter()
                .find(|&side| side != previous_direction)
                .unwrap();
            click(&mut battle, Approach::NAMES[direction as usize]);
            assert_eq!(battle.hive.as_ref().unwrap().charges, 1);

            battle.time = 10.;
            click(&mut battle, Approach::NAMES[direction as usize]);
            let hive = battle.hive.as_ref().unwrap();
            assert!(hive.barrier_tactic == BarrierTactic::Detour);
            assert!(hive.cultures.spent(Culture::Bloom));
            assert!(
                hive.pending_wave(AssaultPhase::Main)
                    .iter()
                    .all(|hatch| hatch.approach == direction)
            );
            assert_eq!(hive.charges, 0);
            assert_eq!(battle.enemies.last().unwrap().kind, Kind::DustMite);

            let shapes = frame(&mut battle, vec![Event::PointerGone]);
            assert_eq!(wave_color(&shapes, AssaultPhase::Opening), MUTED);
            assert_eq!(wave_color(&shapes, AssaultPhase::Main), ACCENT);
            let labels: Vec<_> = shapes
                .iter()
                .filter_map(|s| {
                    let egui::Shape::Text(t) = &s.shape else {
                        return None;
                    };
                    let rect = t.visual_bounding_rect();
                    let format = &t.galley.job.sections.first()?.format;
                    (vp.contains_rect(rect) && s.clip_rect.contains_rect(rect)).then_some((
                        t.galley.text(),
                        format,
                        rect,
                        t.pos.x + t.galley.rect.right(),
                    ))
                })
                .collect();
            let label = |name| {
                labels
                    .iter()
                    .find(|&&(text, ..)| text == name)
                    .unwrap_or_else(|| panic!("{name} clipped at {size:?}"))
            };
            assert_eq!(
                label("Cultures").1.font_id,
                label("Field barriers").1.font_id
            );
            let (_, heading, heading_rect, _) = *label("Assault waves");
            assert_eq!(heading.font_id, egui::FontId::proportional(18.));
            assert_eq!(heading.color, ACCENT);
            assert!(heading_rect.bottom() < label("Opening").2.top());
            let (_, title_format, title, _) = *label("Orders");
            let (_, tally_format, tally, right) = *label("2 / 2");
            assert_eq!(title_format.font_id, tally_format.font_id);
            assert_eq!(title_format.color, tally_format.color);
            for phase in AssaultPhase::ALL {
                let (_, format, rect, _) = *label(phase.name());
                let (_, count, _, count_right) = labels
                    .iter()
                    .find(|(text, _, bounds, _)| {
                        text.contains('/') && rect.y_range().intersects(bounds.y_range())
                    })
                    .unwrap();
                assert_eq!(format.font_id, count.font_id);
                assert!((right - count_right).abs() <= 1.);
            }
            assert!(label("Reserve").2.bottom() < title.top());
            assert!(title.y_range().intersects(tally.y_range()) && title.right() < tally.left());
            assert!(title.bottom() < label("North").2.top());
            assert!(label("Release wave").2.right() < label("Rally").2.left());
            let surface = |name| {
                let text = label(name).2;
                shapes
                    .iter()
                    .filter_map(|s| match &s.shape {
                        egui::Shape::Rect(row) if row.rect.contains_rect(text) => Some(row),
                        _ => None,
                    })
                    .min_by(|a, b| a.rect.area().total_cmp(&b.rect.area()))
                    .unwrap()
            };
            for name in
                Approach::NAMES
                    .into_iter()
                    .chain(["Release wave", "Rally", "Detour", "Break"])
            {
                assert_eq!(label(name).1.font_id, label("Corpse bloom").1.font_id);
                assert_eq!(
                    surface(name).rect.height(),
                    surface("Corpse bloom").rect.height()
                );
            }
            for (selected, alternative) in [
                (
                    Approach::NAMES[direction as usize],
                    Approach::NAMES[previous_direction as usize],
                ),
                ("Detour", "Break"),
            ] {
                assert_eq!(label(selected).1.color, ACCENT);
                assert_eq!(surface(selected).stroke.color, ACCENT);
                assert!(surface(selected).stroke.width > surface(alternative).stroke.width);
                assert_ne!(surface(selected).fill, surface(alternative).fill);
            }
            assert!(
                !labels
                    .iter()
                    .any(|&(text, ..)| text.starts_with("Redirect"))
            );

            battle.time = 20.;
            let shapes = frame(&mut battle, vec![]);
            assert_eq!(wave_color(&shapes, AssaultPhase::Main), MUTED);
            assert_eq!(wave_color(&shapes, AssaultPhase::Reserve), ACCENT);
        }
    }

    #[test]
    fn culture_chamber_opens_directly_on_cultures_after_research() {
        use crate::hive::Culture;

        for size in [vec2(1360., 850.), vec2(390., 740.)] {
            let ctx = egui::Context::default();
            let vp = Rect::from_min_size(Pos2::ZERO, size);
            let mut battle = Battle::siege(Side::Hive);
            let mut ui = Interface::default();
            ui.hive_chamber = Some(Chamber::Culture);
            ui.evolution_textures
                .fill(Some(egui::load::SizedTexture::new(
                    egui::TextureId::User(50),
                    [320., 320.],
                )));
            let frame = |battle: &mut Battle, ui: &mut Interface| {
                let mut output = ctx.run_ui(
                    RawInput {
                        screen_rect: Some(vp),
                        ..Default::default()
                    },
                    |view| play(view.ctx(), vp, battle, ui),
                );
                output.textures_delta.clear();
                output.shapes
            };
            frame(&mut battle, &mut ui);
            assert_eq!(ui.hive_chamber, None);
            let hive = battle.hive.as_mut().unwrap();
            hive.apply_cheat(false);
            for project in [
                Evolution::EggStudies,
                Evolution::EssenceForaging,
                Evolution::CultureChamber,
            ] {
                assert!(hive.apply(Order::Research(project), false, 0.));
            }
            hive.resources = [88, 24, 11];
            ui.hive_chamber = Some(Chamber::Culture);
            frame(&mut battle, &mut ui);
            let shapes = frame(&mut battle, &mut ui);
            let labels: Vec<_> = shapes
                .iter()
                .filter_map(|s| {
                    let egui::Shape::Text(t) = &s.shape else {
                        return None;
                    };
                    let rect = t.visual_bounding_rect();
                    (vp.contains_rect(rect) && s.clip_rect.contains_rect(rect))
                        .then(|| (t.galley.text(), rect.center().y))
                })
                .collect();
            let label_y = |name| labels.iter().find(|(text, _)| *text == name).unwrap().1;
            let heading = label_y(Chamber::Culture.name());
            let cards = label_y(Culture::Bloom.name());
            for balance in ["24", "11"] {
                let count = labels
                    .iter()
                    .filter(|&&(text, y)| text == balance && y > heading && y < cards)
                    .count();
                assert_eq!(count, 0, "Duplicate resource balance {balance} at {size:?}");
            }
            for (label, _) in &labels {
                assert!(!matches!(
                    *label,
                    "Pool"
                        | "Night cultures"
                        | "Ferment resin"
                        | "2/2 selected"
                        | "Activation cost"
                ));
                assert!(!label.contains("slot") && !label.starts_with("Both casts"));
                assert!(!label.starts_with("All brood carry"));
                assert!(
                    !label.starts_with("Choose up to two") && !label.starts_with("A third choice")
                );
            }
            let visible = if mobile::compact(vp) {
                2
            } else {
                Culture::ALL.len()
            };
            for culture in &Culture::ALL[..visible] {
                assert!(
                    labels.iter().any(|(text, _)| *text == culture.name()),
                    "{culture:?} clipped at {size:?}"
                );
            }
        }
    }

    #[test]
    fn sending_scavengers_starts_the_walk_and_shows_the_return_window() {
        for size in [vec2(1325., 808.), vec2(390., 740.)] {
            let ctx = egui::Context::default();
            let vp = Rect::from_min_size(Pos2::ZERO, size);
            let mut battle = Battle::siege(Side::Hive);
            let mut ui = Interface::default();
            ui.hive_chamber = Some(Chamber::Scavenger);
            assert!(battle.issue(PlayerOrder::Hive(Order::Assign {
                chamber: WorkerRole::Essence as usize,
                workers: 0,
            })));
            let frame = |battle: &mut Battle, ui: &mut Interface, events| {
                let mut output = ctx.run_ui(
                    RawInput {
                        screen_rect: Some(vp),
                        events,
                        ..Default::default()
                    },
                    |view| {
                        play(view.ctx(), vp, battle, ui);
                        if ui.hive_chamber.is_none() {
                            crate::ui::controls::draw(view.ctx(), &mut ui.menu, false);
                        }
                    },
                );
                output.textures_delta.clear();
                output
            };
            frame(&mut battle, &mut ui, vec![]);
            let output = frame(&mut battle, &mut ui, vec![]);
            let send = output
                .shapes
                .iter()
                .filter_map(|shape| {
                    let egui::Shape::Text(text) = &shape.shape else {
                        return None;
                    };
                    let bounds = text.visual_bounding_rect();
                    (text.galley.text() == "Send" && shape.clip_rect.contains_rect(bounds))
                        .then_some(bounds.center())
                })
                .min_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)))
                .expect("the closest route's Send button is visible");
            let click = |pressed| Event::PointerButton {
                pos: send,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            frame(
                &mut battle,
                &mut ui,
                vec![Event::PointerMoved(send), click(true)],
            );
            frame(&mut battle, &mut ui, vec![click(false)]);
            assert_eq!(ui.hive_chamber, None);
            assert_eq!(ui.dispatch_sound.take(), Some(Side::Hive));
            assert_eq!(ui.scavenge_sent_at.map(|(day, _)| day), Some(1));
            let active = battle.hive.as_ref().unwrap().scavenging.unwrap();
            assert_eq!(active.route, crate::hive::ScavengeRoute::RootHollows);
            assert_eq!(active.crew, 2);

            let has_label = |output: &egui::FullOutput, label| {
                output.shapes.iter().any(|shape| {
                    matches!(&shape.shape, egui::Shape::Text(text) if text.galley.text() == label)
                })
            };
            frame(&mut battle, &mut ui, vec![]);
            let output = frame(&mut battle, &mut ui, vec![]);
            assert_eq!(ui.dispatch_sound, None);
            assert!(has_label(&output, "Scavengers dispatched"));
            assert!(has_label(&output, "Returns day 2–3"));
            assert!(!has_label(&output, active.route.name()));
            let area = |id| ctx.memory(|memory| memory.area_rect(Id::new(id)).unwrap());
            let toast = area("expedition-departure");
            let controls = area("game-controls");
            assert_eq!(toast.right(), controls.right());
            assert!(toast.top() > controls.bottom() + 24.);
            assert!(vp.contains_rect(toast));

            ui.scavenge_sent_at.as_mut().unwrap().1 -= 5.;
            let output = frame(&mut battle, &mut ui, vec![]);
            assert!(!has_label(&output, "Scavengers dispatched"));

            ui.hive_chamber = Some(Chamber::Scavenger);
            frame(&mut battle, &mut ui, vec![]);
            let output = frame(&mut battle, &mut ui, vec![]);
            assert!(!has_label(&output, "Mission in progress"));
            assert!(has_label(&output, "Returns day 2–3"));
            assert_eq!(ui.dispatch_sound, None);
        }
    }

    #[test]
    fn assault_panel_edits_deployment_and_unlocks_tactics_on_desktop_and_phone() {
        for size in [vec2(1325., 808.), vec2(390., 780.)] {
            let ctx = egui::Context::default();
            let vp = Rect::from_min_size(Pos2::ZERO, size);
            let mut battle = Battle::siege(Side::Hive);
            battle.hive = Some(Default::default());
            let mut ui = Interface::default();
            ui.hive_chamber = Some(Chamber::Tunnels);
            let hive = battle.hive.as_mut().unwrap();
            let hatch = hive.hatch_for_purchase(Kind::WoodAnt);
            assert!(hive.apply(Order::AddBrood(hatch, 6), false, 0.));
            for from in [AssaultPhase::Opening, AssaultPhase::Reserve] {
                assert!(hive.apply(
                    Order::MoveBrood {
                        kind: Kind::WoodAnt,
                        from,
                        to: AssaultPhase::Main,
                        count: 1,
                    },
                    false,
                    0.
                ));
            }
            hive.begin_night();
            hive.spawned = hive.wave.len();
            hive.dawn();
            assert!(hive.apply(Order::ResetAssault, false, 0.));
            for _ in 0..6 {
                hive.dawn();
            }
            hive.restore_legacy_orders(31, true);
            battle.night = 3;
            assert!(hive.apply(
                Order::SetWaveBrood {
                    kind: Kind::WoodAnt,
                    phase: AssaultPhase::Opening,
                    count: 1,
                },
                false,
                0.,
            ));
            for _ in 0..2 {
                hive.resources[2] = 16;
                for phase in AssaultPhase::ALL {
                    let mut north = crate::hive::WaveSettings::default()
                        .toggle_approach(Approach::West)
                        .toggle_approach(Approach::South)
                        .toggle_approach(Approach::East);
                    if phase == AssaultPhase::Opening {
                        north.formation = crate::hive::Formation::Concentrated;
                        north.tactic = crate::hive::Tactic::Frenzy;
                    }
                    hive.apply(Order::ChangeWave(phase, north), false, 0.);
                }
                hive.begin_night();
                hive.spawned = hive.wave.len();
                hive.dawn();
            }
            assert!(hive.apply(Order::ResetAssault, false, 0.));
            hive.resources[2] = 28;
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
                assert_eq!(ui.hive_chamber, Some(Chamber::Tunnels), "at {size:?}");
                let counts = battle
                    .hive
                    .as_ref()
                    .unwrap()
                    .deployment()
                    .map(|wave| wave.len());
                (output, counts)
            };
            let positions = |output: &egui::FullOutput, label: &str| {
                output
                    .shapes
                    .iter()
                    .rev()
                    .filter_map(|clipped| {
                        if let egui::Shape::Text(text) = &clipped.shape
                            && text.galley.text() == label
                        {
                            let rect = text.visual_bounding_rect();
                            if clipped.clip_rect.intersect(vp).contains_rect(rect) {
                                return Some(rect.center());
                            }
                        }
                        None
                    })
                    .collect::<Vec<_>>()
            };
            let position = |output: &egui::FullOutput, label: &str| {
                positions(output, label)
                    .into_iter()
                    .next()
                    .unwrap_or_else(|| panic!("{label} is clipped at {size:?}"))
            };
            let pointer = |pos, pressed| Event::PointerButton {
                pos,
                pressed,
                button: PointerButton::Primary,
                modifiers: Modifiers::NONE,
            };
            let click = |frame: &mut dyn FnMut(Vec<Event>) -> (egui::FullOutput, [usize; 3]),
                         pos| {
                frame(vec![Event::PointerMoved(pos), pointer(pos, true)]);
                frame(vec![pointer(pos, false)]);
                frame(vec![])
            };

            frame(vec![]);
            let (output, counts) = frame(vec![]);
            assert_eq!(counts, [2, 3, 1]);
            for label in [
                "Opening",
                "Main attack",
                "Reserve",
                "Army deployment",
                "North reinforced",
                "+0–8%",
                "Concentrated assault +4% available",
                "Frenzy +4% available",
                Kind::WoodAnt.brood().name,
            ] {
                position(&output, label);
            }
            assert!(positions(&output, Kind::SandSpider.brood().name).is_empty());
            assert!(positions(&output, "Brood").is_empty());
            let (deployment_tab, orders_tab) = if size.x > 800. {
                ("Deployment", "Formations & Tactics")
            } else {
                ("Deploy", "Orders")
            };
            let tabs = position(&output, orders_tab);
            let reset = position(&output, "Reset");
            let in_toolbar = |label| {
                let mut points = positions(&output, label);
                points.retain(|pos| (pos.y - tabs.y).abs() < 3.);
                points
            };
            // Each of the six wood ants costs one breeding capacity.
            let mut totals = in_toolbar("6");
            totals.sort_by(|a, b| a.x.total_cmp(&b.x));
            let [brood, capacity]: [Pos2; 2] = totals.try_into().unwrap();
            assert!(tabs.x < brood.x && brood.x < capacity.x);
            let last_night = output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Rect(button)
                        if button.rect.left() > capacity.x
                            && button.rect.right() < reset.x
                            && (button.rect.center().y - tabs.y).abs() < 3. =>
                    {
                        Some(button.rect)
                    }
                    _ => None,
                })
                .unwrap();
            if size.x > 800. {
                assert!(last_night.contains(position(&output, "Last night")));
            }
            assert!((reset.y - tabs.y).abs() < 3.);
            for label in ["Army total", "Army", "28"] {
                assert!(in_toolbar(label).is_empty());
            }
            assert!(positions(&output, "Release at").is_empty());
            for (phase, amount) in AssaultPhase::ALL.into_iter().zip(["2/3", "3/5", "1/5"]) {
                let (start, end) = phase.window();
                assert!(positions(&output, &format!("{start}–{end}s")).is_empty());
                let title = position(&output, phase.name());
                let stat = position(&output, amount);
                assert!(stat.y > title.y && (stat.x - title.x).abs() < 40.);
            }
            let main = positions(&output, "3")
                .into_iter()
                .max_by(|a, b| a.x.total_cmp(&b.x))
                .unwrap();
            assert!((main.x - position(&output, "Main").x).abs() < 2.);
            let name = position(&output, Kind::WoodAnt.brood().name);
            assert!(positions(&output, "1 each").is_empty());
            let cost = positions(&output, "1")
                .into_iter()
                .min_by(|a, b| a.distance_sq(name).total_cmp(&b.distance_sq(name)))
                .unwrap();
            assert!(name.y < cost.y && cost.x < main.x);
            assert!(
                (main.y - (name.y + cost.y) * 0.5).abs() < 3.,
                "Misaligned row at {size:?}: {main:?}, {name:?}, {cost:?}"
            );
            click(&mut frame, main);
            frame(vec![Event::Text("1".to_owned())]);
            frame(vec![Event::Key {
                key: egui::Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }]);
            let (output, counts) = frame(vec![]);
            assert_eq!(counts, [2, 1, 3]);
            let opening = position(&output, "2");
            let end = opening + vec2(16., 0.);
            frame(vec![Event::PointerMoved(opening), pointer(opening, true)]);
            frame(vec![Event::PointerMoved(end)]);
            frame(vec![pointer(end, false)]);
            let (_, counts) = frame(vec![]);
            assert_eq!(counts, [3, 0, 3]);
            let (output, counts) = click(&mut frame, last_night.center());
            assert_eq!(counts, [1, 4, 1]);
            position(&output, "Concentrated assault");
            position(&output, "Frenzy");
            let (output, counts) = click(&mut frame, position(&output, "Reset"));
            assert_eq!(counts, [2, 3, 1]);
            let (output, _) = click(&mut frame, position(&output, orders_tab));
            assert!(positions(&output, "Opening").is_empty());
            let formation = position(&output, "Discover formation");
            let tactic = position(&output, "Discover tactic");
            assert!(formation.x < tactic.x && (formation.y - tactic.y).abs() < 2.);
            assert_eq!(positions(&output, "6 Essence").len(), 2);
            position(&output, "Skirmish line");
            position(&output, "Rush");
            let (output, _) = click(&mut frame, formation);
            position(&output, "5/8");
            let (output, _) = click(&mut frame, tactic);
            assert_eq!(positions(&output, "5/8").len(), 2);
            let (output, _) = click(&mut frame, position(&output, deployment_tab));
            let (output, _) = click(&mut frame, position(&output, "West"));
            let (output, _) = click(&mut frame, position(&output, "South"));
            let (output, _) = click(&mut frame, position(&output, "Skirmish line"));
            let (output, _) = click(&mut frame, position(&output, "Concentrated assault"));
            position(&output, "Concentrated assault");
            let (output, _) = click(&mut frame, position(&output, "Rush"));
            let (output, _) = click(&mut frame, position(&output, "Frenzy"));
            position(&output, "Frenzy");
            let damage = position(&output, "+8–16%");
            let info = position(&output, "i");
            assert!(info.x > damage.x && (info.y - damage.y).abs() < 3.);
            assert!(positions(&output, "Hive memory").is_empty());
            ctx.all_styles_mut(|style| {
                style.interaction.tooltip_delay = 0.;
                style.interaction.show_tooltips_only_when_still = false;
            });
            // egui suppresses hover help for 100 ms after a click.
            for _ in 0..7 {
                frame(vec![]);
            }
            let mut hover = |pos| {
                frame(vec![Event::PointerMoved(pos)]);
                frame(vec![]);
                frame(vec![]).0
            };
            position(&hover(brood), "Total individual units across all waves");
            position(&hover(capacity), "Total breeding capacity across all waves");
            position(&hover(cost), "6 × 1 = 6 breeding capacity across all waves");
            for phase in AssaultPhase::ALL {
                let help = hover(position(&output, phase.name()));
                let (start, end) = phase.window();
                position(&help, &format!("{} · {start}–{end}s", phase.name()));
                if phase == AssaultPhase::Opening {
                    position(
                        &help,
                        "Opening can use half the total breeding capacity, rounded up.",
                    );
                    position(&help, "Rush helps Swarm brood reach the wall sooner.");
                } else {
                    position(&help, "Keep at least one hatch in another wave.");
                }
                assert!(!help.shapes.iter().any(|shape| {
                    matches!(&shape.shape, egui::Shape::Text(text)
                        if text.galley.text().starts_with("All waves ·")
                            || text.galley.text().contains("capacity assigned"))
                }));
            }
            for label in ["Formation", "Concentrated assault", "Tactic", "Frenzy"] {
                hover(position(&output, label));
                assert!(
                    egui::Tooltip::seconds_since_last_tooltip(&ctx) > 0.,
                    "{label}"
                );
            }
            let hovered = hover(info);
            assert_eq!(
                hovered.platform_output.cursor_icon,
                egui::CursorIcon::Default
            );
            let title = position(&hovered, "Hive memory");
            let directions = position(&hovered, "Directions");
            let orders = position(&hovered, "Formations and Tactics");
            assert!(title.y < directions.y && directions.y < orders.y);
            assert!(positions(&hovered, "Wave orders").is_empty());
            for cap in ["+32%", "+16%", "+8% each"] {
                assert!(hovered.shapes.iter().any(|shape| {
                    matches!(&shape.shape, egui::Shape::Text(text) if text.galley.text().contains(cap))
                }));
            }
            let bonus = hover(damage);
            assert!(positions(&bonus, "Hive memory").is_empty());
            position(&bonus, "Tonight’s damage bonus");
            position(&bonus, "North +8%  ·  +16% total");
            position(&bonus, "East +0%  ·  +8% total");
            frame(vec![Event::PointerMoved(info), pointer(info, true)]);
            let (released, _) = frame(vec![pointer(info, false)]);
            assert!(
                !released
                    .platform_output
                    .events
                    .iter()
                    .any(|event| matches!(event, egui::output::OutputEvent::Clicked(_)))
            );
            let hive = battle.hive.as_ref().unwrap();
            assert_eq!(
                hive.wave_settings(AssaultPhase::Opening).tactic,
                crate::hive::Tactic::Frenzy
            );
            assert!(
                hive.wave_settings(AssaultPhase::Opening)
                    .uses_approach(Approach::North)
            );
            assert!(
                hive.wave_settings(AssaultPhase::Opening)
                    .uses_approach(Approach::East)
            );
            assert!(
                !hive
                    .wave_settings(AssaultPhase::Opening)
                    .uses_approach(Approach::West)
            );
            assert!(
                !hive
                    .wave_settings(AssaultPhase::Opening)
                    .uses_approach(Approach::South)
            );
            assert_eq!(
                hive.wave_settings(AssaultPhase::Opening).formation,
                crate::hive::Formation::Concentrated
            );
            assert_eq!(hive.essence(), 16);
        }
    }

    #[test]
    fn army_deployment_scrolls_by_level_while_reserve_orders_stay_visible() {
        let ctx = egui::Context::default();
        let vp = Rect::from_min_size(Pos2::ZERO, vec2(1325., 808.));
        let mut battle = Battle::siege(Side::Hive);
        battle.hive.as_mut().unwrap().grant_brood(1);
        let totals = battle.hive.as_ref().unwrap().army_capacity();
        let mut ui = Interface::default();
        ui.hive_chamber = Some(Chamber::Tunnels);
        let mut frame = |events| {
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(vp),
                    events,
                    ..Default::default()
                },
                |view| {
                    chamber_panel(view.ctx(), vp, &mut battle, &mut ui, Chamber::Tunnels);
                },
            );
            output.textures_delta.clear();
            output
        };
        let label_pos = |output: &egui::FullOutput, label: &str| {
            output
                .shapes
                .iter()
                .filter_map(|clipped| {
                    if let egui::Shape::Text(text) = &clipped.shape
                        && text.galley.text() == label
                    {
                        let rect = text.visual_bounding_rect();
                        return clipped
                            .clip_rect
                            .intersect(vp)
                            .contains_rect(rect)
                            .then_some(rect.center());
                    }
                    None
                })
                .max_by(|a, b| a.x.total_cmp(&b.x))
        };

        frame(vec![]);
        let output = frame(vec![]);
        // One Grit gnawer and one Vein awl hatch add nine extra individuals.
        let brood = label_pos(&output, &(totals.brood + 9).to_string()).unwrap();
        let capacity = label_pos(&output, &totals.total.to_string()).unwrap();
        assert!(brood.x < capacity.x && (brood.y - capacity.y).abs() < 3.);
        let army = label_pos(&output, "Army deployment").unwrap();
        let ant = label_pos(&output, Kind::WoodAnt.brood().name).unwrap();
        let opening = label_pos(&output, "Opening").unwrap();
        let main = label_pos(&output, "Main attack").unwrap();
        let reserve = label_pos(&output, "Reserve").unwrap();
        assert!(army.x < vp.center().x && opening.x > vp.center().x);
        assert!(opening.x < main.x && main.x < reserve.x);
        let orders = label_pos(&output, "Opening orders").unwrap();
        assert!(reserve.y < orders.y);
        assert!(output.shapes.iter().any(|clipped| {
            matches!(&clipped.shape, egui::Shape::Text(text)
                if text.galley.text() == "+0%"
                    && (text.visual_bounding_rect().center().y - orders.y).abs() < 3.)
        }));
        let click = |pos, pressed| Event::PointerButton {
            pos,
            pressed,
            button: PointerButton::Primary,
            modifiers: Modifiers::NONE,
        };
        frame(vec![Event::PointerMoved(reserve), click(reserve, true)]);
        frame(vec![click(reserve, false)]);
        let output = frame(vec![]);
        assert_eq!(label_pos(&output, Kind::WoodAnt.brood().name), Some(ant));
        let mite = label_pos(&output, "Grit gnawer ×5").unwrap();
        let beetle = label_pos(&output, Kind::StagBeetle.brood().name).unwrap();
        assert!(ant.y < mite.y && mite.y < beetle.y);
        assert!(label_pos(&output, Kind::CrownTarantula.brood().name).is_none());
        let orders = label_pos(&output, "Reserve orders").unwrap();
        assert!(orders.x > vp.center().x && reserve.y < orders.y);

        frame(vec![Event::PointerMoved(mite)]);
        for phase in [
            egui::TouchPhase::Start,
            egui::TouchPhase::Move,
            egui::TouchPhase::End,
        ] {
            frame(vec![Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: vec2(0., -2400.),
                phase,
                modifiers: Modifiers::NONE,
            }]);
        }
        let output = frame(vec![]);
        assert!(label_pos(&output, Kind::WoodAnt.brood().name).is_none());
        let last_name = Kind::CrownTarantula.brood().name;
        let last_y = label_pos(&output, last_name).unwrap().y;
        assert_eq!(label_pos(&output, "Reserve orders"), Some(orders));
        assert_eq!(label_pos(&output, "Army deployment"), Some(army));

        frame(vec![Event::PointerMoved(main), click(main, true)]);
        frame(vec![click(main, false)]);
        let output = frame(vec![]);
        assert!(label_pos(&output, "Main attack orders").is_some());
        assert_eq!(label_pos(&output, last_name).unwrap().y, last_y);
    }

    #[test]
    fn queen_panel_shows_worker_roles_and_next_day_income() {
        for size in [vec2(1325., 808.), vec2(390., 740.)] {
            let ctx = egui::Context::default();
            ctx.all_styles_mut(|style| {
                style.interaction.tooltip_delay = 0.;
                style.interaction.show_tooltips_only_when_still = false;
            });
            let vp = Rect::from_min_size(Pos2::ZERO, size);
            let mut battle = Battle::siege(Side::Hive);
            let mut ui = Interface::default();
            let portraits = WorkerRole::ALL.map(|role| egui::TextureId::User(50 + role as u64));
            ui.hive_worker_portraits = portraits.map(Some);
            let mut frame = |chamber, events| {
                let mut output = ctx.run_ui(
                    RawInput {
                        screen_rect: Some(vp),
                        events,
                        ..Default::default()
                    },
                    |view| {
                        chamber_panel(view.ctx(), vp, &mut battle, &mut ui, chamber);
                    },
                );
                output.textures_delta.clear();
                let hive = battle.hive.as_ref().unwrap();
                (
                    output.shapes,
                    hive.assigned(WorkerRole::Essence),
                    hive.income()[2],
                    hive.assigned(WorkerRole::Queen),
                )
            };
            let button = |label: &str, row: usize, shapes: &[egui::epaint::ClippedShape]| {
                let buttons: Vec<_> = shapes
                    .iter()
                    .filter_map(|clipped| match &clipped.shape {
                        egui::Shape::Text(text) if text.galley.text() == label => {
                            let rect = text.visual_bounding_rect();
                            assert!(clipped.clip_rect.contains_rect(rect), "{label} at {size:?}");
                            Some(rect.center())
                        }
                        _ => None,
                    })
                    .collect();
                assert_eq!(
                    buttons.len(),
                    WorkerRole::SPECIALISTS.len(),
                    "{label} at {size:?}"
                );
                buttons[row]
            };
            let click = |pos, pressed, modifiers| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers,
            };
            frame(Chamber::Scavenger, vec![]);
            let (shapes, ..) = frame(Chamber::Scavenger, vec![]);
            let labels: Vec<_> = shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    egui::Shape::Text(text) => Some(text.galley.text()),
                    _ => None,
                })
                .collect();
            assert!(labels.contains(&Chamber::Scavenger.name()));
            assert!(labels.contains(&crate::hive::ScavengeRoute::RootHollows.name()));
            if size.x > 800. {
                for route in crate::hive::ScavengeRoute::ALL {
                    assert!(labels.contains(&route.name()));
                }
            }

            let mut frame = |events| frame(Chamber::Queen, events);
            frame(vec![]);
            let (shapes, workers, income, attendants) = frame(vec![]);
            assert_eq!((workers, income, attendants), (1, 2, 1));
            let labels: Vec<_> = shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    egui::Shape::Text(text) => Some(text.galley.text()),
                    _ => None,
                })
                .collect();
            let titles = [
                Chamber::Queen.name(),
                "Forage Biomass",
                "Forage Resin",
                "Forage Essence",
                "Sample the pools",
                "Attend the queen",
            ];
            assert!(
                labels
                    .iter()
                    .copied()
                    .filter(|label| titles.contains(label))
                    .eq(titles),
                "Unexpected role order at {size:?}"
            );
            assert!(
                !labels.iter().any(|label| {
                    label.contains("unassigned") || label.starts_with("Grow nest")
                })
            );
            for portrait in portraits {
                assert!(shapes.iter().any(|clipped| {
                    matches!(&clipped.shape, egui::Shape::Rect(rect)
                        if rect.fill_texture_id() == portrait && clipped.clip_rect.contains_rect(rect.rect))
                }), "Missing portrait {portrait:?} at {size:?}");
            }
            for (value, index, tooltip) in [
                ("+30", 0, "+30 Biomass next day"),
                ("+12", 0, "+12 Resin next day"),
                ("+1", 0, "+1 worker next day"),
                ("+2", 0, "+2 Essence next day"),
                ("+2", 1, "+2 Evolution Points next day"),
            ] {
                let position = shapes
                    .iter()
                    .filter_map(|clipped| match &clipped.shape {
                        egui::Shape::Text(text) if text.galley.text() == value => {
                            Some(text.visual_bounding_rect().center())
                        }
                        _ => None,
                    })
                    .nth(index)
                    .unwrap();
                frame(vec![Event::PointerMoved(position)]);
                let (hovered, ..) = frame(vec![]);
                assert!(
                    hovered.iter().any(|clipped| {
                        matches!(&clipped.shape, egui::Shape::Text(text) if text.galley.text() == tooltip)
                    }),
                    "Missing {tooltip:?} at {size:?}"
                );
                frame(vec![Event::PointerGone]);
                frame(vec![]);
            }
            let assign = button("+", 2, &shapes);
            frame(vec![
                Event::PointerMoved(assign),
                click(assign, true, Modifiers::NONE),
            ]);
            let (_, workers, income, attendants) =
                frame(vec![click(assign, false, Modifiers::NONE)]);
            assert_eq!((workers, income, attendants), (2, 4, 0), "{size:?}");

            let release = button("−", 0, &shapes);
            frame(vec![
                Event::PointerMoved(release),
                click(release, true, Modifiers::NONE),
            ]);
            let (_, _, _, attendants) = frame(vec![click(release, false, Modifiers::NONE)]);
            assert_eq!(attendants, 1, "{size:?}");
            let (shapes, ..) = frame(vec![]);
            assert!(shapes.iter().any(|clipped| {
                matches!(&clipped.shape, egui::Shape::Text(text) if text.galley.text() == "+20")
            }));

            frame(vec![Event::ModifiersChanged(Modifiers::SHIFT)]);
            let mut shift_click = |pos| {
                frame(vec![
                    Event::PointerMoved(pos),
                    click(pos, true, Modifiers::SHIFT),
                ]);
                frame(vec![click(pos, false, Modifiers::SHIFT)])
            };
            shift_click(release);
            shift_click(button("−", 1, &shapes));
            let (_, workers, _, attendants) = shift_click(assign);
            assert_eq!((workers, attendants), (7, 0), "{size:?}");
            let release_essence = button("−", 2, &shapes);
            let (_, workers, _, attendants) = shift_click(release_essence);
            assert_eq!((workers, attendants), (2, 5), "{size:?}");
            let (_, workers, _, attendants) = shift_click(release_essence);
            assert_eq!((workers, attendants), (0, 7), "{size:?}");
        }
    }

    #[test]
    fn evolution_chamber_scrolls_sideways_and_researches_at_desktop_and_phone_sizes() {
        for size in [vec2(1325., 808.), vec2(390., 740.), vec2(320., 280.)] {
            let ctx = egui::Context::default();
            let vp = Rect::from_min_size(Pos2::ZERO, size);
            let mut battle = Battle::siege(Side::Hive);
            battle.hive.as_mut().unwrap().resources[2] = 31;
            let mut ui = Interface::default();
            ui.hive_chamber = Some(Chamber::Evolution);
            let project = Evolution::EggStudies;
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
                (
                    output,
                    hive.researched(project),
                    hive.resources,
                    hive.evolution_points(),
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
                                .contains_rect(rect)
                                .then_some(rect.center())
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
            let wheel = |delta| {
                [egui::TouchPhase::Start, egui::TouchPhase::Move]
                    .into_iter()
                    .map(|phase| Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: vec2(0., delta),
                        phase,
                        modifiers: Modifiers::NONE,
                    })
                    .collect()
            };
            let check_panel_width = || {
                let panel = ctx
                    .memory(|memory| memory.area_rect(Id::new("hive-chamber-panel")))
                    .unwrap();
                let expected = if mobile::compact(vp) {
                    vp.width() - 24.
                } else {
                    BUILDING_PANEL_WIDTH
                };
                assert!((panel.width() - expected).abs() <= 2., "{panel:?}");
            };
            frame(vec![]);
            let (output, _, _, _) = frame(vec![]);
            check_panel_width();
            let first_card = position(&output, "Swarm Brood");
            let readouts = |label| {
                output
                    .shapes
                    .iter()
                    .filter_map(move |clipped| match &clipped.shape {
                        egui::Shape::Text(text) if text.galley.text() == label => {
                            let rect = text.visual_bounding_rect();
                            (rect.bottom() < first_card.y).then_some(rect.center())
                        }
                        _ => None,
                    })
            };
            assert!(readouts("31").any(|essence| {
                readouts("8")
                    .any(|points| points.x < essence.x && (points.y - essence.y).abs() < 1.)
            }));
            for label in ["Colony", "Swarm Brood", "Winged Brood", "Chitin Brood"] {
                position(&output, label);
            }
            frame(vec![Event::PointerMoved(first_card)]);
            frame(wheel(-1600.));
            let (scrolled, _, _, _) = frame(vec![]);
            let last_card = position(&scrolled, "Swarm Rush");
            assert!((first_card.y - last_card.y).abs() < 3.);
            frame(wheel(1600.));
            let (output, _, _, _) = frame(vec![]);
            assert_eq!(position(&output, "Swarm Brood"), first_card);
            assert!(!output.shapes.iter().any(|clipped| matches!(
                &clipped.shape,
                egui::Shape::Text(text) if matches!(
                    text.galley.text(),
                    "Swarm" | "Air" | "Armor" | "Evolution workers" | "Sample the pools" | "−" | "+"
                )
            )));
            let tab = position(&output, "Utility");
            frame(vec![Event::PointerMoved(tab), button(tab, true)]);
            frame(vec![button(tab, false)]);
            let (output, researched, balances, points) = frame(vec![]);
            check_panel_width();
            assert!(!researched);
            assert!(
                output.shapes.iter().any(|clipped| matches!(
                    &clipped.shape, egui::Shape::Rect(rect) if rect.fill_texture_id() == art
                )),
                "Missing card artwork at {size:?}"
            );
            let card = position(&output, project.spec().name);
            for attempt in 0..2 {
                frame(vec![Event::PointerMoved(card), button(card, true)]);
                let (_, researched, remaining, remaining_points) = frame(vec![button(card, false)]);
                assert!(researched, "attempt {attempt} at {size:?}");
                assert_eq!(remaining_points, points - project.spec().points);
                assert_eq!(
                    remaining,
                    [
                        balances[0],
                        balances[1],
                        balances[2] - project.spec().essence
                    ],
                );
            }
            frame(wheel(-1600.));
            let (scrolled, _, _, _) = frame(vec![]);
            position(&scrolled, "Guided Search");

            assert!(!scrolled.shapes.iter().any(|shape| {
                matches!(&shape.shape, egui::Shape::Text(text) if text.galley.text() == "Assault")
            }));
        }
    }

    #[test]
    fn hatchery_filters_the_roster_and_updates_counts_resources_and_breeding_capacity() {
        for size in [
            vec2(1360., 850.),
            vec2(1000., 800.),
            vec2(390., 740.),
            vec2(320., 660.),
        ] {
            let ctx = egui::Context::default();
            let vp = Rect::from_min_size(Pos2::ZERO, size);
            let mut battle = Battle::siege(Side::Hive);
            let mut ui = Interface::default();
            ui.hive_chamber = Some(Chamber::Hatchery);
            let portrait = egui::TextureId::User(1);
            ui.brood_texture = Some(portrait);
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
                    (hive.army_size(), hive.resources, hive.breeding_remaining()),
                    Approach::ALL.map(|approach| {
                        hive.army_at(Hatch {
                            kind: Kind::WoodAnt,
                            approach,
                        })
                    }),
                )
            };
            let bounds = |output: &egui::FullOutput, label: &str, area: Rect| {
                output
                    .shapes
                    .iter()
                    .find_map(|clipped| match &clipped.shape {
                        egui::Shape::Text(text) if text.galley.text() == label => {
                            let rect = text.visual_bounding_rect();
                            clipped
                                .clip_rect
                                .intersect(area)
                                .contains_rect(rect)
                                .then_some(rect)
                        }
                        _ => None,
                    })
            };
            let find = |output: &egui::FullOutput, label: &str| {
                bounds(output, label, vp).map(|rect| rect.center())
            };
            let position = |output: &egui::FullOutput, label: &str| {
                find(output, label).unwrap_or_else(|| panic!("{label} is clipped at {size:?}"))
            };
            let portrait_count = |output: &egui::FullOutput, label: &str| {
                let portrait_rect = output
                    .shapes
                    .iter()
                    .find_map(|clipped| match &clipped.shape {
                        egui::Shape::Rect(rect)
                            if rect.fill_texture_id() == portrait
                                && rect.rect.width() >= 72.
                                && clipped.clip_rect.contains_rect(rect.rect) =>
                        {
                            Some(rect.rect)
                        }
                        _ => None,
                    })
                    .expect("Missing brood portrait");
                let bottom_right = Rect::from_min_max(portrait_rect.center(), portrait_rect.max);
                bounds(output, label, bottom_right)
            };
            let click = |pos, pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            let shift_click = |pos, pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::SHIFT,
            };

            frame(vec![]);
            let (output, initial, initial_tunnels) = frame(vec![]);
            assert_eq!(initial.0, 5);
            assert_eq!(initial_tunnels, [2, 1, 1, 1]);
            let [biomass, resin, essence] = initial.1;
            let capacity = initial.2;
            for label in [
                "Unlocked",
                "Swarm",
                "Air",
                "Armor",
                "Bark ripper",
                "Silt widow",
                "Statistics",
                "Costs",
                "51",
                "8",
                "2%",
                "11.0",
                "SIZE",
                "THREAT",
                "COUNTER",
                "Ranged attacks can hit it before it closes in.",
            ] {
                position(&output, label);
            }
            let grit_visible = find(&output, "Grit gnawer").is_some();
            position(&output, Kind::WoodAnt.brood().description);
            for label in [
                "Purchase approach",
                "Buy",
                "Undo",
                "Undo today's purchases",
                "Level 1",
                "12 per hatch",
                "CROSSING",
                "Unlocked only",
                "Army total 0",
                "In army",
            ] {
                assert!(find(&output, label).is_none());
            }
            assert!(portrait_count(&output, "0").is_none());
            assert!(portrait_count(&output, "5").is_some());
            let header_capacity = position(&output, &capacity.to_string());
            let swarm = position(&output, "Swarm");
            let unlocked = position(&output, "Unlocked");
            assert!(unlocked.x < swarm.x && (unlocked.y - swarm.y).abs() < 5.);
            let armor = position(&output, "Armor");
            assert!(header_capacity.x > armor.x);
            assert_eq!(header_capacity.y > armor.y + 5., size.x < 550.);
            let plus = position(&output, "+");
            assert!(plus.x > position(&output, "Bark ripper").x);
            if size.x >= 1000. {
                let description = bounds(&output, Kind::WoodAnt.brood().description, vp).unwrap();
                let size_note = position(&output, "SIZE");
                let statistics = position(&output, "Statistics");
                let health = position(&output, "51");
                let costs = position(&output, "Costs");
                let cost = position(&output, "3");
                assert!(description.height() > 30.);
                assert!(description.right() < size_note.x && size_note.y < description.bottom());
                assert!(size_note.x < statistics.x && statistics.x < plus.x);
                assert!(statistics.y < health.y && health.y < costs.y && costs.y < cost.y);
                assert!((cost.x - health.x).abs() < 8.);
            }
            for i in 1..=2 {
                frame(vec![Event::PointerMoved(plus), click(plus, true)]);
                let (_, state, tunnels) = frame(vec![click(plus, false)]);
                assert_eq!(
                    state,
                    (
                        5 + i as usize,
                        [biomass - 3 * i, resin, essence],
                        capacity - i
                    )
                );
                assert_eq!(tunnels, [2, 2, i as usize, 1]);
            }
            let (output, _, _) = frame(vec![]);
            assert!(portrait_count(&output, "7").is_some());
            assert!(find(&output, "Army total 2").is_none());
            let remaining = position(&output, &(capacity - 2).to_string());
            assert!(remaining.distance(header_capacity) < 5.);
            let minus = position(&output, "−");
            let quantity = Rect::from_min_max(minus - vec2(0., 10.), plus + vec2(0., 10.));
            assert!(bounds(&output, "7", quantity).is_some());
            frame(vec![Event::PointerMoved(minus), click(minus, true)]);
            let (_, state, tunnels) = frame(vec![click(minus, false)]);
            assert_eq!(state, (6, [biomass - 3, resin, essence], capacity - 1));
            assert_eq!(tunnels, [2, 2, 1, 1]);
            assert!(portrait_count(&frame(vec![]).0, "6").is_some());

            frame(vec![
                Event::ModifiersChanged(Modifiers::SHIFT),
                Event::PointerMoved(plus),
                shift_click(plus, true),
            ]);
            let (_, shifted, tunnels) = frame(vec![shift_click(plus, false)]);
            assert_eq!(shifted, (11, [biomass - 18, resin, essence], capacity - 6));
            assert_eq!(tunnels, [3, 3, 3, 2]);
            frame(vec![Event::PointerMoved(minus), shift_click(minus, true)]);
            let (_, shifted, tunnels) = frame(vec![shift_click(minus, false)]);
            assert_eq!(shifted, state);
            assert_eq!(tunnels, [2, 2, 1, 1]);
            frame(vec![Event::ModifiersChanged(Modifiers::NONE)]);

            if !grit_visible {
                frame(vec![Event::PointerMoved(plus)]);
                for phase in [
                    egui::TouchPhase::Start,
                    egui::TouchPhase::Move,
                    egui::TouchPhase::End,
                ] {
                    frame(vec![Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: vec2(0., -220.),
                        phase,
                        modifiers: Modifiers::NONE,
                    }]);
                }
                position(&frame(vec![]).0, "Grit gnawer");
            }

            let (output, _, _) = frame(vec![]);
            let swarm = position(&output, "Swarm");
            frame(vec![Event::PointerMoved(swarm), click(swarm, true)]);
            let (filtered, _, _) = frame(vec![click(swarm, false)]);
            assert!(find(&filtered, "Bark ripper").is_none());
            position(&filtered, "Gallowhorn");
            position(&filtered, "Cinder lance");
            if size.x >= 1000. {
                position(&filtered, Kind::FireWasp.brood().description);
                position(&filtered, "ABILITY");
                position(&filtered, crate::hive::Trait::Needles.name());
            }
            let air = position(&filtered, "Air");
            frame(vec![Event::PointerMoved(air), click(air, true)]);
            let (armor_only, _, _) = frame(vec![click(air, false)]);
            assert!(find(&armor_only, "Cinder lance").is_none());
            let needed = Evolution::ChitinBrood.spec().name;
            position(&armor_only, &format!("Requires {needed}"));
            let locked_plus = position(&armor_only, "+");
            frame(vec![
                Event::PointerMoved(locked_plus),
                click(locked_plus, true),
            ]);
            assert_eq!(frame(vec![click(locked_plus, false)]).1, state);

            frame(vec![Event::PointerMoved(unlocked), click(unlocked, true)]);
            let (filtered, _, _) = frame(vec![click(unlocked, false)]);
            assert!(find(&filtered, "Gallowhorn").is_none());
            position(&filtered, "No unlocked brood in the selected types");
            assert!(find(&filtered, "Army total 1").is_none());

            frame(vec![Event::PointerMoved(swarm), click(swarm, true)]);
            let (filtered, _, _) = frame(vec![click(swarm, false)]);
            position(&filtered, "Bark ripper");
            assert!(find(&filtered, "Gallowhorn").is_none());
            assert!(portrait_count(&filtered, "6").is_some());

            let minus = position(&filtered, "−");
            frame(vec![Event::PointerMoved(minus), click(minus, true)]);
            let (_, state, _) = frame(vec![click(minus, false)]);
            assert_eq!(state, initial);
            let (output, _, _) = frame(vec![]);
            assert!(portrait_count(&output, "5").is_some());
            assert!(portrait_count(&output, "0").is_none());
        }
    }

    #[test]
    fn chambers_highlight_and_open_building_sized_panels_that_dismiss_on_outside_click() {
        for (size, scale) in [
            (vec2(1360., 850.), 1.),
            (vec2(2040., 1275.), 1.5),
            (vec2(390., 740.), 1.),
        ] {
            let ctx = egui::Context::default();
            let vp = Rect::from_min_size(Pos2::ZERO, size);
            let texture = egui::TextureId::User(1);
            let mut interface = Interface::default();
            interface.chamber_art[0] = Some(texture);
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
                    .enumerate()
                    .filter_map(|(index, clipped)| match &clipped.shape {
                        egui::Shape::Text(text)
                            if Chamber::ALL
                                .iter()
                                .any(|chamber| text.galley.text() == chamber.name())
                                && text.galley.job.sections[0].format.font_id.size
                                    == 13. * scale =>
                        {
                            assert!(clipped.clip_rect.contains_rect(text.visual_bounding_rect()));
                            assert!(output.shapes[..index].iter().any(|shape| matches!(
                                &shape.shape, egui::Shape::Mesh(mesh) if mesh.texture_id == texture
                            )));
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
                            if mesh.texture_id == texture
                                && mesh.vertices.iter().any(|vertex| vertex.color.r() > 223))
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
            for chamber in Chamber::ALL
                .into_iter()
                .filter(|&chamber| chamber != Chamber::Culture)
            {
                let pos = colony::starting_room_center(vp, chamber);
                assert_eq!(
                    frame(vec![Event::PointerMoved(pos)]),
                    (vec![chamber.name().to_owned()], 1, None)
                );
                frame(vec![click(pos, true)]);
                assert_eq!(frame(vec![click(pos, false)]).2, Some(chamber));
                frame(vec![]);
                let transform = ctx
                    .layer_transform_to_global(egui::LayerId::new(egui::Order::Middle, panel_id))
                    .unwrap_or_default();
                let panel = transform * ctx.memory(|memory| memory.area_rect(panel_id)).unwrap();
                let bounds = inspector_bounds(vp, Phase::Day);
                let expected = if mobile::compact(vp) {
                    bounds.size()
                } else {
                    vec2(BUILDING_PANEL_WIDTH, 600.) * scale
                };
                assert!(panel.center().distance(bounds.center()) <= 1.);
                assert!(
                    (panel.size() - expected).abs().max_elem() <= 2.,
                    "{chamber:?} at {size:?}: {panel:?}"
                );
                let inside = panel.right_bottom() - vec2(40., 25.);
                frame(vec![Event::PointerMoved(inside), click(inside, true)]);
                assert_eq!(frame(vec![click(inside, false)]).2, Some(chamber));

                let outside = vp.lerp_inside(vec2(0.01, 0.14));
                assert_eq!(
                    frame(vec![Event::PointerMoved(outside), click(outside, true)]),
                    (vec![], 0, Some(chamber))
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
                let mut entered = None;
                let mut output = ctx.run_ui(
                    RawInput {
                        screen_rect: Some(vp),
                        events,
                        ..Default::default()
                    },
                    |view| {
                        let (selected, hover) = side_picker(view.ctx(), vp, &mut interface);
                        assert!(selected.is_none());
                        entered = hover;
                    },
                );
                output.textures_delta.clear();
                (output, interface.front == Front::Menu, entered)
            };

            frame(vec![]);
            let (output, _, _) = frame(vec![]);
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
            label_rect("Choose your side");
            let outpost = label_rect("Outpost").center();
            let hive = label_rect("Hive").center();
            assert_eq!(
                frame(vec![Event::PointerMoved(outpost)]).2,
                Some(Side::Outpost)
            );
            assert_eq!(frame(vec![]).2, None);
            assert_eq!(frame(vec![Event::PointerMoved(hive)]).2, Some(Side::Hive));
            assert_eq!(frame(vec![Event::PointerGone]).2, None);
            assert_eq!(frame(vec![Event::PointerMoved(hive)]).2, Some(Side::Hive));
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
            interface.front = Front::Sides;
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(vp),
                    events: vec![Event::Key {
                        key: egui::Key::Escape,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: Modifiers::NONE,
                    }],
                    ..Default::default()
                },
                |view| {
                    side_picker(view.ctx(), vp, &mut interface);
                },
            );
            output.textures_delta.clear();
            assert!(interface.front == Front::Menu);
        }
    }
}

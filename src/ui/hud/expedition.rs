use crate::combat::orders::FortOrder;
use bevy_egui::egui::{self, Align2, Color32, FontId, Id, RichText, Stroke, TextureId};

use crate::{
    combat::Battle,
    hive::Side,
    outposts::expeditions::Route,
    ui::{
        controls::HUD_INSET,
        interface::{ACCENT, BORDER, INK, Interface, MUTED, action_surface, window_frame},
        mobile,
    },
};

use super::{
    BALANCE_SIZE, Glyph, RIGHT_HUD_TOP, glyph, inspector_balances, inspector_header_row, status,
};

const REWARD: Color32 = Color32::from_rgb(175, 205, 143);
const RISK: Color32 = Color32::from_rgb(240, 129, 121);
pub(in crate::ui) const FOOT_DEPARTURE_CALLOUT_SECS: f32 = 4.55;

pub(super) fn draw(view: &mut egui::Ui, battle: &mut Battle, ui: &mut Interface, height: f32) {
    let body_top = view.cursor().top();
    let row = inspector_header_row(view);
    if battle.expeditions.has_active() {
        view.new_child(
            egui::UiBuilder::new()
                .max_rect(row)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        )
        .label(
            RichText::new("Expedition in progress")
                .color(ACCENT)
                .size(15.)
                .strong(),
        );
    }
    inspector_balances(
        view,
        view.make_persistent_id("expedition-crew"),
        row,
        ACCENT,
        BALANCE_SIZE + 1.,
        &[(
            Glyph::Soldier,
            battle.expedition_crew().to_string(),
            "Soldiers available for expeditions",
        )],
    );

    let remaining_height = height - (view.cursor().top() - body_top);
    let mut launch = None;
    mission_cards(
        view,
        Route::ALL,
        height,
        remaining_height,
        |card, route, compact, card_height| {
            if route_card(
                card,
                battle,
                route,
                ui.expedition_textures[route as usize],
                compact,
                card_height,
            ) {
                launch = Some(route);
            }
        },
    );

    if let Some(route) = launch
        && battle.issue_fort(FortOrder::Launch(route))
    {
        ui.dispatch_sound = Some(Side::Outpost);
        ui.selected = None;
        ui.hovered = None;
    }
}

pub(in crate::ui) fn mission_cards<R: Copy, const N: usize>(
    view: &mut egui::Ui,
    routes: [R; N],
    panel_height: f32,
    remaining_height: f32,
    mut draw_card: impl FnMut(&mut egui::Ui, R, bool, f32),
) {
    let compact = panel_height < 425.;
    if view.available_width() >= 630. {
        let card_height = (remaining_height - 6.).max(0.);
        view.spacing_mut().item_spacing.x = 12.;
        view.columns(N, |columns| {
            for (column, route) in columns.iter_mut().zip(routes) {
                draw_card(column, route, compact, card_height);
            }
        });
    } else {
        for route in routes {
            draw_card(view, route, compact, 0.);
        }
    }
}

fn route_card(
    view: &mut egui::Ui,
    battle: &Battle,
    route: Route,
    art: Option<TextureId>,
    compact: bool,
    card_height: f32,
) -> bool {
    let spec = route.spec();
    let active = battle.expeditions.routes[route as usize].as_ref();
    let (can_launch, fuel) = battle.quote_expedition(route);
    let [
        [ammo_low, fuel_low, scrap_low],
        [ammo_high, fuel_high, scrap_high],
    ] = route.supply_range();
    let tech_chance = battle.expedition_tech_chance(route);
    let crew = battle.expedition_crew();
    let missing = format!("{:.1}", 100. * route.missing_chance());
    let missing = missing.trim_end_matches(".0");
    let casualties = 100. * Route::CASUALTY_CHANCE;
    mission_card(view, art, compact, card_height, |view| {
        view.label(
            RichText::new(spec.name)
                .color(INK)
                .size(if compact { 18. } else { 21. })
                .strong(),
        );
        let timing = if let Some(departure) = active {
            return_eta(departure.return_window(route, battle.night))
        } else {
            let (short, long) = battle.expedition_days(route).into_inner();
            if short == long {
                format!("{short} day")
            } else {
                format!("{short}–{long} days")
            }
        };
        view.label(RichText::new(timing).size(14.).color(ACCENT));
        if !compact {
            view.separator();
        }
        view.label(RichText::new("Commit and risk").color(INK).strong());
        view.horizontal_wrapped(|view| {
            for (icon, cost, available, name) in [
                (Glyph::Soldier, spec.crew, crew, "soldiers"),
                (Glyph::Ammo, spec.ammo, battle.ammo, "ammo"),
                (Glyph::Fuel, fuel, battle.fuel, "fuel"),
            ] {
                let detail = if active.is_none() && cost > available {
                    format!("{cost} {name} required, {available} available")
                } else {
                    format!("{cost} {name} required")
                };
                readout(view, icon, cost.to_string(), detail);
            }
        });
        view.horizontal_wrapped(|view| {
            readout(
                view,
                Glyph::Skull,
                format!("{missing}%"),
                format!("{missing}% chance the entire crew goes missing"),
            );
            readout(
                view,
                Glyph::Health,
                format!("{casualties:.0}%"),
                format!("{casualties:.0}% chance of casualties on return"),
            );
        });
        if !compact {
            view.separator();
        }
        view.label(RichText::new("Recover on return").color(INK).strong());
        view.horizontal_wrapped(|view| {
            view.spacing_mut().item_spacing.x = 9.;
            for (icon, low, high, name) in [
                (Glyph::Ammo, ammo_low, ammo_high, "ammo"),
                (Glyph::Fuel, fuel_low, fuel_high, "fuel"),
                (Glyph::Scrap, scrap_low, scrap_high, "scrap"),
            ] {
                let range = format!("{low}–{high}");
                let detail = format!("{range} {name} on return");
                readout(view, icon, range, detail);
            }
        });
        let tech_percent = format!("{:.0}%", tech_chance * 100.);
        let tech_detail = if tech_chance > 0. {
            format!("{tech_percent} chance to discover one technology if the crew returns")
        } else if battle.has_undiscovered_technologies() {
            "Remaining technologies still have unmet prerequisites".to_owned()
        } else {
            "All technologies discovered".to_owned()
        };
        let (recruit_min, recruit_max) = route.recruit_range().into_inner();
        let recruit_chance = format!("{:.0}%", spec.recruit_chance * 100.);
        let recruit_detail = format!(
            "{recruit_chance} chance to bring back {recruit_min}–{recruit_max} survivors if the crew returns"
        );
        view.horizontal_wrapped(|view| {
            readout(view, Glyph::Research, tech_percent, tech_detail);
            readout(
                view,
                Glyph::Survivors,
                format!("{recruit_min}–{recruit_max} ({recruit_chance})"),
                recruit_detail,
            );
        });
        MissionAction {
            name: spec.name,
            enabled: can_launch,
            blocker: battle.expeditions.has_active().then_some(
                "An expedition is already in progress. Only one can be active at a time.",
            ),
        }
    })
}

pub(in crate::ui) struct MissionAction<'a> {
    pub name: &'a str,
    pub enabled: bool,
    pub blocker: Option<&'a str>,
}

pub(in crate::ui) fn mission_card<'a>(
    view: &mut egui::Ui,
    art: Option<TextureId>,
    compact: bool,
    card_height: f32,
    details: impl FnOnce(&mut egui::Ui) -> MissionAction<'a>,
) -> bool {
    let width = (view.available_width() - 22.).max(1.);
    let padding = if compact { 7 } else { 10 };
    let inner_height = card_height - 2. * (f32::from(padding) + 1.);
    let button_height = if compact { 40. } else { 46. };
    let (cover_limit, details_height) = if compact {
        (57_f32, 245.)
    } else if width < 256. {
        // The larger supply ranges can wrap onto a second row.
        (175_f32, 325.)
    } else {
        (175_f32, 310.)
    };
    let cover_height = if card_height > 0. {
        // Keep room for the stats and Send button in short panels.
        cover_limit.min((card_height - details_height).max(32.))
    } else {
        cover_limit
    }
    .min(width * 0.5);

    egui::Frame::new()
        .fill(Color32::from_rgb(29, 35, 31))
        .corner_radius(8)
        .stroke(Stroke::new(1., BORDER))
        .inner_margin(egui::Margin::symmetric(10, padding))
        .show(view, |view| {
            view.set_width(width);
            view.style_mut().override_font_id = Some(FontId::proportional(13.));
            view.spacing_mut().item_spacing.y = if compact { 2. } else { 6. };
            let top = view.cursor().top();
            mission_cover(view, art, width, cover_height);
            view.add_space(3.);
            let action = details(view);
            let remaining = inner_height - (view.cursor().top() - top) - button_height;
            view.add_space(remaining.max(if compact { 2. } else { 5. }));
            mission_send(view, action, width, button_height)
        })
        .inner
}

fn mission_cover(view: &mut egui::Ui, art: Option<TextureId>, width: f32, height: f32) {
    let size = egui::vec2(width, height);
    if let Some(art) = art {
        let crop = (0.5 - height / width).max(0.);
        let uv = egui::Rect::from_min_max(egui::pos2(0., crop), egui::pos2(1., 1. - crop));
        view.add(egui::Image::new((art, size)).uv(uv).corner_radius(4));
    } else {
        view.allocate_space(size);
    }
}

fn mission_send(view: &mut egui::Ui, action: MissionAction<'_>, width: f32, height: f32) -> bool {
    let MissionAction {
        name,
        enabled,
        blocker,
    } = action;
    let (rect, mut response, color) = action_surface(view, enabled, true, width, height);
    let painter = view.painter();
    let label = painter.layout_no_wrap("Send".to_owned(), FontId::proportional(16.), color);
    let left = rect.center() - egui::vec2((22. + label.size().x) / 2., 0.);
    glyph(painter, left + egui::vec2(8., 0.), Glyph::Send, color, 0.9);
    painter.galley(left + egui::vec2(22., -label.size().y / 2.), label, color);
    let mut title = format!("Send {name}");
    if let Some(reason) = blocker {
        title.push_str(". ");
        title.push_str(reason);
        response = response.on_hover_text(reason);
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, &title));
    enabled && response.clicked()
}

pub(in crate::ui) fn readout(view: &mut egui::Ui, icon: Glyph, value: String, description: String) {
    colored_readout(view, icon, value, description, 14., INK);
}

fn colored_readout(
    view: &mut egui::Ui,
    icon: Glyph,
    value: String,
    description: String,
    size: f32,
    color: Color32,
) {
    let wrap_width = if view.layout().is_vertical() {
        (view.available_width() - 20.).max(1.)
    } else {
        f32::INFINITY
    };
    let painter = view.painter();
    let number = painter.layout(value, FontId::proportional(size), color, wrap_width);
    let height = 17_f32.max(number.size().y);
    let (rect, response) = view.allocate_exact_size(
        egui::vec2(20. + number.size().x, height),
        egui::Sense::hover(),
    );
    let left = rect.left_center();
    let painter = view.painter();
    glyph(painter, left + egui::vec2(8., 0.), icon, color, 0.85);
    painter.galley(left + egui::vec2(20., -number.size().y / 2.), number, color);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &description));
    response.on_hover_text(description);
}

#[test]
fn crew_balance_matches_workshop_alignment() {
    use crate::outposts::fort::Site;

    let ctx = egui::Context::default();
    let mut battle = Battle::new(true);
    battle.population = 30;
    battle.scrap = battle.expedition_crew();
    let count = battle.scrap.to_string();
    let mut ui = Interface::default();

    for (size, same_row) in [([760., 570.], true), ([390., 844.], false)] {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size.into());
        let mut balance = |site| {
            let mut draw = || {
                ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(screen),
                        ..Default::default()
                    },
                    |_| super::inspector(&ctx, screen, &mut battle, &mut ui, site),
                )
            };
            draw().textures_delta.clear();
            draw()
                .shapes
                .into_iter()
                .find_map(|clipped| match clipped.shape {
                    egui::Shape::Text(text) if text.galley.text() == count => {
                        assert!(clipped.clip_rect.contains_rect(text.visual_bounding_rect()));
                        let bounds = text.galley.rect.translate(text.pos.to_vec2());
                        let font = text.galley.job.sections[0].format.font_id.clone();
                        Some((bounds.right_center(), font))
                    }
                    _ => None,
                })
                .unwrap()
        };
        let (crew, crew_font) = balance(Site::Garage);
        let (scrap, scrap_font) = balance(Site::Workshop);
        assert_eq!(crew.x, scrap.x, "{size:?}");
        if same_row {
            assert_eq!(crew.y, scrap.y, "{size:?}");
        }
        assert_eq!(crew_font, FontId::monospace(scrap_font.size + 1.));
    }
}

#[test]
fn route_cards_fill_the_garage_with_aligned_send_buttons() {
    use crate::outposts::fort::Site;

    for size in [[1360., 850.], [900., 664.], [760., 664.], [760., 570.]] {
        let mut battle = Battle::new(true);
        battle.population = 30;
        battle.fuel = 300;
        let mut ui = Interface::default();
        let ctx = egui::Context::default();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size.into());
        let mut frame = |events| {
            ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(screen),
                    events,
                    ..Default::default()
                },
                |_| super::inspector(&ctx, screen, &mut battle, &mut ui, Site::Garage),
            )
        };
        frame(vec![]).textures_delta.clear();
        let output = frame(vec![]);
        let visible_labels: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|clipped| {
                let egui::Shape::Text(text) = &clipped.shape else {
                    return None;
                };
                let bounds = text.visual_bounding_rect();
                clipped
                    .clip_rect
                    .contains_rect(bounds.expand2(egui::vec2(0., 10.)))
                    .then_some((text.galley.text(), bounds, clipped.clip_rect))
            })
            .collect();
        let send_labels: Vec<_> = visible_labels
            .iter()
            .filter(|(label, _, _)| *label == "Send")
            .collect();
        assert_eq!(send_labels.len(), Route::ALL.len(), "{size:?}");
        for (_, bounds, clip) in &send_labels {
            assert!(
                (bounds.center().y - send_labels[0].1.center().y).abs() < 1.,
                "Send labels are misaligned at {size:?}: {send_labels:?}"
            );
            assert!(
                clip.bottom() - bounds.bottom() <= 48.,
                "Unused space below the cards at {size:?}: {send_labels:?}"
            );
        }
        for expected in [
            "1–2 days",
            "2–3 days",
            "3–4 days",
            "40%",
            "60%",
            "80%",
            "252–924",
            "252–588",
            "168–504",
            "1–2 (35%)",
            "3–6 (60%)",
            "9–18 (90%)",
        ] {
            assert!(
                visible_labels
                    .iter()
                    .any(|(label, _, _)| *label == expected),
                "{expected} is clipped at {size:?}"
            );
        }
        let pos = send_labels[0].1.center();
        let click = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(vec![egui::Event::PointerMoved(pos), click(true)]);
        frame(vec![click(false)]);
        assert_eq!(ui.dispatch_sound, Some(Side::Outpost));
    }
}

#[test]
fn expedition_tech_tooltip_shows_when_all_technologies_are_discovered() {
    use crate::outposts::{fort::Site, research::Research};

    let ctx = egui::Context::default();
    ctx.global_style_mut(|style| {
        style.interaction.tooltip_delay = 0.;
        style.interaction.show_tooltips_only_when_still = false;
    });
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1360., 850.));
    let mut battle = Battle::new(true);
    for project in Research::ALL {
        if project.available_in_workshop() {
            battle.mark_researched(project);
        }
    }
    let mut ui = Interface::default();
    let mut frame = |events| {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            },
            |_| super::inspector(&ctx, screen, &mut battle, &mut ui, Site::Garage),
        );
        output.textures_delta.clear();
        output
    };
    frame(Vec::new());
    let positions: Vec<_> = frame(Vec::new())
        .shapes
        .into_iter()
        .filter_map(|clipped| match clipped.shape {
            egui::Shape::Text(text) if text.galley.text() == "0%" => {
                Some(text.visual_bounding_rect().center())
            }
            _ => None,
        })
        .collect();
    assert_eq!(positions.len(), Route::ALL.len());
    frame(vec![egui::Event::PointerMoved(positions[0])]);
    assert!(frame(Vec::new()).shapes.iter().any(|clipped| {
        matches!(&clipped.shape, egui::Shape::Text(text) if text.galley.text() == "All technologies discovered")
    }));
}

#[test]
fn dispatched_recon_shows_its_return_window_and_blocks_send_in_the_garage() {
    use crate::outposts::{fort::Site, research::Research};

    let ctx = egui::Context::default();
    ctx.global_style_mut(|style| {
        style.interaction.tooltip_delay = 0.;
        style.interaction.show_tooltips_only_when_still = false;
    });
    let mut battle = Battle::new(true);
    battle.night = 3;
    battle.population = 30;
    battle.fuel = 300;
    battle.scrap = 200;
    battle.research_points = 30;
    for research in [
        Research::Jeep,
        Research::RouteMapping,
        Research::FieldRecovery,
    ] {
        battle.complete_research(research);
    }
    let route = Route::Recon;
    assert!(battle.issue_fort(FortOrder::Launch(route)));
    let window = battle.expeditions.routes[route as usize]
        .as_ref()
        .unwrap()
        .return_window(route, battle.night);
    let mut ui = Interface::default();
    for (size, in_garage) in [
        ([1360., 850.], false),
        ([390., 844.], false),
        ([1360., 850.], true),
        ([390., 844.], true),
    ] {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size.into());
        let mut frame = |events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(screen),
                    events,
                    ..Default::default()
                },
                |_| {
                    if in_garage {
                        super::inspector(&ctx, screen, &mut battle, &mut ui, Site::Garage);
                    } else {
                        callout(&ctx, route.spec().name, window);
                    }
                },
            );
            output.textures_delta.clear();
            output
        };
        frame(Vec::new());
        let output = frame(Vec::new());
        let has_label = |output: &egui::FullOutput, label| {
            output.shapes.iter().any(|clipped| {
                matches!(
                    &clipped.shape,
                    egui::Shape::Text(text) if text.galley.text() == label
                        && clipped.clip_rect.contains_rect(text.visual_bounding_rect())
                )
            })
        };
        if in_garage {
            assert!(has_label(&output, "Expedition in progress"));
        } else {
            assert!(has_label(&output, "Deep recon dispatched"));
            assert!(has_label(&output, "Returns day 5–6"));
            let toast =
                ctx.memory(|memory| memory.area_rect(Id::new("expedition-departure")).unwrap());
            let (inset, top) = if mobile::compact(screen) {
                (mobile::INSET, 108.)
            } else {
                (HUD_INSET, RIGHT_HUD_TOP)
            };
            assert_eq!(toast.right(), screen.right() - inset);
            assert_eq!(toast.top(), screen.top() + top);
            assert!(screen.contains_rect(toast));
        }
        if in_garage && size[0] > 720. {
            assert!(has_label(&output, "Returns day 5–6"));
            assert!(has_label(&output, "88%"));
            let send_buttons: Vec<_> = output
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    egui::Shape::Text(text) if text.galley.text() == "Send" => {
                        Some(text.visual_bounding_rect().center())
                    }
                    _ => None,
                })
                .collect();
            assert_eq!(send_buttons.len(), Route::ALL.len());
            for position in send_buttons {
                frame(vec![egui::Event::PointerMoved(position)]);
                let hovered = frame(Vec::new());
                assert!(
                    has_label(
                        &hovered,
                        "An expedition is already in progress. Only one can be active at a time."
                    ),
                    "Missing expedition tooltip at {position:?}"
                );
                frame(vec![egui::Event::PointerGone]);
            }
        }
    }
}

pub(in crate::ui) fn return_eta((earliest, latest): (u32, u32)) -> String {
    if earliest == latest {
        format!("Returns day {earliest}")
    } else {
        format!("Returns day {earliest}–{latest}")
    }
}

pub(in crate::ui) fn toast_area(id: Id, vp: egui::Rect) -> (egui::Area, f32) {
    let inset = if mobile::compact(vp) {
        mobile::INSET
    } else {
        HUD_INSET
    };
    let top = if mobile::stack_status(vp) {
        108.
    } else {
        RIGHT_HUD_TOP.max(status::desktop_bottom(vp) + 8.)
    };
    let width = 344_f32.min(vp.width() - 2. * inset);
    let area = egui::Area::new(id)
        .anchor(Align2::RIGHT_TOP, [-inset, top])
        .order(egui::Order::Foreground)
        .fade_in(false);
    (area, width)
}

pub(in crate::ui) fn callout(ctx: &egui::Context, crew: &str, return_window: (u32, u32)) -> f32 {
    let (area, width) = toast_area(Id::new("expedition-departure"), ctx.content_rect());
    area.interactable(false)
        .show(ctx, |view| {
            view.set_max_width(width);
            window_frame()
                .inner_margin(egui::Margin::symmetric(16, 8))
                .show(view, |view| {
                    view.set_width(view.available_width().min(212.));
                    view.label(
                        RichText::new(format!("{crew} dispatched"))
                            .color(ACCENT)
                            .size(17.)
                            .strong(),
                    );
                    view.label(RichText::new(return_eta(return_window)).color(MUTED));
                });
        })
        .response
        .rect
        .bottom()
}

pub(super) fn return_toasts(
    ctx: &egui::Context,
    vp: egui::Rect,
    ui: &mut Interface,
) -> Option<f32> {
    if ui.expedition_toasts.is_empty() {
        return None;
    }

    let compact = mobile::compact(vp);
    let (area, width) = toast_area(Id::new("expedition-returns"), vp);
    let padding = if compact { 9 } else { 12 };
    let line_size = if compact { 14. } else { 15. };
    let bottom = area
        .show(ctx, |view| {
            view.spacing_mut().item_spacing.y = 6.;
            ui.expedition_toasts.retain(|toast| {
                let result = &toast.result;
                let spec = result.route.spec();
                let art = ui.expedition_textures[result.route as usize];
                let [ammo, fuel, scrap] = result.resources;
                let ammo_spent = result.ammo_spent;
                let cover_width = if art.is_some() {
                    let limit = if compact { 86_f32 } else { 112. };
                    limit.min(width * 0.33).round() as i8
                } else {
                    0
                };
                let margin = egui::Margin {
                    left: cover_width + padding,
                    right: padding,
                    top: padding,
                    bottom: padding,
                };
                let draw = |view: &mut egui::Ui| {
                    view.set_width(width - f32::from(margin.left) - f32::from(margin.right) - 2.);
                    view.spacing_mut().item_spacing.y = if compact { 1. } else { 2. };
                    view.style_mut().interaction.selectable_labels = false;
                    view.label(
                        RichText::new("Expedition returned")
                            .color(ACCENT)
                            .size(if compact { 18. } else { 21. })
                            .strong(),
                    );
                    view.label(RichText::new(spec.name).color(INK).size(line_size).strong());
                    view.separator();
                    view.columns(2, |columns| {
                        let readout = |view: &mut egui::Ui, icon, value, description, color| {
                            colored_readout(view, icon, value, description, line_size, color);
                        };
                        let recovered = &mut columns[0];
                        recovered.label(RichText::new("Recovered").color(INK).strong());
                        for (icon, amount, label) in [
                            (Glyph::Ammo, ammo, "ammo"),
                            (Glyph::Fuel, fuel, "fuel"),
                            (Glyph::Scrap, scrap, "scrap"),
                        ] {
                            let color = if amount > 0 { REWARD } else { MUTED };
                            readout(
                                recovered,
                                icon,
                                format!("+{amount}"),
                                format!("+{amount} {label}"),
                                color,
                            );
                        }
                        let costs = &mut columns[1];
                        costs.label(RichText::new("Costs").color(INK).strong());
                        readout(
                            costs,
                            Glyph::Ammo,
                            format!("−{ammo_spent}"),
                            format!("−{ammo_spent} ammo"),
                            RISK,
                        );
                        if let Some(fuel) = result.fuel_spent {
                            readout(
                                costs,
                                Glyph::Fuel,
                                format!("−{fuel}"),
                                format!("−{fuel} fuel"),
                                RISK,
                            );
                        } else {
                            readout(
                                costs,
                                Glyph::Fuel,
                                "—".to_owned(),
                                "Fuel unrecorded".to_owned(),
                                MUTED,
                            );
                        }
                        if result.lost > 0 {
                            let unit = if result.lost == 1 {
                                "soldier"
                            } else {
                                "soldiers"
                            };
                            readout(
                                costs,
                                Glyph::Soldier,
                                format!("−{}", result.lost),
                                format!("{} {unit} lost", result.lost),
                                RISK,
                            );
                        }
                    });
                    let (technology, description, color) = match result.technology {
                        Some(research) => {
                            let name = research.spec().name;
                            (name, format!("Discovered {name}"), REWARD)
                        }
                        None => ("+0", "No technology discovered".to_owned(), MUTED),
                    };
                    colored_readout(
                        view,
                        Glyph::Research,
                        technology.to_owned(),
                        description,
                        line_size,
                        color,
                    );
                };
                let toast = view.scope_builder(
                    egui::UiBuilder::new()
                        .id_salt((result.route as usize, toast.expires_at))
                        .sense(egui::Sense::click()),
                    |view| {
                        let card = window_frame().inner_margin(margin).show(view, draw);
                        if let Some(art) = art {
                            let inner = card.response.rect.shrink(1.);
                            let size = egui::vec2(f32::from(cover_width), inner.height());
                            let cover = egui::Rect::from_min_size(inner.min, size);
                            let visible = (size.x / (size.y * 2.)).min(1.);
                            let focus = match result.route {
                                Route::Scout => 0.27,
                                Route::Convoy => 0.57,
                                Route::Recon => 0.29,
                            };
                            let crop_left = (focus - visible * 0.5).clamp(0., 1. - visible);
                            let uv = egui::Rect::from_min_size(
                                egui::pos2(crop_left, 0.),
                                egui::vec2(visible, 1.),
                            );
                            egui::Image::new((art, size))
                                .uv(uv)
                                .corner_radius(egui::CornerRadius {
                                    nw: 7,
                                    sw: 7,
                                    ..Default::default()
                                })
                                .paint_at(view, cover);
                        }
                    },
                );
                !toast
                    .response
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
            });
        })
        .response
        .rect
        .bottom();
    Some(bottom)
}

#[test]
fn expedition_toast_shows_rewards_and_costs_at_the_top_right() {
    use crate::{
        outposts::{expeditions::ExpeditionReturn, research::Research},
        ui::interface::ExpeditionToast,
    };

    let ctx = egui::Context::default();
    ctx.global_style_mut(|style| {
        style.interaction.tooltip_delay = 0.;
        style.interaction.show_tooltips_only_when_still = false;
    });
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(300., 280.));
    let textures = [TextureId::User(1), TextureId::User(2), TextureId::User(3)];
    let mut ui = Interface::default();
    ui.expedition_textures = textures.map(Some);
    ui.expedition_toasts.push(ExpeditionToast {
        result: ExpeditionReturn {
            route: Route::Scout,
            jeep: false,
            crew: 2,
            lost: 0,
            ammo_spent: 18,
            fuel_spent: Some(28),
            resources: [72, 54, 42],
            technology: None,
            recruits: 1,
        },
        expires_at: std::time::Duration::from_millis(2500),
    });
    let frame = |ui: &mut Interface, screen, events| {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            },
            |_| {
                return_toasts(&ctx, screen, ui);
            },
        );
        output.textures_delta.clear();
        output
    };
    frame(&mut ui, screen, Vec::new());
    for (route, lost, ammo_spent, fuel_spent, costs, technology) in [
        (Route::Scout, 0, 18, Some(28), &["−18", "−28"][..], None),
        (
            Route::Convoy,
            1,
            34,
            Some(45),
            &["−34", "−45", "−1"][..],
            Some(Research::CommunityOutreach),
        ),
        (Route::Scout, 0, 18, None, &["−18", "—"][..], None),
    ] {
        let result = &mut ui.expedition_toasts[0].result;
        result.route = route;
        result.crew = route.spec().crew;
        result.lost = lost;
        result.ammo_spent = ammo_spent;
        result.fuel_spent = fuel_spent;
        result.technology = technology;
        let output = frame(&mut ui, screen, Vec::new());
        let text: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) => Some(text),
                _ => None,
            })
            .collect();
        let expected = [
            "Expedition returned",
            route.spec().name,
            "Recovered",
            "+72",
            "+54",
            "+42",
            "Costs",
        ]
        .into_iter()
        .chain(costs.iter().copied())
        .chain([technology.map_or("+0", |research| research.spec().name)])
        .collect::<Vec<_>>();
        assert_eq!(
            text.iter()
                .map(|text| text.galley.text())
                .collect::<Vec<_>>(),
            expected,
        );
        for cost in text
            .iter()
            .filter(|text| text.galley.text().starts_with('−'))
        {
            assert_eq!(cost.galley.job.sections[0].format.color, RISK);
        }

        let art = output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(rect) if rect.fill_texture_id() == textures[route as usize] => {
                    Some(rect.rect)
                }
                _ => None,
            })
            .unwrap();
        let title = text[0].visual_bounding_rect();
        let route_name = text[1].visual_bounding_rect();
        let recovered = text[2].visual_bounding_rect();
        assert_eq!(text[0].galley.rows.len(), 1);
        assert!(art.right() < title.left() && art.right() < route_name.left());
        assert!(title.bottom() < route_name.top());
        assert!(route_name.bottom() < recovered.top());
        let area = ctx.memory(|memory| memory.area_rect(Id::new("expedition-returns")).unwrap());
        assert_eq!(art.left(), area.left() + 1.);
        assert_eq!(art.top(), area.top() + 1.);
        assert_eq!(art.bottom(), area.bottom() - 1.);
    }
    let area = ctx.memory(|memory| memory.area_rect(Id::new("expedition-returns")).unwrap());
    assert_eq!(area.right(), screen.right() - mobile::INSET);
    assert_eq!(area.top(), screen.top() + 108.);
    assert!(screen.contains_rect(area));
    let desktop = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1360., 850.));
    frame(&mut ui, desktop, Vec::new());
    frame(&mut ui, desktop, Vec::new());
    let area = ctx.memory(|memory| memory.area_rect(Id::new("expedition-returns")).unwrap());
    assert_eq!(area.width(), 344.);
    assert_eq!(area.right(), desktop.right() - HUD_INSET);

    frame(&mut ui, screen, Vec::new());
    let output = frame(&mut ui, screen, Vec::new());
    let pos = output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) if text.galley.text() == "—" => {
                Some(text.visual_bounding_rect().center())
            }
            _ => None,
        })
        .unwrap();
    frame(&mut ui, screen, vec![egui::Event::PointerMoved(pos)]);
    let output = frame(&mut ui, screen, Vec::new());
    assert!(output.shapes.iter().any(|clipped| {
        matches!(&clipped.shape, egui::Shape::Text(text) if text.galley.text() == "Fuel unrecorded")
    }));
    let pointer = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    frame(
        &mut ui,
        screen,
        vec![egui::Event::PointerMoved(pos), pointer(true)],
    );
    frame(&mut ui, screen, vec![pointer(false)]);
    assert!(ui.expedition_toasts.is_empty());
}

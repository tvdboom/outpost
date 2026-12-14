use bevy_egui::egui::{
    self, Align, Align2, Color32, CursorIcon, FontId, Layout, Rect, RichText, Sense, Stroke,
    StrokeKind, vec2,
};

use super::{brood_by_level, hatchery::brood_count_badge};
use crate::{
    combat::Kind,
    hive::{
        Approach, AssaultPhase, Formation, Hatch, Hive, Order, REROUTE_DAMAGE_PENALTY,
        TACTIC_DISCOVERY_COST, Tactic, WaveAbility, WaveSettings,
    },
    ui::{
        hud::{Glyph, TAB_GAP, glyph, glyph_widget, inspector_tab_strip},
        interface::{ACCENT, BORDER, INK, Interface, MUTED, brood_portrait_uv, scrollbar_cursor},
        mobile,
    },
};

const CARD_FILL: Color32 = Color32::from_rgb(28, 35, 30);
const CARD_GAP: f32 = 8.;
const CARD_PADDING: f32 = 22.;
const DEPLOYMENT_SPLIT_WIDTH: f32 = 700.;
const PHASE_LABELS: [&str; 3] = ["Opening", "Main", "Reserve"];

pub(super) fn draw(view: &mut egui::Ui, hive: &Hive, ui: &Interface) -> Option<Order> {
    let selection = view.make_persistent_id("assault-phase");
    let (tab, reset) = toolbar(view, hive);
    let height = view.available_height().max(0.);
    view.style_mut().interaction.selectable_labels = false;
    let order = if tab == 0 && view.available_width() >= DEPLOYMENT_SPLIT_WIDTH {
        deployment(view, hive, ui, Some(height), selection)
    } else {
        let body = egui::ScrollArea::vertical()
            .id_salt(("assault-body", tab))
            .auto_shrink([false, false])
            .max_height(height)
            .show(view, |view| {
                if tab == 0 {
                    deployment(view, hive, ui, None, selection)
                } else {
                    tactics(view, hive)
                }
            });
        let order = body.inner;
        scrollbar_cursor(view, body);
        order
    };
    if reset {
        Some(Order::ResetAssault)
    } else {
        order
    }
}

fn toolbar(view: &mut egui::Ui, hive: &Hive) -> (usize, bool) {
    let id = view.make_persistent_id("assault-tab");
    let mut tab = view.data(|data| data.get_temp::<usize>(id)).unwrap_or(0);
    let balance_help = format!(
        "Available Essence\n{} reserved for tonight’s tactics",
        hive.reserved_tactic_essence()
    );
    let height = control_height(view);
    let width = view.available_width();
    let compact = width < 465.;
    let reset = view
        .allocate_ui_with_layout(vec2(width, height + 3.), Layout::left_to_right(Align::Center), |view| {
            view.spacing_mut().item_spacing.x = if compact { 4. } else { 8. };
            let tab_width = if compact { (width * 0.235).clamp(62., 84.) } else { 128. };
            let (mut row, _) = view.allocate_exact_size(vec2(2. * tab_width + TAB_GAP, height + 3.), Sense::hover());
            row.max.x = row.min.x + width;
            tab = inspector_tab_strip(view, id, row, &["Deployment", "Tactics"], tab_width, ACCENT, tab);
            view.with_layout(Layout::right_to_left(Align::Center), |view| {
                view.spacing_mut().item_spacing.x = 4.;
                view.spacing_mut().button_padding.x = 2.;
                let reset = tab == 0
                    && icon_button(view, Glyph::Reset, "Reset", hive.assault_edited(), vec2(0., height))
                        .on_hover_text("Restore the default wave assignments and orders. Refunds reserved Essence.")
                        .clicked();
                balance(view, Glyph::Essence, hive.essence(), &balance_help, compact);
                if tab == 0 {
                    balance(
                        view,
                        Glyph::BreedingCapacity,
                        hive.breeding_capacity(),
                        "Total breeding capacity",
                        compact,
                    );
                }
                reset
            }).inner
        })
        .inner;
    view.data_mut(|data| data.insert_temp(id, tab));
    (tab, reset)
}

fn balance(view: &mut egui::Ui, icon: Glyph, value: impl ToString, help: &str, compact: bool) {
    let mark = view.next_auto_id().with("balance-icon");
    let size = if compact { 16. } else { 19. };
    let balance = egui::AtomLayout::new((
        egui::Atom::custom(mark, vec2(size, size)),
        RichText::new(value.to_string())
            .monospace()
            .color(INK)
            .size(if compact { 12. } else { 14. }),
    ))
    .gap(if compact { 2. } else { 4. })
    .show(view);
    if let Some(rect) = balance.rect(mark) {
        glyph(view.painter(), rect.center(), icon, ACCENT, size / 21.);
    }
    balance.response.on_hover_text(help);
}

fn icon_button(
    view: &mut egui::Ui,
    icon: Glyph,
    label: &str,
    enabled: bool,
    size: egui::Vec2,
) -> egui::Response {
    let icon_id = view.next_auto_id().with("icon");
    let button = view
        .add_enabled_ui(enabled, |view| {
            egui::Button::new((egui::Atom::custom(icon_id, vec2(17., 17.)), label))
                .gap(6.)
                .min_size(size)
                .atom_ui(view)
        })
        .inner;
    if let Some(rect) = button.rect(icon_id) {
        glyph(
            view.painter(),
            rect.center(),
            icon,
            if enabled {
                ACCENT
            } else {
                MUTED.gamma_multiply(0.65)
            },
            0.85,
        );
    }
    button.response.on_hover_cursor(CursorIcon::PointingHand)
}

fn control_height(view: &egui::Ui) -> f32 {
    if mobile::compact(view.ctx().content_rect()) {
        mobile::TAP_HEIGHT
    } else {
        32.
    }
}

fn deployment(
    view: &mut egui::Ui,
    hive: &Hive,
    ui: &Interface,
    split_height: Option<f32>,
    selection: egui::Id,
) -> Option<Order> {
    let top = view.next_widget_position().y;
    let waves = hive.deployment();
    let counts = waves.each_ref().map(Vec::len);
    let total = counts.iter().sum();
    let capacities = AssaultPhase::ALL.map(|phase| phase.capacity(total));
    let free = std::array::from_fn(|index| capacities[index] - counts[index]);
    let previous = view
        .data(|data| data.get_temp(selection))
        .unwrap_or(AssaultPhase::Opening);
    let clicked = timeline(view, counts, capacities, previous);
    let phase = clicked.unwrap_or(previous);
    view.data_mut(|data| data.insert_temp(selection, phase));
    let rerouted = hive.rerouted_brood(&waves);
    if rerouted > 0 {
        view.horizontal(|view| {
            glyph_widget(view, Glyph::Damage, ACCENT, 18.);
            view.add(egui::Label::new(RichText::new(format!(
                    "Rerouting reduces strike damage by {REROUTE_DAMAGE_PENALTY}% for {rerouted} brood."
            )).color(ACCENT)).wrap())
            .on_hover_text(
                "This applies to brood sent beyond a direction’s share of the previous assault.",
            );
        });
    }
    view.add_space(2.);

    let wave = &waves[phase as usize];
    let width = view.available_width();
    if let Some(height) = split_height {
        let height = (height - (view.next_widget_position().y - top)).max(0.);
        let army_width = (width - CARD_GAP) * 0.57;
        view.horizontal_top(|view| {
            view.spacing_mut().item_spacing.x = CARD_GAP;
            let army = view.allocate_ui_with_layout(
                vec2(army_width, height),
                Layout::top_down(Align::Min),
                |view| army_panel(view, ui, &waves, free, Some(height)),
            );
            let controls = view.allocate_ui_with_layout(
                vec2(width - CARD_GAP - army_width, height),
                Layout::top_down(Align::Min),
                |view| {
                    let scroll = egui::ScrollArea::vertical()
                        .id_salt(("assault-orders", phase))
                        .max_height(height)
                        .min_scrolled_height(0.)
                        .show(view, |view| wave_controls(view, hive, phase, wave, false));
                    let order = scroll.inner;
                    scrollbar_cursor(view, scroll);
                    order
                },
            );
            army.inner.or(controls.inner)
        })
        .inner
    } else {
        let army = army_panel(view, ui, &waves, free, None);
        let controls = wave_controls(view, hive, phase, wave, clicked.is_some());
        army.or(controls)
    }
}

fn timeline(
    view: &mut egui::Ui,
    counts: [usize; AssaultPhase::ALL.len()],
    capacities: [usize; AssaultPhase::ALL.len()],
    previous: AssaultPhase,
) -> Option<AssaultPhase> {
    let width = ((view.available_width() - 2. * CARD_GAP) / 3.).max(1.);
    let roomy = width >= 158.;
    let height = if roomy { 92. } else { 112. };
    let mut selected = None;
    view.horizontal(|view| {
        view.spacing_mut().item_spacing.x = CARD_GAP;
        for phase in AssaultPhase::ALL {
            let count = counts[phase as usize];
            let capacity = capacities[phase as usize];
            let (start, end) = phase.window();
            let (rect, response) = view.allocate_exact_size(vec2(width, height), Sense::click());
            let limit = if phase == AssaultPhase::Opening {
                "Opening can hold half the army, rounded up."
            } else {
                "Armies of two or more must use at least two waves."
            };
            let response = response
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(format!(
                    "{count} of {capacity} assigned to {}\n{limit}",
                    phase.name()
                ));
            if response.clicked() {
                selected = Some(phase);
            }
            response.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::WidgetType::SelectableLabel,
                    true,
                    previous == phase,
                    format!(
                        "{} · {start}–{end}s · {count} of {capacity} assigned",
                        phase.name()
                    ),
                )
            });
            let active = selected.unwrap_or(previous) == phase;
            let edge = if active || response.has_focus() {
                ACCENT
            } else {
                BORDER
            };
            let fill = if active {
                Color32::from_rgb(53, 48, 34)
            } else if response.hovered() {
                Color32::from_rgb(39, 49, 39)
            } else {
                CARD_FILL
            };
            let painter = view
                .painter()
                .with_clip_rect(rect.intersect(view.clip_rect()));
            painter.rect(rect, 5, fill, Stroke::new(1., edge), StrokeKind::Inside);
            if active {
                painter.rect_filled(
                    Rect::from_min_size(rect.left_bottom() + vec2(7., -4.), vec2(width - 14., 3.)),
                    1,
                    ACCENT,
                );
            }
            let (x, y) = if roomy { (66., 13.) } else { (8., 41.) };
            let icon = if roomy {
                rect.left_center() + vec2(34., 0.)
            } else {
                rect.left_top() + vec2(23., 20.)
            };
            let scale = if roomy { 1.65 } else { 1.2 };
            painter.circle_filled(icon, 14. * scale, Color32::from_rgb(40, 45, 33));
            glyph(&painter, icon, Glyph::AssaultPhase(phase), ACCENT, scale);
            painter.text(
                rect.left_top() + vec2(x, y),
                Align2::LEFT_TOP,
                phase.name(),
                FontId::proportional(if roomy {
                    17.
                } else if width >= 95. {
                    14.
                } else {
                    12.
                }),
                INK,
            );
            painter.text(
                rect.left_top() + vec2(x, y + 22.),
                Align2::LEFT_TOP,
                format!("{start}–{end}s"),
                FontId::proportional(12.),
                MUTED,
            );
            painter.text(
                rect.left_top() + vec2(x, y + 40.),
                Align2::LEFT_TOP,
                format!("{count} / {capacity}"),
                FontId::proportional(if width >= 95. { 14. } else { 12. }),
                if active { ACCENT } else { INK },
            );
        }
    });
    selected
}

fn wave_controls(
    view: &mut egui::Ui,
    hive: &Hive,
    phase: AssaultPhase,
    wave: &[Hatch],
    scroll_to_orders: bool,
) -> Option<Order> {
    let current = hive.wave_settings(phase);
    let mut settings = current;
    let width = view.available_width();
    let height = control_height(view);
    let card = card_frame().show(view, |view| {
        view.set_width((width - CARD_PADDING).max(1.));
        view.label(
            RichText::new(format!("{} orders", phase.name()))
                .size(17.)
                .strong(),
        );
        view.horizontal(|view| {
            glyph_widget(view, Glyph::Compass(None), ACCENT, 17.);
            view.label("Assault directions");
        });
        settings = direction_buttons(view, settings, height);

        view.separator();
        let base = settings;
        if let Some(chosen) = tactic_picker(
            view,
            hive,
            phase,
            "Formation",
            (Tactic::Formation(base.formation), base),
            Formation::ALL
                .into_iter()
                .map(|formation| (Tactic::Formation(formation), base.with_formation(formation))),
        ) {
            settings = chosen;
        }
        if matches!(
            settings.formation,
            Formation::Vanguard | Formation::Spearhead
        ) && !wave.is_empty()
            && !wave
                .iter()
                .any(|hatch| settings.formation.leads(hatch.kind))
        {
            let needed = if settings.formation == Formation::Vanguard {
                "armor"
            } else {
                "winged"
            };
            view.colored_label(ACCENT, format!("This wave has no {needed} brood."));
        }
        let base = settings;
        if let Some(chosen) = tactic_picker(
            view,
            hive,
            phase,
            "Wave ability",
            (Tactic::Ability(base.ability), base),
            WaveAbility::ALL
                .into_iter()
                .map(|ability| (Tactic::Ability(ability), base.with_ability(ability))),
        ) {
            settings = chosen;
        }
    });
    if scroll_to_orders {
        card.response.scroll_to_me(Some(Align::Min));
    }
    (settings != current).then_some(Order::ChangeWave(phase, settings))
}

fn direction_buttons(view: &mut egui::Ui, mut settings: WaveSettings, height: f32) -> WaveSettings {
    let gap = 4.;
    let columns = if view.available_width() >= 4. * 62. + 3. * gap {
        4
    } else {
        2
    };
    let width = (view.available_width() - (columns - 1) as f32 * gap) / columns as f32;
    for row in Approach::ALL.chunks(columns) {
        view.horizontal(|view| {
            view.spacing_mut().item_spacing.x = gap;
            for &approach in row {
                let selected = settings.uses_approach(approach);
                let enabled = !selected
                    || Approach::ALL
                        .iter()
                        .any(|&other| other != approach && settings.uses_approach(other));
                let icon = view.next_auto_id().with("compass");
                let label = RichText::new(Approach::NAMES[approach as usize])
                    .size(13.)
                    .color(INK);
                let button = view
                    .add_enabled_ui(enabled, |view| {
                        egui::Button::new((egui::Atom::custom(icon, vec2(16., 16.)), label))
                            .gap(4.)
                            .selected(selected)
                            .min_size(vec2(width, height))
                            .atom_ui(view)
                    })
                    .inner;
                if let Some(rect) = button.rect(icon) {
                    glyph(
                        view.painter(),
                        rect.center(),
                        Glyph::Compass(Some(approach)),
                        if selected { ACCENT } else { MUTED },
                        0.8,
                    );
                }
                if button
                    .response
                    .on_disabled_hover_text("Keep at least one direction selected.")
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .clicked()
                {
                    settings = settings.toggle_approach(approach);
                }
            }
        });
    }
    settings
}

fn tactic_picker(
    view: &mut egui::Ui,
    hive: &Hive,
    phase: AssaultPhase,
    label: &str,
    (current, settings): (Tactic, WaveSettings),
    choices: impl IntoIterator<Item = (Tactic, WaveSettings)>,
) -> Option<WaveSettings> {
    let spec = current.spec();
    let category = match current {
        Tactic::Formation(_) => Glyph::FormationLayout,
        Tactic::Ability(_) => Glyph::WavePower,
    };
    view.horizontal(|view| {
        glyph_widget(view, category, ACCENT, 17.);
        view.label(label);
    })
    .response
    .on_hover_text(spec.description);
    view.scope(|view| {
        view.spacing_mut().icon_width = 37.;
        view.spacing_mut().interact_size.y = control_height(view);
        let picker = egui::ComboBox::from_id_salt(label)
            .width(view.available_width())
            .height((view.ctx().content_rect().height() * 0.48).clamp(120., 340.))
            .selected_text(RichText::new(spec.name).strong())
            .popup_style(egui::style::StyleModifier::new(|style| {
                style.visuals.window_fill = CARD_FILL;
            }))
            .icon(move |view, rect, _, open| {
                glyph(
                    view.painter(),
                    rect.left_center() + vec2(10., 0.),
                    tactic_icon(current),
                    ACCENT,
                    1.,
                );
                let center = rect.right_center() - vec2(5., 0.);
                let direction = if open { -1. } else { 1. };
                view.painter().line(
                    vec![
                        center + vec2(-4., -2. * direction),
                        center + vec2(0., 2. * direction),
                        center + vec2(4., -2. * direction),
                    ],
                    Stroke::new(1.4, MUTED),
                );
            })
            .show_ui(view, |view| {
                let mut chosen = None;
                for (tactic, choice) in choices {
                    if hive.tactic_unlocked(tactic)
                        && tactic_option(
                            view,
                            tactic,
                            tactic.spec().essence,
                            Some(choice == settings),
                            hive.can_afford_wave_settings(phase, choice),
                            None,
                        )
                        .on_disabled_hover_text("Not enough Essence to prepare this tactic")
                        .clicked()
                    {
                        chosen = Some(choice);
                    }
                }
                chosen
            });
        picker.response.on_hover_text(spec.description);
        picker.inner.flatten()
    })
    .inner
}

fn tactic_option(
    view: &mut egui::Ui,
    tactic: Tactic,
    essence: u32,
    selected: Option<bool>,
    enabled: bool,
    status: Option<&str>,
) -> egui::Response {
    let spec = tactic.spec();
    let width = view.available_width();
    let painter = view.painter();
    let text_width = (width - 100.).max(40.);
    let title = painter.layout(spec.name.into(), FontId::proportional(14.), INK, text_width);
    let description = painter.layout(
        spec.description.into(),
        FontId::proportional(12.),
        MUTED,
        text_width,
    );
    let status_text = status.map(|status| {
        painter.layout(
            status.into(),
            FontId::proportional(12.),
            ACCENT.gamma_multiply(0.85),
            text_width,
        )
    });
    let status_height = status_text.as_ref().map_or(0., |text| text.size().y + 4.);
    let height = (title.size().y + description.size().y + status_height + 17.).max(48.);
    let selectable = selected.is_some();
    let selected = selected.unwrap_or(false);
    let sense = if selectable {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = view
        .add_enabled_ui(enabled, |view| {
            view.allocate_exact_size(vec2(width, height), sense)
        })
        .inner;
    let response = if selectable {
        response.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        response
    };
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            if selectable {
                egui::WidgetType::Button
            } else {
                egui::WidgetType::Label
            },
            enabled,
            selected,
            format!(
                "{} · {essence} Essence. {} {}",
                spec.name,
                spec.description,
                status.unwrap_or_default()
            ),
        )
    });
    let fill = if selected {
        Color32::from_rgb(53, 48, 34)
    } else if selectable && response.hovered() {
        Color32::from_rgb(39, 49, 39)
    } else {
        CARD_FILL
    };
    let painter = view.painter();
    let edge = if selected || response.has_focus() {
        ACCENT
    } else {
        BORDER
    };
    painter.rect(rect, 5, fill, Stroke::new(1., edge), StrokeKind::Inside);

    let tint = if enabled || selected { ACCENT } else { MUTED };
    let center = rect.left_top() + vec2(22., 24.);
    painter.circle_filled(center, 15., Color32::from_rgb(43, 49, 37));
    glyph(painter, center, tactic_icon(tactic), tint, 1.28);
    let title_top = rect.left_top() + vec2(45., 6.);
    let title_height = title.size().y;
    painter.galley(title_top, title, tint);
    let description_top = title_top + vec2(0., title_height + 2.);
    let description_height = description.size().y;
    painter.galley(description_top, description, MUTED);
    if let Some(status) = status_text {
        painter.galley(
            description_top + vec2(0., description_height + 4.),
            status,
            ACCENT,
        );
    }

    let right = rect.right_top() + vec2(-8., 14.);
    let cost = painter.text(
        right,
        Align2::RIGHT_CENTER,
        essence.to_string(),
        FontId::monospace(13.),
        tint,
    );
    glyph(
        painter,
        egui::pos2(cost.left() - 11., right.y),
        Glyph::Essence,
        tint,
        0.8,
    );
    response
}

fn army_panel(
    view: &mut egui::Ui,
    ui: &Interface,
    waves: &[Vec<Hatch>; AssaultPhase::ALL.len()],
    free: [usize; AssaultPhase::ALL.len()],
    height: Option<f32>,
) -> Option<Order> {
    let width = view.available_width();
    let mut counts = [[0; AssaultPhase::ALL.len()]; Kind::HIVE.len()];
    for (index, wave) in waves.iter().enumerate() {
        for hatch in wave {
            counts[hatch.kind.brood_index()][index] += 1;
        }
    }
    let slider_height = control_height(view) - 6.;
    card_frame()
        .show(view, |view| {
            view.set_width((width - CARD_PADDING).max(1.));
            let top = view.next_widget_position().y;
            view.set_min_height((height.unwrap_or_default() - CARD_PADDING).max(0.));
            view.horizontal(|view| {
                glyph_widget(view, Glyph::Ant, ACCENT, 24.);
                view.label(RichText::new("Army deployment").size(17.).strong());
            });
            if waves.iter().all(Vec::is_empty) {
                view.colored_label(MUTED, "Buy brood in the Hatchery to fill your waves.");
                return None;
            }

            let mut rows_width = view.available_width();
            if height.is_some() {
                let scroll_style = egui::style::ScrollStyle::solid();
                rows_width = (rows_width - scroll_style.allocated_width()).max(1.);
                view.spacing_mut().scroll = scroll_style;
            }
            let gap = 5.;
            let phase_width = (rows_width * 0.16).clamp(44., 104.);
            let name_width = (rows_width - 3. * (phase_width + gap)).max(1.);
            let portrait_size = (name_width - 44.).clamp(42., 56.);
            let row_height = (portrait_size + 2.).max(slider_height + 24.);
            let headers = view
                .horizontal(|view| {
                    view.spacing_mut().item_spacing.x = gap;
                    let (rect, _) = view.allocate_exact_size(vec2(name_width, 34.), Sense::hover());
                    view.painter().text(
                        rect.left_center() + vec2(portrait_size + 8., 0.),
                        Align2::LEFT_CENTER,
                        "Brood",
                        FontId::proportional(13.),
                        MUTED,
                    );
                    AssaultPhase::ALL.map(|phase| {
                        let label = PHASE_LABELS[phase as usize];
                        let (rect, response) =
                            view.allocate_exact_size(vec2(phase_width, 34.), Sense::hover());
                        glyph(
                            view.painter(),
                            rect.center_top() + vec2(0., 10.),
                            Glyph::AssaultPhase(phase),
                            ACCENT,
                            0.93,
                        );
                        view.painter().text(
                            rect.center_bottom(),
                            Align2::CENTER_BOTTOM,
                            label,
                            FontId::proportional(11.),
                            MUTED,
                        );
                        response.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::WidgetType::Label, true, label)
                        });
                        response.id
                    })
                })
                .inner;
            view.separator();
            let rows = |view: &mut egui::Ui| {
                let mut order = None;
                for kind in brood_by_level() {
                    let counts = counts[kind.brood_index()];
                    let total: usize = counts.iter().sum();
                    if total == 0 {
                        continue;
                    }
                    view.push_id(kind.brood_index(), |view| {
                        view.allocate_ui_with_layout(
                            vec2(rows_width, row_height),
                            Layout::left_to_right(Align::Center),
                            |view| {
                                view.spacing_mut().item_spacing.x = gap;
                                view.allocate_ui_with_layout(
                                    vec2(name_width, row_height),
                                    Layout::left_to_right(Align::Center),
                                    |view| {
                                        view.set_min_width(name_width);
                                        view.spacing_mut().item_spacing.x = 8.;
                                        let size = vec2(portrait_size, portrait_size);
                                        let portrait = if let Some(texture) = ui.brood_texture {
                                            view.add(
                                                egui::Image::new((texture, size))
                                                    .uv(brood_portrait_uv(kind))
                                                    .corner_radius(5),
                                            )
                                            .rect
                                        } else {
                                            glyph_widget(view, Glyph::Ant, MUTED, size.x).rect
                                        };
                                        brood_count_badge(view, portrait, total);
                                        view.add(
                                            egui::Label::new(
                                                RichText::new(kind.brood().name).strong(),
                                            )
                                            .wrap(),
                                        );
                                    },
                                );
                                for (phase, count) in AssaultPhase::ALL.into_iter().zip(counts) {
                                    let range = phase.brood_range(counts, free);
                                    let mut value = count;
                                    view.allocate_ui_with_layout(
                                        vec2(phase_width, row_height),
                                        Layout::top_down(Align::Center),
                                        |view| {
                                            view.add_space((row_height - slider_height - 24.) / 2.);
                                            view.spacing_mut().item_spacing.y = 2.;
                                            view.add_enabled_ui(
                                                range.start() < range.end(),
                                                |view| {
                                                    let heading = headers[phase as usize];
                                                    let spacing = view.spacing_mut();
                                                    spacing.slider_width = phase_width;
                                                    spacing.slider_rail_height = 5.;
                                                    spacing.interact_size.y = slider_height;
                                                    view.add(
                                                        egui::Slider::new(
                                                            &mut value,
                                                            range.clone(),
                                                        )
                                                        .show_value(false)
                                                        .trailing_fill(true),
                                                    )
                                                    .labelled_by(heading)
                                                    .on_hover_text(format!(
                                                        "{} in {}",
                                                        kind.brood().name,
                                                        phase.name()
                                                    ));
                                                    view.spacing_mut().interact_size =
                                                        vec2(34., 22.);
                                                    view.add(
                                                        egui::DragValue::new(&mut value)
                                                            .range(range)
                                                            .update_while_editing(false),
                                                    )
                                                    .labelled_by(heading)
                                                    .on_hover_text("Click to type an exact count");
                                                },
                                            );
                                        },
                                    );
                                    if value != count {
                                        order = Some(Order::SetWaveBrood {
                                            kind,
                                            phase,
                                            count: value,
                                        });
                                    }
                                }
                            },
                        );
                    });
                }
                order
            };
            if let Some(height) = height {
                let rows_height = height - CARD_PADDING - (view.next_widget_position().y - top);
                let scroll = egui::ScrollArea::vertical()
                    .id_salt("army-deployment-rows")
                    .max_height(rows_height.max(0.))
                    .min_scrolled_height(0.)
                    .auto_shrink([false, false])
                    .show(view, rows);
                let order = scroll.inner;
                scrollbar_cursor(view, scroll);
                order
            } else {
                rows(view)
            }
        })
        .inner
}

fn tactics(view: &mut egui::Ui, hive: &Hive) -> Option<Order> {
    let discovered = Tactic::all().filter(|&tactic| hive.tactic_unlocked(tactic));
    let mut discover = false;
    if discovered.clone().count() == Tactic::all().count() {
        view.label("All tactics discovered");
    } else {
        discover = icon_button(
            view,
            Glyph::Essence,
            &format!("Discover tactic · {TACTIC_DISCOVERY_COST} Essence"),
            hive.essence() >= TACTIC_DISCOVERY_COST,
            vec2(0., control_height(view)),
        )
        .on_hover_text("Reveal one undiscovered formation or wave ability.")
        .on_disabled_hover_text("Gather more Essence to make a discovery.")
        .clicked();
    }
    let latest = hive.latest_tactic();
    for tactic in latest
        .into_iter()
        .chain(discovered.filter(|&tactic| Some(tactic) != latest))
    {
        tactic_option(
            view,
            tactic,
            tactic.spec().essence,
            None,
            true,
            (Some(tactic) == latest).then_some("Latest discovery"),
        );
    }
    discover.then_some(Order::DiscoverTactic)
}

fn card_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(CARD_FILL)
        .stroke(Stroke::new(1., BORDER))
        .corner_radius(5)
        .inner_margin(10)
}

fn tactic_icon(tactic: Tactic) -> Glyph {
    match tactic {
        Tactic::Formation(formation) => Glyph::Formation(formation),
        Tactic::Ability(ability) => Glyph::WaveAbility(ability),
    }
}

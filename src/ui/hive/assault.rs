use bevy_egui::egui::{
    self, Align, Align2, Color32, CursorIcon, FontId, Layout, Rect, RichText, Sense, Stroke,
    StrokeKind, vec2,
};

use super::{brood_by_level, hatchery::brood_count_badge};
use crate::{
    combat::{Battle, Kind},
    hive::{
        Approach, ArmyCapacity, AssaultPhase, DIRECTION_STEP, Formation, Hatch, Hive,
        MEMORY_NIGHTS, Order, OrderCategory, TACTIC_DISCOVERY_COST, TACTIC_STEP, WaveOrder,
        WaveSettings,
    },
    ui::{
        hud::{Glyph, TAB_GAP, glyph, glyph_widget, inspector_tab_strip},
        interface::{ACCENT, BORDER, INK, Interface, MUTED, brood_portrait_uv, scrollbar_cursor},
        mobile,
    },
};

const CARD_FILL: Color32 = Color32::from_rgb(28, 35, 30);
const TACTIC_GREEN: Color32 = Color32::from_rgb(167, 201, 140);
const CARD_GAP: f32 = 8.;
const CARD_PADDING: f32 = 22.;
const ORDER_SECTION_GAP: f32 = 20.;
const DEPLOYMENT_SPLIT_WIDTH: f32 = 700.;
const PHASE_LABELS: [&str; 3] = ["Opening", "Main", "Reserve"];

pub(super) fn draw(view: &mut egui::Ui, battle: &Battle, ui: &Interface) -> Option<Order> {
    let hive = battle.hive.as_ref().unwrap();
    let selection = view.make_persistent_id("assault-phase");
    let (tab, toolbar_order) = toolbar(view, hive);
    let height = view.available_height().max(0.);
    view.style_mut().interaction.selectable_labels = false;
    let order = if tab == 0 && view.available_width() >= DEPLOYMENT_SPLIT_WIDTH {
        deployment(view, battle, ui, Some(height), selection)
    } else {
        let body = egui::ScrollArea::vertical()
            .id_salt(("assault-body", tab))
            .auto_shrink([false, false])
            .max_height(height)
            .show(view, |view| {
                if tab == 0 {
                    deployment(view, battle, ui, None, selection)
                } else {
                    discoveries(view, hive)
                }
            });
        let order = body.inner;
        scrollbar_cursor(view, body);
        order
    };
    toolbar_order.or(order)
}

fn toolbar(view: &mut egui::Ui, hive: &Hive) -> (usize, Option<Order>) {
    let id = view.make_persistent_id("assault-tab");
    let previous = view.data(|data| data.get_temp::<usize>(id)).unwrap_or(0);
    let height = control_height(view);
    let width = view.available_width();
    let compact = width < DEPLOYMENT_SPLIT_WIDTH;
    let (tab_width, tabs) = if width < 400. {
        (if width < 300. { 52. } else { 62. }, ["Deploy", "Orders"])
    } else if compact {
        (88., ["Deployment", "Orders"])
    } else {
        (164., ["Deployment", "Formations & Tactics"])
    };
    let (row, _) = view.allocate_exact_size(vec2(width, height + 3.), Sense::hover());
    let tab = inspector_tab_strip(view, id, row, &tabs, tab_width, ACCENT, previous);
    view.data_mut(|data| data.insert_temp(id, tab));

    let mut controls = row;
    controls.min.x += 2. * tab_width + TAB_GAP + if compact { 4. } else { 8. };
    // Include the 3 pt gap and the lower half of the 6 pt heading separator.
    controls.min.y -= 6.;
    let view = &mut view.new_child(
        egui::UiBuilder::new()
            .max_rect(controls)
            .layout(Layout::right_to_left(Align::Center)),
    );
    if tab != 0 {
        balance(
            view,
            Glyph::Essence,
            hive.essence(),
            "Essence available for discoveries",
            compact,
        );
        return (tab, None);
    }

    let icons_only = width < 340.;
    let order = plan_buttons(view, hive, width, height, icons_only);
    let army = hive.army_capacity();
    let totals = |view: &mut egui::Ui| {
        balance(
            view,
            Glyph::BreedingCapacity,
            army.total,
            "Total breeding capacity across all waves",
            compact,
        );
        balance(
            view,
            Glyph::Ant,
            Kind::HIVE
                .into_iter()
                .map(|kind| hive.army_kind(kind) * kind.purchase_hatch_count())
                .sum::<usize>(),
            "Total individual units across all waves",
            compact,
        );
    };
    if icons_only {
        // Stack the totals so large armies still leave room for both touch targets.
        view.spacing_mut().item_spacing.y = 4.;
        view.allocate_ui_with_layout(
            vec2(view.available_width(), 36.),
            Layout::bottom_up(Align::Max),
            totals,
        );
    } else {
        view.spacing_mut().item_spacing.x = if compact { 4. } else { 12. };
        totals(view);
    }
    (tab, order)
}

fn plan_buttons(
    view: &mut egui::Ui,
    hive: &Hive,
    width: f32,
    height: f32,
    icons_only: bool,
) -> Option<Order> {
    let (padding, gap) = if icons_only {
        (10., 6.)
    } else if width < DEPLOYMENT_SPLIT_WIDTH {
        (6., 8.)
    } else {
        (10., 12.)
    };
    view.spacing_mut().item_spacing.x = gap;
    view.spacing_mut().button_padding.x = padding;
    let size = vec2(0., height);
    let reset = icon_button(
        view,
        Glyph::Reset,
        if icons_only { "" } else { "Reset" },
        hive.assault_edited(),
        size,
    )
    .on_hover_text("Restore default assignments, directions and orders. Keep all discoveries.");
    let restore = icon_button(
        view,
        Glyph::Moon,
        if width < 470. { "" } else { "Last night" },
        hive.can_restore_previous_assault(),
        size,
    )
    .on_hover_text("Restore last night’s assignments, directions and orders. Keep today’s brood and discoveries.")
    .on_disabled_hover_text("Available once you’ve completed a night and changed your plan.");
    reset
        .clicked()
        .then_some(Order::ResetAssault)
        .or(restore.clicked().then_some(Order::RestorePreviousAssault))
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
                .gap(if label.is_empty() { 0. } else { 6. })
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
    battle: &Battle,
    ui: &Interface,
    split_height: Option<f32>,
    selection: egui::Id,
) -> Option<Order> {
    let hive = battle.hive.as_ref().unwrap();
    let waves = hive.deployment();
    let army = hive.army_capacity();
    let used = ArmyCapacity::used(&waves);
    let orders = |view: &mut egui::Ui| {
        let previous = view
            .data(|data| data.get_temp(selection))
            .unwrap_or(AssaultPhase::Opening);
        let phase = timeline(view, army, used, previous);
        view.data_mut(|data| data.insert_temp(selection, phase));
        if split_height.is_none() {
            return wave_controls(view, battle, phase, &waves, 0.);
        }
        let height = view.available_height().max(0.);
        let scroll = egui::ScrollArea::vertical()
            .id_salt(("assault-orders", phase))
            .max_height(height)
            .min_scrolled_height(0.)
            .show(view, |view| {
                wave_controls(view, battle, phase, &waves, height)
            });
        let order = scroll.inner;
        scrollbar_cursor(view, scroll);
        order
    };
    if split_height.is_some() {
        view.spacing_mut().item_spacing.x = CARD_GAP;
        view.columns_const(|[left, right]| {
            army_panel(left, ui, &waves, army, used, split_height).or(orders(right))
        })
    } else {
        army_panel(view, ui, &waves, army, used, None).or(orders(view))
    }
}

fn timeline(
    view: &mut egui::Ui,
    army: ArmyCapacity,
    used: [usize; AssaultPhase::ALL.len()],
    mut selected: AssaultPhase,
) -> AssaultPhase {
    let width = ((view.available_width() - 2. * CARD_GAP) / 3.).max(1.);
    let roomy = width >= 166.;
    let height = if roomy { 60. } else { 68. };
    view.horizontal(|view| {
        view.spacing_mut().item_spacing.x = CARD_GAP;
        for phase in AssaultPhase::ALL {
            let assigned = used[phase as usize];
            let capacity = army.limit(phase);
            let (rect, response) = view.allocate_exact_size(vec2(width, height), Sense::click());
            let response = response
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_ui(|view| wave_help(view, phase, army.brood));
            if response.clicked() {
                selected = phase;
                response.scroll_to_me(Some(Align::Min));
            }
            let active = selected == phase;
            response.widget_info(|| {
                let (start, end) = phase.window();
                egui::WidgetInfo::selected(
                    egui::WidgetType::SelectableLabel,
                    true,
                    active,
                    format!(
                        "{} · {start}–{end}s · {assigned} of {capacity} breeding capacity",
                        phase.name()
                    ),
                )
            });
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
            let (title, align) = if roomy {
                let icon = rect.left_center() + vec2(26., 0.);
                painter.circle_filled(icon, 18., Color32::from_rgb(40, 45, 33));
                glyph(&painter, icon, Glyph::AssaultPhase(phase), ACCENT, 1.4);
                (rect.left_top() + vec2(52., 18.), Align2::LEFT_CENTER)
            } else {
                let icon = rect.center_top() + vec2(0., 14.);
                glyph(&painter, icon, Glyph::AssaultPhase(phase), ACCENT, 1.05);
                (rect.center_top() + vec2(0., 33.), Align2::CENTER_CENTER)
            };
            painter.text(
                title,
                align,
                phase.name(),
                FontId::proportional(if roomy { 16. } else { 13. }),
                INK,
            );
            let color = if active { ACCENT } else { INK };
            let label = painter.layout_no_wrap(
                format!("{assigned}/{capacity}"),
                FontId::proportional(if !roomy && capacity >= 1000 { 11. } else { 13. }),
                color,
            );
            let size = label.size();
            let amount = if roomy {
                title + vec2(0., 22.)
            } else {
                title + vec2(-(size.x + 18.) * 0.5, 19.)
            };
            glyph(
                &painter,
                amount + vec2(7., 0.),
                Glyph::BreedingCapacity,
                color,
                0.85,
            );
            painter.galley(amount + vec2(18., -size.y * 0.5), label, color);
        }
    });
    selected
}

fn wave_help(view: &mut egui::Ui, phase: AssaultPhase, brood: usize) {
    let (start, end) = phase.window();
    view.set_width(310_f32.min(view.ctx().content_rect().width() - 48.));
    view.label(
        RichText::new(format!("{} · {start}–{end}s", phase.name()))
            .size(16.)
            .color(ACCENT),
    );
    view.add_space(4.);
    view.label(if brood == 1 {
        "Your only hatch can be assigned to any wave."
    } else if phase == AssaultPhase::Opening {
        "Opening can use half the total breeding capacity, rounded up."
    } else {
        "Keep at least one hatch in another wave."
    });
    view.add_space(4.);
    view.label(match phase {
        AssaultPhase::Opening => "Rush helps Swarm brood reach the wall sooner.",
        AssaultPhase::Main => "Try Concentrated assault to boost Armor damage. Follow Opening through the same gap or approach from a different side.",
        AssaultPhase::Reserve => "Fast or flying brood can still reach the wall late. Send them from a different side to avoid reinforced defenses.",
    });
}

fn damage_label(view: &mut egui::Ui, amount: &str, color: Color32, size: f32) -> egui::Response {
    // The orders and picker headers lay out their bonuses from right to left.
    view.spacing_mut().item_spacing.x = 4.;
    let value = view.label(RichText::new(amount).size(size).strong().color(color));
    value.union(glyph_widget(view, Glyph::Damage, color, size + 3.))
}

fn damage_preview(
    view: &mut egui::Ui,
    hive: &Hive,
    phase: AssaultPhase,
    by_side: &[usize; Approach::ALL.len()],
) {
    let active = Approach::ALL
        .into_iter()
        .filter(|&side| by_side[side as usize] > 0);
    let bonuses = active.clone().map(|side| hive.memory_bonus(phase, side));
    let low = bonuses.clone().min().unwrap_or(0);
    let high = bonuses.max().unwrap_or(0);
    let amount = if low == high {
        format!("+{high}%")
    } else {
        format!("+{low}–{high}%")
    };
    let color = if high > 0 { ACCENT } else { MUTED };
    damage_label(view, &amount, color, 15.)
        .on_hover_ui(|view| {
            view.set_max_width(310_f32.min(view.ctx().content_rect().width() - 32.));
            view.label(RichText::new("Tonight’s damage bonus").size(16.).strong());
            let Some(first) = active.clone().next() else {
                view.label("This wave is empty. Assign brood to see their bonus from Hive memory.");
                return;
            };
            if high == 0 {
                view.label(
                    "Hive memory adds no damage to this wave tonight. Repeating orders or \
                     attacking from the same side helps brood hit guards and barriers harder.",
                );
                return;
            }
            view.label(format!(
                "Hive memory gives all brood in this wave {amount} damage per hit against guards and barriers."
            ));
            let settings = hive.wave_settings(phase);
            let memory = &hive.memory;
            let formation = memory.tactic_bonus(phase, WaveOrder::Formation(settings.formation));
            let tactic = memory.tactic_bonus(phase, WaveOrder::Tactic(settings.tactic));
            view.label(format!("Formation +{formation}%  ·  Tactic +{tactic}%"));
            if low == high {
                let direction = memory.direction_bonus(first);
                view.colored_label(ACCENT, format!("Direction +{direction}%  ·  {amount} total"));
                return;
            }
            for side in active {
                let name = Approach::NAMES[side as usize];
                let direction = memory.direction_bonus(side);
                let total = hive.memory_bonus(phase, side);
                view.colored_label(ACCENT, format!("{name} +{direction}%  ·  +{total}% total"));
            }
        });
}

fn memory_info(view: &mut egui::Ui) {
    let (rect, info) = view.allocate_exact_size(vec2(22., 22.), Sense::hover());
    view.painter()
        .circle_stroke(rect.center(), 10., Stroke::new(1.5, BORDER));
    view.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        "i",
        FontId::proportional(15.),
        ACCENT,
    );
    info.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Label, true, "About Hive memory")
    });
    let mut tooltip = egui::Tooltip::for_enabled(&info);
    tooltip.popup = tooltip.popup.frame(
        egui::Frame::popup(view.style())
            .inner_margin(10)
            .fill(CARD_FILL),
    );
    tooltip.show(memory_help);
}

fn memory_help(view: &mut egui::Ui) {
    let direction_max = DIRECTION_STEP * MEMORY_NIGHTS as u32;
    let order_max = TACTIC_STEP * MEMORY_NIGHTS as u32;
    let maximum = direction_max + 2 * order_max;
    view.set_width(360_f32.min(view.ctx().content_rect().width() - 68.));
    view.spacing_mut().item_spacing.y = 4.;
    let section = |view: &mut egui::Ui, title: &str| {
        view.add_space(8.);
        view.label(RichText::new(title).size(15.).strong().color(ACCENT));
    };
    view.label(
        RichText::new("Hive memory")
            .size(19.)
            .strong()
            .color(ACCENT),
    );
    view.label(format!(
        "Your brood start at +0% damage. Repeating orders increases damage per hit. \
         Each brood can earn up to +{maximum}% from its direction, formation and tactic combined."
    ));
    section(view, "Directions");
    view.label(format!(
        "Each side earns up to +{DIRECTION_STEP}% per night based on its share of breeding capacity across all waves, rounded up. \
         Only brood attacking from that side get the bonus, up to +{direction_max}%."
    ));
    view.label(format!(
        "If brood from North use half of tonight’s breeding capacity, North earns +{}% for the next night. \
         Skipping a side resets its bonus.",
        DIRECTION_STEP.div_ceil(2)
    ));
    section(view, "Formations and Tactics");
    view.label(format!(
        "Repeating a wave’s formation adds +{TACTIC_STEP}% per night. \
         Repeating its tactic adds another +{TACTIC_STEP}%. \
         Both bonuses apply to all brood in that wave, up to +{order_max}% each."
    ));
    view.label("Changing one order resets only its bonus. An empty wave loses both at dawn.");
}

fn wave_controls(
    view: &mut egui::Ui,
    battle: &Battle,
    phase: AssaultPhase,
    waves: &[Vec<Hatch>; AssaultPhase::ALL.len()],
    min_height: f32,
) -> Option<Order> {
    let hive = battle.hive.as_ref().unwrap();
    let wave = &waves[phase as usize];
    let current = hive.wave_settings(phase);
    let mut settings = current;
    let mut by_side = [0; Approach::ALL.len()];
    for hatch in wave {
        by_side[hatch.approach as usize] += hatch.kind.breeding_cost();
    }
    let width = view.available_width();
    card_frame().show(view, |view| {
        view.set_width((width - CARD_PADDING).max(1.));
        view.set_min_height((min_height - CARD_PADDING).max(0.));
        let compact = mobile::compact(view.ctx().content_rect());
        let section_gap = if compact { 2. } else { 4. };
        view.spacing_mut().item_spacing.y = if compact { 5. } else { 7. };
        view.horizontal(|view| {
            view.label(RichText::new(format!("{} orders", phase.name())).size(17.).strong());
            view.with_layout(Layout::right_to_left(Align::Center), |view| {
                view.spacing_mut().item_spacing.x = 10.;
                memory_info(view);
                damage_preview(view, hive, phase, &by_side);
            });
        });
        view.add_space(section_gap);
        view.horizontal(|view| {
            view.spacing_mut().item_spacing.x = if view.available_width() < 280. { 5. } else { CARD_GAP };
            glyph_widget(view, Glyph::Compass(None), ACCENT, 17.);
            view.label("Assault directions");
            if let Some((side, posts)) = battle.defender_focus() {
                view.with_layout(Layout::right_to_left(Align::Center), |view| {
                    let name = Approach::NAMES[side as usize];
                    view.colored_label(ACCENT, format!("{name} reinforced"))
                        .on_hover_text(format!(
                            "The Outpost expects another attack from the {name}.\nExtra posts tonight · {posts}"
                        ));
                    glyph_widget(view, Glyph::Shield, ACCENT, 16.);
                });
            }
        });
        settings = direction_buttons(view, hive, settings, by_side);

        view.add_space(section_gap);
        view.separator();
        view.add_space(section_gap);
        if let Some(WaveOrder::Formation(formation)) = order_picker(
            view, hive, phase, WaveOrder::Formation(settings.formation),
        ) {
            settings = settings.with_formation(formation);
        }
        order_description(view, settings.formation.spec().description, ACCENT);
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
            order_description(view, format!("This wave has no {needed} brood."), ACCENT);
        }
        view.add_space(ORDER_SECTION_GAP);
        if let Some(WaveOrder::Tactic(tactic)) = order_picker(
            view, hive, phase, WaveOrder::Tactic(settings.tactic),
        ) {
            settings = settings.with_tactic(tactic);
        }
        let description = settings.tactic.spec().description;
        let affected: usize = wave
            .iter()
            .filter(|hatch| settings.tactic.applies_to(hatch.kind))
            .map(|hatch| hatch.kind.purchase_hatch_count())
            .sum();
        let creatures: usize = wave
            .iter()
            .map(|hatch| hatch.kind.purchase_hatch_count())
            .sum();
        let (detail, tint) = if wave.is_empty() {
            (description.to_owned(), MUTED)
        } else if affected == 0 {
            (format!("{description} No matching brood in this wave."), ACCENT)
        } else {
            (format!("{description}  ·  {affected} of {creatures} brood affected"), TACTIC_GREEN)
        };
        order_description(view, detail, tint);
    });
    (settings != current).then_some(Order::ChangeWave(phase, settings))
}

fn order_description(view: &mut egui::Ui, text: impl Into<String>, color: Color32) {
    egui::Frame::new()
        .inner_margin(egui::Margin {
            left: 10,
            ..Default::default()
        })
        .show(view, |view| {
            view.label(RichText::new(text).size(13.).color(color));
        });
}

fn direction_buttons(
    view: &mut egui::Ui,
    hive: &Hive,
    mut settings: WaveSettings,
    by_side: [usize; Approach::ALL.len()],
) -> WaveSettings {
    let gap = if view.available_width() >= 380. {
        8.
    } else {
        4.
    };
    let min_width = if by_side.iter().any(|&capacity| capacity >= 100) {
        78.
    } else {
        70.
    };
    let columns = if view.available_width() >= 4. * min_width + 3. * gap {
        4
    } else {
        2
    };
    let width = (view.available_width() - (columns - 1) as f32 * gap) / columns as f32;
    let roomy = width >= 88.;
    let height = if roomy { 78. } else { 66. };
    let row_offset = if roomy { 16. } else { 13. };
    let half = (width * 0.5 - 4.).min(48.);
    let (icon_radius, icon_gap, font_size) = if width >= 104. {
        (7., 4., 13.)
    } else if roomy {
        (6., 3., 11.)
    } else {
        (5., 2., 10.)
    };
    let font = FontId::monospace(font_size);
    for row in Approach::ALL.chunks(columns) {
        view.horizontal(|view| {
            view.spacing_mut().item_spacing.x = gap;
            for &approach in row {
                let selected = settings.uses_approach(approach);
                let enabled = !selected
                    || Approach::ALL
                        .iter()
                        .any(|&other| other != approach && settings.uses_approach(other));
                let name = Approach::NAMES[approach as usize];
                let capacity = by_side[approach as usize];
                let bonus = hive.memory.direction_bonus(approach);
                let mut control = egui::Button::new(())
                    .selected(selected)
                    .min_size(vec2(width, height));
                if selected {
                    control = control.stroke(Stroke::new(1., ACCENT));
                }
                let button = view.add_enabled(enabled, control);
                let center = button.rect.center();
                let painter = view.painter();
                glyph(
                    painter,
                    center + vec2(if roomy { -23. } else { -19. }, -row_offset),
                    Glyph::Compass(Some(approach)),
                    if selected { ACCENT } else { MUTED },
                    if roomy { 1.2 } else { 1. },
                );
                painter.text(
                    center + vec2(if roomy { 13. } else { 10. }, -row_offset),
                    Align2::CENTER_CENTER,
                    name,
                    FontId::proportional(if roomy { 15. } else { 13. }),
                    INK,
                );
                let brood_color = if capacity > 0 { INK } else { MUTED };
                let damage_color = if capacity > 0 && bonus > 0 { ACCENT } else { MUTED };
                glyph(
                    painter,
                    center + vec2(icon_radius - half, row_offset),
                    Glyph::BreedingCapacity,
                    brood_color,
                    icon_radius / 9.,
                );
                painter.text(
                    center + vec2(2. * icon_radius + icon_gap - half, row_offset),
                    Align2::LEFT_CENTER,
                    capacity.to_string(),
                    font.clone(),
                    brood_color,
                );
                let damage = painter.text(
                    center + vec2(half, row_offset),
                    Align2::RIGHT_CENTER,
                    format!("+{bonus}%"),
                    font.clone(),
                    damage_color,
                );
                glyph(
                    painter,
                    damage.left_center() - vec2(icon_radius + icon_gap, 0.),
                    Glyph::Damage,
                    damage_color,
                    icon_radius / 9.,
                );
                let detail = format!(
                    "{name} · {capacity} breeding capacity in this wave\n+{bonus}% damage for brood entering from this side"
                );
                button.widget_info(|| {
                    egui::WidgetInfo::selected(egui::WidgetType::Button, enabled, selected, &detail)
                });
                if button
                    .on_disabled_hover_text(format!(
                        "{detail}\nKeep at least one direction selected."
                    ))
                    .on_hover_text(detail)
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

fn order_picker(
    view: &mut egui::Ui,
    hive: &Hive,
    phase: AssaultPhase,
    current: WaveOrder,
) -> Option<WaveOrder> {
    let spec = current.spec();
    let last = hive.memory.last_tactics(phase);
    let (category, label, previous) = match current {
        WaveOrder::Formation(_) => (
            OrderCategory::Formation,
            "Formation",
            last.map(|(formation, _)| WaveOrder::Formation(formation)),
        ),
        WaveOrder::Tactic(_) => (
            OrderCategory::Tactic,
            "Tactic",
            last.map(|(_, tactic)| WaveOrder::Tactic(tactic)),
        ),
    };
    let (icon, tint) = category_style(category);
    view.horizontal(|view| {
        glyph_widget(view, icon, tint, 17.);
        view.label(label);
        if let Some(previous) = previous {
            let bonus = hive.memory.tactic_bonus(phase, previous);
            if bonus > 0 {
                view.with_layout(Layout::right_to_left(Align::Center), |view| {
                    if previous == current {
                        damage_label(view, &format!("+{bonus}%"), ACCENT, 13.);
                    } else {
                        view.colored_label(
                            MUTED,
                            format!("{} +{bonus}% available", previous.spec().name),
                        );
                    }
                });
            }
        }
    });
    view.scope(|view| {
        view.spacing_mut().button_padding.x = 12.;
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
                    order_icon(current),
                    tint,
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
                for order in category.choices() {
                    if !hive.order_unlocked(order) {
                        continue;
                    }
                    let bonus = hive.memory.tactic_bonus(phase, order);
                    let memory = (bonus > 0).then(|| format!("Hive memory · +{bonus}% damage"));
                    if order_card(view, order, Some(order == current), memory.as_deref(), 0.)
                        .clicked()
                    {
                        chosen = Some(order);
                    }
                }
                chosen
            });
        picker.inner.flatten()
    })
    .inner
}

fn order_card(
    view: &mut egui::Ui,
    order: WaveOrder,
    selected: Option<bool>,
    status: Option<&str>,
    min_height: f32,
) -> egui::Response {
    let spec = order.spec();
    let tint = match order {
        WaveOrder::Formation(_) => ACCENT,
        WaveOrder::Tactic(_) => TACTIC_GREEN,
    };
    let width = view.available_width();
    let compact = width < 240.;
    let painter = view.painter();
    let selectable = selected.is_some();
    let radius = match (compact, selectable) {
        (true, true) => 12.,
        (true, false) => 14.,
        (false, true) => 17.,
        (false, false) => (min_height * 0.38).round().clamp(20., 24.),
    };
    let left = 2. * radius + if compact { 12. } else { 16. };
    let text_width = (width - left - 9.).max(40.);
    let title = painter.layout(
        spec.name.into(),
        FontId::proportional(if width < 135. {
            12.
        } else if compact {
            13.
        } else {
            15.
        }),
        tint,
        text_width,
    );
    let description = painter.layout(
        spec.description.into(),
        FontId::proportional(12.),
        MUTED,
        if compact { width - 18. } else { text_width },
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
    let title_height = title.size().y.max(if compact { 2. * radius } else { 18. });
    let text_gap = if selectable { 3. } else { 6. };
    let min_padding = if selectable || compact { 8. } else { 4. };
    let content_height = title_height + text_gap + description.size().y + status_height;
    let height = (content_height + 2. * min_padding).max(46.).max(min_height);
    let padding = (height - content_height) * 0.5;
    let selected = selected.unwrap_or(false);
    let sense = if selectable {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = view.allocate_exact_size(vec2(width, height), sense);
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
            true,
            selected,
            format!(
                "{}. {} {}",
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

    let title_top = rect.left_top() + vec2(left, padding);
    let center = if compact {
        rect.left_top() + vec2(radius + 7., padding + title_height * 0.5)
    } else {
        rect.left_center() + vec2(left * 0.5, 0.)
    };
    let badge = match order {
        WaveOrder::Formation(_) => Color32::from_rgb(61, 52, 33),
        WaveOrder::Tactic(_) => Color32::from_rgb(42, 59, 39),
    };
    painter.circle_filled(center, radius, badge);
    glyph(painter, center, order_icon(order), tint, radius / 12.);
    painter.galley(
        title_top + vec2(0., (title_height - title.size().y) * 0.5),
        title,
        tint,
    );
    let description_top = rect.left_top()
        + vec2(
            if compact { 9. } else { left },
            padding + title_height + text_gap,
        );
    let description_height = description.size().y;
    painter.galley(description_top, description, MUTED);
    if let Some(status) = status_text {
        painter.galley(
            description_top + vec2(0., description_height + 4.),
            status,
            ACCENT,
        );
    }

    response
}

fn army_panel(
    view: &mut egui::Ui,
    ui: &Interface,
    waves: &[Vec<Hatch>; AssaultPhase::ALL.len()],
    army: ArmyCapacity,
    used: [usize; AssaultPhase::ALL.len()],
    height: Option<f32>,
) -> Option<Order> {
    let width = view.available_width();
    let free = army.free(used);
    let mut counts = [[0; AssaultPhase::ALL.len()]; Kind::HIVE.len()];
    for (index, wave) in waves.iter().enumerate() {
        for hatch in wave {
            counts[hatch.kind.brood_index()][index] += 1;
        }
    }
    card_frame()
        .show(view, |view| {
            view.set_width((width - CARD_PADDING).max(1.));
            let top = view.next_widget_position().y;
            view.set_min_height((height.unwrap_or_default() - CARD_PADDING).max(0.));
            let scroll_style = egui::style::ScrollStyle::solid();
            let rows_width = (view.available_width() - scroll_style.allocated_width()).max(1.);
            view.spacing_mut().scroll = scroll_style;
            let gap = 5.;
            let name_width = (rows_width * 0.46)
                .min(rows_width - 3. * (mobile::TAP_HEIGHT + gap))
                .clamp(1., 180.);
            let phase_width = ((rows_width - name_width) / 3. - gap).max(mobile::TAP_HEIGHT);
            let count_size = vec2(
                (phase_width * 0.6).max(mobile::TAP_HEIGHT),
                control_height(view),
            );
            let row_height = 58.;
            let (name_layout, portrait_size) = if name_width < 136. {
                (Layout::top_down(Align::Center), 42.)
            } else {
                (Layout::left_to_right(Align::Center), 56.)
            };
            let title = |view: &mut egui::Ui| {
                glyph_widget(view, Glyph::Ant, ACCENT, 24.);
                view.label(RichText::new("Army deployment").size(17.).strong());
            };
            let empty = waves.iter().all(Vec::is_empty);
            let inline_title = name_width >= 170.;
            if empty || !inline_title {
                view.horizontal(title);
            }
            if empty {
                view.colored_label(MUTED, "Buy brood in the Hatchery to fill your waves.");
                return None;
            }
            let headers = view
                .horizontal(|view| {
                    view.spacing_mut().item_spacing.x = gap;
                    if inline_title {
                        view.allocate_ui_with_layout(
                            vec2(name_width, 34.),
                            Layout::left_to_right(Align::Center),
                            |view| {
                                view.set_min_width(name_width);
                                title(view);
                            },
                        );
                    } else {
                        view.add_space(name_width + gap);
                    }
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
                let style = view.style_mut();
                if let Some(font) = style.text_styles.get_mut(&style.drag_value_text_style) {
                    font.size = 15.;
                }
                let mut order = None;
                for kind in brood_by_level() {
                    let counts = counts[kind.brood_index()];
                    let total: usize = counts.iter().sum();
                    if total == 0 {
                        continue;
                    }
                    let cost = kind.breeding_cost();
                    let pack = kind.purchase_hatch_count();
                    let name = if pack > 1 {
                        format!("{} ×{pack}", kind.brood().name)
                    } else {
                        kind.brood().name.to_owned()
                    };
                    let cost_unit = if pack > 1 { "per hatch" } else { "each" };
                    view.push_id(kind.brood_index(), |view| {
                        view.allocate_ui_with_layout(
                            vec2(rows_width, row_height),
                            Layout::left_to_right(Align::Center),
                            |view| {
                                view.spacing_mut().item_spacing.x = gap;
                                view.allocate_ui_with_layout(
                                    vec2(name_width, row_height),
                                    name_layout,
                                    |view| {
                                        view.set_min_width(name_width);
                                        view.spacing_mut().item_spacing = vec2(8., 1.);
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
                                        view.allocate_ui_with_layout(
                                            vec2(view.available_width(), 40.),
                                            Layout::top_down(if name_width < 136. { Align::Center } else { Align::Min }),
                                            |view| {
                                                view.spacing_mut().item_spacing.y = 5.;
                                                view.add(egui::Label::new(RichText::new(&name).size(15.).strong()).wrap());
                                                balance(
                                                    view, Glyph::BreedingCapacity, cost,
                                                    &format!("{total} × {cost} = {} breeding capacity across all waves", total * cost),
                                                    true,
                                                );
                                            },
                                        );
                                    },
                                );
                                let slots = free.map(|capacity| capacity / cost);
                                for (phase, count) in AssaultPhase::ALL.into_iter().zip(counts) {
                                    let range = phase.brood_range(counts, slots);
                                    let mut value = count;
                                    let (cell, _) = view.allocate_exact_size(
                                        vec2(phase_width, row_height),
                                        Sense::hover(),
                                    );
                                    view.place(
                                        Rect::from_center_size(cell.center(), count_size),
                                        |view: &mut egui::Ui| {
                                            view.add_enabled(
                                                range.start() < range.end(),
                                                egui::DragValue::new(&mut value)
                                                    .range(range)
                                                    .update_while_editing(false),
                                            )
                                        },
                                    )
                                    .labelled_by(headers[phase as usize])
                                    .on_hover_text(format!(
                                        "{} · {cost} breeding capacity {cost_unit}\n{count} assigned · {} capacity\nDrag to adjust or click to type a count.",
                                        name, count * cost
                                    ))
                                    .on_disabled_hover_ui(|view| {
                                        view.label(format!("{name} · {cost} breeding capacity {cost_unit}"));
                                        let name = phase.name();
                                        let limit = army.limit(phase);
                                        if cost > limit {
                                            view.label(format!("One costs more than the entire {name} limit of {limit}."));
                                        } else if count == 0 {
                                            view.label(format!("{name} has {} capacity free. Move other brood first.", free[phase as usize]));
                                        } else if phase == AssaultPhase::Main {
                                            view.label("Neither Opening nor Reserve has room for this hatch.");
                                        } else {
                                            view.label("Reducing this count sends brood to Main attack, which has too little space.");
                                        }
                                    });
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
            // In the stacked layout, keep the wave selector within reach even with a full army.
            let rows_height = match height {
                Some(height) => height - CARD_PADDING - (view.next_widget_position().y - top),
                None => 3. * row_height + 2. * view.spacing().item_spacing.y,
            };
            let scroll = egui::ScrollArea::vertical()
                .id_salt("army-deployment-rows")
                .max_height(rows_height.max(0.))
                .min_scrolled_height(0.)
                .auto_shrink([false, height.is_none()])
                .show(view, rows);
            let order = scroll.inner;
            scrollbar_cursor(view, scroll);
            order
        })
        .inner
}

fn discoveries(view: &mut egui::Ui, hive: &Hive) -> Option<Order> {
    view.add_space(8.);
    view.spacing_mut().item_spacing = vec2(ORDER_SECTION_GAP, 4.);
    view.columns_const(|[left, right]| {
        let formations = discovery_column(left, hive, OrderCategory::Formation);
        let tactics = discovery_column(right, hive, OrderCategory::Tactic);
        formations.or(tactics)
    })
}

fn discovery_column(view: &mut egui::Ui, hive: &Hive, category: OrderCategory) -> Option<Order> {
    let choices = category.choices();
    let known = choices
        .into_iter()
        .filter(|&order| hive.order_unlocked(order));
    let count = known.clone().count();
    let complete = count == choices.len();
    let (heading, label) = match category {
        OrderCategory::Formation => ("Formations", "Discover formation"),
        OrderCategory::Tactic => ("Tactics", "Discover tactic"),
    };
    let (icon, tint) = category_style(category);
    let width = view.available_width();
    let compact = width < 260.;
    view.horizontal(|view| {
        view.spacing_mut().item_spacing.x = 5.;
        if width >= 150. {
            glyph_widget(view, icon, tint, if compact { 18. } else { 22. });
        }
        view.label(
            RichText::new(heading)
                .strong()
                .color(tint)
                .size(if compact { 14. } else { 18. }),
        );
        view.with_layout(Layout::right_to_left(Align::Center), |view| {
            view.label(
                RichText::new(format!("{count}/{}", choices.len()))
                    .monospace()
                    .size(if compact { 14. } else { 16. })
                    .color(INK),
            );
        });
    });

    let clicked = !complete && discovery_button(view, hive, label, tint, compact);
    let gap = view.spacing().item_spacing.y;
    for (index, order) in known.enumerate() {
        // Share the remaining space without stretching a starter card across the panel.
        let rows = (count.max(5) - index) as f32;
        let height = ((view.available_height() + gap) / rows - gap).round();
        order_card(view, order, None, None, height);
    }
    clicked.then_some(Order::Discover(category))
}

fn discovery_button(
    view: &mut egui::Ui,
    hive: &Hive,
    label: &str,
    tint: Color32,
    compact: bool,
) -> bool {
    let width = view.available_width();
    let enabled = hive.essence() >= TACTIC_DISCOVERY_COST;
    let height = if compact {
        53.
    } else {
        control_height(view).max(38.)
    };
    let mut button = egui::Button::new(()).min_size(vec2(width, height));
    if enabled {
        button = button.stroke(Stroke::new(1., tint));
    }
    let button = view.add_enabled(enabled, button);
    let center = button.rect.center();
    let painter = view.painter();
    let text_color = if enabled { INK } else { MUTED };
    let font = FontId::proportional(if width < 140. { 12. } else { 14. });
    let offset = if compact {
        vec2(0., -10.)
    } else {
        vec2(-45., 0.)
    };
    let name = painter.text(
        center + offset,
        Align2::CENTER_CENTER,
        label,
        font,
        text_color,
    );
    let cost = format!("{TACTIC_DISCOVERY_COST} Essence");
    let price = if compact {
        center + vec2(10., 10.)
    } else {
        egui::pos2(name.right() + 57., center.y)
    };
    let color = if enabled { ACCENT } else { MUTED };
    let rect = painter.text(
        price,
        Align2::CENTER_CENTER,
        &cost,
        FontId::proportional(13.),
        color,
    );
    glyph(
        painter,
        rect.left_center() - vec2(12., 0.),
        Glyph::Essence,
        color,
        0.86,
    );
    button.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            enabled,
            format!("{label} · {cost}"),
        )
    });
    button.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

fn card_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(CARD_FILL)
        .stroke(Stroke::new(1., BORDER))
        .corner_radius(5)
        .inner_margin(10)
}

fn category_style(category: OrderCategory) -> (Glyph, Color32) {
    match category {
        OrderCategory::Formation => (Glyph::FormationLayout, ACCENT),
        OrderCategory::Tactic => (Glyph::WavePower, TACTIC_GREEN),
    }
}

fn order_icon(order: WaveOrder) -> Glyph {
    match order {
        WaveOrder::Formation(formation) => Glyph::Formation(formation),
        WaveOrder::Tactic(tactic) => Glyph::Tactic(tactic),
    }
}

#[cfg(test)]
#[test]
fn completed_discovery_columns_reclaim_their_button_space_independently() {
    let ctx = egui::Context::default();
    let panel = Rect::from_min_size(egui::Pos2::ZERO, vec2(1052., 484.));
    let mut hive = Hive::default();
    hive.resources[2] = 14 * TACTIC_DISCOVERY_COST;
    for category in [OrderCategory::Formation, OrderCategory::Tactic] {
        for _ in 1..category.choices().len() {
            assert!(hive.apply(Order::Discover(category), false, 0.));
        }
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(panel),
                ..Default::default()
            },
            |view| {
                discoveries(view, &hive);
            },
        );
        output.textures_delta.clear();
        let has_label = |label: &str| {
            output.shapes.iter().any(|shape| {
                matches!(&shape.shape, egui::Shape::Text(text) if text.galley.text() == label)
            })
        };
        assert!(!has_label("All discovered"));
        assert!(!has_label("Discover formation"));
        assert_eq!(
            has_label("Discover tactic"),
            category == OrderCategory::Formation
        );

        let cards = output.shapes.iter().filter_map(|shape| match &shape.shape {
            egui::Shape::Rect(card) if card.fill == CARD_FILL => Some(card.rect),
            _ => None,
        });
        let completed = cards
            .filter(|rect| {
                (rect.center().x < panel.center().x) == (category == OrderCategory::Formation)
            })
            .collect::<Vec<_>>();
        assert_eq!(completed.len(), category.choices().len());
        assert!((completed.last().unwrap().bottom() - panel.bottom()).abs() < 1.);
    }
}

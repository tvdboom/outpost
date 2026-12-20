use bevy_egui::egui::{self, Align, Color32, CursorIcon, Layout, RichText, TextureId, Vec2, vec2};

use super::brood_by_level;
use crate::{
    combat::Kind,
    hive::{Adaptations, BroodPath, Hive, Order, Side, mutation_power},
    ui::{
        day::{quantity_control, quantity_control_width},
        hud::{
            Glyph, brood_combat_stats, brood_stat, brood_tactical_notes, inspector_balances,
            purchase::PurchaseBlocker,
        },
        interface::{ACCENT, INK, MUTED, brood_portrait_uv, scrollbar_cursor},
        mobile,
    },
};

pub(super) fn draw(
    view: &mut egui::Ui,
    hive: &Hive,
    texture: Option<TextureId>,
    compact: bool,
) -> Option<Order> {
    let (unlocked_only, paths) = toolbar(view, hive, compact);
    view.separator();
    let mut order = None;
    let scroll = egui::ScrollArea::vertical()
        .id_salt(("hatchery-list", unlocked_only, paths))
        .wheel_scroll_multiplier(vec2(1., 1.5))
        .max_height(view.available_height().max(0.))
        .auto_shrink([false, false])
        .show(view, |view| {
            if !paths.iter().any(|&selected| selected) {
                view.colored_label(MUTED, "No brood types selected");
                return;
            }
            view.style_mut().interaction.selectable_labels = false;
            let adaptations = hive.adaptations();
            let mut matching = brood_by_level()
                .filter(|kind| {
                    paths[kind.brood_path() as usize]
                        && (!unlocked_only || hive.unlock_requirement(*kind).is_none())
                })
                .peekable();
            if matching.peek().is_none() {
                view.colored_label(MUTED, "No unlocked brood in the selected types");
            }
            for kind in matching {
                order = view
                    .push_id(kind.brood_index(), |view| {
                        brood_row(view, hive, kind, adaptations, texture, compact)
                    })
                    .inner
                    .or(order);
                view.separator();
            }
        });
    scrollbar_cursor(view, scroll);
    order
}

fn toolbar(
    view: &mut egui::Ui,
    hive: &Hive,
    compact: bool,
) -> (bool, [bool; BroodPath::ALL.len()]) {
    let id = view.make_persistent_id("hatchery-filters");
    let (mut unlocked_only, mut paths) = view
        .data(|data| data.get_temp(id))
        .unwrap_or((false, [true; BroodPath::ALL.len()]));
    let split = view.available_width() < 550.;
    let height = if compact { mobile::TAP_HEIGHT } else { 31. };
    let balances = |view: &mut egui::Ui| {
        let [biomass, resin, _] = hive.resources;
        inspector_balances(
            view,
            id,
            view.available_rect_before_wrap(),
            ACCENT,
            if compact { 12. } else { 14. },
            &[
                (Glyph::Biomass, biomass.to_string(), "Available Biomass"),
                (Glyph::Resin, resin.to_string(), "Available Resin"),
                (
                    Glyph::BreedingCapacity,
                    hive.breeding_remaining().to_string(),
                    &format!(
                        "Breeding capacity remaining\n{} used today · {} total",
                        hive.breeding_used(),
                        hive.breeding_capacity()
                    ),
                ),
            ],
        );
    };
    view.allocate_ui_with_layout(
        vec2(view.available_width(), height),
        Layout::left_to_right(Align::Center),
        |view| {
            view.set_min_height(height);
            view.spacing_mut().item_spacing.x = if split { 5. } else { 12. };
            view.checkbox(&mut unlocked_only, RichText::new("Unlocked").size(12.))
                .on_hover_text("Hide brood that still require research")
                .on_hover_cursor(CursorIcon::PointingHand);
            for (checked, label) in paths.iter_mut().zip(BroodPath::NAMES) {
                view.checkbox(checked, RichText::new(label).size(12.))
                    .on_hover_cursor(CursorIcon::PointingHand);
            }
            if !split {
                balances(view);
            }
        },
    );
    if split {
        view.allocate_ui_with_layout(
            vec2(view.available_width(), 22.),
            Layout::left_to_right(Align::Center),
            |view| {
                view.set_min_height(22.);
                balances(view);
            },
        );
    }
    let filters = (unlocked_only, paths);
    view.data_mut(|data| data.insert_temp(id, filters));
    filters
}

pub(super) fn brood_count_badge(view: &egui::Ui, portrait: egui::Rect, count: usize) {
    if count == 0 {
        return;
    }
    let painter = view.painter();
    let number = painter.layout_no_wrap(count.to_string(), egui::FontId::monospace(14.), INK);
    let badge_size = (number.size() + vec2(10., 4.)).max(vec2(20., 20.));
    let corner = portrait.right_bottom() - vec2(4., 4.);
    let badge = egui::Rect::from_min_size(corner - badge_size, badge_size);
    painter.rect_filled(badge, 4, Color32::from_black_alpha(220));
    painter.galley(badge.center() - number.size() * 0.5, number, INK);
}

fn brood_row(
    view: &mut egui::Ui,
    hive: &Hive,
    kind: Kind,
    adaptations: Adaptations,
    texture: Option<TextureId>,
    compact: bool,
) -> Option<Order> {
    let width = view.available_width();
    const COLUMN_BREAKPOINT: f32 = 800.;
    let wide = width >= COLUMN_BREAKPOINT;
    let room = egui::remap_clamp(width, COLUMN_BREAKPOINT..=1050., 0. ..=1.);
    let portrait_size = if wide {
        egui::lerp(96. ..=118., room)
    } else if width >= 340. {
        86.
    } else {
        72.
    };
    let control_size = if compact { mobile::TAP_HEIGHT } else { 36. };
    let controls_width = quantity_control_width(control_size);
    let gap = if wide {
        egui::lerp(8. ..=20., room)
    } else {
        8.
    };
    let readout_width = if wide {
        216.
    } else {
        width - controls_width - gap - 4.
    };
    let requirement = hive.unlock_requirement(kind);
    let affordable = hive.affordable_brood(kind);
    let purchase_blocker = (affordable == 0).then(|| {
        let [biomass, resin] = hive.hatch_price(kind);
        match requirement {
            Some(project) => PurchaseBlocker::Research(format!("Requires {}", project.spec().name)),
            None if hive.resources[0] < biomass => {
                PurchaseBlocker::Resources("Not enough Biomass".into())
            }
            None if hive.resources[1] < resin => {
                PurchaseBlocker::Resources("Not enough Resin".into())
            }
            None => PurchaseBlocker::Resources("Not enough breeding capacity today".into()),
        }
    });
    let boss = kind == Kind::CrownTarantula;
    let count = hive.army_kind(kind);

    let portrait = |view: &mut egui::Ui| {
        let size = Vec2::splat(portrait_size);
        let rect = if let Some(texture) = texture {
            view.add(
                egui::Image::new((texture, size))
                    .uv(brood_portrait_uv(kind))
                    .corner_radius(5)
                    .tint(if requirement.is_some() {
                        Color32::WHITE.gamma_multiply(0.48)
                    } else {
                        Color32::WHITE
                    }),
            )
            .rect
        } else {
            view.allocate_space(size).1
        };
        brood_count_badge(view, rect, count);
    };
    let identity = |view: &mut egui::Ui| {
        let portrait_bottom = view.next_widget_position().y + portrait_size;
        view.label(
            RichText::new(kind.brood().name)
                .size(if compact { 18. } else { 20. })
                .strong()
                .color(if requirement.is_some() { MUTED } else { INK }),
        );
        view.add(
            egui::Label::new(
                RichText::new(kind.brood().description)
                    .size(14.)
                    .color(MUTED),
            )
            .wrap(),
        );
        if let Some(blocker) = &purchase_blocker {
            blocker.show_below(view, portrait_bottom);
        }
    };
    let notes = |view: &mut egui::Ui| {
        brood_tactical_notes(view, kind, boss, Side::Hive);
    };
    let font_size = if compact { 12. } else { 13. };
    let readouts = |view: &mut egui::Ui| {
        view.set_width(readout_width);
        view.spacing_mut().item_spacing = vec2(6., 3.);
        brood_statistics(view, hive, kind, adaptations, font_size);
        view.add_space(8.);
        brood_costs(view, hive, kind, font_size);
    };
    let controls = |view: &mut egui::Ui| {
        view.allocate_ui_with_layout(
            vec2(controls_width, 0.),
            Layout::top_down(Align::Center),
            |view| {
                view.set_width(controls_width);
                quantity_controls(view, hive, kind, count, control_size, affordable)
            },
        )
        .inner
    };

    view.spacing_mut().item_spacing = vec2(gap, 4.);
    if wide {
        let notes_width = egui::lerp(178. ..=246., room);
        let identity_width =
            width - portrait_size - notes_width - readout_width - controls_width - 4. * gap - 4.;
        view.horizontal_top(|view| {
            portrait(view);
            view.allocate_ui_with_layout(
                vec2(identity_width, 0.),
                Layout::top_down(Align::Min),
                |view| {
                    view.set_width(identity_width);
                    identity(view);
                },
            );
            view.allocate_ui_with_layout(
                vec2(notes_width, 0.),
                Layout::top_down(Align::Min),
                |view| {
                    view.set_width(notes_width);
                    notes(view);
                },
            );
            view.allocate_ui_with_layout(
                vec2(readout_width, 0.),
                Layout::top_down(Align::Min),
                readouts,
            );
            controls(view)
        })
        .inner
    } else {
        let identity_width = width - portrait_size - gap - 4.;
        view.horizontal_top(|view| {
            portrait(view);
            view.allocate_ui_with_layout(
                vec2(identity_width, 0.),
                Layout::top_down(Align::Min),
                |view| {
                    view.set_width(identity_width);
                    identity(view);
                },
            );
        });
        view.scope(|view| {
            view.spacing_mut().item_spacing = vec2(6., 3.);
            brood_statistics(view, hive, kind, adaptations, font_size);
        });
        let order = view
            .horizontal_top(|view| {
                view.allocate_ui_with_layout(
                    vec2(readout_width, 0.),
                    Layout::top_down(Align::Min),
                    |view| {
                        view.set_width(readout_width);
                        view.spacing_mut().item_spacing = vec2(6., 3.);
                        brood_costs(view, hive, kind, font_size);
                    },
                );
                controls(view)
            })
            .inner;
        notes(view);
        order
    }
}

fn section_title(view: &mut egui::Ui, title: &str) {
    view.label(RichText::new(title).size(12.).strong().color(MUTED));
}

fn brood_statistics(
    view: &mut egui::Ui,
    hive: &Hive,
    kind: Kind,
    adaptations: Adaptations,
    font_size: f32,
) {
    let mut spec = kind.spec();
    spec.speed *= adaptations.speed(kind);
    let boss = kind == Kind::CrownTarantula;
    let mutation = hive.mutation_level(kind);
    let health = kind.starting_health(boss, mutation, adaptations);
    let damage = kind.stats(boss).damage * mutation_power(mutation) * adaptations.damage(kind);
    section_title(view, "Statistics");
    brood_combat_stats(view, &spec, health, damage, kind.armor(boss), font_size);
}

fn brood_costs(view: &mut egui::Ui, hive: &Hive, kind: Kind, font_size: f32) {
    let pack = kind.purchase_hatch_count();
    let title = if pack > 1 {
        format!("Costs · {pack} per hatch")
    } else {
        "Costs".to_owned()
    };
    section_title(view, &title);
    let [biomass, resin] = hive.hatch_price(kind);
    let unit = if pack > 1 { "hatch" } else { "creature" };
    view.horizontal_wrapped(|view| {
        for (glyph, amount, hint) in [
            (Glyph::Biomass, biomass, format!("Biomass per {unit}")),
            (Glyph::Resin, resin, format!("Resin per {unit}")),
            (
                Glyph::BreedingCapacity,
                kind.brood().breeding,
                format!("Breeding capacity per {unit}"),
            ),
        ] {
            if amount > 0 {
                brood_stat(view, glyph, &amount.to_string(), &hint, font_size);
            }
        }
    });
}

fn quantity_controls(
    view: &mut egui::Ui,
    hive: &Hive,
    kind: Kind,
    count: usize,
    size: f32,
    affordable: u32,
) -> Option<Order> {
    let count = u32::try_from(count).unwrap_or(u32::MAX);
    let refundable = hive.refundable_brood(kind);
    let pack = kind.purchase_hatch_count();
    let decrease_hint = if refundable > 0 {
        if pack > 1 {
            "Refund one hatch"
        } else {
            "Refund one"
        }
    } else {
        "Refunds are available for creatures bought today"
    };
    let value_hint = if pack > 1 {
        format!(
            "{} hatches of {pack} · {} creatures in army",
            count,
            count as usize * pack
        )
    } else {
        format!("{} in army", kind.brood().name)
    };
    let increase_hint = if pack > 1 {
        format!("Hatch {pack} together")
    } else {
        "Hatch one".to_owned()
    };
    let next = quantity_control(
        view,
        size,
        count,
        count.saturating_sub(refundable)..=count.saturating_add(affordable),
        [&value_hint, &increase_hint, decrease_hint],
    )?;
    if next > count {
        Some(Order::AddBrood(hive.hatch_for_purchase(kind), next - count))
    } else {
        Some(Order::RemoveBrood(kind, count - next))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hive::Evolution;

    #[test]
    fn crown_statistics_fit_on_one_row_at_desktop_and_mobile_widths() {
        let hive = Hive::default();
        for width in [1070., 830., 320.] {
            let ctx = egui::Context::default();
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 600.));
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                },
                |view| {
                    brood_row(
                        view,
                        &hive,
                        Kind::CrownTarantula,
                        hive.adaptations(),
                        None,
                        width < 800.,
                    );
                },
            );
            output.textures_delta.clear();
            let stat_position = |label| {
                output
                    .shapes
                    .iter()
                    .find_map(|clipped| match &clipped.shape {
                        egui::Shape::Text(text) if text.galley.text() == label => {
                            let rect = text.visual_bounding_rect();
                            screen.contains_rect(rect).then_some(text.pos)
                        }
                        _ => None,
                    })
                    .unwrap_or_else(|| panic!("missing {label} at width {width}"))
            };
            let positions = ["20K", "1.1K", "78%", "8.3"].map(stat_position);
            for pair in positions.windows(2) {
                assert!(pair[0].x < pair[1].x);
                assert!((pair[0].y - pair[1].y).abs() < 1., "width {width}");
            }
        }
    }

    #[test]
    fn purchase_blocker_appears_below_the_description_and_updates_with_the_hive() {
        let kind = Kind::StagBeetle;
        let texture = TextureId::User(1);
        for width in [1070., 320.] {
            let ctx = egui::Context::default();
            let check = |hive: &Hive, expected: Option<&str>| {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            vec2(width, 400.),
                        )),
                        ..Default::default()
                    },
                    |view| {
                        brood_row(
                            view,
                            hive,
                            kind,
                            hive.adaptations(),
                            Some(texture),
                            width < 800.,
                        );
                    },
                );
                output.textures_delta.clear();
                let labels = output
                    .shapes
                    .iter()
                    .filter_map(|clipped| match &clipped.shape {
                        egui::Shape::Text(text) => Some(text),
                        _ => None,
                    });
                let warning = labels.clone().find(|text| {
                    let label = text.galley.text();
                    label.starts_with("Requires ") || label.starts_with("Not enough ")
                });
                assert_eq!(warning.map(|text| text.galley.text()), expected);
                if let Some(warning) = warning {
                    let description = labels
                        .clone()
                        .find(|text| text.galley.text() == kind.brood().description)
                        .unwrap();
                    let color = if warning.galley.text().starts_with("Requires ") {
                        PurchaseBlocker::Research(String::new()).style().text
                    } else {
                        crate::ui::hud::WALL_DANGER
                    };
                    assert_eq!(warning.galley.job.sections[0].format.color, color);
                    assert_eq!(warning.pos.x, description.pos.x);
                    assert!(warning.pos.y > description.visual_bounding_rect().bottom());
                    if width >= 800. {
                        let portrait = output
                            .shapes
                            .iter()
                            .find_map(|clipped| match &clipped.shape {
                                egui::Shape::Rect(rect) if rect.fill_texture_id() == texture => {
                                    Some(rect.rect)
                                }
                                _ => None,
                            })
                            .unwrap();
                        assert!(
                            (warning.visual_bounding_rect().bottom() - portrait.bottom()).abs()
                                < 5.
                        );
                    }
                }
            };

            let mut hive = Hive::default();
            let [biomass, resin, _] = hive.resources;
            hive.resources[0] = 0;
            check(&hive, Some("Requires Chitin Brood"));
            assert!(hive.apply(Order::Research(Evolution::ChitinBrood), false, 0.));
            check(&hive, Some("Not enough Biomass"));
            hive.resources[0] = biomass;
            hive.resources[1] = 0;
            check(&hive, Some("Not enough Resin"));
            hive.resources[1] = resin;
            check(&hive, None);

            let hatch = hive.hatch_for_purchase(Kind::WoodAnt);
            assert!(hive.apply(Order::AddBrood(hatch, 8), false, 0.));
            check(&hive, Some("Not enough breeding capacity today"));
        }
    }
}

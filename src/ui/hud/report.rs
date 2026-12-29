use bevy_egui::egui::{self, Color32, RichText, vec2};

use super::{
    Glyph, TAB_GAP, TAB_WIDTH, day_panel_transform, enemy, engineering::equipment_image, glyph,
    gun_icon, inspector_bounds, inspector_header_row, inspector_heading, inspector_panel,
    inspector_tab_strip, row_surface,
};
use crate::{
    combat::{Battle, GuardWeapon, NightReport, WeaponSource},
    hive::Side,
    ui::{
        assets::EngineeringArt,
        interface::{
            ACCENT, BORDER, INK, Interface, MUTED, brood_portrait_uv, scrollbar_cursor,
            window_frame,
        },
        mobile,
    },
};

const THUMBNAIL: f32 = 38.;

pub(crate) fn draw(
    ctx: &egui::Context,
    vp: egui::Rect,
    battle: &Battle,
    ui: &mut Interface,
) -> egui::Response {
    inspector_panel(
        ctx,
        inspector_bounds(vp, battle.phase),
        day_panel_transform(vp, battle.phase, ui.touch_input),
        egui::Id::new("night-report"),
        enemy::OVERVIEW_MAX_WIDTH,
        enemy::OVERVIEW_MARGIN,
        |view| {
            let compact = mobile::compact(vp);
            if inspector_heading(
                view,
                "Night Report",
                Glyph::NightReport,
                ACCENT,
                compact,
                false,
            ) {
                ui.night_report_open = false;
            }
            let reports = battle.night_reports();
            if reports.is_empty() {
                view.add_space(12.);
                view.colored_label(
                    MUTED,
                    "No night reports yet. Reports appear after each night.",
                );
                return;
            }
            let selected = reports
                .iter()
                .position(|report| Some(report.night) == ui.report_night);
            let index = night_tabs(view, reports, selected);
            let report = &reports[index];
            ui.report_night = Some(report.night);
            view.add_space(10.);
            details(view, report, ui, compact, view.available_height());
        },
    )
}

fn night_tabs(view: &mut egui::Ui, reports: &[NightReport], selected: Option<usize>) -> usize {
    let labels: Vec<_> = reports
        .iter()
        .map(|report| format!("Night {}", report.night))
        .collect();
    let width = TAB_WIDTH * labels.len() as f32 + TAB_GAP * (labels.len() - 1) as f32;
    let mut index = selected.unwrap_or(labels.len() - 1);
    let id = view.make_persistent_id("night-report-tab");
    let draw = |view: &mut egui::Ui, index| {
        let row = inspector_header_row(view);
        inspector_tab_strip(view, id, row, &labels, TAB_WIDTH, ACCENT, index)
    };
    if width <= view.available_width() {
        return draw(view, index);
    }

    view.scope(|view| {
        view.style_mut().always_scroll_the_only_direction = true;
        view.spacing_mut().scroll = egui::style::ScrollStyle::solid();
        let mut scroll = egui::ScrollArea::horizontal()
            .id_salt("night-report-tabs")
            .auto_shrink([false, true]);
        if selected.is_none() {
            scroll = scroll.horizontal_scroll_offset(width - view.available_width());
        }
        let output = scroll.show(view, |view| {
            view.set_width(width);
            index = draw(view, index);
        });
        scrollbar_cursor(view, output);
    });
    index
}

pub(super) fn details(
    view: &mut egui::Ui,
    report: &NightReport,
    ui: &mut Interface,
    compact: bool,
    height: f32,
) {
    let columns = view.available_width() >= 560.;
    let gap = if compact { 12. } else { 24. };
    let card_height = if columns { height } else { (height - gap) / 2. };
    let padding = if compact { 9 } else { 14 };
    let frame = window_frame()
        .fill(Color32::from_rgb(28, 35, 31))
        .inner_margin(egui::Margin::symmetric(
            padding,
            if card_height < 110. { 3 } else { padding },
        ));
    let mut card = |view: &mut egui::Ui, side: Side| {
        frame.show(view, |view| {
            view.set_min_width(view.available_width());
            view.set_max_height((card_height - frame.total_margin().sum().y).max(0.));
            view.style_mut().interaction.selectable_labels = false;
            view.spacing_mut().item_spacing = vec2(8., 6.);
            view.spacing_mut().scroll = egui::style::ScrollStyle::solid();
            let scroll = egui::ScrollArea::vertical()
                .id_salt(("night-report-body", report.night, side.index()))
                .min_scrolled_height(0.)
                .auto_shrink([false, true]);
            let mut contents = |view: &mut egui::Ui, rows| {
                damage_heading(view, side, compact, &mut ui.report_average);
                match side {
                    Side::Hive => brood_table(view, report, ui.brood_texture, rows),
                    Side::Outpost => weapon_chart(view, report, ui, rows),
                }
            };
            // Pin headings and totals when there is room for at least one full row below.
            if view.available_height() >= 132. {
                contents(view, Some(scroll));
            } else {
                let output = scroll.show(view, |view| contents(view, None));
                scrollbar_cursor(view, output);
            }
        });
    };
    if columns {
        view.spacing_mut().item_spacing.x = gap;
        view.columns_const(|[left, right]| {
            card(left, Side::Hive);
            card(right, Side::Outpost);
        });
    } else {
        card(view, Side::Hive);
        view.add_space(gap - view.spacing().item_spacing.y);
        card(view, Side::Outpost);
    }
}

fn damage_heading(view: &mut egui::Ui, side: Side, compact: bool, average: &mut bool) {
    let button_size = if compact { mobile::TAP_HEIGHT } else { 27. };
    view.horizontal(|view| {
        view.set_height(button_size);
        match side {
            Side::Hive => {
                view.heading("Brood damage");
            }
            Side::Outpost => {
                view.heading("Outpost damage");
                damage_modes(view, button_size, average);
            }
        }
    });
}

fn damage_rows(
    view: &mut egui::Ui,
    scroll: Option<egui::ScrollArea>,
    rows: impl FnOnce(&mut egui::Ui),
) {
    if let Some(scroll) = scroll {
        let output = scroll.show(view, rows);
        scrollbar_cursor(view, output);
    } else {
        rows(view);
    }
}

fn weapon_chart(
    view: &mut egui::Ui,
    report: &NightReport,
    ui: &Interface,
    scroll: Option<egui::ScrollArea>,
) {
    let mut rows: Vec<_> = report
        .weapons
        .iter()
        .filter(|weapon| weapon.source != WeaponSource::ElectricFence)
        .map(|weapon| {
            let value = if ui.report_average {
                weapon.damage_per_weapon()
            } else {
                weapon.damage
            };
            (weapon, value)
        })
        .collect();
    if rows.is_empty() {
        view.colored_label(MUTED, "No weapons or traps deployed.");
        return;
    }
    view.horizontal(|view| {
        view.colored_label(
            ACCENT,
            if ui.report_average {
                "Average damage per unit"
            } else {
                "Total damage"
            },
        );
        let damage = rows.iter().map(|(row, _)| row.damage).sum();
        // Each soldier already counts once under their issued weapon.
        let count = rows
            .iter()
            .filter(|(row, _)| row.source != WeaponSource::Knife)
            .map(|(row, _)| row.count)
            .sum();
        chart_damage(
            view,
            weapon_damage_label(damage_stat(damage, count, ui.report_average)),
            ACCENT,
        );
    });
    view.add_space(6.);
    rows.sort_by(|(a, x), (b, y)| {
        y.total_cmp(x)
            .then_with(|| a.source.name().cmp(b.source.name()))
    });
    let scale = rows[0].1;
    damage_rows(view, scroll, |view| {
        for (weapon, damage) in rows {
            view.horizontal(|view| {
                weapon_thumbnail(view, weapon.source, ui, THUMBNAIL);
                view.vertical(|view| {
                    view.horizontal(|view| {
                        view.label(weapon.source.name());
                        chart_damage(view, weapon_damage_label(damage), INK);
                    });
                    damage_bar(view, damage, scale);
                });
            });
        }
    });
}

fn damage_stat(damage: f32, count: u32, average: bool) -> f32 {
    if average {
        damage / count.max(1) as f32
    } else {
        damage
    }
}

fn chart_damage(view: &mut egui::Ui, label: String, color: Color32) {
    view.with_layout(egui::Layout::right_to_left(egui::Align::Center), |view| {
        view.label(RichText::new(label).monospace().color(color));
    });
}

fn damage_bar(view: &mut egui::Ui, damage: f32, scale: f32) {
    let (bar, _) = view.allocate_exact_size(vec2(view.available_width(), 7.), egui::Sense::hover());
    view.painter().rect_filled(bar, 2, BORDER);
    if damage > 0. {
        let width = (bar.width() * (damage / scale)).max(1.).min(bar.width());
        let fill = egui::Rect::from_min_size(bar.min, vec2(width, bar.height()));
        view.painter().rect_filled(fill, 2, ACCENT);
    }
}

fn damage_modes(view: &mut egui::Ui, size: f32, show_average: &mut bool) {
    view.with_layout(egui::Layout::right_to_left(egui::Align::Center), |view| {
        view.spacing_mut().item_spacing.x = 5.;
        for (average, icon, label, tooltip) in [
            (
                true,
                Glyph::Average,
                "Average damage per unit",
                "Average damage per unit.",
            ),
            (false, Glyph::NightReport, "Total damage", "Total damage."),
        ] {
            if damage_mode_button(view, icon, label, tooltip, size, *show_average == average) {
                *show_average = average;
            }
        }
    });
}

fn damage_mode_button(
    view: &mut egui::Ui,
    icon: Glyph,
    label: &str,
    tooltip: &str,
    size: f32,
    selected: bool,
) -> bool {
    let (_, rect) = view.allocate_space(egui::Vec2::splat(size));
    let response = view
        .interact(
            rect,
            egui::Id::new(("night-report-damage-mode", label)),
            egui::Sense::click(),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tooltip);
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, selected, label)
    });
    row_surface(
        view.painter(),
        rect,
        true,
        selected || response.hovered() || response.has_focus(),
    );
    glyph(
        view.painter(),
        rect.center(),
        icon,
        if selected { INK } else { ACCENT },
        0.8,
    );
    response.clicked()
}

pub(super) fn thumbnail_frame(view: &mut egui::Ui, size: f32) -> egui::Rect {
    let (rect, _) = view.allocate_exact_size(egui::Vec2::splat(size), egui::Sense::hover());
    row_surface(view.painter(), rect, true, false);
    rect
}

pub(super) fn weapon_thumbnail(
    view: &mut egui::Ui,
    source: WeaponSource,
    ui: &Interface,
    size: f32,
) {
    let rect = thumbnail_frame(view, size);
    match source {
        WeaponSource::Mount(gun) => gun_icon(
            view.painter(),
            rect.center(),
            Some(gun),
            &ui.gun_textures,
            size - 6.,
        ),
        WeaponSource::Guard(weapon) | WeaponSource::Marine(weapon) => {
            if let Some(texture) = ui.infantry_portrait_texture {
                // Each row is a unit type, with the rifle on the left and bazooka on the right.
                let x = if weapon == GuardWeapon::Bazooka {
                    0.5
                } else {
                    0.
                };
                let y = if matches!(source, WeaponSource::Marine(_)) {
                    0.5
                } else {
                    0.
                };
                let uv = egui::Rect::from_min_size(egui::pos2(x, y), vec2(0.5, 0.5));
                egui::Image::new((texture, rect.size()))
                    .uv(uv)
                    .corner_radius(4)
                    .paint_at(view, rect.shrink(1.));
            } else {
                glyph(view.painter(), rect.center(), Glyph::Soldier, ACCENT, 0.9);
            }
        }
        WeaponSource::Knife => glyph(view.painter(), rect.center(), Glyph::Soldier, ACCENT, 0.9),
        WeaponSource::Trap(trap) => {
            equipment_image(view, ui, trap.into(), rect.center(), size - 6.);
        }
        WeaponSource::ElectricFence => {
            equipment_image(
                view,
                ui,
                EngineeringArt::OuterFence,
                rect.center(),
                size - 6.,
            );
        }
    }
}

fn brood_table(
    view: &mut egui::Ui,
    report: &NightReport,
    texture: Option<egui::TextureId>,
    scroll: Option<egui::ScrollArea>,
) {
    if !report.automated_cultures.is_empty() {
        let names = report
            .automated_cultures
            .iter()
            .map(|culture| culture.name())
            .collect::<Vec<_>>()
            .join(", ");
        view.colored_label(MUTED, format!("Hive used {names}"));
    }
    if report.enemies.is_empty() {
        view.colored_label(MUTED, "No brood encountered.");
        return;
    }
    let mut enemies: Vec<_> = report.enemies.iter().collect();
    enemies.sort_by_key(|(kind, _)| (kind.difficulty_level(), kind.spec().name));
    // Reserve the same gutter for the fixed header and the scrolling tallies.
    let gutter = if scroll.is_some() {
        view.spacing().scroll.allocated_width()
    } else {
        0.
    };
    let width = view.available_width() - gutter;
    let tally_widths = [36., 58., 50.];
    let available = width - tally_widths.iter().sum::<f32>();
    // Distribute spare width between the tallies instead of stretching the name column.
    let column_gap = ((available - 150.) / 3.).max(7.).floor();
    let name_width = (available - 3. * column_gap).max(60.);
    let portrait = if name_width >= 110. {
        Some(THUMBNAIL)
    } else if name_width >= 84. {
        Some(24.)
    } else {
        None
    };
    let portrait_space = portrait.map_or(0., |size| size + view.spacing().item_spacing.x);
    let tally_cell = |view: &mut egui::Ui, size, valign, text| {
        view.allocate_ui_with_layout(size, egui::Layout::right_to_left(valign), |view| {
            view.set_min_size(size);
            view.add(egui::Label::new(text).extend().halign(egui::Align::RIGHT))
        })
        .inner
    };
    let heading = |text| RichText::new(text).color(MUTED).size(12.);
    let heading_height = 2.
        * view
            .fonts_mut(|fonts| fonts.row_height(&egui::FontId::proportional(12.)))
            .ceil();
    view.horizontal(|view| {
        view.spacing_mut().item_spacing.x = column_gap;
        view.allocate_space(vec2(name_width, heading_height));
        let headings = [
            ("Killed", "Brood of this type killed by Outpost defenses."),
            (
                "Structure\ndamage",
                "Damage this brood type dealt to Outpost structures.",
            ),
            (
                "Soldiers\nkilled",
                "Outpost soldiers killed by this brood type.",
            ),
        ];
        for (width, (label, tooltip)) in tally_widths.into_iter().zip(headings) {
            tally_cell(
                view,
                vec2(width, heading_height),
                egui::Align::TOP,
                heading(label),
            )
            .on_hover_text(tooltip);
        }
    });
    damage_rows(view, scroll, |view| {
        egui::Grid::new("night-report-brood")
            .min_col_width(0.)
            .spacing(vec2(column_gap, 8.))
            .start_row(1)
            .striped(true)
            .show(view, |view| {
                for (kind, tally) in enemies {
                    let name = egui::WidgetText::from(kind.spec().name).into_galley(
                        view,
                        Some(egui::TextWrapMode::Wrap),
                        name_width - portrait_space,
                        egui::FontSelection::Default,
                    );
                    let height = name.size().y.max(THUMBNAIL);
                    let size = vec2(name_width, height);
                    view.allocate_ui_with_layout(
                        size,
                        egui::Layout::left_to_right(egui::Align::Center),
                        |view| {
                            view.set_min_size(size);
                            if let Some(portrait) = portrait {
                                let portrait_size = egui::Vec2::splat(portrait);
                                if let Some(texture) = texture {
                                    view.add(
                                        egui::Image::new((texture, portrait_size))
                                            .uv(brood_portrait_uv(*kind))
                                            .corner_radius(4),
                                    );
                                } else {
                                    view.allocate_space(portrait_size);
                                }
                            }
                            view.label(name);
                        },
                    );
                    let values = [
                        tally.killed.to_string(),
                        damage_label(tally.structure_damage),
                        tally.soldiers_killed.to_string(),
                    ];
                    for (width, value) in tally_widths.into_iter().zip(values) {
                        tally_cell(
                            view,
                            vec2(width, height),
                            egui::Align::Center,
                            RichText::new(value).monospace(),
                        );
                    }
                    view.end_row();
                }
            });
    });
}

fn weapon_damage_label(damage: f32) -> String {
    let rounded = damage.round();
    if damage > 0. && rounded == 0. {
        "<1".into()
    } else {
        format!("{rounded:.0}")
    }
}

fn damage_label(damage: f32) -> String {
    if damage == 0. {
        "0".into()
    } else if damage < 0.05 {
        "<0.1".into()
    } else {
        format!("{damage:.1}")
    }
}

#[cfg(test)]
#[test]
fn day_overview_panels_open_and_dismiss_without_interrupting_report_controls() {
    use crate::hive::Side;
    use bevy::ecs::world::{CommandQueue, World};
    use bevy::prelude::{Commands, NextState};
    use egui::{Event, Id, Modifiers, PointerButton, Pos2, Rect};

    for (side, size) in Side::ALL.into_iter().flat_map(|side| {
        [vec2(1360., 850.), vec2(2040., 1275.), vec2(360., 760.)].map(|size| (side, size))
    }) {
        let hive = side == Side::Hive;
        let mut battle = if hive {
            Battle::siege(side)
        } else {
            Battle::new(false)
        };
        for _ in 0..2 {
            battle.start_night();
            if let Some(hive) = &mut battle.hive {
                hive.spawned = hive.wave.len();
            }
            battle.time = battle.duration;
            battle.tick(0.01);
        }
        let ctx = egui::Context::default();
        let viewport = Rect::from_min_size(Pos2::ZERO, size);
        let mut ui = Interface::default();
        let world = World::new();
        let mut queue = CommandQueue::default();
        let mut next = NextState::default();
        let mut frame = |ui: &mut Interface, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(viewport),
                    events,
                    ..Default::default()
                },
                |root| {
                    if hive {
                        crate::ui::hive::play(root.ctx(), viewport, &mut battle, ui);
                    } else {
                        super::draw(
                            root.ctx(),
                            viewport,
                            &mut battle,
                            ui,
                            &mut next,
                            &mut Commands::new(&mut queue, &world),
                        );
                    }
                },
            );
            output.textures_delta.clear();
            output.shapes
        };
        let click = |ui: &mut Interface,
                     frame: &mut dyn FnMut(&mut Interface, Vec<Event>) -> Vec<_>,
                     pos| {
            frame(ui, vec![Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                frame(
                    ui,
                    vec![Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    }],
                );
            }
        };
        frame(&mut ui, vec![]);
        frame(&mut ui, vec![]);
        let control_rect = |id| {
            let response = ctx.read_response(id).unwrap();
            ctx.layer_transform_to_global(response.layer_id)
                .unwrap_or_default()
                * response.rect
        };
        let panel_rect = |id| {
            ctx.layer_transform_to_global(egui::LayerId::new(egui::Order::Middle, id))
                .unwrap_or_default()
                * ctx.memory(|memory| memory.area_rect(id)).unwrap()
        };
        let other_button = if hive {
            Id::new("hive-weapons")
        } else {
            Id::new(("day-overview", "Enemies"))
        };
        let other = control_rect(other_button);
        let report = control_rect(Id::new(("day-overview", "Night Report")));
        assert!(other.right() <= report.left());
        assert!(viewport.contains_rect(report));

        click(&mut ui, &mut frame, other.center());
        assert!(ui.enemy_overview_open);
        frame(&mut ui, vec![]);
        let other_panel_id = Id::new(if hive {
            "weapons-overview"
        } else {
            "enemy-overview"
        });
        let other_panel = panel_rect(other_panel_id);
        let inside = other_panel.left_bottom() + vec2(4., -12.);
        let outside = viewport.lerp_inside(vec2(0.01, 0.14));
        assert!(!other_panel.contains(outside));
        click(&mut ui, &mut frame, inside);
        assert!(ui.enemy_overview_open);
        click(&mut ui, &mut frame, outside);
        assert!(!ui.overview_open());
        frame(&mut ui, vec![]);
        click(&mut ui, &mut frame, report.center());
        frame(&mut ui, vec![]);
        let shapes = frame(&mut ui, vec![]);
        let report_panel = panel_rect(Id::new("night-report"));
        assert_eq!(report_panel, other_panel);
        assert_eq!(ui.report_night, Some(2));

        let text_center = |label| {
            shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::Shape::Text(text) if text.galley.text() == label => {
                        Some(text.visual_bounding_rect().center())
                    }
                    _ => None,
                })
                .unwrap()
        };
        click(&mut ui, &mut frame, text_center("Night 1"));
        assert_eq!(ui.report_night, Some(1));
        let total = control_rect(Id::new(("night-report-damage-mode", "Total damage")));
        let average = control_rect(Id::new((
            "night-report-damage-mode",
            "Average damage per unit",
        )));
        let activity = text_center("Brood damage");
        let damage = text_center("Outpost damage");
        assert!(report_panel.contains(activity));
        assert!(report_panel.contains(damage));
        assert!(damage.x < total.left());
        if mobile::compact(viewport) {
            assert!(activity.y < damage.y);
        } else {
            assert!(activity.x < damage.x);
            assert!((activity.y - damage.y).abs() <= 1.);
        }
        assert!(total.right() <= average.left());
        assert_eq!(total.center().y, average.center().y);
        click(&mut ui, &mut frame, average.center());
        assert!(ui.report_average);
        click(&mut ui, &mut frame, total.center());
        assert!(!ui.report_average);
        assert!(ui.night_report_open);
        click(&mut ui, &mut frame, outside);
        assert!(!ui.overview_open());

        frame(&mut ui, vec![]);
        click(&mut ui, &mut frame, report.center());
        assert!(ui.night_report_open);
        if !mobile::compact(viewport) {
            frame(&mut ui, vec![]);
            click(&mut ui, &mut frame, other.center());
            assert!(ui.enemy_overview_open && !ui.night_report_open);
            frame(&mut ui, vec![]);
            click(&mut ui, &mut frame, other.center());
            assert!(!ui.overview_open());
            click(&mut ui, &mut frame, report.center());
            assert!(ui.night_report_open);
        }
        ui.escape(crate::combat::Phase::Day);
        assert!(!ui.overview_open());
        assert!(!ui.game_menu_open);
    }
}

#[cfg(test)]
#[test]
fn crowded_night_tabs_scroll_horizontally_with_the_vertical_mouse_wheel() {
    let reports: Vec<_> = (1..=12)
        .map(|night| NightReport {
            night,
            weapons: vec![],
            enemies: vec![],
            automated_cultures: vec![],
            has_brood_stats: true,
        })
        .collect();
    let ctx = egui::Context::default();
    let viewport = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(420., 300.));
    let mut selected = None;
    let mut tabs_id = egui::Id::NULL;
    let mut frame = |events| {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(viewport),
                events,
                ..Default::default()
            },
            |view| {
                tabs_id = view.make_persistent_id("night-report-tab");
                selected = Some(night_tabs(view, &reports, selected));
            },
        );
        output.textures_delta.clear();
        (
            selected,
            ctx.read_response(tabs_id.with(0)).unwrap(),
            ctx.read_response(tabs_id.with(11)).unwrap(),
        )
    };

    frame(vec![]);
    let (selected, first, last) = frame(vec![]);
    assert_eq!(selected, Some(11));
    assert!(viewport.contains_rect(last.rect));
    assert!(!viewport.intersects(first.rect));

    frame(vec![egui::Event::PointerMoved(last.rect.center())]);
    for phase in [
        egui::TouchPhase::Start,
        egui::TouchPhase::Move,
        egui::TouchPhase::End,
    ] {
        frame(vec![egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0., 2400.),
            phase,
            modifiers: egui::Modifiers::NONE,
        }]);
    }

    let (selected, first, last) = frame(vec![]);
    assert_eq!(selected, Some(11));
    assert!(viewport.contains_rect(first.rect));
    assert!(!viewport.intersects(last.rect));
}

#[cfg(test)]
#[test]
fn damage_lists_scroll_independently_in_columns_and_when_stacked() {
    use crate::combat::Kind;
    use egui::{Event, Modifiers, MouseWheelUnit, Pos2, Rect, TouchPhase};

    let report = NightReport {
        night: 1,
        automated_cultures: vec![],
        has_brood_stats: true,
        enemies: Kind::HIVE
            .into_iter()
            .map(|kind| (kind, Default::default()))
            .collect(),
        weapons: ron::from_str(
            "[
            (source:Mount(MachineGun),count:1,damage:120.0),
            (source:Mount(Cannon),count:1,damage:110.0),
            (source:Mount(Mortar),count:1,damage:100.0),
            (source:Mount(Missile),count:1,damage:90.0),
            (source:Trap(Mine),count:1,damage:80.0),
            (source:Knife,count:1,damage:70.0)
        ]",
        )
        .unwrap(),
    };
    for size in [vec2(1020., 240.), vec2(370., 460.)] {
        let ctx = egui::Context::default();
        let mut ui = Interface::default();
        let mut frame = |events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                    events,
                    ..Default::default()
                },
                |view| details(view, &report, &mut ui, size.x < 560., size.y),
            );
            output.textures_delta.clear();
            [
                "Grit gnawer",
                "Machine gun",
                "Brood damage",
                "Outpost damage",
                "Killed",
                "Total damage",
            ]
            .map(|label| {
                output
                    .shapes
                    .iter()
                    .find_map(|clipped| match &clipped.shape {
                        egui::Shape::Text(text) if text.galley.text() == label => {
                            let center = text.visual_bounding_rect().center();
                            clipped.clip_rect.contains(center).then_some(center)
                        }
                        _ => None,
                    })
            })
        };
        frame(vec![]);
        let [brood, gun, left, right, killed, total] = frame(vec![]);
        assert!(left.is_some() && right.is_some());
        assert!(killed.is_some() && total.is_some());
        let mut scroll = |pos| {
            frame(vec![Event::PointerMoved(pos)]);
            frame(vec![Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: vec2(0., -600.),
                phase: TouchPhase::Move,
                modifiers: Modifiers::NONE,
            }]);
            frame(vec![])
        };
        assert_eq!(
            scroll(brood.unwrap()),
            [None, gun, left, right, killed, total]
        );
        assert_eq!(
            scroll(gun.unwrap()),
            [None, None, left, right, killed, total]
        );
    }
}

#[cfg(test)]
#[test]
fn brood_damage_aligns_headers_and_centers_rows_in_difficulty_order() {
    use crate::combat::Kind;
    use egui::{ColorImage, Pos2, Rect, TextureOptions};

    let mut report = NightReport {
        night: 1,
        weapons: vec![],
        automated_cultures: vec![],
        has_brood_stats: true,
        enemies: vec![
            (Kind::CrownTarantula, Default::default()),
            (Kind::DustMite, Default::default()),
        ],
    };
    for ((_, tally), (killed, damage, soldiers_killed)) in report
        .enemies
        .iter_mut()
        .zip([(111, 999.5, 77), (1, 9.5, 7)])
    {
        tally.killed = killed;
        tally.structure_damage = damage;
        tally.soldiers_killed = soldiers_killed;
    }
    for width in [320., 890.] {
        let ctx = egui::Context::default();
        let atlas = ctx.load_texture(
            "brood-portraits",
            ColorImage::filled([4, 5], Color32::WHITE),
            TextureOptions::LINEAR,
        );
        let mut ui = Interface::default();
        ui.brood_texture = Some(atlas.id());
        let viewport = Rect::from_min_size(Pos2::ZERO, vec2(width, 420.));
        let mut frame = || {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(viewport),
                    ..Default::default()
                },
                |view| details(view, &report, &mut ui, width < 670., 400.),
            );
            output.textures_delta.clear();
            output
        };
        frame();
        let output = frame();
        let text = |label| {
            output
                .shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::Shape::Text(text) if text.galley.text() == label => Some(text),
                    _ => None,
                })
                .unwrap()
        };
        let text_rect = |label| text(label).visual_bounding_rect();
        let header_y = text("Killed").pos.y;
        for header in ["Killed", "Structure\ndamage", "Soldiers\nkilled"] {
            assert!((header_y - text(header).pos.y).abs() <= 1.);
            assert!(viewport.contains_rect(text_rect(header)));
        }
        assert!(text_rect("Grit gnawer").bottom() < text_rect("Crown tarantula").top());
        if width > 670. {
            let first_gap = text_rect("111").right() - text_rect("Crown tarantula").right();
            let next_gap = text_rect("999.5").right() - text_rect("111").right();
            assert!(first_gap <= next_gap * 1.3);
        }
        for (short, long) in [("1", "111"), ("9.5", "999.5"), ("7", "77")] {
            assert!((text_rect(short).right() - text_rect(long).right()).abs() <= 1.);
        }
        for (left, right) in [("111", "999.5"), ("999.5", "77")] {
            assert!(text_rect(right).left() - text_rect(left).right() >= 12.);
        }
        let stripe_color = ctx.global_style().visuals.faint_bg_color;
        let stripe = output
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(rect) if rect.fill == stripe_color => Some(rect.rect),
                _ => None,
            })
            .unwrap();
        let row_y = stripe.center().y;
        for label in ["Grit gnawer", "1", "9.5", "7"] {
            let label = text(label);
            assert!((label.pos.y + label.galley.size().y / 2. - row_y).abs() <= 1.);
        }
        assert!(output.shapes.iter().any(
            |clipped| matches!(&clipped.shape, egui::Shape::Rect(rect)
            if rect.brush.as_ref().is_some_and(|brush| brush.fill_texture_id == atlas.id())
                && (rect.rect.center().y - row_y).abs() <= 1.)
        ));
    }
}

#[cfg(test)]
#[test]
fn report_charts_only_weapons_and_traps_alongside_brood_damage() {
    let report: NightReport = ron::from_str(
        "(night:1,has_brood_stats:true,
          weapons:[(source:Mount(MachineGun),count:3,damage:63.0),
                   (source:Trap(Mine),count:2,damage:32.0),
                   (source:ElectricFence,count:1,damage:150.0)],
          enemies:[(CrownTarantula,(spawned:2,killed:1,structure_damage:84.0,
                                   soldier_damage:40.0,soldiers_killed:1))])",
    )
    .unwrap();
    for width in [320., 890.] {
        let ctx = egui::Context::default();
        let vp = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 420.));
        for (average, summary, total, weapon, trap) in [
            (false, "Total damage", "95", "63", "32"),
            (true, "Average damage per unit", "19", "21", "16"),
        ] {
            let mut ui = Interface::default();
            ui.report_average = average;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(vp),
                    ..Default::default()
                },
                |view| details(view, &report, &mut ui, width < 670., 400.),
            );
            output.textures_delta.clear();
            for label in [
                "Brood damage",
                "Outpost damage",
                summary,
                total,
                "Machine gun",
                weapon,
                "Land mine",
                trap,
                "Killed",
                "Structure\ndamage",
                "84.0",
                "Soldiers\nkilled",
            ] {
                assert!(output.shapes.iter().any(|clipped| {
                    matches!(&clipped.shape, egui::Shape::Text(text) if text.galley.text() == label
                        && clipped.clip_rect.intersect(vp).contains_rect(text.visual_bounding_rect()))
                }), "Missing {label} at {width} points (average {average})");
            }
            for label in [summary, total] {
                assert!(output.shapes.iter().any(|clipped| {
                    matches!(&clipped.shape, egui::Shape::Text(text)
                        if text.galley.text() == label && text.galley.job.sections[0].format.color == ACCENT)
                }), "Expected a gold {label}");
            }
            assert!(!output.shapes.iter().any(|clipped| {
                matches!(&clipped.shape, egui::Shape::Text(text) if {
                    let label = text.galley.text();
                    matches!(label, "Unit" | "Brood damage dealt" | "Brood structure damage"
                        | "124.0" | "62.0" | "Electric fence")
                        || label.starts_with("Structures ")
                        || label.contains("deployed at dusk")
                        || label.contains("Lost 1")
                })
            }));
        }
    }
}

#[cfg(test)]
#[test]
fn weapon_damage_uses_whole_numbers_without_hiding_small_hits() {
    assert_eq!(weapon_damage_label(20_284.5), "20285");
    assert_eq!(weapon_damage_label(210.6), "211");
    assert_eq!(weapon_damage_label(0.25), "<1");
    assert_eq!(weapon_damage_label(0.), "0");
}

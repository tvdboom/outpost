use bevy_egui::egui::{self, Color32, RichText, vec2};

use super::{
    Glyph, TAB_GAP, TAB_WIDTH, enemy, engineering::equipment_image, glyph, gun_icon,
    inspector_header_row, inspector_heading, inspector_panel, inspector_tab_strip, row_surface,
};
use crate::{
    combat::{Battle, GuardWeapon, NightReport, WeaponSource},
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

pub(super) fn draw(ctx: &egui::Context, vp: egui::Rect, battle: &Battle, ui: &mut Interface) {
    inspector_panel(
        ctx,
        vp,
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
    );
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
    let output = egui::ScrollArea::vertical()
        .id_salt(("night-report-body", report.night))
        .max_height(height)
        .min_scrolled_height(0.)
        .auto_shrink([false, true])
        .show(view, |view| {
            view.style_mut().interaction.selectable_labels = false;
            let button_size = if compact { mobile::TAP_HEIGHT } else { 27. };
            let card = window_frame()
                .fill(Color32::from_rgb(28, 35, 31))
                .inner_margin(egui::Margin::same(if compact { 9 } else { 14 }));
            let brood_texture = ui.brood_texture;
            let mut weapon_card = |view: &mut egui::Ui| {
                card.show(view, |view| weapon_chart(view, report, ui, button_size));
            };
            let enemy_card = |view: &mut egui::Ui| {
                card.show(view, |view| {
                    view.set_min_width(view.available_width());
                    enemy_table(view, report, brood_texture, button_size);
                });
            };
            if view.available_width() >= 670. {
                view.spacing_mut().item_spacing.x = 24.;
                view.columns_const(|[weapons, enemies]| {
                    weapon_card(weapons);
                    enemy_card(enemies);
                });
            } else {
                weapon_card(view);
                view.add_space(12.);
                enemy_card(view);
            }
        });
    scrollbar_cursor(view, output);
}

fn weapon_chart(view: &mut egui::Ui, report: &NightReport, ui: &mut Interface, button_size: f32) {
    view.spacing_mut().item_spacing.x = 8.;
    view.horizontal(|view| {
        view.set_height(button_size);
        view.heading("Weapon damage").on_hover_text(
            "Enemy health removed after armor and shields. Each hit can only count the health the target had left.",
        );
        view.with_layout(egui::Layout::right_to_left(egui::Align::Center), |view| {
            view.spacing_mut().item_spacing.x = 5.;
            for (average, icon, label, tooltip) in [
                (
                    true,
                    Glyph::Average,
                    "Average per weapon",
                    "Total damage divided by the number of weapons deployed at dusk.",
                ),
                (false, Glyph::NightReport, "Total", "Total weapon damage."),
            ] {
                if damage_mode_button(
                    view,
                    icon,
                    label,
                    tooltip,
                    button_size,
                    ui.report_average == average,
                ) {
                    ui.report_average = average;
                }
            }
        });
    });
    view.add_space(6.);
    if report.weapons.is_empty() {
        view.colored_label(MUTED, "No weapons deployed.");
        return;
    }
    let mut rows: Vec<_> = report
        .weapons
        .iter()
        .map(|weapon| {
            let value = if ui.report_average {
                weapon.damage_per_weapon()
            } else {
                weapon.damage
            };
            (weapon, value)
        })
        .collect();
    rows.sort_by(|(a, x), (b, y)| {
        y.total_cmp(x)
            .then_with(|| a.source.name().cmp(b.source.name()))
    });
    let scale = rows[0].1;
    for (weapon, damage) in rows {
        view.horizontal(|view| {
            weapon_thumbnail(view, weapon.source, ui);
            view.vertical(|view| {
                view.horizontal(|view| {
                    view.label(weapon.source.name())
                        .on_hover_text(format!("{} deployed at dusk", weapon.count));
                    view.with_layout(egui::Layout::right_to_left(egui::Align::Center), |view| {
                        view.label(RichText::new(weapon_damage_label(damage)).monospace());
                    });
                });
                let (bar, _) = view
                    .allocate_exact_size(vec2(view.available_width(), 7.), egui::Sense::hover());
                view.painter().rect_filled(bar, 2, BORDER);
                if damage > 0. {
                    let width = (bar.width() * (damage / scale)).max(1.).min(bar.width());
                    let fill = egui::Rect::from_min_size(bar.min, vec2(width, bar.height()));
                    view.painter().rect_filled(fill, 2, ACCENT);
                }
            });
        });
    }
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

fn weapon_thumbnail(view: &mut egui::Ui, source: WeaponSource, ui: &Interface) {
    let (rect, _) = view.allocate_exact_size(egui::Vec2::splat(THUMBNAIL), egui::Sense::hover());
    row_surface(view.painter(), rect, true, false);
    match source {
        WeaponSource::Mount(gun) => gun_icon(
            view.painter(),
            rect.center(),
            Some(gun),
            &ui.gun_textures,
            THUMBNAIL - 6.,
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
        WeaponSource::Trap(trap) => {
            equipment_image(view, ui, trap.into(), rect.center(), THUMBNAIL - 6.);
        }
        WeaponSource::ElectricFence => {
            equipment_image(
                view,
                ui,
                EngineeringArt::OuterFence,
                rect.center(),
                THUMBNAIL - 6.,
            );
        }
    }
}

fn enemy_table(
    view: &mut egui::Ui,
    report: &NightReport,
    texture: Option<egui::TextureId>,
    header_height: f32,
) {
    view.spacing_mut().item_spacing.x = 8.;
    view.horizontal(|view| {
        view.set_height(header_height);
        view.heading("Enemy activity");
    });
    view.add_space(6.);
    if report.enemies.is_empty() {
        view.colored_label(MUTED, "No enemies encountered.");
        return;
    }
    let mut enemies: Vec<_> = report.enemies.iter().collect();
    enemies.sort_by_key(|(kind, _)| (kind.difficulty_level(), kind.spec().name));
    let width = view.available_width();
    let column_gap = if width >= 350. { 18. } else { 12. };
    let tally_widths = [36., 60., 55.];
    let name_width = (width - tally_widths.iter().sum::<f32>() - 3. * column_gap).max(60.);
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
    egui::Grid::new("night-report-enemies")
        .min_col_width(0.)
        .spacing(vec2(column_gap, 8.))
        .striped(true)
        .show(view, |view| {
            let size = vec2(name_width, heading_height);
            view.allocate_ui_with_layout(
                size,
                egui::Layout::left_to_right(egui::Align::TOP),
                |view| {
                    view.set_min_size(size);
                    view.label(heading("Enemy"));
                },
            );
            let headings = [
                ("Killed", "Enemies of this type killed by your defenses."),
                (
                    "Structure\ndamage",
                    "Damage this enemy type dealt to your defenses.",
                ),
                ("Soldiers\nlost", "Your soldiers killed by this enemy type."),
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
            view.end_row();
            for (kind, tally) in enemies {
                let name = egui::WidgetText::from(kind.spec().name).into_galley(
                    view,
                    Some(egui::TextWrapMode::Wrap),
                    name_width - THUMBNAIL - view.spacing().item_spacing.x,
                    egui::FontSelection::Default,
                );
                let height = name.size().y.max(THUMBNAIL);
                let size = vec2(name_width, height);
                view.allocate_ui_with_layout(
                    size,
                    egui::Layout::left_to_right(egui::Align::Center),
                    |view| {
                        view.set_min_size(size);
                        let portrait_size = egui::Vec2::splat(THUMBNAIL);
                        if let Some(texture) = texture {
                            view.add(
                                egui::Image::new((texture, portrait_size))
                                    .uv(brood_portrait_uv(kind.brood_index()))
                                    .corner_radius(4),
                            );
                        } else {
                            view.allocate_space(portrait_size);
                        }
                        view.label(name);
                    },
                );
                let values = [
                    tally.killed.to_string(),
                    structure_damage_label(tally.structure_damage),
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
}

fn weapon_damage_label(damage: f32) -> String {
    let rounded = damage.round();
    if damage > 0. && rounded == 0. {
        "<1".into()
    } else {
        format!("{rounded:.0}")
    }
}

fn structure_damage_label(damage: f32) -> String {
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
fn day_overview_buttons_open_matching_panels_and_the_report_tabs_work() {
    use bevy::ecs::world::{CommandQueue, World};
    use bevy::prelude::{Commands, NextState};
    use egui::{Event, Id, Modifiers, PointerButton, Pos2, Rect};

    let mut battle = Battle::new(false);
    for _ in 0..2 {
        battle.start_night();
        battle.time = battle.duration;
        battle.tick(0.01);
    }

    for size in [vec2(1360., 850.), vec2(360., 760.)] {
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
                    super::draw(
                        root.ctx(),
                        viewport,
                        &mut battle,
                        ui,
                        &mut next,
                        &mut Commands::new(&mut queue, &world),
                    );
                },
            );
            output.textures_delta.clear();
            output.shapes
        };
        let click = |ui: &mut Interface,
                     frame: &mut dyn FnMut(&mut Interface, Vec<Event>) -> Vec<_>,
                     pos| {
            for pressed in [true, false] {
                frame(
                    ui,
                    vec![
                        Event::PointerMoved(pos),
                        Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        },
                    ],
                );
            }
        };
        frame(&mut ui, vec![]);
        frame(&mut ui, vec![]);
        let enemies = ctx
            .read_response(Id::new(("day-overview", "Enemies")))
            .unwrap()
            .rect;
        let report = ctx
            .read_response(Id::new(("day-overview", "Night Report")))
            .unwrap()
            .rect;
        assert!(enemies.right() <= report.left());
        assert!(viewport.contains_rect(report));

        click(&mut ui, &mut frame, enemies.center());
        assert!(ui.enemy_overview_open);
        frame(&mut ui, vec![]);
        let enemy_panel = ctx
            .memory(|memory| memory.area_rect(Id::new("enemy-overview")))
            .unwrap();
        ui.escape(crate::combat::Phase::Day);
        frame(&mut ui, vec![]);
        click(&mut ui, &mut frame, report.center());
        frame(&mut ui, vec![]);
        let shapes = frame(&mut ui, vec![]);
        let report_panel = ctx
            .memory(|memory| memory.area_rect(Id::new("night-report")))
            .unwrap();
        assert_eq!(report_panel, enemy_panel);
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
        let total = ctx
            .read_response(Id::new(("night-report-damage-mode", "Total")))
            .unwrap()
            .rect;
        let average = ctx
            .read_response(Id::new(("night-report-damage-mode", "Average per weapon")))
            .unwrap()
            .rect;
        assert!(text_center("Weapon damage").x < total.left());
        assert!(total.right() <= average.left());
        assert_eq!(total.center().y, average.center().y);
        click(&mut ui, &mut frame, average.center());
        assert!(ui.report_average);
        click(&mut ui, &mut frame, total.center());
        assert!(!ui.report_average);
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
fn enemy_activity_aligns_headers_and_centers_rows_in_difficulty_order() {
    use crate::combat::Kind;
    use egui::{ColorImage, Pos2, Rect, TextureOptions};

    let mut report = NightReport {
        night: 1,
        weapons: vec![],
        enemies: vec![
            (Kind::CrownTarantula, Default::default()),
            (Kind::DustMite, Default::default()),
        ],
    };
    for ((_, tally), (killed, damage, losses)) in report
        .enemies
        .iter_mut()
        .zip([(111, 999.5, 77), (1, 9.5, 7)])
    {
        tally.killed = killed;
        tally.structure_damage = damage;
        tally.soldiers_killed = losses;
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
        let header_y = text("Enemy").pos.y;
        for header in ["Killed", "Structure\ndamage", "Soldiers\nlost"] {
            assert!((header_y - text(header).pos.y).abs() <= 1.);
        }
        assert!(text_rect("Grit gnawer").bottom() < text_rect("Crown tarantula").top());
        assert!(viewport.contains_rect(text_rect("Soldiers\nlost")));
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
fn weapon_damage_uses_whole_numbers_without_hiding_small_hits() {
    assert_eq!(weapon_damage_label(20_284.5), "20285");
    assert_eq!(weapon_damage_label(210.6), "211");
    assert_eq!(weapon_damage_label(0.25), "<1");
    assert_eq!(weapon_damage_label(0.), "0");
}

use crate::combat::orders::FortOrder;
use bevy_egui::egui::{
    self, Align2, Color32, FontId, Id, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, pos2, vec2,
};

use super::{
    Glyph, day_panel_transform, icon_button, row_surface, scaled_panel,
    status::{StatusIcon, status_icon},
    within_popover, within_popover_path,
};
use crate::{
    combat::{Battle, BroadcastPower},
    outposts::{
        fort::{ANTENNA_POS, ANTENNA_SIZE, FortTarget},
        research::Research,
    },
    ui::{
        interface::{ACCENT, BORDER, INK, Interface, MUTED, scrollbar_cursor, window_frame},
        mobile,
    },
};

pub(super) fn draw(ctx: &egui::Context, vp: Rect, battle: &mut Battle, ui: &mut Interface) {
    let target = FortTarget::Antenna;
    let selected = ui.selected == Some(target);
    let offset = (ANTENNA_POS - ui.map_center) / ui.map_scale;
    let anchor = vp.center() + vec2(offset.x, -offset.y);
    let half_size = ANTENNA_SIZE * 0.5 / ui.map_scale;
    let over_panel = ui.antenna_popover.is_some_and(|panel| {
        ctx.pointer_hover_pos().is_some_and(|pointer| {
            within_popover(pointer, anchor, panel, half_size.y)
                || within_popover_path(
                    pointer,
                    Rect::from_center_size(anchor, vec2(half_size.x, half_size.y) * 2.),
                    panel,
                )
        })
    });
    let hovered = !ui.touch_input && (ui.hovered == Some(target) || over_panel);
    if !target.accessible(battle)
        || (!selected && !hovered)
        || (!ui.touch_input && !vp.contains(anchor))
    {
        ui.antenna_popover = None;
        return;
    }

    let transform = day_panel_transform(vp, battle.phase, ui.touch_input);
    let local_vp = transform.inverse() * vp;
    let anchor = transform.inverse() * anchor;
    let width = (local_vp.width() - 2. * mobile::INSET).min(328.);
    let area = egui::Area::new(Id::new("antenna-popover"))
        .order(egui::Order::Foreground)
        .default_size([width, 290.]);
    let area = scaled_panel(ctx, area, transform, vp.shrink(5. * transform.scaling));
    let area = if ui.touch_input {
        area.anchor(Align2::CENTER_BOTTOM, [0., -80.])
    } else {
        let gap = half_size.x / transform.scaling + 4.;
        let x = if anchor.x + gap + width <= local_vp.right() {
            anchor.x + gap
        } else {
            anchor.x - gap - width
        };
        area.fixed_pos(Pos2::new(x, anchor.y - 42.))
    };
    let response = area.show(ctx, |view| {
        window_frame()
            .inner_margin(12)
            .show(view, |view| {
                view.set_width(width - 26.);
                // Allow the scroll area to grow when the viewport gets taller.
                view.set_max_height(local_vp.height());
                view.spacing_mut().item_spacing.y = 5.;
                let close = header(view, ui, selected);
                let (row_height, reserved_height) = if ui.touch_input {
                    (mobile::TAP_HEIGHT, 220.)
                } else {
                    (37., 112.)
                };
                let scroll = egui::ScrollArea::vertical()
                    .auto_shrink([false, true])
                    .max_height((local_vp.height() - reserved_height).max(56.))
                    .show(view, |view| settings(view, battle, row_height));
                scrollbar_cursor(view, scroll);
                close
            })
            .inner
    });
    if response.inner {
        ui.selected = None;
        ui.antenna_popover = None;
    } else {
        ui.antenna_popover = Some(transform * response.response.rect);
    }
}

fn header(view: &mut egui::Ui, ui: &Interface, selected: bool) -> bool {
    let art_size = vec2(66., 72.);
    let close_size = if ui.touch_input {
        mobile::TAP_HEIGHT
    } else {
        23.
    };
    view.horizontal(|view| {
        view.spacing_mut().item_spacing.x = 8.;
        let (art, _) = view.allocate_exact_size(art_size, Sense::hover());
        let painter = view.painter();
        painter.rect(
            art,
            5,
            view.visuals().extreme_bg_color,
            Stroke::new(1., BORDER),
            StrokeKind::Inside,
        );
        if let Some(texture) = ui.research_textures[Research::BroadcastAntenna as usize] {
            let scale = (art.shrink(4.).size() / texture.size).min_elem();
            painter.image(
                texture.id,
                Rect::from_center_size(art.center(), texture.size * scale),
                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                Color32::WHITE,
            );
        }
        let close_width = if selected { close_size + 8. } else { 0. };
        let title_width = (view.available_width() - close_width).max(0.);
        view.allocate_ui_with_layout(
            vec2(title_width, art_size.y),
            egui::Layout::top_down(egui::Align::Min),
            |view| {
                view.set_width(title_width);
                view.add_space(6.);
                view.label(
                    RichText::new("Broadcast Antenna")
                        .size(18.)
                        .strong()
                        .color(INK),
                );
                view.label(
                    RichText::new("Send out a signal to attract more survivors.")
                        .size(12.)
                        .color(MUTED),
                );
            },
        );
        selected
            && view
                .allocate_ui_with_layout(
                    vec2(close_size, art_size.y),
                    egui::Layout::top_down(egui::Align::Center),
                    |view| icon_button(view, Glyph::Close, "Close", close_size),
                )
                .inner
    })
    .inner
}

fn settings(view: &mut egui::Ui, battle: &mut Battle, row_height: f32) {
    let width = view.available_width();
    let columns = [10., width * 0.42, width * 0.72];
    let (headings, _) = view.allocate_exact_size(vec2(width, 16.), Sense::hover());
    for (x, label) in columns.into_iter().zip(["Power", "Fuel / day", "Recruits"]) {
        view.painter().text(
            headings.left_center() + vec2(x, 0.),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(11.),
            MUTED,
        );
    }

    let current = battle.broadcast_power();
    for power in BroadcastPower::ALL {
        let (name, fuel, recruits) = power.spec();
        let (min, max) = recruits.into_inner();
        let amount = if min == max {
            min.to_string()
        } else {
            format!("+{min}–{max}")
        };
        let selected = current == power;
        let (rect, response) = view.allocate_exact_size(vec2(width, row_height), Sense::click());
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
        response.widget_info(|| {
            let spoken_recruits = if min == max {
                min.to_string()
            } else {
                format!("{min} to {max}")
            };
            egui::WidgetInfo::selected(
                egui::WidgetType::SelectableLabel,
                true,
                selected,
                format!("{name}, {fuel} fuel per day, {spoken_recruits} extra recruits"),
            )
        });
        let painter = view.painter();
        let highlighted = response.hovered() || response.has_focus();
        if selected {
            painter.rect(
                rect,
                5,
                if highlighted {
                    Color32::from_rgb(79, 70, 50)
                } else {
                    view.visuals().selection.bg_fill
                },
                Stroke::new(1., ACCENT),
                StrokeKind::Inside,
            );
        } else {
            row_surface(painter, rect, true, highlighted);
        }
        let left = rect.left_center();
        painter.text(
            left + vec2(columns[0], 0.),
            Align2::LEFT_CENTER,
            name,
            FontId::proportional(15.),
            if selected { ACCENT } else { INK },
        );
        for (x, icon, amount) in [
            (columns[1], StatusIcon::Fuel, fuel.to_string()),
            (columns[2], StatusIcon::People, amount),
        ] {
            status_icon(painter, left + vec2(x + 8., 0.), &icon, 0.84);
            painter.text(
                left + vec2(x + 22., 0.),
                Align2::LEFT_CENTER,
                amount,
                FontId::monospace(13.),
                INK,
            );
        }
        if response.clicked() {
            battle.issue_fort(FortOrder::Broadcast(power));
        }
    }
    if battle.forecast_broadcast() != battle.broadcast_power() {
        view.label(
            RichText::new("Too little fuel for the selected broadcast.")
                .size(12.)
                .color(MUTED),
        );
    }
}

#[test]
fn hover_panel_stays_open_to_select_power_and_closes_away_from_the_antenna() {
    use egui::{Event, Modifiers, PointerButton, RawInput, Shape};

    let ctx = egui::Context::default();
    let viewport = Rect::from_min_size(Pos2::ZERO, vec2(1000., 700.));
    let mut battle = Battle::new(false);
    battle.research_points = 1_000;
    battle.scrap = 1_000;
    battle.fuel = 1_000;
    for research in [
        Research::CommunityOutreach,
        Research::RadioNetwork,
        Research::BroadcastAntenna,
    ] {
        battle.complete_research(research);
    }

    let mut ui = Interface::default();
    ui.hovered = Some(FortTarget::Antenna);
    ui.touch_input = false;
    let art_id = egui::TextureId::User(1);
    ui.research_textures[Research::BroadcastAntenna as usize] =
        Some(egui::load::SizedTexture::new(art_id, [191., 320.]));
    let frame = |viewport, battle: &mut Battle, ui: &mut Interface, events| {
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(viewport),
                events,
                ..RawInput::default()
            },
            |view| draw(view.ctx(), viewport, battle, ui),
        );
        output.textures_delta.clear();
        output.shapes
    };
    let anchor = viewport.center() + vec2(ANTENNA_POS.x, -ANTENNA_POS.y);
    frame(
        viewport,
        &mut battle,
        &mut ui,
        vec![Event::PointerMoved(anchor)],
    );
    let shapes = frame(viewport, &mut battle, &mut ui, vec![]);
    let text_at = |label: &str| {
        shapes.iter().find_map(|clipped| match &clipped.shape {
            Shape::Text(text) if text.galley.text() == label => {
                Some(Rect::from_min_size(text.pos, text.galley.size()))
            }
            _ => None,
        })
    };
    let art_right = shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            Shape::Mesh(mesh) if mesh.texture_id == art_id => Some(mesh.calc_bounds().right()),
            _ => None,
        })
        .unwrap();
    let title = text_at("Broadcast Antenna").unwrap();
    let description = text_at("Send out a signal to attract more survivors.").unwrap();
    assert!(art_right < title.left());
    assert!(art_right < description.left() && title.bottom() < description.top());
    for (name, fuel, recruits) in [
        ("Off", "0", "0"),
        ("Low", "30", "+1–3"),
        ("Medium", "70", "+2–5"),
        ("High", "140", "+4–6"),
    ] {
        let row_y = text_at(name).unwrap().center().y;
        for value in [fuel, recruits] {
            assert!(shapes.iter().any(|clipped| {
                matches!(&clipped.shape, Shape::Text(text)
                    if text.galley.text() == value
                        && (Rect::from_min_size(text.pos, text.galley.size()).center().y - row_y).abs() <= 1.)
            }));
        }
    }
    assert!(!shapes.iter().any(|clipped| {
        matches!(&clipped.shape, Shape::Text(text) if text.galley.text().starts_with("Next dawn"))
    }));
    let high = text_at("High").unwrap().center();

    ui.hovered = None;
    let panel = ui.antenna_popover.unwrap();
    let gap = Pos2::new(panel.left() - 2., anchor.y - 30.);
    frame(
        viewport,
        &mut battle,
        &mut ui,
        vec![Event::PointerMoved(gap)],
    );
    assert!(ui.antenna_popover.is_some());
    let high_near_edge = Pos2::new(panel.left() + 15., high.y);
    let far_corner = anchor + vec2(-0.4 * ANTENNA_SIZE.x, 0.45 * ANTENNA_SIZE.y);
    for start in [anchor, far_corner] {
        ui.hovered = Some(FortTarget::Antenna);
        frame(
            viewport,
            &mut battle,
            &mut ui,
            vec![Event::PointerMoved(start)],
        );
        ui.hovered = None;
        for progress in [0.15, 0.45, 0.6] {
            let pointer = start.lerp(high_near_edge, progress);
            assert!(!panel.contains(pointer));
            frame(
                viewport,
                &mut battle,
                &mut ui,
                vec![Event::PointerMoved(pointer)],
            );
            assert!(ui.antenna_popover.is_some(), "{start:?} to {pointer:?}");
        }
    }
    frame(
        viewport,
        &mut battle,
        &mut ui,
        vec![Event::PointerMoved(high)],
    );
    for pressed in [true, false] {
        frame(
            viewport,
            &mut battle,
            &mut ui,
            vec![Event::PointerButton {
                pos: high,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }],
        );
    }
    assert_eq!(battle.broadcast_power(), BroadcastPower::High);
    frame(
        viewport,
        &mut battle,
        &mut ui,
        vec![Event::PointerMoved(Pos2::ZERO)],
    );
    assert!(ui.antenna_popover.is_none());

    ui.touch_input = true;
    ui.selected = Some(FortTarget::Antenna);
    let phone = Rect::from_min_size(Pos2::ZERO, vec2(390., 540.));
    frame(phone, &mut battle, &mut ui, vec![Event::PointerGone]);
    let shapes = frame(phone, &mut battle, &mut ui, vec![]);
    for label in ["High", "+4–6"] {
        assert!(shapes.iter().any(|clipped| {
            matches!(&clipped.shape, Shape::Text(text)
                if text.galley.text() == label
                    && clipped.clip_rect.contains_rect(Rect::from_min_size(text.pos, text.galley.size())))
        }));
    }
}

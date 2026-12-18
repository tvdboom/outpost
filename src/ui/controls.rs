use bevy_egui::egui::{
    self, Align2, Color32, CursorIcon, Id, Order, Painter, Pos2, Response, RichText, Sense, Stroke,
    WidgetInfo, WidgetType, vec2,
};

use crate::ui::{
    audio::{AudioMode, AudioSettings, set_ui_click, set_volume_toggle_click, volume_feedback},
    interface::{ACCENT, BORDER, INK, MUTED, PANEL, window_frame},
    menu::{self, Menu},
    mobile,
};

pub(crate) const HUD_INSET: f32 = 18.;
const BUTTON_SIZE: f32 = 36.;
const GAP: f32 = 8.;
pub(crate) const HUD_BOTTOM: f32 = HUD_INSET + BUTTON_SIZE;
pub(crate) const HUD_SPACE: f32 = 2. * BUTTON_SIZE + GAP + 16.;

pub(crate) fn draw(ctx: &egui::Context, menu: &mut Menu, show_settings: bool) {
    if show_settings {
        settings_panel(ctx, menu);
    }
    let compact = mobile::compact(ctx.content_rect());
    let (inset, size) = if compact {
        (mobile::INSET, mobile::TAP_HEIGHT)
    } else {
        (HUD_INSET, BUTTON_SIZE)
    };
    let (settings, volume) = egui::Area::new(Id::new("game-controls"))
        .anchor(Align2::RIGHT_TOP, [-inset, inset])
        .order(Order::Tooltip)
        .fade_in(false)
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing.x = if compact { mobile::TOOLBAR_GAP } else { GAP };
            ui.horizontal(|ui| {
                let settings = round_button(ui, "Settings", menu.settings_open, size);
                let volume = round_button(ui, "Volume", false, size);
                gear(ui.painter(), settings.rect.center());
                speaker(
                    ui.painter(),
                    volume.rect.center(),
                    menu.audio.mode() == AudioMode::Muted,
                );
                (settings, volume)
            })
            .inner
        })
        .inner;
    if settings.clicked() {
        menu.settings_open = !menu.settings_open;
        set_ui_click(ctx, true);
    }
    if volume.clicked() {
        menu.audio.toggle_mute();
        set_volume_toggle_click(ctx, menu.audio.mode());
    }
    if !compact {
        volume_popover(&volume, settings.hovered(), &mut menu.audio);
    }
}

fn settings_panel(ctx: &egui::Context, menu: &mut Menu) {
    let vp = ctx.content_rect();
    let close = menu::overlay("settings-panel")
        .show(ctx, |ui| menu::draw_settings(ui, vp, menu))
        .inner;
    menu.settings_open = !close;
}

fn volume_popover(button: &Response, suppressed: bool, audio: &mut AudioSettings) {
    let id = Id::new("quick-volume");
    let ctx = &button.ctx;
    let (was_open, was_dragging) =
        ctx.data(|data| data.get_temp::<(bool, bool)>(id).unwrap_or_default());
    let popup = egui::Popup::from_response(button)
        .id(id)
        .kind(egui::PopupKind::Tooltip)
        .align(egui::RectAlign::BOTTOM_END)
        .gap(0.)
        .width(204.)
        .close_behavior(egui::PopupCloseBehavior::IgnoreClicks)
        .frame(window_frame().inner_margin(10));
    // Keep the slider reachable from the speaker, including during drags outside the popup.
    let over_popup = popup.get_popup_rect().is_some_and(|rect| {
        ctx.pointer_hover_pos()
            .is_some_and(|pos| rect.union(button.rect).expand(4.).contains(pos))
    });
    let dragging = was_dragging && ctx.input(|input| input.pointer.primary_down());
    let mut open = dragging || (!suppressed && (button.hovered() || (was_open && over_popup)));
    let response = popup.open_bool(&mut open).show(|ui| {
        ui.set_width(204.);
        master_slider(ui, audio)
    });
    ctx.data_mut(|data| data.insert_temp(id, (open, response.is_some_and(|r| r.inner.dragged()))));
}

fn master_slider(ui: &mut egui::Ui, audio: &mut AudioSettings) -> Response {
    let mut volume = audio.master();
    let response = slider(ui, "Volume", &mut volume);
    if response.changed() {
        audio.set_master(volume);
    }
    volume_feedback(&response);
    response
}

fn slider(ui: &mut egui::Ui, label: &str, value: &mut f32) -> Response {
    ui.label(RichText::new(format!("{label}  {:.0}%", *value * 100.)).color(INK));
    let width = ui.available_width();
    let style = ui.style_mut();
    style.spacing.slider_width = width;
    style.spacing.slider_rail_height = 6.;
    style.visuals.selection.bg_fill = ACCENT;
    for widget in [
        &mut style.visuals.widgets.inactive,
        &mut style.visuals.widgets.hovered,
        &mut style.visuals.widgets.active,
    ] {
        widget.bg_fill = Color32::from_rgb(55, 66, 59);
        widget.fg_stroke = Stroke::new(1.5, INK);
    }
    let response = ui
        .add(
            egui::Slider::new(value, 0.0..=1.0)
                .step_by(0.01)
                .show_value(false)
                .trailing_fill(true),
        )
        .on_hover_cursor(CursorIcon::PointingHand);
    response.widget_info(|| WidgetInfo::slider(true, (*value).into(), label));
    response
}

pub(super) fn round_button(ui: &mut egui::Ui, label: &str, selected: bool, size: f32) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    let highlighted = response.hovered() || response.has_focus();
    let fill = if highlighted || selected {
        Color32::from_rgb(72, 65, 48)
    } else {
        PANEL
    };
    ui.painter().circle(
        rect.center(),
        size * 0.5 - 1.,
        fill,
        Stroke::new(
            1.5,
            if highlighted {
                INK
            } else if selected {
                ACCENT
            } else {
                BORDER
            },
        ),
    );
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), label));
    response.on_hover_cursor(CursorIcon::PointingHand)
}

fn gear(painter: &Painter, center: Pos2) {
    let stroke = Stroke::new(1.7, ACCENT);
    painter.circle_stroke(center, 5.2, stroke);
    for step in 0..8 {
        let angle = std::f32::consts::TAU * step as f32 / 8.;
        let direction = vec2(angle.cos(), angle.sin());
        painter.line_segment([center + direction * 5.8, center + direction * 9.], stroke);
    }
}

fn speaker(painter: &Painter, center: Pos2, muted: bool) {
    let at = |x, y| center + vec2(x, y);
    let color = if muted { MUTED } else { ACCENT };
    let stroke = Stroke::new(1.6, color);
    painter.add(egui::Shape::convex_polygon(
        vec![
            at(-9., -3.),
            at(-5., -3.),
            at(0., -7.),
            at(0., 7.),
            at(-5., 3.),
            at(-9., 3.),
        ],
        color,
        Stroke::NONE,
    ));
    if muted {
        painter.line_segment([at(3., -3.), at(9., 3.)], stroke);
        painter.line_segment([at(3., 3.), at(9., -3.)], stroke);
    } else {
        for radius in [4.5, 8.] {
            let arc = (0..=8)
                .map(|step| {
                    let angle = (step as f32 / 8. - 0.5) * 1.8;
                    at(radius * angle.cos(), radius * angle.sin())
                })
                .collect();
            painter.add(egui::Shape::line(arc, stroke));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Modifiers, PointerButton, RawInput, Rect};

    fn frame(ctx: &egui::Context, menu: &mut Menu, events: Vec<Event>) {
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1360., 850.))),
                events,
                ..Default::default()
            },
            |ui| {
                draw(ui.ctx(), menu, menu.settings_open);
            },
        );
        output.textures_delta.clear();
    }

    fn button(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }
    }

    #[test]
    fn quick_volume_restores_the_mix_and_stays_open_during_a_drag() {
        let ctx = egui::Context::default();
        let mut menu = Menu::default();
        menu.audio.set_master(0.65);
        assert_eq!(menu.audio.mode(), AudioMode::Effects);
        let mut update = |events| {
            frame(&ctx, &mut menu, events);
            menu.audio.master()
        };
        update(vec![]);
        update(vec![]);
        let toolbar = ctx
            .memory(|memory| memory.area_rect(Id::new("game-controls")))
            .unwrap();
        let speaker = toolbar.right_center() - vec2(BUTTON_SIZE / 2., 0.);
        update(vec![Event::PointerMoved(speaker)]);
        update(vec![button(speaker, true)]);
        assert_eq!(update(vec![button(speaker, false)]), 0.);
        update(vec![button(speaker, true)]);
        assert_eq!(update(vec![button(speaker, false)]), 0.65);

        let popup = ctx
            .memory(|memory| memory.area_rect(Id::new("quick-volume")))
            .unwrap();
        let track = popup.center_bottom() - vec2(0., 19.);
        update(vec![Event::PointerMoved(track)]);
        let halfway = update(vec![button(track, true)]);
        assert!((0.4..0.6).contains(&halfway), "volume was {halfway}");
        let outside = Pos2::new(popup.right() + 10., track.y + 40.);
        assert_eq!(update(vec![Event::PointerMoved(outside)]), 1.);
        update(vec![button(outside, false)]);
        assert_eq!(menu.audio.mode(), AudioMode::Effects);
    }

    #[test]
    fn gear_toggles_the_settings_panel() {
        let ctx = egui::Context::default();
        let mut menu = Menu::default();
        frame(&ctx, &mut menu, vec![]);
        frame(&ctx, &mut menu, vec![]);
        let toolbar = ctx
            .memory(|memory| memory.area_rect(Id::new("game-controls")))
            .unwrap();
        let gear = toolbar.left_center() + vec2(BUTTON_SIZE / 2., 0.);
        frame(&ctx, &mut menu, vec![Event::PointerMoved(gear)]);
        frame(
            &ctx,
            &mut menu,
            vec![button(gear, true), button(gear, false)],
        );
        assert!(menu.settings_open);
        frame(&ctx, &mut menu, vec![]);
        frame(
            &ctx,
            &mut menu,
            vec![button(gear, true), button(gear, false)],
        );
        assert!(!menu.settings_open);
    }
}

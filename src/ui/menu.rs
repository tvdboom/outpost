use bevy_egui::egui::{
    self, Align2, Color32, CornerRadius, FontId, Id, Pos2, Rect, RichText, Stroke, StrokeKind,
};

use crate::{
    combat::Phase,
    ui::{
        audio::{AudioMode, AudioSettings, set_ui_click, volume_feedback},
        mobile,
    },
};

const CREATOR_CREDIT: &str = "Created by Mavs";
const ACTION_WIDTH: f32 = 308.;
const FORM_WIDTH: f32 = 452.;
const CARD_GAP: f32 = 12.;
const CONTROL_HEIGHT: f32 = 36.;
const BUTTON: Color32 = Color32::from_rgba_unmultiplied_const(33, 35, 33, 238);
const HOVER: Color32 = Color32::from_rgb(54, 57, 53);
const SELECTED: Color32 = Color32::from_rgb(67, 63, 54);
const BORDER: Color32 = Color32::from_rgba_unmultiplied_const(170, 176, 166, 115);
const SELECTED_BORDER: Color32 = Color32::from_rgb(195, 164, 116);
const LABEL: Color32 = Color32::from_rgb(218, 210, 194);
const MUTED: Color32 = Color32::from_rgb(184, 187, 180);

pub(crate) enum GameMenuAction {
    Resume,
    Save,
    Settings,
    MainMenu,
}

#[derive(Clone, Copy)]
pub(crate) enum MainMenuAction {
    SelectSide,
    #[cfg(not(target_arch = "wasm32"))]
    Multiplayer,
    Load,
    #[cfg(target_arch = "wasm32")]
    LoadAutosave,
    #[cfg(target_arch = "wasm32")]
    LoadBrowserSave(usize),
    Settings,
    #[cfg(not(target_arch = "wasm32"))]
    Quit,
}

#[derive(Default)]
pub(crate) struct Menu {
    pub audio: AudioSettings,
    pub settings_open: bool,
    pub autosave: bool,
    #[cfg(target_arch = "wasm32")]
    pub has_autosave: bool,
    #[cfg(target_arch = "wasm32")]
    pub browser_saves: Vec<crate::platform::save::BrowserSave>,
}

impl Menu {
    pub(crate) fn draw(
        &self,
        ctx: &egui::Context,
        vp: Rect,
        wordmark: Option<(egui::TextureId, egui::Vec2)>,
    ) -> Option<MainMenuAction> {
        egui::Area::new(Id::new("menu-footer"))
            .pivot(Align2::RIGHT_BOTTOM)
            .fixed_pos(vp.right_bottom() - egui::vec2(24., 18.))
            .order(egui::Order::Foreground)
            .fade_in(false)
            .interactable(false)
            .show(ctx, |view| {
                view.label(RichText::new(CREATOR_CREDIT).size(20.).color(MUTED));
            });
        let (size, text_size) = navigation_metrics(vp);
        let start_label = if cfg!(target_arch = "wasm32") {
            "New Game"
        } else {
            "Single Player"
        };
        let mut actions = vec![
            (start_label, Some(MainMenuAction::SelectSide)),
            #[cfg(not(target_arch = "wasm32"))]
            ("Multiplayer", Some(MainMenuAction::Multiplayer)),
            ("Load Game", Some(MainMenuAction::Load)),
            ("Settings", Some(MainMenuAction::Settings)),
        ];
        #[cfg(not(target_arch = "wasm32"))]
        actions.push(("Quit", Some(MainMenuAction::Quit)));
        #[cfg(target_arch = "wasm32")]
        if self.has_autosave {
            actions.insert(2, ("Load Autosave", Some(MainMenuAction::LoadAutosave)));
        }
        let gap = navigation_gap(vp);
        let columns = if vp.height() < 500. && vp.width() >= 500. {
            2
        } else {
            1
        };
        let rows = actions.len().div_ceil(columns);
        #[cfg(target_arch = "wasm32")]
        let rows = rows + usize::from(!self.browser_saves.is_empty());
        let width = size
            .x
            .min((vp.width() - 2. * mobile::INSET - gap * (columns - 1) as f32) / columns as f32);
        let group_width = width * columns as f32 + gap * (columns - 1) as f32;
        let height = (size.y + gap) * rows as f32 - gap;
        let actions_bottom = vp.bottom() - 65.;
        let available_top = actions_bottom - height;
        let top = (vp.top() + vp.height() * 0.365)
            .min(available_top)
            .max(vp.top() + mobile::INSET);
        let title_area = Rect::from_min_max(vp.left_top(), Pos2::new(vp.right(), top - 8.));
        let title_height = title_area.height().min(vp.height() * 0.24);
        let title_width = (vp.width() * if mobile::compact(vp) { 0.76 } else { 0.52 }).min(620.);
        if title_height > 0. {
            let painter = ctx.layer_painter(egui::LayerId::background());
            paint_wordmark(
                &painter,
                title_area.center(),
                "OUTPOST",
                wordmark,
                egui::vec2(title_width, title_height),
            );
        }

        egui::Area::new(Id::new("main-actions"))
            .fade_in(false)
            .fixed_pos(Pos2::new(vp.center().x - group_width / 2., top))
            .show(ctx, |view| {
                view.spacing_mut().item_spacing = egui::vec2(gap, gap);
                let output = egui::ScrollArea::vertical()
                    .max_height(actions_bottom - top)
                    .show(view, |view| {
                        let mut action = None;
                        for row in actions.chunks(columns) {
                            view.horizontal(|view| {
                                for &(title, destination) in row {
                                    if menu_action(
                                        view,
                                        title,
                                        destination.is_some(),
                                        false,
                                        egui::vec2(width, size.y),
                                        text_size,
                                    ) {
                                        action = destination;
                                    }
                                }
                            });
                        }
                        #[cfg(target_arch = "wasm32")]
                        if !self.browser_saves.is_empty() {
                            let id = view.make_persistent_id("older-browser-saves");
                            let was_open = egui::ComboBox::is_open(view.ctx(), id);
                            let saves = egui::ComboBox::from_id_salt("older-browser-saves")
                                .selected_text("Older Browser Saves")
                                .width(group_width)
                                .show_ui(view, |view| {
                                    for (index, save) in self.browser_saves.iter().enumerate() {
                                        if view.button(&save.label).clicked() {
                                            action = Some(MainMenuAction::LoadBrowserSave(index));
                                            view.close();
                                        }
                                    }
                                });
                            if was_open && saves.response.clicked() {
                                set_ui_click(view.ctx(), false);
                            }
                        }
                        action
                    });
                output.inner
            })
            .inner
    }
}

pub(crate) fn draw_startup(ctx: &egui::Context, vp: Rect) {
    let size = (vp.width() * 0.04).clamp(24., 32.);
    ctx.layer_painter(egui::LayerId::background()).text(
        vp.center(),
        Align2::CENTER_CENTER,
        "Loading...",
        FontId::proportional(size),
        Color32::from_rgb(225, 228, 219),
    );
}

pub(crate) fn paint_wordmark(
    painter: &egui::Painter,
    center: Pos2,
    text: &str,
    wordmark: Option<(egui::TextureId, egui::Vec2)>,
    bounds: egui::Vec2,
) {
    if let Some((texture, source)) = wordmark {
        let fit = (bounds.x / source.x).min(bounds.y / source.y);
        painter.image(
            texture,
            Rect::from_center_size(center, source * fit),
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
            Color32::WHITE,
        );
    } else {
        painter.text(
            center,
            Align2::CENTER_CENTER,
            text,
            FontId::proportional((bounds.y * 0.65).min(bounds.x * 0.21)),
            Color32::from_rgb(231, 179, 118),
        );
    }
}

pub(crate) fn overlay(id: &'static str) -> egui::Modal {
    let id = Id::new(id);
    egui::Modal::new(id)
        .area(egui::Modal::default_area(id).fade_in(false))
        .frame(egui::Frame::NONE)
        .backdrop_color(Color32::from_black_alpha(155))
}

pub(crate) fn draw_game_menu(
    ctx: &egui::Context,
    vp: Rect,
    touch: bool,
    phase: Phase,
) -> Option<GameMenuAction> {
    let (size, text) = navigation_metrics(vp);
    overlay("game-menu")
        .show(ctx, |view| {
            view.spacing_mut().item_spacing.y = navigation_gap(vp);
            let mut action = ((touch || mobile::compact(vp))
                && menu_action(view, "Resume", true, false, size, text))
            .then_some(GameMenuAction::Resume);
            for (name, destination, enabled) in [
                ("Save Game", GameMenuAction::Save, phase == Phase::Day),
                ("Settings", GameMenuAction::Settings, true),
                ("Return to Main Menu", GameMenuAction::MainMenu, true),
            ] {
                if menu_action(view, name, enabled, false, size, text) {
                    action = Some(destination);
                }
            }
            action
        })
        .inner
}

pub(crate) fn draw_settings(ui: &mut egui::Ui, vp: Rect, menu: &mut Menu) -> bool {
    let short = vp.height() < 430.;
    let compact_cards = vp.height() < 540.;
    let (size, text_size) = back_button_metrics(vp);
    let (heading_gap, back_gap) = if short {
        (4., 4.)
    } else if mobile::compact(vp) {
        (14., 14.)
    } else {
        (28., 24.)
    };
    let heading_size = if short {
        24.
    } else if vp.height() < 660. {
        32.
    } else {
        38.
    };
    ui.set_width(FORM_WIDTH.min(vp.width() - 2. * mobile::INSET));
    ui.set_max_height(vp.height() - 2. * mobile::INSET);
    apply_style(ui);
    ui.vertical_centered(|ui| {
        ui.spacing_mut().item_spacing.y = 0.;
        ui.heading(RichText::new("Settings").size(heading_size));
        ui.add_space(heading_gap);
        egui::ScrollArea::vertical()
            .auto_shrink([false, true])
            .max_height((ui.available_height() - back_gap - size.y).max(0.))
            .show(ui, |ui| {
                audio_settings(ui, &mut menu.audio, compact_cards);
                ui.add_space(if compact_cards { 4. } else { CARD_GAP });
                autosave_settings(ui, &mut menu.autosave, compact_cards);
            });
        ui.add_space(back_gap);
        let back = menu_action(ui, "Back", true, false, size, text_size);
        if back {
            set_ui_click(ui.ctx(), false);
        }
        back
    })
    .inner
}

pub(crate) fn back_button_metrics(vp: Rect) -> (egui::Vec2, f32) {
    let (mut size, text_size) = navigation_metrics(vp);
    if vp.height() < 430. {
        size.y = 34.;
    }
    (size, text_size)
}

pub(crate) fn navigation_metrics(vp: Rect) -> (egui::Vec2, f32) {
    let (height, text) = if vp.height() < 660. {
        (44., 19.)
    } else {
        (55., 23.)
    };
    (egui::vec2(ACTION_WIDTH.min(vp.width() - 38.), height), text)
}

pub(crate) fn navigation_gap(vp: Rect) -> f32 {
    if vp.height() < 660. { 8. } else { CARD_GAP }
}

fn audio_settings(ui: &mut egui::Ui, audio: &mut AudioSettings, short: bool) {
    let gap = if short { 4. } else { CARD_GAP };
    form_card(
        ui,
        short,
        "Audio",
        "Muted silences both channels. Effects plays sound effects only. Music plays music and sound effects.",
        |ui| {
            if let Some(mode) = settings_options(
                ui,
                short,
                audio.mode(),
                &[
                    (AudioMode::Muted, "Muted"),
                    (AudioMode::Effects, "Effects"),
                    (AudioMode::Music, "Music"),
                ],
                paint_audio_icon,
            ) {
                audio.set_mode(mode);
            }
        },
    );
    ui.add_space(gap);
    volume_card(
        ui,
        short,
        "Sound volume",
        "Adjusts menu clicks and battlefield sound effects.",
        &mut audio.effects,
    );
    ui.add_space(gap);
    volume_card(
        ui,
        short,
        "Music volume",
        "Adjusts the background music in the menu and during gameplay.",
        &mut audio.music,
    );
}

fn autosave_settings(ui: &mut egui::Ui, enabled: &mut bool, short: bool) {
    let choice = form_card(
        ui,
        short,
        "Autosave",
        "Save automatically at the start of each day.",
        |ui| {
            settings_options(
                ui,
                short,
                *enabled,
                &[(true, "Enabled"), (false, "Disabled")],
                paint_autosave_icon,
            )
        },
    );
    if let Some(choice) = choice {
        *enabled = choice;
    }
}

fn settings_options<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    short: bool,
    current: T,
    options: &[(T, &str)],
    paint_icon: impl Fn(&egui::Painter, Pos2, T),
) -> Option<T> {
    ui.horizontal(|ui| {
        let gap = 8.;
        ui.spacing_mut().item_spacing.x = gap;
        let count = options.len() as f32;
        let width = (ui.available_width() - (count - 1.) * gap) / count;
        let height = if short { 28. } else { CONTROL_HEIGHT };
        let mut choice = None;
        for &(value, title) in options {
            let selected = current == value;
            let response = button_surface(ui, egui::vec2(width, height), true, selected);
            response.widget_info(|| {
                egui::WidgetInfo::selected(egui::WidgetType::Button, true, selected, title)
            });
            let painter = ui.painter();
            let text_size = if width < 90. { 16. } else { 20. };
            let color = Color32::WHITE;
            let label =
                painter.layout_no_wrap(title.to_owned(), FontId::proportional(text_size), color);
            let origin = response.rect.center() - egui::vec2((label.size().x + 23.) / 2. - 8., 0.);
            paint_icon(painter, origin, value);
            painter.galley(origin + egui::vec2(15., -label.size().y / 2.), label, color);
            if response.clicked() {
                choice = Some(value);
            }
        }
        choice
    })
    .inner
}

fn volume_card(ui: &mut egui::Ui, short: bool, title: &str, help: &str, volume: &mut f32) {
    form_card(ui, short, title, help, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().slider_width = ui.available_width() - 60.;
            ui.spacing_mut().slider_rail_height = 6.;
            ui.spacing_mut().interact_size.y = if short { 24. } else { 26. };
            let response = ui
                .add(
                    egui::Slider::new(volume, 0.0..=1.0)
                        .step_by(0.01)
                        .show_value(false)
                        .trailing_fill(true),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            response.widget_info(|| egui::WidgetInfo::slider(true, (*volume).into(), title));
            ui.label(
                RichText::new(format!("{:.0}%", *volume * 100.))
                    .size(16.)
                    .color(MUTED),
            );
            volume_feedback(&response);
        });
    });
}

fn form_card<R>(
    ui: &mut egui::Ui,
    short: bool,
    label: &str,
    help: &str,
    content: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let frame = egui::Frame::new()
        .fill(Color32::from_rgba_unmultiplied(25, 27, 25, 246))
        .stroke(Stroke::new(1., BORDER))
        .corner_radius(6)
        .inner_margin(egui::Margin::symmetric(18, if short { 4 } else { 12 }));
    let width = ui.available_width() - frame.total_margin().sum().x;
    frame
        .show(ui, |ui| {
            ui.set_width(width);
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    info_button(ui, label, help);
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(label.to_uppercase())
                                .size(17.)
                                .strong()
                                .color(LABEL),
                        );
                    });
                });
            });
            ui.add_space(if short { 2. } else { 12. });
            content(ui)
        })
        .inner
}

fn info_button(ui: &mut egui::Ui, label: &str, help: &str) {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(28., 24.), egui::Sense::click());
    let color = if response.hovered() || response.has_focus() {
        Color32::WHITE
    } else {
        MUTED
    };
    ui.painter()
        .circle_stroke(rect.center(), 8., Stroke::new(1.5, color));
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        "i",
        FontId::proportional(14.),
        color,
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("About {label}"))
    });
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    let explain = |ui: &mut egui::Ui| {
        ui.set_max_width(360.);
        ui.add(egui::Label::new(RichText::new(help).size(17.)).wrap());
    };
    let popup = egui::Popup::from_toggle_button_response(&response).kind(egui::PopupKind::Tooltip);
    if response.clicked() && popup.is_open() {
        set_ui_click(ui.ctx(), false);
    }
    if popup.show(explain).is_none() {
        response.on_hover_ui(explain);
    }
}

fn apply_style(ui: &mut egui::Ui) {
    let visuals = &mut ui.style_mut().visuals;
    visuals.override_text_color = Some(Color32::WHITE);
    visuals.extreme_bg_color = Color32::from_rgb(25, 27, 25);
    visuals.selection.bg_fill = SELECTED;
    visuals.selection.stroke = Stroke::new(1., LABEL);
    for (state, fill) in [
        (&mut visuals.widgets.inactive, BUTTON),
        (&mut visuals.widgets.hovered, HOVER),
        (&mut visuals.widgets.active, SELECTED),
        (&mut visuals.widgets.open, SELECTED),
        (&mut visuals.widgets.noninteractive, BUTTON),
    ] {
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.bg_stroke = Stroke::new(1., BORDER);
        state.corner_radius = CornerRadius::same(6);
        state.expansion = 0.;
    }
}

fn button_surface(
    ui: &mut egui::Ui,
    size: egui::Vec2,
    enabled: bool,
    highlighted: bool,
) -> egui::Response {
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    let fill = match (
        enabled,
        highlighted,
        response.is_pointer_button_down_on(),
        response.hovered(),
    ) {
        (false, _, _, _) => Color32::from_rgba_unmultiplied(31, 33, 31, 225),
        (true, true, true, _) => Color32::from_rgb(83, 75, 62),
        (true, true, _, true) => Color32::from_rgb(77, 72, 61),
        (true, true, _, _) => SELECTED,
        (true, false, true, _) => Color32::from_rgb(64, 67, 62),
        (true, false, _, true) => HOVER,
        _ => BUTTON,
    };
    let border = if (enabled && highlighted) || response.has_focus() {
        SELECTED_BORDER
    } else {
        BORDER
    };
    ui.painter()
        .rect(rect, 6, fill, Stroke::new(1., border), StrokeKind::Inside);
    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

pub(crate) fn menu_action(
    ui: &mut egui::Ui,
    title: &str,
    enabled: bool,
    primary: bool,
    size: egui::Vec2,
    text: f32,
) -> bool {
    let response = button_surface(ui, size, enabled, primary);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, title));
    let color = if enabled {
        Color32::WHITE
    } else {
        Color32::from_rgb(139, 143, 136)
    };
    ui.painter().text(
        response.rect.center(),
        Align2::CENTER_CENTER,
        title,
        FontId::proportional(text),
        color,
    );
    response.clicked()
}

fn paint_audio_icon(painter: &egui::Painter, origin: Pos2, mode: AudioMode) {
    let color = Color32::WHITE;
    let p = |x, y| origin + egui::vec2(x, y);
    let stroke = Stroke::new(1.6, color);
    match mode {
        AudioMode::Music => {
            painter.add(egui::Shape::line(
                vec![p(2., 4.), p(2., -6.), p(7., -4.)],
                stroke,
            ));
            painter.circle_filled(p(-1., 4.), 3., color);
        }
        AudioMode::Muted | AudioMode::Effects => {
            painter.add(egui::Shape::convex_polygon(
                vec![
                    p(-6., -2.5),
                    p(-3., -2.5),
                    p(1., -6.),
                    p(1., 6.),
                    p(-3., 2.5),
                    p(-6., 2.5),
                ],
                color,
                Stroke::NONE,
            ));
            if mode == AudioMode::Muted {
                painter.line_segment([p(4., -3.), p(10., 3.)], stroke);
                painter.line_segment([p(10., -3.), p(4., 3.)], stroke);
            } else {
                painter.add(egui::Shape::line(
                    vec![p(4., -3.5), p(7., -1.5), p(7., 1.5), p(4., 3.5)],
                    stroke,
                ));
            }
        }
    }
}

fn paint_autosave_icon(painter: &egui::Painter, origin: Pos2, enabled: bool) {
    let p = |x, y| origin + egui::vec2(x, y);
    let stroke = Stroke::new(1.6, Color32::WHITE);
    if enabled {
        painter.add(egui::Shape::line(
            vec![p(-5., 0.), p(-1., 4.), p(7., -4.)],
            stroke,
        ));
    } else {
        painter.line_segment([p(-3., -4.), p(5., 4.)], stroke);
        painter.line_segment([p(-3., 4.), p(5., -4.)], stroke);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Modifiers, PointerButton, RawInput};

    #[test]
    fn creator_credit_is_visible_only_in_the_main_menu() {
        for (width, height) in [(1360., 850.), (709., 360.), (300., 280.)] {
            let ctx = egui::Context::default();
            let vp = Rect::from_min_size(Pos2::ZERO, egui::vec2(width, height));
            let frame = |loading| {
                let mut output = ctx.run_ui(
                    RawInput {
                        screen_rect: Some(vp),
                        ..Default::default()
                    },
                    |view| {
                        if loading {
                            draw_startup(view.ctx(), vp);
                        } else {
                            Menu::default().draw(view.ctx(), vp, None);
                        }
                    },
                );
                output.textures_delta.clear();
                output
            };
            assert!(!frame(true).shapes.iter().any(|clipped| matches!(
                &clipped.shape,
                egui::Shape::Text(text) if text.galley.text() == CREATOR_CREDIT
            )));
            frame(false);
            let menu = frame(false);
            let credit = menu.shapes.iter().find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) if text.galley.text() == CREATOR_CREDIT => Some(text),
                _ => None,
            });
            let credit = credit.expect("main menu creator credit");
            assert_eq!(credit.galley.job.sections[0].format.font_id.size, 20.);
            let bounds = credit.galley.rect.translate(credit.pos.to_vec2());
            assert!(vp.contains_rect(bounds));
            assert!((vp.right() - bounds.right() - 24.).abs() <= 2.);
            assert!((vp.bottom() - bounds.bottom() - 18.).abs() <= 2.);
        }
    }

    #[test]
    fn settings_controls_and_back_are_clickable() {
        for (width, height) in [
            (783., 558.),
            (1360., 850.),
            (390., 740.),
            (615., 464.),
            (640., 430.),
            (300., 280.),
        ] {
            let ctx = egui::Context::default();
            let vp = Rect::from_min_size(Pos2::ZERO, egui::vec2(width, height));
            let mut menu = Menu::default();
            let mut frame = |events| {
                let mut close = false;
                let mut output = ctx.run_ui(
                    RawInput {
                        screen_rect: Some(vp),
                        events,
                        ..Default::default()
                    },
                    |view| {
                        close = overlay("settings-panel")
                            .show(view.ctx(), |ui| draw_settings(ui, vp, &mut menu))
                            .inner;
                    },
                );
                output.textures_delta.clear();
                (output, close, menu.autosave)
            };

            frame(vec![]);
            let (mut output, _, _) = frame(vec![]);
            let visible_label = |output: &egui::FullOutput, label| {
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
            for label in [
                "Settings", "Muted", "Effects", "Music", "58%", "65%", "Back",
            ] {
                visible_label(&output, label);
            }
            if height == 280. {
                frame(vec![
                    Event::PointerMoved(vp.center()),
                    Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: egui::vec2(0., -600.),
                        phase: egui::TouchPhase::Move,
                        modifiers: Modifiers::NONE,
                    },
                ]);
                output = frame(vec![]).0;
            }
            visible_label(&output, "AUTOSAVE");
            let click = |pos, pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            for (label, enabled) in [("Enabled", true), ("Disabled", false)] {
                let pos = visible_label(&output, label).center();
                frame(vec![Event::PointerMoved(pos), click(pos, true)]);
                assert_eq!(
                    frame(vec![click(pos, false)]).2,
                    enabled,
                    "{label} at {width} x {height}"
                );
            }
            let pos = visible_label(&output, "Back").center();
            frame(vec![Event::PointerMoved(pos), click(pos, true)]);
            assert!(
                frame(vec![click(pos, false)]).1,
                "Back at {width} x {height}"
            );
        }
    }

    #[test]
    fn game_menu_actions_use_a_centered_stack() {
        let ctx = egui::Context::default();
        let vp = Rect::from_min_size(Pos2::ZERO, egui::vec2(1360., 850.));
        let frame = |events, phase| {
            let mut action = None;
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(vp),
                    events,
                    ..Default::default()
                },
                |view| action = draw_game_menu(view.ctx(), vp, false, phase),
            );
            output.textures_delta.clear();
            action
        };
        frame(vec![], Phase::Day);
        frame(vec![], Phase::Day);
        let (size, _) = navigation_metrics(vp);
        for index in -1..=1 {
            let pos = vp.center() + egui::vec2(0., index as f32 * (size.y + navigation_gap(vp)));
            let click = |pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            frame(vec![Event::PointerMoved(pos), click(true)], Phase::Day);
            assert!(matches!(
                (index, frame(vec![click(false)], Phase::Day)),
                (-1, Some(GameMenuAction::Save))
                    | (0, Some(GameMenuAction::Settings))
                    | (1, Some(GameMenuAction::MainMenu))
            ));
        }

        let pos = vp.center() - egui::vec2(0., size.y + navigation_gap(vp));
        let click = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        frame(vec![Event::PointerMoved(pos), click(true)], Phase::Night);
        assert!(frame(vec![click(false)], Phase::Night).is_none());
    }
}

use bevy::{app::AppExit, prelude::*};
use bevy_egui::egui::{
    self, Align2, Color32, CornerRadius, FontId, Id, Pos2, Rect, RichText, Stroke, StrokeKind,
};

use crate::{
    Screen,
    audio::{AudioMode, AudioSettings},
    battle::Battle,
    save_ui::{Outcome, SaveBrowser},
};

pub(crate) const TITLE: &str = "Z O M B O";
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
    Save,
    Settings,
    MainMenu,
}

#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq)]
enum Page {
    #[default]
    Home,
    Setup(bool),
    Load,
}

#[derive(Default)]
pub(crate) struct Menu {
    page: Page,
    player: String,
    saves: Option<SaveBrowser>,
    pub audio: AudioSettings,
    pub settings_open: bool,
}

impl Menu {
    pub(crate) fn go_home(&mut self) {
        self.page = Page::Home;
        self.saves = None;
    }

    pub(crate) fn draw(
        &mut self,
        ctx: &egui::Context,
        vp: Rect,
        wordmark: Option<(egui::TextureId, egui::Vec2)>,
        next: &mut NextState<Screen>,
        commands: &mut Commands,
        exit: &mut MessageWriter<AppExit>,
    ) -> bool {
        egui::Area::new(Id::new("menu-footer"))
            .pivot(Align2::RIGHT_BOTTOM)
            .fixed_pos(vp.right_bottom() - egui::vec2(24., 18.))
            .order(egui::Order::Foreground)
            .fade_in(false)
            .interactable(false)
            .show(ctx, |view| {
                view.label(RichText::new(CREATOR_CREDIT).size(17.).color(MUTED));
            });
        let compact = vp.height() < 660.;
        let (size, text_size) = navigation_metrics(vp);
        if self.page == Page::Home {
            return self.home(ctx, vp, wordmark, size, text_size, exit);
        }

        let page = self.page;
        if !self.settings_open && ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            self.go_home();
            return true;
        }
        if page == Page::Load {
            return match self
                .saves
                .get_or_insert_with(|| SaveBrowser::open(None))
                .show(ctx, vp, None)
            {
                Outcome::Stay => false,
                Outcome::Back => {
                    self.go_home();
                    true
                }
                Outcome::Load(battle) => {
                    self.go_home();
                    commands.insert_resource(*battle);
                    next.set(Screen::Loading);
                    true
                }
            };
        }
        let heading = match page {
            Page::Home | Page::Load => unreachable!(),
            Page::Setup(true) => "Local Practice",
            Page::Setup(false) => "Single Player",
        };
        egui::Area::new(Id::new(("menu-form", page)))
            .pivot(Align2::CENTER_CENTER)
            .fixed_pos(vp.center() - egui::vec2(0., 24.))
            .fade_in(false)
            .show(ctx, |view| {
                view.set_width(FORM_WIDTH.min(vp.width() - 40.));
                apply_style(view);
                view.vertical_centered(|view| {
                    view.spacing_mut().item_spacing.y = 0.;
                    view.heading(RichText::new(heading).size(if compact { 32. } else { 38. }));
                    view.add_space(28.);
                    match page {
                        Page::Home | Page::Load => unreachable!(),
                        Page::Setup(practice) => {
                            let (back, start) =
                                player_setup(view, &mut self.player, practice, size, text_size);
                            if back {
                                self.go_home();
                            } else if start {
                                commands.insert_resource(Battle::new(
                                    self.player.trim().to_owned(),
                                    practice,
                                ));
                                next.set(Screen::Loading);
                            }
                            back || start
                        }
                    }
                })
                .inner
            })
            .inner
    }

    fn home(
        &mut self,
        ctx: &egui::Context,
        vp: Rect,
        wordmark: Option<(egui::TextureId, egui::Vec2)>,
        size: egui::Vec2,
        text_size: f32,
        exit: &mut MessageWriter<AppExit>,
    ) -> bool {
        let actions = [
            ("Single Player", Some(Page::Setup(false))),
            ("Load Game", Some(Page::Load)),
            ("Multiplayer", None),
            ("Local Practice", Some(Page::Setup(true))),
        ];
        let gap = navigation_gap(vp);
        let actions_height = 2. * size.y + gap + (size.y + gap) * actions.len() as f32;
        let available_top = vp.bottom() - 65. - actions_height;
        let top = (vp.top() + vp.height() * 0.365).min(available_top);

        let title_area = Rect::from_min_max(
            vp.left_top() + egui::vec2(0., 16.),
            Pos2::new(vp.right(), top - 24.),
        );
        let title_height = title_area.height().min(vp.height() * 0.21);
        let title_width = (vp.width() * 0.52).min(620.);
        if title_height > 0. {
            let painter = ctx.layer_painter(egui::LayerId::background());
            if let Some((texture, source)) = wordmark {
                let fit = (title_width / source.x).min(title_height / source.y);
                painter.image(
                    texture,
                    Rect::from_center_size(title_area.center(), source * fit),
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
                    Color32::WHITE,
                );
            } else {
                painter.text(
                    title_area.center(),
                    Align2::CENTER_CENTER,
                    "ZOMBO",
                    FontId::proportional((title_height * 0.65).min(title_width * 0.26)),
                    Color32::from_rgb(231, 179, 118),
                );
            }
        }

        egui::Area::new(Id::new("main-actions"))
            .fade_in(false)
            .fixed_pos(Pos2::new(vp.center().x - size.x / 2., top))
            .show(ctx, |view| {
                view.spacing_mut().item_spacing.y = gap;
                for (title, destination) in actions {
                    if menu_action(view, title, destination.is_some(), false, size, text_size)
                        && let Some(page) = destination
                    {
                        self.page = page;
                    }
                }
                let settings = menu_action(view, "Settings", true, false, size, text_size);
                if settings {
                    self.settings_open = true;
                }
                let quit = menu_action(view, "Quit", true, false, size, text_size);
                if quit {
                    exit.write(AppExit::Success);
                }
                self.page != Page::Home || settings || quit
            })
            .inner
    }
}

pub(crate) fn overlay(id: &'static str) -> egui::Modal {
    let id = Id::new(id);
    egui::Modal::new(id)
        .area(egui::Modal::default_area(id).fade_in(false))
        .frame(egui::Frame::NONE)
        .backdrop_color(Color32::from_black_alpha(155))
}

pub(crate) fn draw_game_menu(ctx: &egui::Context, vp: Rect) -> Option<GameMenuAction> {
    let (size, text) = navigation_metrics(vp);
    overlay("game-menu")
        .show(ctx, |view| {
            view.spacing_mut().item_spacing.y = navigation_gap(vp);
            let mut action = None;
            for (name, destination) in [
                ("Save Game", GameMenuAction::Save),
                ("Settings", GameMenuAction::Settings),
                ("Return to Main Menu", GameMenuAction::MainMenu),
            ] {
                if menu_action(view, name, true, false, size, text) {
                    action = Some(destination);
                }
            }
            action
        })
        .inner
}

fn player_setup(
    ui: &mut egui::Ui,
    player: &mut String,
    practice: bool,
    size: egui::Vec2,
    text_size: f32,
) -> (bool, bool) {
    let response = form_card(
        ui,
        "Player name",
        if practice {
            "Choose a name for your practice run. Practice has shorter nights and extra starting scrap."
        } else {
            "Choose the name displayed during your defense of the outpost."
        },
        |ui| {
            ui.add_sized(
                [ui.available_width(), CONTROL_HEIGHT],
                egui::TextEdit::singleline(player)
                    .id_salt("player-name")
                    .char_limit(24)
                    .horizontal_align(egui::Align::Center)
                    .vertical_align(egui::Align::Center)
                    .font(FontId::proportional(20.))
                    .hint_text(RichText::new("Enter player name").size(20.))
                    .margin(egui::vec2(12., 6.)),
            )
        },
    );
    let submit = response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
    let valid_name = !player.trim().is_empty();
    ui.add_space(24.);
    let width = ui.available_width();
    let half = egui::vec2((width - CARD_GAP) / 2., size.y);
    ui.allocate_ui_with_layout(
        [width, size.y].into(),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = CARD_GAP;
            let back = menu_action(ui, "Back", true, false, half, text_size);
            let start = menu_action(
                ui,
                if practice {
                    "Start Practice"
                } else {
                    "Start Game"
                },
                valid_name,
                true,
                half,
                text_size,
            );
            (back, valid_name && (start || submit))
        },
    )
    .inner
}

pub(crate) fn draw_settings(
    ui: &mut egui::Ui,
    vp: Rect,
    audio: &mut AudioSettings,
) -> (bool, bool) {
    let (size, text_size) = navigation_metrics(vp);
    ui.set_width(FORM_WIDTH.min(vp.width() - 40.));
    apply_style(ui);
    ui.vertical_centered(|ui| {
        ui.spacing_mut().item_spacing.y = 0.;
        let heading_size = if vp.height() < 660. { 32. } else { 38. };
        ui.heading(RichText::new("Settings").size(heading_size));
        ui.add_space(28.);
        let feedback = audio_settings(ui, audio);
        ui.add_space(24.);
        let back = menu_action(ui, "Back", true, false, size, text_size);
        (back, feedback)
    })
    .inner
}

fn navigation_metrics(vp: Rect) -> (egui::Vec2, f32) {
    let (height, text) = if vp.height() < 660. {
        (43., 19.)
    } else {
        (55., 23.)
    };
    (egui::vec2(ACTION_WIDTH.min(vp.width() - 38.), height), text)
}

fn navigation_gap(vp: Rect) -> f32 {
    if vp.height() < 660. { 8. } else { CARD_GAP }
}

fn audio_settings(ui: &mut egui::Ui, audio: &mut AudioSettings) -> bool {
    let mode_clicked = form_card(
        ui,
        "Audio",
        "Muted silences both channels. Effects plays sound effects only. Music plays music and sound effects.",
        |ui| {
            let mut clicked = false;
            ui.horizontal(|ui| {
                let gap = 8.;
                ui.spacing_mut().item_spacing.x = gap;
                let width = (ui.available_width() - 2. * gap) / 3.;
                for (mode, title) in [
                    (AudioMode::Muted, "Muted"),
                    (AudioMode::Effects, "Effects"),
                    (AudioMode::Music, "Music"),
                ] {
                    let selected = audio.mode() == mode;
                    let response =
                        button_surface(ui, egui::vec2(width, CONTROL_HEIGHT), true, selected);
                    response.widget_info(|| {
                        egui::WidgetInfo::selected(egui::WidgetType::Button, true, selected, title)
                    });
                    paint_mode_label(ui, response.rect, mode, title);
                    if response.clicked() {
                        audio.set_mode(mode);
                        clicked = true;
                    }
                }
            });
            clicked
        },
    );
    ui.add_space(CARD_GAP);
    let effects_changed = volume_card(
        ui,
        "Sound volume",
        "Adjusts menu clicks and battlefield sound effects.",
        &mut audio.effects,
    );
    ui.add_space(CARD_GAP);
    volume_card(
        ui,
        "Music volume",
        "Adjusts the background music in the menu and during gameplay.",
        &mut audio.music,
    );
    mode_clicked || effects_changed
}

fn volume_card(ui: &mut egui::Ui, title: &str, help: &str, volume: &mut f32) -> bool {
    form_card(ui, title, help, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().slider_width = ui.available_width() - 60.;
            ui.spacing_mut().slider_rail_height = 6.;
            ui.spacing_mut().interact_size.y = 26.;
            let response = ui.add(
                egui::Slider::new(volume, 0.0..=1.0)
                    .step_by(0.01)
                    .show_value(false)
                    .trailing_fill(true),
            );
            response.widget_info(|| egui::WidgetInfo::slider(true, (*volume).into(), title));
            ui.label(
                RichText::new(format!("{:.0}%", *volume * 100.))
                    .size(16.)
                    .color(MUTED),
            );
            response.drag_stopped() || (response.changed() && !response.dragged())
        })
        .inner
    })
}

fn form_card<R>(
    ui: &mut egui::Ui,
    label: &str,
    help: &str,
    content: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let frame = egui::Frame::new()
        .fill(Color32::from_rgba_unmultiplied(25, 27, 25, 246))
        .stroke(Stroke::new(1., BORDER))
        .corner_radius(6)
        .inner_margin(egui::Margin::symmetric(18, 12));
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
            ui.add_space(12.);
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

fn menu_action(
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

fn paint_mode_label(ui: &egui::Ui, rect: Rect, mode: AudioMode, title: &str) {
    let painter = ui.painter();
    let color = Color32::WHITE;
    let label = painter.layout_no_wrap(title.to_owned(), FontId::proportional(20.), color);
    let origin = rect.center() - egui::vec2((label.size().x + 23.) / 2. - 8., 0.);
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
    painter.galley(origin + egui::vec2(15., -label.size().y / 2.), label, color);
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Modifiers, PointerButton, RawInput};

    #[test]
    fn game_menu_actions_use_a_centered_stack() {
        let ctx = egui::Context::default();
        let vp = Rect::from_min_size(Pos2::ZERO, egui::vec2(1360., 850.));
        let frame = |events| {
            let mut action = None;
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(vp),
                    events,
                    ..Default::default()
                },
                |view| action = draw_game_menu(view.ctx(), vp),
            );
            output.textures_delta.clear();
            action
        };
        frame(vec![]);
        frame(vec![]);
        let (size, _) = navigation_metrics(vp);
        for index in -1..=1 {
            let pos = vp.center() + egui::vec2(0., index as f32 * (size.y + navigation_gap(vp)));
            let click = |pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            frame(vec![Event::PointerMoved(pos), click(true)]);
            assert!(matches!(
                (index, frame(vec![click(false)])),
                (-1, Some(GameMenuAction::Save))
                    | (0, Some(GameMenuAction::Settings))
                    | (1, Some(GameMenuAction::MainMenu))
            ));
        }
    }
}

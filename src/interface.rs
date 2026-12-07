use bevy::{app::AppExit, prelude::*};
use bevy_egui::{
    EguiContexts, EguiTextureHandle,
    egui::{
        self, Align2, Color32, CornerRadius, FontId, Id, Pos2, Rect, RichText, Stroke, StrokeKind,
    },
};

use crate::{
    Screen,
    assets::{Art, Covers},
    battle::{Battle, EnemyState, Gun, Perimeter, Phase, Rate, Target, TrapKind},
    day_ui,
};

const INK: Color32 = Color32::from_rgb(225, 228, 219);
pub(crate) const MUTED: Color32 = Color32::from_rgb(161, 172, 164);
pub(crate) const ACCENT: Color32 = Color32::from_rgb(206, 166, 105);
const BORDER: Color32 = Color32::from_rgba_premultiplied(87, 94, 89, 165);
const PANEL: Color32 = Color32::from_rgba_premultiplied(22, 27, 24, 247);
const TITLE: &str = "Z O M B O";

#[derive(Default, Eq, PartialEq)]
enum Page {
    #[default]
    Home,
    Setup(bool),
    Settings,
}

#[derive(Resource)]
pub struct Interface {
    page: Page,
    player: String,
    pub selected: Option<usize>,
    pub paused: bool,
    pub recenter: bool,
    pub trap: Option<TrapKind>,
    pub trap_preview: Option<Vec2>,
    pub trap_hint: &'static str,
    pub volume: f32,
    pub loading_time: f32,
    shown_progress: f32,
    pub error: Option<String>,
    pub reveal: f32,
    menu_texture: Option<egui::TextureId>,
    loading_texture: Option<egui::TextureId>,
}

impl Default for Interface {
    fn default() -> Self {
        Self {
            page: Page::Home,
            player: String::new(),
            selected: None,
            paused: false,
            recenter: false,
            trap: None,
            trap_preview: None,
            trap_hint: "",
            volume: 0.58,
            loading_time: 0.,
            shown_progress: 0.,
            error: None,
            reveal: 0.,
            menu_texture: None,
            loading_texture: None,
        }
    }
}

pub fn load_field(mut commands: Commands, server: Res<AssetServer>, mut ui: ResMut<Interface>) {
    commands.insert_resource(Art::load(&server));
    ui.loading_time = 0.;
    ui.shown_progress = 0.;
    ui.error = None;
    ui.reveal = 0.;
    ui.paused = false;
    ui.selected = None;
    ui.trap = None;
    ui.trap_preview = None;
}

pub fn update_loading(
    time: Res<Time>,
    mut ui: ResMut<Interface>,
    art: Res<Art>,
    server: Res<AssetServer>,
    mut next: ResMut<NextState<Screen>>,
) {
    let dt = time.delta_secs();
    ui.loading_time += dt;
    let (progress, error) = art.progress(&server);
    // Let progress catch up to the actual handles after decoding completes.
    ui.shown_progress = (ui.shown_progress + dt * 0.93).min(progress);
    ui.error = error;
    if ui.error.is_none() && ui.shown_progress >= 0.999 && ui.loading_time >= 1.5 {
        ui.reveal = 1.;
        next.set(Screen::Playing);
    }
}

pub fn advance_reveal(time: Res<Time>, mut ui: ResMut<Interface>) {
    ui.reveal = (ui.reveal - time.delta_secs() * 1.42).max(0.);
}

pub fn paint(
    mut commands: Commands,
    mut contexts: EguiContexts,
    covers: Res<Covers>,
    images: Res<Assets<Image>>,
    screen: Res<State<Screen>>,
    mut ui: ResMut<Interface>,
    mut next: ResMut<NextState<Screen>>,
    battle: Option<ResMut<Battle>>,
    mut exit: MessageWriter<AppExit>,
) {
    for (texture, handle) in [(&mut ui.menu_texture, &covers.menu)] {
        if texture.is_none() && images.get(handle).is_some() {
            *texture = Some(contexts.add_image(EguiTextureHandle::Strong(handle.clone())));
        }
    }
    if ui.loading_texture.is_none() && images.get(&covers.loading).is_some() {
        ui.loading_texture =
            Some(contexts.add_image(EguiTextureHandle::Strong(covers.loading.clone())));
    }
    let menu = ui
        .menu_texture
        .zip(images.get(&covers.menu).map(Image::size_f32));
    let loading = ui
        .loading_texture
        .zip(images.get(&covers.loading).map(Image::size_f32));
    let Ok(ctx) = contexts.ctx_mut() else {
        return;
    };
    theme(ctx);
    let vp = ctx.content_rect();
    match screen.get() {
        Screen::Menu => {
            let painter = ctx.layer_painter(egui::LayerId::background());
            painter.rect_filled(vp, 0, Color32::from_rgb(15, 20, 17));
            cover(&painter, vp, menu, 1.);
            shade(&painter, vp, 0.31, 0.60);
            menu_page(ctx, vp, &mut ui, &mut next, &mut commands, &mut exit);
        }
        Screen::Loading => {
            draw_loading(ctx, vp, menu, loading, &ui, 1.);
            if ui.error.is_some() {
                egui::Area::new(Id::new("load-back"))
                    .order(egui::Order::Tooltip)
                    .anchor(Align2::CENTER_BOTTOM, [0., -19.])
                    .show(ctx, |view| {
                        if action(view, "Back", true, false, 130., 34., 16.) {
                            ui.page = Page::Home;
                            next.set(Screen::Menu);
                        }
                    });
            }
        }
        Screen::Playing => {
            if let Some(mut battle) = battle {
                if ui.reveal < 0.52 {
                    hud(ctx, vp, &mut battle, &mut ui, &mut next, &mut commands);
                }
                if ui.reveal > 0. {
                    draw_loading(ctx, vp, menu, loading, &ui, smooth(ui.reveal));
                }
            }
        }
    }
}

fn theme(ctx: &egui::Context) {
    ctx.global_style_mut(|style| {
        style.visuals.override_text_color = Some(INK);
        style.visuals.panel_fill = PANEL;
        style.visuals.window_fill = PANEL;
        style.visuals.extreme_bg_color = Color32::from_rgb(20, 25, 22);
        style.visuals.selection.bg_fill = Color32::from_rgb(77, 80, 65);
        style.visuals.selection.stroke = Stroke::new(1.0, INK);
        for widget in [
            &mut style.visuals.widgets.inactive,
            &mut style.visuals.widgets.hovered,
            &mut style.visuals.widgets.active,
            &mut style.visuals.widgets.open,
        ] {
            widget.corner_radius = CornerRadius::same(6);
            widget.bg_stroke = Stroke::new(1., BORDER);
        }
    });
}

fn smooth(v: f32) -> f32 {
    let v = v.clamp(0., 1.);
    v * v * (3. - 2. * v)
}

fn cover(painter: &egui::Painter, rect: Rect, art: Option<(egui::TextureId, Vec2)>, alpha: f32) {
    if let Some((texture, source)) = art {
        let aspect = rect.width() / rect.height().max(1.);
        let ratio = source.x / source.y;
        let (w, h) = if ratio > aspect {
            (aspect / ratio, 1.)
        } else {
            (1., ratio / aspect)
        };
        let uv = Rect::from_center_size(Pos2::new(0.5, 0.5), egui::vec2(w, h));
        painter.image(texture, rect, uv, Color32::WHITE.gamma_multiply(alpha));
    }
}

fn shade(painter: &egui::Painter, vp: Rect, top: f32, bottom: f32) {
    let mut mesh = egui::Mesh::default();
    for (p, opacity) in [
        (vp.left_top(), top),
        (vp.right_top(), top),
        (vp.left_bottom(), bottom),
        (vp.right_bottom(), bottom),
    ] {
        mesh.colored_vertex(p, Color32::BLACK.gamma_multiply(opacity));
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    painter.add(mesh);
}

fn menu_page(
    ctx: &egui::Context,
    vp: Rect,
    ui: &mut Interface,
    next: &mut NextState<Screen>,
    commands: &mut Commands,
    exit: &mut MessageWriter<AppExit>,
) {
    let compact = vp.height() < 660.;
    let width = 308.0_f32.min(vp.width() - 38.);
    let height = if compact { 43. } else { 55. };
    let size = if compact { 19. } else { 23. };
    if ui.page == Page::Home {
        let painter = ctx.layer_painter(egui::LayerId::background());
        painter.text(
            Pos2::new(vp.center().x, vp.top() + vp.height() * 0.17),
            Align2::CENTER_CENTER,
            TITLE,
            FontId::proportional((vp.height() * 0.11).clamp(54., 100.).min(vp.width() * 0.18)),
            INK,
        );
        egui::Area::new(Id::new("main-actions"))
            .fade_in(false)
            .fixed_pos(Pos2::new(
                vp.center().x - width / 2.,
                vp.top() + vp.height() * 0.354,
            ))
            .show(ctx, |view| {
                view.spacing_mut().item_spacing.y = if compact { 8. } else { 13. };
                if action(view, "Single Player", true, false, width, height, size) {
                    ui.page = Page::Setup(false);
                }
                action(view, "Multiplayer", false, false, width, height, size);
                if action(view, "Local Practice", true, false, width, height, size) {
                    ui.page = Page::Setup(true);
                }
                if action(view, "Settings", true, false, width, height, size) {
                    ui.page = Page::Settings;
                }
                if action(view, "Quit", true, false, width, height, size) {
                    exit.write(AppExit::Success);
                }
            });
        painter.text(
            Pos2::new(vp.right() - 24., vp.bottom() - 23.),
            Align2::RIGHT_BOTTOM,
            "v0.1.0",
            FontId::monospace(13.),
            MUTED,
        );
        return;
    }
    let form_width = (width * 1.68).min(vp.width() - 40.);
    egui::Area::new(Id::new("setup-actions"))
        .fade_in(false)
        .fixed_pos(Pos2::new(
            vp.center().x - form_width / 2.,
            vp.top() + vp.height() * 0.275,
        ))
        .show(ctx, |view| {
            view.set_width(form_width);
            let heading = match ui.page {
                Page::Home => unreachable!(),
                Page::Setup(true) => "Local Practice",
                Page::Setup(false) => "Single Player",
                Page::Settings => "Settings",
            };
            view.vertical_centered(|view| {
                view.label(RichText::new(heading).size(if compact { 32. } else { 38. }));
            });
            view.add_space(28.);
            let mut start = false;
            match ui.page {
                Page::Setup(practice) => {
                    window_frame().show(view, |view| {
                        view.set_width(form_width - 38.);
                        view.horizontal(|view| {
                            view.label(RichText::new("Player name").size(17.));
                            let input = view.add_sized(
                                [view.available_width(), 37.],
                                egui::TextEdit::singleline(&mut ui.player)
                                    .char_limit(24)
                                    .font(FontId::proportional(19.))
                                    .hint_text("Enter player name"),
                            );
                            start = input.lost_focus()
                                && view.input(|input| input.key_pressed(egui::Key::Enter));
                        });
                        view.add_space(5.);
                        view.label(
                            RichText::new(if practice {
                                "Offline play with a shorter night and extra scrap."
                            } else {
                                "Defend the outpost through escalating nights."
                            })
                            .color(MUTED),
                        );
                    });
                    view.add_space(12.);
                    let half = (form_width - 12.) / 2.;
                    view.horizontal(|view| {
                        view.spacing_mut().item_spacing.x = 12.;
                        if action(view, "Back", true, false, half, height, size) {
                            ui.page = Page::Home;
                        }
                        start |= action(
                            view,
                            if practice {
                                "Start Practice"
                            } else {
                                "Start Game"
                            },
                            !ui.player.trim().is_empty(),
                            true,
                            half,
                            height,
                            size,
                        );
                    });
                    if start && !ui.player.trim().is_empty() && ui.page != Page::Home {
                        commands
                            .insert_resource(Battle::new(ui.player.trim().to_owned(), practice));
                        next.set(Screen::Loading);
                    }
                }
                Page::Settings => {
                    window_frame().show(view, |view| {
                        view.set_width(form_width - 38.);
                        view.add(egui::Slider::new(&mut ui.volume, 0.0..=1.0).text("Sound volume"));
                        view.label(
                            RichText::new("Drag to pan · Wheel to zoom · Home to recenter")
                                .color(MUTED),
                        );
                    });
                    view.add_space(12.);
                    if action(view, "Back", true, false, form_width, height, size) {
                        ui.page = Page::Home;
                    }
                }
                Page::Home => {}
            }
        });
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        ui.page = Page::Home;
    }
}

fn draw_loading(
    ctx: &egui::Context,
    vp: Rect,
    menu: Option<(egui::TextureId, Vec2)>,
    loading: Option<(egui::TextureId, Vec2)>,
    ui: &Interface,
    alpha: f32,
) {
    egui::Area::new(Id::new("load-cover"))
        .order(egui::Order::Foreground)
        .fade_in(false)
        .fixed_pos(vp.min)
        .show(ctx, |view| {
            view.set_opacity(alpha);
            view.allocate_exact_size(vp.size(), egui::Sense::click_and_drag());
            let painter = view.painter();
            painter.rect_filled(vp, 0, Color32::from_rgb(14, 17, 15));
            cover(painter, vp, menu, 1.);
            cover(
                painter,
                vp,
                loading,
                smooth((ui.loading_time - 0.08) / 0.62),
            );
            shade(painter, vp, 0.13, 0.87);
            let scale = (vp.height() / 760.).clamp(0.7, 1.2);
            let x = vp.center().x;
            let y = vp.bottom() - 117. * scale;
            painter.text(
                Pos2::new(x, y - 53. * scale),
                Align2::CENTER_CENTER,
                TITLE,
                FontId::proportional(30. * scale),
                INK,
            );
            let bar = Rect::from_center_size(
                Pos2::new(x, y),
                egui::vec2((560. * scale).min(vp.width() - 50.), 6. * scale),
            );
            painter.rect_filled(bar, 3, Color32::from_rgb(53, 61, 55));
            let filled = Rect::from_min_size(
                bar.min,
                egui::vec2(bar.width() * ui.shown_progress, bar.height()),
            );
            if ui.shown_progress > 0. {
                painter.rect_filled(filled, 3, ACCENT);
            }
            let message = if let Some(error) = &ui.error {
                format!("Loading interrupted · {error}")
            } else if ui.shown_progress >= 0.999 {
                "Ready. Entering the outpost…".to_owned()
            } else {
                format!(
                    "Loading battlefield assets…  {:.0}%",
                    ui.shown_progress * 100.
                )
            };
            painter.text(
                Pos2::new(x, y + 22. * scale),
                Align2::CENTER_CENTER,
                message,
                FontId::proportional(15. * scale),
                INK,
            );
        });
}

fn window_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1., BORDER))
        .corner_radius(8)
        .inner_margin(egui::Margin::same(18))
}

fn action(
    ui: &mut egui::Ui,
    title: &str,
    enabled: bool,
    primary: bool,
    w: f32,
    h: f32,
    text: f32,
) -> bool {
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(w.max(1.), h),
        if enabled {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        },
    );
    let fill = match (
        enabled,
        primary,
        response.is_pointer_button_down_on(),
        response.hovered(),
    ) {
        (false, _, _, _) => Color32::from_rgba_unmultiplied(34, 39, 36, 219),
        (true, true, true, _) => Color32::from_rgb(111, 91, 61),
        (true, true, _, true) => Color32::from_rgb(101, 86, 62),
        (true, true, _, _) => Color32::from_rgb(79, 70, 50),
        (true, false, true, _) => Color32::from_rgba_unmultiplied(65, 73, 68, 242),
        (true, false, _, true) => Color32::from_rgba_unmultiplied(50, 59, 54, 238),
        _ => Color32::from_rgba_unmultiplied(25, 32, 29, 228),
    };
    let edge = if primary && enabled {
        Color32::from_rgba_unmultiplied(214, 175, 116, 166)
    } else {
        Color32::from_rgba_unmultiplied(159, 174, 166, 107)
    };
    ui.painter()
        .rect(rect, 6, fill, Stroke::new(1., edge), StrokeKind::Inside);
    let fg = if enabled {
        INK
    } else {
        Color32::from_rgb(119, 131, 124)
    };
    let galley = ui
        .painter()
        .layout_no_wrap(title.to_owned(), FontId::proportional(text), fg);
    let text = text * ((w - 14.).max(1.) / galley.size().x.max(1.)).min(1.);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        title,
        FontId::proportional(text),
        fg,
    );
    enabled
        && response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
}

pub(crate) fn small(ui: &mut egui::Ui, title: &str, enabled: bool, primary: bool) -> bool {
    action(ui, title, enabled, primary, ui.available_width(), 34., 15.)
}

fn hud(
    ctx: &egui::Context,
    vp: Rect,
    battle: &mut Battle,
    ui: &mut Interface,
    next: &mut NextState<Screen>,
    commands: &mut Commands,
) {
    let sidebar = (vp.width() * 0.273).clamp(254., 333.);
    let pad = 15.;
    let field_width = (vp.width() - sidebar - pad * 3.).max(200.);
    egui::Area::new(Id::new("hold-status"))
        .fade_in(false)
        .fixed_pos(vp.min + egui::vec2(pad, pad))
        .show(ctx, |view| {
            window_frame()
                .inner_margin(egui::Margin::symmetric(16, 11))
                .show(view, |view| {
                    view.set_width(field_width - 32.);
                    let wall = battle.wall / battle.wall_max;
                    view.horizontal(|view| {
                        if field_width >= 650. {
                            view.vertical(|view| {
                                view.label(
                                    RichText::new("OUTPOST 01")
                                        .color(ACCENT)
                                        .size(12.)
                                        .monospace(),
                                );
                                view.label(RichText::new(&battle.name).size(19.));
                            });
                            view.add_space(12.);
                            view.separator();
                        }
                        resource(view, "AMMO", battle.ammo, INK);
                        resource(view, "FUEL", battle.fuel, ACCENT);
                        resource(view, "SCRAP", battle.scrap, INK);
                        resource(view, "PEOPLE", battle.population, INK);
                        view.separator();
                        view.vertical(|view| {
                            view.label(
                                RichText::new(format!(
                                    "WALL  {} / {}",
                                    battle.wall.ceil() as u32,
                                    battle.wall_max as u32
                                ))
                                .color(MUTED)
                                .size(11.)
                                .monospace(),
                            );
                            view.add(
                                egui::ProgressBar::new(wall)
                                    .desired_width(view.available_width().clamp(78., 250.))
                                    .desired_height(7.)
                                    .fill(if wall < 0.35 {
                                        Color32::from_rgb(173, 75, 58)
                                    } else {
                                        ACCENT
                                    }),
                            );
                        });
                    });
                });
        });
    egui::Area::new(Id::new("command-post"))
        .fade_in(false)
        .interactable(!ui.paused && battle.phase != Phase::Lost)
        .fixed_pos(Pos2::new(vp.right() - sidebar - pad, vp.top() + pad))
        .show(ctx, |view| {
            window_frame().show(view, |view| {
                view.set_width(sidebar - 48.);
                view.set_max_height(vp.height() - 64.);
                view.label(RichText::new("Defense command").size(24.));
                view.label(
                    RichText::new(match battle.phase {
                        Phase::Day => format!("DAY {} · PREPARATION", battle.night),
                        Phase::Night => format!("NIGHT {} · HOLD THE WALL", battle.night),
                        Phase::Lost => format!("NIGHT {} · BREACH", battle.night),
                    })
                    .size(12.)
                    .monospace()
                    .color(ACCENT),
                );
                view.add_space(7.);
                if battle.phase == Phase::Night {
                    let remaining = (battle.duration - battle.time).max(0.);
                    view.label(
                        RichText::new(if remaining > 0. {
                            format!(
                                "{:02}:{:02}  ·  {} hostiles",
                                remaining.ceil() as u32 / 60,
                                remaining.ceil() as u32 % 60,
                                battle.hostiles()
                            )
                        } else {
                            format!("Clear remaining hostiles  ·  {}", battle.hostiles())
                        })
                        .color(INK),
                    );
                    view.add(
                        egui::ProgressBar::new(remaining / battle.duration)
                            .desired_height(5.)
                            .fill(ACCENT),
                    );
                } else if battle.phase == Phase::Day {
                    if small(view, "Begin night", !ui.paused, true) {
                        battle.start_night();
                    }
                    if battle.night > 1 {
                        view.label(
                            RichText::new(format!("Dawn · {} new arrivals", battle.arrivals))
                                .size(13.)
                                .color(MUTED),
                        );
                    }
                }
                view.add_space(9.);
                view.separator();
                egui::ScrollArea::vertical()
                    .id_salt("defense-scroll")
                    .max_height((vp.height() - 197.).max(135.))
                    .auto_shrink([false, true])
                    .show(view, |view| {
                        view.label(RichText::new("Wall mounts").size(17.));
                        for side in 0..4 {
                            view.horizontal(|view| {
                                view.label(
                                    RichText::new(["N", "E", "S", "W"][side])
                                        .color(MUTED)
                                        .size(11.)
                                        .monospace(),
                                );
                                let cell = ((view.available_width() - 12.) / 3.).max(37.);
                                for column in 0..3 {
                                    let slot = side * 3 + column;
                                    let mount = battle.mounts[slot];
                                    let label = mount.gun.map_or("+", short_gun);
                                    if action(
                                        view,
                                        label,
                                        battle.phase != Phase::Lost,
                                        ui.selected == Some(slot),
                                        cell,
                                        27.,
                                        12.,
                                    ) {
                                        ui.selected = Some(slot);
                                    }
                                }
                            });
                        }
                        view.add_space(8.);
                        view.separator();
                        if let Some(slot) = ui.selected {
                            mount_controls(view, battle, slot);
                        } else {
                            view.label(
                                RichText::new(
                                    "Select a mount to build or adjust its fire settings.",
                                )
                                .color(MUTED)
                                .size(14.),
                            );
                        }
                        view.add_space(8.);
                        view.separator();
                        if battle.phase == Phase::Day {
                            egui::CollapsingHeader::new("Fortifications")
                                .default_open(true)
                                .show(view, |view| day_ui::fortifications(view, battle));
                            egui::CollapsingHeader::new("Obstacle traps")
                                .default_open(false)
                                .show(view, |view| day_ui::traps(view, battle, ui));
                            egui::CollapsingHeader::new("Shelter population")
                                .default_open(false)
                                .show(view, |view| day_ui::shelter(view, battle));
                            egui::CollapsingHeader::new("Expeditions")
                                .default_open(false)
                                .show(view, |view| day_ui::expeditions(view, battle));
                        } else if battle.fence.built {
                            view.label(
                                RichText::new(format!(
                                    "Fence  {} / {}{}",
                                    battle.fence.health.ceil() as u32,
                                    Perimeter::HP as u32,
                                    if battle.fence.electric {
                                        " · electric"
                                    } else {
                                        ""
                                    }
                                ))
                                .color(MUTED)
                                .size(13.),
                            );
                        }
                        if battle.phase != Phase::Lost {
                            view.label(RichText::new("Supplies").size(17.));
                            if small(view, "+110 ammo   ·   18 scrap", battle.scrap >= 18, false) {
                                battle.resupply(false);
                            }
                            if small(view, "+40 fuel   ·   12 scrap", battle.scrap >= 12, false) {
                                battle.resupply(true);
                            }
                        }
                    });
            });
        });
    egui::Area::new(Id::new("field-controls"))
        .fade_in(false)
        .interactable(!ui.paused && battle.phase != Phase::Lost)
        .fixed_pos(Pos2::new(vp.left() + pad, vp.bottom() - 52.))
        .show(ctx, |view| {
            window_frame()
                .inner_margin(egui::Margin::symmetric(12, 6))
                .show(view, |view| {
                    view.horizontal(|view| {
                        if action(view, "Focus fort", true, false, 97., 24., 13.) {
                            ui.recenter = true;
                        }
                        if action(
                            view,
                            "Pause",
                            battle.phase != Phase::Lost,
                            false,
                            68.,
                            24.,
                            13.,
                        ) {
                            ui.paused = true;
                        }
                        if ui.trap.is_some() {
                            view.label(RichText::new(ui.trap_hint).size(13.).color(ACCENT));
                        } else if field_width > 580. {
                            view.label(
                                RichText::new(
                                    "Drag to pan   ·   Wheel to zoom   ·   Click a mount",
                                )
                                .size(13.)
                                .color(MUTED),
                            );
                        }
                    });
                });
        });
    if battle.boss_warning > 0.
        && let Some(boss) = battle
            .enemies
            .iter()
            .find(|e| e.boss && !matches!(e.state, EnemyState::Dead(_)))
    {
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            Id::new("boss alert"),
        ));
        let center = Pos2::new(vp.left() + pad + field_width * 0.5, vp.top() + 111.);
        let rect = Rect::from_center_size(center, egui::vec2(385.0_f32.min(field_width), 40.));
        painter.rect(
            rect,
            7,
            Color32::from_rgba_unmultiplied(51, 29, 23, 232),
            Stroke::new(1., Color32::from_rgb(163, 91, 61)),
            StrokeKind::Inside,
        );
        painter.text(
            center,
            Align2::CENTER_CENTER,
            format!("{} APPROACHING", boss.kind.spec().name.to_uppercase()),
            FontId::monospace(16.),
            ACCENT,
        );
    }
    if ui.paused || battle.phase == Phase::Lost {
        let lost = battle.phase == Phase::Lost;
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            Id::new("hold-dim"),
        ));
        painter.rect_filled(vp, 0, Color32::BLACK.gamma_multiply(0.67));
        egui::Area::new(Id::new("hold-overlay"))
            .order(egui::Order::Tooltip)
            .anchor(Align2::CENTER_CENTER, [0., 0.])
            .fade_in(false)
            .show(ctx, |view| {
                window_frame().show(view, |view| {
                    view.set_width(314.);
                    view.label(
                        RichText::new(if lost {
                            "The wall has fallen"
                        } else {
                            "Paused"
                        })
                        .size(30.),
                    );
                    if lost {
                        view.label(
                            RichText::new(format!(
                                "Night {} · {} infected eliminated",
                                battle.night, battle.kills
                            ))
                            .color(MUTED),
                        );
                    }
                    view.add_space(14.);
                    if small(view, if lost { "Try again" } else { "Resume" }, true, true) {
                        if lost {
                            commands
                                .insert_resource(Battle::new(battle.name.clone(), battle.practice));
                            next.set(Screen::Loading);
                        } else {
                            ui.paused = false;
                        }
                    }
                    if small(view, "Main menu", true, false) {
                        ui.page = Page::Home;
                        next.set(Screen::Menu);
                    }
                });
            });
    }
}

fn resource(ui: &mut egui::Ui, label: &str, amount: u32, color: Color32) {
    ui.vertical(|ui| {
        ui.set_min_width(51.);
        ui.label(RichText::new(label).color(MUTED).size(11.).monospace());
        ui.label(RichText::new(amount.to_string()).color(color).size(20.));
    });
}

fn short_gun(gun: Gun) -> &'static str {
    match gun {
        Gun::MachineGun => "MG",
        Gun::Cannon => "CN",
        Gun::Rotary => "ROT",
        Gun::Flamethrower => "FLM",
        Gun::Mortar => "MTR",
        Gun::Artillery => "ART",
        Gun::Missile => "MSL",
        Gun::Flak => "FLK",
    }
}

fn mount_controls(view: &mut egui::Ui, battle: &mut Battle, slot: usize) {
    let Some(mount) = battle.mounts.get(slot).copied() else {
        return;
    };
    let label = format!("{}{}", ["N", "E", "S", "W"][slot / 3], slot % 3 + 1);
    if let Some(gun) = mount.gun {
        let spec = gun.spec();
        view.label(RichText::new(format!("{label} · {}", spec.name)).size(18.));
        view.label(
            RichText::new(format!(
                "Level {} · {} {} / shot",
                mount.level,
                spec.supply + u32::from(mount.heavy),
                if gun == Gun::Flamethrower {
                    "fuel"
                } else {
                    "ammo"
                }
            ))
            .size(13.)
            .color(MUTED),
        );
        if battle.phase != Phase::Lost {
            egui::ComboBox::from_id_salt("target")
                .selected_text(format!("Target · {}", mount.target.name()))
                .width(view.available_width())
                .show_ui(view, |view| {
                    for option in Target::ALL {
                        view.selectable_value(
                            &mut battle.mounts[slot].target,
                            option,
                            option.name(),
                        );
                    }
                });
            egui::ComboBox::from_id_salt("rate")
                .selected_text(format!("Rate · {}", mount.rate.name()))
                .width(view.available_width())
                .show_ui(view, |view| {
                    for option in Rate::ALL {
                        view.selectable_value(&mut battle.mounts[slot].rate, option, option.name());
                    }
                });
            if gun == Gun::Mortar || gun == Gun::Artillery || gun == Gun::Flamethrower {
                let label = if gun == Gun::Flamethrower {
                    "High fuel flow"
                } else {
                    "Heavy shells"
                };
                view.checkbox(&mut battle.mounts[slot].heavy, label);
            }
            if battle.phase == Phase::Day
                && mount.level < 4
                && small(
                    view,
                    &format!("Upgrade   ·   {} scrap", 25 * u32::from(mount.level)),
                    battle.scrap >= 25 * u32::from(mount.level),
                    false,
                )
            {
                battle.upgrade_gun(slot);
            }
        }
    } else {
        view.label(RichText::new(format!("{label} · Empty mount")).size(18.));
        if battle.phase != Phase::Day {
            view.label(RichText::new("You can install weapons at dawn.").color(MUTED));
        } else {
            for gun in Gun::ALL {
                let spec = gun.spec();
                let start = view.cursor().min;
                if small(
                    view,
                    &format!("{}   ·   {} scrap", spec.name, spec.build),
                    battle.scrap >= spec.build,
                    false,
                ) {
                    battle.install(slot, gun);
                    break;
                }
                if view.rect_contains_pointer(Rect::from_min_size(
                    start,
                    egui::vec2(view.available_width(), 34.),
                )) {
                    egui::Tooltip::always_open(
                        view.ctx().clone(),
                        view.layer_id(),
                        Id::new(("gun-role", gun as usize)),
                        egui::PopupAnchor::Pointer,
                    )
                    .show(|view| {
                        view.label(spec.role);
                    });
                }
            }
        }
    }
}

use std::collections::VecDeque;

use bevy::{app::AppExit, asset::LoadState, prelude::*};
use bevy_egui::{
    EguiContexts, EguiTextureHandle,
    egui::{self, Align2, Color32, CornerRadius, FontId, Id, Pos2, Rect, Stroke, StrokeKind},
};
use bevy_kira_audio::Audio;

use crate::{
    Screen,
    assets::{Art, Covers, LOADING_COVERS},
    audio::EffectsPlayback,
    battle::{Battle, Gun, Phase, Research, TrapKind, WallEquipment},
    controls, day_ui,
    expeditions::Route,
    fort::{ExpeditionLaunch, FortTarget},
    hud,
    menu::{Menu, TITLE},
    save_ui::SaveBrowser,
    scene::Drag,
};

pub(crate) const INK: Color32 = Color32::from_rgb(225, 228, 219);
pub(crate) const MUTED: Color32 = Color32::from_rgb(161, 172, 164);
pub(crate) const ACCENT: Color32 = Color32::from_rgb(206, 166, 105);
pub(crate) const BORDER: Color32 = Color32::from_rgba_premultiplied(87, 94, 89, 165);
pub(crate) const PANEL: Color32 = Color32::from_rgba_premultiplied(22, 27, 24, 247);
pub(crate) const DEFEAT_READY: f32 = 0.56;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Placement {
    Trap(TrapKind),
    Wall(WallEquipment),
}

#[derive(Clone, Copy)]
pub(crate) enum DefeatView {
    Results { elapsed: f32 },
    Spectating,
}

#[derive(Resource)]
pub struct Interface {
    pub(crate) menu: Menu,
    pub selected: Option<FortTarget>,
    pub hovered: Option<FortTarget>,
    pub hovered_enemy: Option<u64>,
    pub departures: VecDeque<ExpeditionLaunch>,
    pub expedition_textures: [Option<egui::TextureId>; Route::ALL.len()],
    pub map_center: Vec2,
    pub map_scale: f32,
    pub paused: bool,
    pub(crate) guard_control: bool,
    pub(crate) defeat: Option<DefeatView>,
    pub game_menu_open: bool,
    pub save_browser: Option<SaveBrowser>,
    pub placement: Option<Placement>,
    pub placement_preview: Option<Vec2>,
    pub placement_hint: &'static str,
    pub loading_time: f32,
    shown_progress: f32,
    pub error: Option<String>,
    pub reveal: f32,
    menu_texture: Option<egui::TextureId>,
    menu_wordmark_texture: Option<egui::TextureId>,
    loading_cover: Option<LoadingCover>,
    pub gun_textures: [Option<egui::TextureHandle>; Gun::ALL.len()],
    pub research_textures: [Option<egui::TextureId>; Research::ALL.len()],
    pub enemy_portrait_texture: Option<egui::TextureId>,
}

struct LoadingCover {
    index: usize,
    image: Handle<Image>,
    texture: Option<egui::TextureId>,
}

impl Default for Interface {
    fn default() -> Self {
        Self {
            menu: Menu::default(),
            selected: None,
            hovered: None,
            hovered_enemy: None,
            departures: VecDeque::new(),
            expedition_textures: [None; Route::ALL.len()],
            map_center: Vec2::ZERO,
            map_scale: 1.,
            paused: false,
            guard_control: false,
            defeat: None,
            game_menu_open: false,
            save_browser: None,
            placement: None,
            placement_preview: None,
            placement_hint: "",
            loading_time: 0.,
            shown_progress: 0.,
            error: None,
            reveal: 0.,
            menu_texture: None,
            menu_wordmark_texture: None,
            loading_cover: None,
            gun_textures: std::array::from_fn(|_| None),
            research_textures: [None; Research::ALL.len()],
            enemy_portrait_texture: None,
        }
    }
}

impl Interface {
    pub fn start_placement(&mut self, placement: Placement) {
        self.placement = Some(placement);
        self.placement_hint = match placement {
            Placement::Trap(_) => "Click clear ground beyond the walls to place. Esc cancels.",
            Placement::Wall(_) => "Click a marked wall slot to build. Esc cancels.",
        };
        self.selected = None;
    }

    pub fn gameplay_blocked(&self) -> bool {
        self.game_menu_open || self.save_browser.is_some() || self.menu.settings_open
    }

    pub fn game_paused(&self) -> bool {
        self.paused || self.gameplay_blocked()
    }

    pub(crate) fn spectating(&self) -> bool {
        matches!(self.defeat, Some(DefeatView::Spectating))
    }

    pub fn escape(&mut self, phase: Phase) {
        if self.menu.settings_open {
            self.menu.settings_open = false;
            return;
        }
        if self.save_browser.take().is_some() {
            return;
        }
        if self.spectating() {
            self.defeat = Some(DefeatView::Results {
                elapsed: DEFEAT_READY,
            });
        } else if self.game_menu_open {
            self.game_menu_open = false;
        } else if phase != Phase::Lost
            && self.placement.take().is_none()
            && self.selected.take().is_none()
        {
            self.game_menu_open = true;
        }
    }

    pub fn begin_night(&mut self, battle: &mut Battle) {
        if !self.game_paused() && battle.phase == Phase::Day {
            battle.start_night();
            self.selected = None;
            self.hovered = None;
            self.placement = None;
            self.placement_preview = None;
        }
    }
}

pub fn load_field(
    mut commands: Commands,
    server: Res<AssetServer>,
    mut ui: ResMut<Interface>,
    mut contexts: EguiContexts,
) {
    commands.insert_resource(Art::load(&server));
    let index = if let Some(previous) = ui.loading_cover.take() {
        contexts.remove_image(previous.image.id());
        let index = fastrand::usize(..LOADING_COVERS.len() - 1);
        index + usize::from(index >= previous.index)
    } else {
        fastrand::usize(..LOADING_COVERS.len())
    };
    ui.loading_cover = Some(LoadingCover {
        index,
        image: server.load(LOADING_COVERS[index]),
        texture: None,
    });
    ui.loading_time = 0.;
    ui.shown_progress = 0.;
    ui.error = None;
    ui.reveal = 0.;
    ui.paused = false;
    ui.guard_control = false;
    ui.defeat = None;
    ui.game_menu_open = false;
    ui.menu.settings_open = false;
    ui.selected = None;
    ui.hovered = None;
    ui.hovered_enemy = None;
    ui.departures.clear();
    ui.save_browser = None;
    ui.placement = None;
    ui.placement_preview = None;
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
    let cover_pending = ui.loading_cover.as_ref().is_some_and(|cover| {
        !matches!(
            server.get_load_state(cover.image.id()),
            Some(LoadState::Loaded | LoadState::Failed(_))
        )
    });
    if ui.error.is_none() && ui.shown_progress >= 0.999 && ui.loading_time >= 1.5 && !cover_pending
    {
        ui.reveal = 1.;
        next.set(Screen::Playing);
    }
}

pub fn advance_presentation(
    time: Res<Time>,
    battle: Res<Battle>,
    art: Res<Art>,
    audio: Res<Audio>,
    mut effects: ResMut<EffectsPlayback>,
    mut drag: ResMut<Drag>,
    mut ui: ResMut<Interface>,
) {
    let dt = time.delta_secs();
    ui.reveal = (ui.reveal - dt * 1.42).max(0.);
    if let Some(departure) = ui.departures.front()
        && departure.elapsed == 0.
    {
        effects.expedition(&ui.menu.audio, &art, &audio, departure.jeep);
    }
    if let Some(departure) = ui.departures.front_mut() {
        departure.elapsed += dt;
        if departure.elapsed >= ExpeditionLaunch::DURATION {
            ui.departures.pop_front();
        }
    }
    if battle.phase != Phase::Lost {
        return;
    }
    match &mut ui.defeat {
        None => {
            ui.defeat = Some(DefeatView::Results { elapsed: 0. });
            ui.guard_control = false;
            ui.selected = None;
            ui.hovered = None;
            ui.hovered_enemy = None;
            ui.placement = None;
            ui.placement_preview = None;
            ui.game_menu_open = false;
            ui.save_browser = None;
            *drag = Drag::default();
            effects.defeat(&ui.menu.audio, &art, &audio);
        }
        Some(DefeatView::Results { elapsed }) => {
            *elapsed = (*elapsed + dt).min(DEFEAT_READY);
        }
        Some(DefeatView::Spectating) => {}
    }
}

pub fn paint(
    mut commands: Commands,
    mut contexts: EguiContexts,
    covers: Res<Covers>,
    images: Res<Assets<Image>>,
    screen: Res<State<Screen>>,
    mut ui: ResMut<Interface>,
    drag: Res<Drag>,
    mut next: ResMut<NextState<Screen>>,
    battle: Option<ResMut<Battle>>,
    art: Option<Res<Art>>,
    mut exit: MessageWriter<AppExit>,
    audio: Res<Audio>,
    mut effects: ResMut<EffectsPlayback>,
) {
    let Interface {
        menu_texture,
        menu_wordmark_texture,
        ..
    } = &mut *ui;
    for (texture, handle) in [
        (menu_texture, &covers.menu),
        (menu_wordmark_texture, &covers.menu_wordmark),
    ] {
        if texture.is_none() && images.get(handle).is_some() {
            *texture = Some(contexts.add_image(EguiTextureHandle::Strong(handle.clone())));
        }
    }
    let art = art.as_deref().filter(|_| *screen.get() == Screen::Playing);
    if let Some(art) = art {
        for (texture, handle) in ui
            .expedition_textures
            .iter_mut()
            .zip(&art.expedition_covers)
        {
            if texture.is_none() && images.get(handle).is_some() {
                *texture = Some(contexts.add_image(EguiTextureHandle::Strong(handle.clone())));
            }
        }
    }
    if let Some(art) = art {
        for (texture, handle) in ui
            .research_textures
            .iter_mut()
            .zip(&art.research_illustrations)
        {
            if texture.is_none() && images.get(handle).is_some() {
                *texture = Some(contexts.add_image(EguiTextureHandle::Strong(handle.clone())));
            }
        }
    }
    if let Some(art) = art
        && ui.enemy_portrait_texture.is_none()
        && images.get(&art.enemy_portraits).is_some()
    {
        ui.enemy_portrait_texture =
            Some(contexts.add_image(EguiTextureHandle::Strong(art.enemy_portraits.clone())));
    }
    let menu = ui
        .menu_texture
        .zip(images.get(&covers.menu).map(Image::size_f32));
    let loading = ui.loading_cover.as_mut().and_then(|cover| {
        let image = images.get(&cover.image)?;
        let texture = cover.texture.get_or_insert_with(|| {
            contexts.add_image(EguiTextureHandle::Strong(cover.image.clone()))
        });
        Some((*texture, image.size_f32()))
    });
    let Ok(ctx) = contexts.ctx_mut() else {
        return;
    };
    if let Some(art) = art {
        for (index, (texture, handle)) in ui.gun_textures.iter_mut().zip(&art.gun_icons).enumerate()
        {
            if texture.is_none()
                && let Some(source) = images.get(handle)
                && let Some(pixels) = source.data.as_deref()
            {
                let size = [source.width() as usize, source.height() as usize];
                if pixels.len() == size[0] * size[1] * 4 {
                    // The PNG data has straight alpha. Egui manages conversion for its own textures.
                    *texture = Some(ctx.load_texture(
                        format!("gun-icon-{index}"),
                        egui::ColorImage::from_rgba_unmultiplied(size, pixels),
                        egui::TextureOptions::LINEAR,
                    ));
                }
            }
        }
    }
    theme(ctx);
    let vp = ctx.content_rect();
    if *screen.get() != Screen::Playing
        && ui.menu.settings_open
        && ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
    {
        ui.menu.settings_open = false;
        effects.menu_click(&ui.menu.audio, &covers, &audio);
    }
    match screen.get() {
        Screen::Menu => {
            let painter = ctx.layer_painter(egui::LayerId::background());
            painter.rect_filled(vp, 0, Color32::from_rgb(15, 20, 17));
            cover(&painter, vp, menu, 1.);
            shade(&painter, vp, 0.31, 0.60);
            let wordmark = ui
                .menu_wordmark_texture
                .zip(images.get(&covers.menu_wordmark).map(|image| {
                    let size = image.size_f32();
                    egui::vec2(size.x, size.y)
                }));
            if ui
                .menu
                .draw(ctx, vp, wordmark, &mut next, &mut commands, &mut exit)
            {
                effects.menu_click(&ui.menu.audio, &covers, &audio);
            }
        }
        Screen::Loading => {
            draw_loading(ctx, vp, menu, loading, &ui, 1.);
            if ui.error.is_some() {
                egui::Area::new(Id::new("load-back"))
                    .order(egui::Order::Foreground)
                    .anchor(Align2::CENTER_BOTTOM, [0., -19.])
                    .show(ctx, |view| {
                        if action(view, "Back", true, false, 130., 34., 16.) {
                            ui.menu.go_home();
                            next.set(Screen::Menu);
                        }
                    });
            }
        }
        Screen::Playing => {
            if let Some(mut battle) = battle {
                if ui.reveal < 0.52 {
                    if hud::draw(ctx, vp, &mut battle, &mut ui, &mut next, &mut commands) {
                        effects.menu_click(&ui.menu.audio, &covers, &audio);
                    }
                    if ui.placement.is_some() && !ui.game_paused() {
                        day_ui::placement_hint(ctx, ui.placement_hint);
                    }
                }
                if ui.reveal > 0. {
                    draw_loading(ctx, vp, menu, loading, &ui, smooth(ui.reveal));
                }
                if ui.hovered.is_some() && !ui.gameplay_blocked() && !ui.spectating() {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
            }
        }
    }
    if controls::draw(ctx, &mut ui.menu) {
        effects.menu_click(&ui.menu.audio, &covers, &audio);
    }
    if *screen.get() == Screen::Playing && drag.panning && !ui.gameplay_blocked() {
        ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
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

pub(crate) fn window_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1., BORDER))
        .corner_radius(8)
        .inner_margin(egui::Margin::same(18))
}

pub(crate) fn action(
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

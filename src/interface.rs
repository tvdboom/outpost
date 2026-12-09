use std::{collections::VecDeque, time::Duration};

#[cfg(not(target_arch = "wasm32"))]
use bevy::app::AppExit;
use bevy::{asset::LoadState, ecs::system::NonSendMarker, prelude::*, window::PrimaryWindow};
use bevy_egui::{
    EguiContexts, EguiTextureHandle,
    egui::{self, Align2, Color32, CornerRadius, FontId, Id, Pos2, Rect, Stroke, StrokeKind},
};
use bevy_kira_audio::Audio;

use crate::{
    Screen,
    assets::{
        Art, BROOD_PORTRAIT_COLUMNS, Covers, EngineeringArt, LOADING_COVERS, brood_portraits,
    },
    audio::EffectsPlayback,
    battle::{Battle, Gun, Kind, Phase, Research, Resupply, TrapKind, WallTile},
    controls, day_ui,
    expeditions::{ExpeditionMovement, ExpeditionReturn, Route},
    file_picker::FilePicker,
    fort::{ExpeditionAnimation, FortTarget},
    hive::Evolution,
    hud,
    menu::{MainMenuAction, Menu, paint_wordmark},
    save,
    scene::{Drag, expedition},
};

pub(crate) const INK: Color32 = Color32::from_rgb(225, 228, 219);
pub(crate) const MUTED: Color32 = Color32::from_rgb(161, 172, 164);
pub(crate) const ACCENT: Color32 = Color32::from_rgb(206, 166, 105);
pub(crate) const BORDER: Color32 = Color32::from_rgba_premultiplied(87, 94, 89, 165);
pub(crate) const PANEL: Color32 = Color32::from_rgba_premultiplied(22, 27, 24, 247);
pub(crate) const DEFEAT_READY: f32 = 0.56;
pub(crate) const PHASE_TRANSITION: Duration = Duration::from_millis(2800);
const EXPEDITION_TOAST_DURATION: Duration = Duration::from_secs(10);
const MIN_SPEED_STEP: i8 = -2;
const MAX_SPEED_STEP: i8 = 3;
pub(crate) const SPEED_LEVELS: usize = (MAX_SPEED_STEP - MIN_SPEED_STEP + 1) as usize;

pub(crate) fn brood_portrait_uv(index: usize) -> Rect {
    const COLUMNS: usize = BROOD_PORTRAIT_COLUMNS;
    const ROWS: usize = Kind::HIVE.len().div_ceil(COLUMNS);
    let cell = egui::vec2(1. / COLUMNS as f32, 1. / ROWS as f32);
    Rect::from_min_size(
        Pos2::new(
            (index % COLUMNS) as f32 * cell.x,
            (index / COLUMNS) as f32 * cell.y,
        ),
        cell,
    )
}

#[derive(Clone, Copy)]
pub(crate) enum DefeatView {
    Results { elapsed: f32 },
    Spectating,
}

pub(crate) struct ExpeditionToast {
    pub(crate) result: ExpeditionReturn,
    pub(crate) expires_at: Duration,
}

#[derive(Resource)]
pub struct Interface {
    pub(crate) menu: Menu,
    pub(crate) front: crate::hive_ui::Front,
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) lobby: crate::lan::Lobby,
    pub(crate) side_art: [Option<(egui::TextureId, Vec2)>; 2],
    pub(crate) chamber_art: Option<(egui::TextureId, Vec2)>,
    pub(crate) brood_texture: Option<egui::TextureId>,
    pub(crate) hive_chamber: Option<crate::hive_ui::Chamber>,
    pub(crate) hive_approach: crate::hive::Approach,
    pub selected: Option<FortTarget>,
    pub hovered: Option<FortTarget>,
    pub(crate) mount_popover: Option<(usize, Rect)>,
    pub(crate) wall_equipment_popover: Option<(FortTarget, Rect)>,
    pub(crate) searchlight_popover: Option<(WallTile, Rect)>,
    pub(crate) antenna_popover: Option<Rect>,
    pub(crate) repair_popover: Option<(crate::fort::RepairTarget, Rect)>,
    pub hovered_enemy: Option<u64>,
    pub(crate) enemy_overview_open: bool,
    pub(crate) touch_input: bool,
    pub(crate) tapped_mount: Option<usize>,
    pub(crate) tapped_enemy: Option<u64>,
    pub(crate) recenter_map: bool,
    pub(crate) battle_controls_open: bool,
    pub(crate) resupply_times: [Option<f64>; Resupply::ALL.len()],
    pub(crate) expedition_animations: VecDeque<ExpeditionAnimation>,
    expedition_arrivals: Vec<ExpeditionReturn>,
    pub(crate) expedition_toasts: Vec<ExpeditionToast>,
    pub expedition_textures: [Option<egui::TextureId>; Route::ALL.len()],
    pub map_center: Vec2,
    pub map_scale: f32,
    pub paused: bool,
    speed_step: i8,
    pub shelter_role_texture: Option<egui::TextureId>,
    pub(crate) defeat: Option<DefeatView>,
    pub game_menu_open: bool,
    pub(crate) files: FilePicker,
    pub(crate) save_requested: bool,
    new_campaign: bool,
    pub placement: Option<TrapKind>,
    pub placement_preview: Option<Vec2>,
    pub placement_hint: &'static str,
    pub loading_time: f32,
    shown_progress: f32,
    pub error: Option<String>,
    pub reveal: f32,
    daylight: Daylight,
    menu_texture: Option<egui::TextureId>,
    menu_wordmark_texture: Option<egui::TextureId>,
    loading_cover: Option<LoadingCover>,
    pub gun_textures: [Option<egui::TextureHandle>; Gun::ALL.len()],
    pub engineering_textures: [Option<egui::load::SizedTexture>; EngineeringArt::COUNT],
    pub research_textures: [Option<egui::load::SizedTexture>; Research::ALL.len()],
    pub(crate) evolution_textures: [Option<egui::load::SizedTexture>; Evolution::ALL.len()],
    pub enemy_portrait_texture: Option<egui::TextureId>,
}

struct LoadingCover {
    index: usize,
    image: Handle<Image>,
    texture: Option<egui::TextureId>,
}

#[derive(Default)]
struct Daylight {
    phase: Option<Phase>,
    from: f32,
    elapsed: f32,
}

impl Daylight {
    fn advance(&mut self, battle: &mut Battle, delta: f32) {
        let phase = battle.phase;
        let previous = self.phase.replace(phase);
        let target = match phase {
            Phase::Day => 1.,
            Phase::Night => 0.,
            Phase::Lost => return,
        };
        let duration = PHASE_TRANSITION.as_secs_f32();
        match previous {
            None => {
                self.from = target;
                self.elapsed = duration;
            }
            Some(previous) if previous != phase => {
                self.from = battle.light;
                self.elapsed = 0.;
            }
            _ => {}
        }
        self.elapsed = if phase == Phase::Night && !battle.lan {
            battle.time as f32
        } else {
            self.elapsed + delta
        }
        .min(duration);
        battle.light = self.from + (target - self.from) * smooth(self.elapsed / duration);
    }
}

impl Default for Interface {
    fn default() -> Self {
        Self {
            menu: Menu::default(),
            front: Default::default(),
            #[cfg(not(target_arch = "wasm32"))]
            lobby: Default::default(),
            side_art: [None; 2],
            chamber_art: None,
            brood_texture: None,
            hive_chamber: None,
            hive_approach: crate::hive::Approach::North,
            selected: None,
            hovered: None,
            mount_popover: None,
            wall_equipment_popover: None,
            searchlight_popover: None,
            antenna_popover: None,
            repair_popover: None,
            hovered_enemy: None,
            enemy_overview_open: false,
            touch_input: crate::mobile::touch_device(),
            tapped_mount: None,
            tapped_enemy: None,
            recenter_map: false,
            battle_controls_open: false,
            resupply_times: [None; Resupply::ALL.len()],
            expedition_animations: VecDeque::new(),
            expedition_arrivals: Vec::new(),
            expedition_toasts: Vec::new(),
            expedition_textures: [None; Route::ALL.len()],
            map_center: Vec2::ZERO,
            map_scale: 1.,
            paused: false,
            speed_step: 0,
            shelter_role_texture: None,
            defeat: None,
            game_menu_open: false,
            files: FilePicker::default(),
            save_requested: false,
            new_campaign: false,
            placement: None,
            placement_preview: None,
            placement_hint: "",
            loading_time: 0.,
            shown_progress: 0.,
            error: None,
            reveal: 0.,
            daylight: Daylight::default(),
            menu_texture: None,
            menu_wordmark_texture: None,
            loading_cover: None,
            gun_textures: std::array::from_fn(|_| None),
            engineering_textures: [None; EngineeringArt::COUNT],
            research_textures: [None; Research::ALL.len()],
            evolution_textures: [None; Evolution::ALL.len()],
            enemy_portrait_texture: None,
        }
    }
}

impl Interface {
    fn start_siege(
        &mut self,
        side: crate::hive::Side,
        commands: &mut Commands,
        next: &mut NextState<Screen>,
    ) {
        self.front = Default::default();
        self.hive_chamber = None;
        self.new_campaign = true;
        commands.insert_resource(Battle::siege(side));
        next.set(Screen::Loading);
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn start_lan(
        &mut self,
        side: crate::hive::Side,
        guest: bool,
        commands: &mut Commands,
        next: &mut NextState<Screen>,
    ) {
        self.front = Default::default();
        self.hive_chamber = None;
        self.new_campaign = false;
        let mut battle = Battle::siege(side);
        battle.lan = true;
        battle.lan_guest = guest;
        commands.insert_resource(battle);
        next.set(Screen::Loading);
    }

    pub(crate) fn leave_match(&mut self, next: &mut NextState<Screen>) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.lobby = Default::default();
        }
        self.front = Default::default();
        self.game_menu_open = false;
        next.set(Screen::Menu);
    }

    pub(crate) fn faction_game_menu(
        &mut self,
        ctx: &egui::Context,
        vp: Rect,
        battle: &Battle,
        next: &mut NextState<Screen>,
    ) -> bool {
        use crate::menu::{self, GameMenuAction};
        let phase = if battle.lan {
            Phase::Night
        } else {
            battle.phase
        };
        if self.menu.settings_open || !self.game_menu_open {
            return false;
        }
        let Some(action) = menu::draw_game_menu(ctx, vp, self.touch_input, phase) else {
            return false;
        };
        match action {
            GameMenuAction::Resume => self.game_menu_open = false,
            GameMenuAction::Save => {
                self.game_menu_open = false;
                self.save_requested = true;
            }
            GameMenuAction::Settings => self.menu.settings_open = true,
            GameMenuAction::MainMenu => self.leave_match(next),
        }
        true
    }

    pub(crate) fn start_campaign(
        &mut self,
        practice: bool,
        commands: &mut Commands,
        next: &mut NextState<Screen>,
    ) {
        self.new_campaign = true;
        commands.insert_resource(Battle::new(practice));
        next.set(Screen::Loading);
    }

    fn resume_campaign(
        &mut self,
        mut battle: Battle,
        commands: &mut Commands,
        next: &mut NextState<Screen>,
    ) {
        self.new_campaign = false;
        self.hive_chamber = None;
        battle.enable_siege(battle.local_side);
        commands.insert_resource(battle);
        next.set(Screen::Loading);
    }

    fn autosave_at_dawn(&mut self, battle: &Battle) {
        let new_campaign = std::mem::take(&mut self.new_campaign);
        if battle.lan
            || !self.menu.autosave
            || battle.phase != Phase::Day
            || !(new_campaign || self.daylight.phase == Some(Phase::Night))
        {
            return;
        }
        match save::write_autosave(battle) {
            Ok(()) => {
                #[cfg(target_arch = "wasm32")]
                {
                    self.menu.has_autosave = true;
                }
            }
            Err(error) => self.files.report("Could not autosave", error),
        }
    }

    pub(crate) fn presented_phase(&self) -> Option<Phase> {
        self.daylight.phase
    }

    fn queue_expeditions(&mut self, battle: &mut Battle) {
        self.expedition_animations.extend(
            battle
                .expeditions
                .returns
                .drain(..)
                .map(ExpeditionMovement::Return)
                .chain(battle.expeditions.movements.drain(..))
                .map(ExpeditionAnimation::new),
        );
    }

    fn advance_expeditions(&mut self, dt: f32) -> Option<bool> {
        let animation = self.expedition_animations.front_mut()?;
        let sound_start = if animation.movement.returning() {
            0.
        } else {
            animation.boarding_duration()
        };
        let travel_sound = (animation.elapsed <= sound_start
            && animation.elapsed + dt > sound_start)
            .then(|| animation.movement.uses_jeep());
        animation.elapsed += dt;
        if expedition::finished(animation)
            && let Some(animation) = self.expedition_animations.pop_front()
            && let ExpeditionMovement::Return(result) = animation.movement
        {
            self.expedition_arrivals.push(result);
        }
        travel_sound
    }

    fn update_expedition_toasts(&mut self, now: Duration) -> bool {
        self.expedition_toasts
            .retain(|toast| now < toast.expires_at);
        if self.gameplay_blocked() || self.reveal >= 0.52 || self.expedition_arrivals.is_empty() {
            return false;
        }
        let expires_at = now + EXPEDITION_TOAST_DURATION;
        self.expedition_toasts.extend(
            self.expedition_arrivals
                .drain(..)
                .map(|result| ExpeditionToast { result, expires_at }),
        );
        true
    }

    pub(crate) fn show_parked_jeep(&self, battle: &Battle) -> bool {
        battle.jeep_parked()
            && !battle.expeditions.returns.iter().any(|result| result.jeep)
            && !self
                .expedition_animations
                .iter()
                .map(|animation| animation.movement)
                .chain(battle.expeditions.movements.iter().copied())
                .any(|movement| movement.uses_jeep())
    }

    pub fn start_placement(&mut self, trap: TrapKind) {
        self.placement = Some(trap);
        self.placement_hint = if self.touch_input {
            "Tap clear ground beyond the walls to place."
        } else {
            "Click visible, clear ground beyond the walls to place. Esc cancels."
        };
        self.selected = None;
        self.clear_touch_inspection();
        self.mount_popover = None;
    }

    pub(crate) fn clear_touch_inspection(&mut self) {
        self.tapped_mount = None;
        self.tapped_enemy = None;
        if matches!(
            self.selected,
            Some(FortTarget::Searchlight(_) | FortTarget::WallBuild(_) | FortTarget::Watchtower(_))
        ) {
            self.selected = None;
        }
    }

    pub fn gameplay_blocked(&self) -> bool {
        self.game_menu_open || self.files.is_open() || self.menu.settings_open
    }

    pub fn game_paused(&self, phase: Phase) -> bool {
        self.paused
            || self.gameplay_blocked()
            || (phase == Phase::Night && self.enemy_overview_open)
    }

    pub(crate) fn change_speed(&mut self, step: i8) {
        let speed_step = (self.speed_step + step).clamp(MIN_SPEED_STEP, MAX_SPEED_STEP);
        if speed_step != self.speed_step {
            self.speed_step = speed_step;
            self.paused = false;
        }
    }

    pub(crate) fn speed_multiplier(&self) -> f64 {
        2_f64.powi(self.speed_step.into())
    }

    pub(crate) fn active_speed_levels(&self) -> usize {
        if self.game_paused(Phase::Night) {
            0
        } else {
            (self.speed_step - MIN_SPEED_STEP + 1) as usize
        }
    }

    pub(crate) fn spectating(&self) -> bool {
        matches!(self.defeat, Some(DefeatView::Spectating))
    }

    pub fn escape(&mut self, phase: Phase) {
        if self.menu.settings_open {
            self.menu.settings_open = false;
            return;
        }
        if self.files.is_open() {
            return;
        }
        if self.spectating() {
            self.defeat = Some(DefeatView::Results {
                elapsed: DEFEAT_READY,
            });
        } else if self.game_menu_open {
            self.game_menu_open = false;
        } else if phase != Phase::Lost
            && !std::mem::take(&mut self.enemy_overview_open)
            && self.placement.take().is_none()
            && self.hive_chamber.take().is_none()
            && self.selected.take().is_none()
            && self.tapped_mount.take().is_none()
            && self.tapped_enemy.take().is_none()
        {
            self.game_menu_open = true;
        }
    }

    pub fn begin_night(&mut self, battle: &mut Battle) {
        if battle.phase == Phase::Day && !self.game_paused(battle.phase) {
            if battle.lan {
                let ready = battle.hive.as_ref().unwrap().ready[battle.local_side.index()];
                battle.issue(crate::battle::orders::PlayerOrder::Ready(!ready));
                return;
            }
            // Finish arrivals before closing the gates for combat.
            self.expedition_animations.retain(|animation| {
                if let ExpeditionMovement::Return(result) = animation.movement {
                    self.expedition_arrivals.push(result);
                    return false;
                }
                true
            });
            self.expedition_arrivals
                .append(&mut battle.expeditions.returns);
            battle.start_night();
            self.selected = None;
            self.hovered = None;
            self.mount_popover = None;
            self.wall_equipment_popover = None;
            self.antenna_popover = None;
            self.repair_popover = None;
            self.searchlight_popover = None;
            self.clear_touch_inspection();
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
    battle: Res<Battle>,
) {
    commands.insert_resource(Art::load(&server, battle.hive.is_none()));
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
    ui.daylight = Daylight::default();
    ui.paused = false;
    ui.speed_step = 0;
    ui.defeat = None;
    ui.game_menu_open = false;
    ui.menu.settings_open = false;
    ui.selected = None;
    ui.hovered = None;
    ui.mount_popover = None;
    ui.wall_equipment_popover = None;
    ui.antenna_popover = None;
    ui.repair_popover = None;
    ui.searchlight_popover = None;
    ui.hovered_enemy = None;
    ui.enemy_overview_open = false;
    ui.clear_touch_inspection();
    ui.recenter_map = false;
    ui.battle_controls_open = false;
    ui.resupply_times.fill(None);
    ui.expedition_animations.clear();
    ui.expedition_arrivals.clear();
    ui.expedition_toasts.clear();
    ui.files = FilePicker::default();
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
    real_time: Res<Time<Real>>,
    mut battle: ResMut<Battle>,
    art: Res<Art>,
    audio: Res<Audio>,
    mut effects: ResMut<EffectsPlayback>,
    mut drag: ResMut<Drag>,
    mut ui: ResMut<Interface>,
) {
    let dt = time.delta_secs();
    ui.reveal = (ui.reveal - dt * 1.42).max(0.);
    ui.autosave_at_dawn(&battle);
    let phase = battle.phase;
    if ui.daylight.phase == Some(Phase::Day) && phase == Phase::Night {
        ui.hive_chamber = None;
    }
    ui.daylight.advance(&mut battle, dt);
    ui.queue_expeditions(&mut battle);
    if let Some(jeep) = ui.advance_expeditions(dt) {
        effects.expedition(&ui.menu.audio, &art, &audio, jeep);
    }
    if battle.phase != Phase::Lost && ui.update_expedition_toasts(real_time.elapsed()) {
        effects.expedition_return(&ui.menu.audio, &art, &audio);
    }
    if battle.phase != Phase::Lost {
        return;
    }
    match &mut ui.defeat {
        None => {
            ui.defeat = Some(DefeatView::Results { elapsed: 0. });
            ui.selected = None;
            ui.hovered = None;
            ui.mount_popover = None;
            ui.wall_equipment_popover = None;
            ui.searchlight_popover = None;
            ui.hovered_enemy = None;
            ui.enemy_overview_open = false;
            ui.clear_touch_inspection();
            ui.battle_controls_open = false;
            ui.placement = None;
            ui.placement_preview = None;
            ui.game_menu_open = false;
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
    mut images: ResMut<Assets<Image>>,
    screen: Res<State<Screen>>,
    mut ui: ResMut<Interface>,
    drag: Res<Drag>,
    mut next: ResMut<NextState<Screen>>,
    battle: Option<ResMut<Battle>>,
    art: Option<Res<Art>>,
    #[cfg(not(target_arch = "wasm32"))] mut exit: MessageWriter<AppExit>,
    audio: Res<Audio>,
    mut effects: ResMut<EffectsPlayback>,
    window: Single<Entity, With<PrimaryWindow>>,
    _main_thread: NonSendMarker,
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
    let Interface {
        side_art,
        chamber_art,
        ..
    } = &mut *ui;
    for (texture, handle) in side_art
        .iter_mut()
        .zip(&covers.sides)
        .chain(std::iter::once((chamber_art, &covers.chambers)))
    {
        if texture.is_none()
            && let Some(image) = images.get(handle)
        {
            *texture = Some((
                contexts.add_image(EguiTextureHandle::Strong(handle.clone())),
                image.size_f32(),
            ));
        }
    }
    let art = art.as_deref().filter(|_| *screen.get() == Screen::Playing);
    if let Some(art) = art {
        if ui.brood_texture.is_none()
            && let Some(portraits) = images.get(&art.brood).and_then(brood_portraits)
        {
            ui.brood_texture =
                Some(contexts.add_image(EguiTextureHandle::Strong(images.add(portraits))));
        }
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
            if texture.is_none()
                && let Some(handle) = handle
                && let Some(image) = images.get(handle)
            {
                let id = contexts.add_image(EguiTextureHandle::Strong(handle.clone()));
                *texture = Some(egui::load::SizedTexture::new(
                    id,
                    [image.width() as f32, image.height() as f32],
                ));
            }
        }
    }
    if let Some(illustrations) = art.and_then(|art| art.evolution_illustrations.as_ref()) {
        for (texture, handle) in ui.evolution_textures.iter_mut().zip(illustrations) {
            if texture.is_none()
                && let Some(image) = images.get(handle)
            {
                let id = contexts.add_image(EguiTextureHandle::Strong(handle.clone()));
                *texture = Some(egui::load::SizedTexture::new(id, image.size_f32().to_array()));
            }
        }
    }
    if let Some(art) = art {
        for (texture, icon) in ui.engineering_textures.iter_mut().zip(EngineeringArt::ALL) {
            let handle = icon.image(art);
            if texture.is_none()
                && let Some(image) = images.get(handle)
            {
                let id = contexts.add_image(EguiTextureHandle::Strong(handle.clone()));
                *texture = Some(egui::load::SizedTexture::new(
                    id,
                    [image.width() as f32, image.height() as f32],
                ));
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
    if let Some(art) = art
        && ui.shelter_role_texture.is_none()
        && images.get(&art.shelter_roles).is_some()
    {
        ui.shelter_role_texture =
            Some(contexts.add_image(EguiTextureHandle::Strong(art.shelter_roles.clone())));
    }
    let menu = ui
        .menu_texture
        .zip(images.get(&covers.menu).map(Image::size_f32));
    let wordmark = ui
        .menu_wordmark_texture
        .zip(images.get(&covers.menu_wordmark).map(|image| {
            let size = image.size_f32();
            egui::vec2(size.x, size.y)
        }));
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
        for (index, (texture, handle)) in ui.gun_textures.iter_mut().zip(&art.guns).enumerate() {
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
    #[cfg(target_arch = "wasm32")]
    if let Some(battle) = ui.files.poll() {
        ui.resume_campaign(battle, &mut commands, &mut next);
        return;
    }
    if *screen.get() != Screen::Playing
        && ui.menu.settings_open
        && ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
    {
        ui.menu.settings_open = false;
        effects.menu_click(&ui.menu.audio, &covers, &audio);
    }
    // Keep the menu and settings from appearing together when a click changes the view.
    let settings_open = ui.menu.settings_open;
    match screen.get() {
        Screen::Menu => {
            let painter = ctx.layer_painter(egui::LayerId::background());
            painter.rect_filled(vp, 0, Color32::from_rgb(15, 20, 17));
            cover(&painter, vp, menu, 1.);
            shade(&painter, vp, 0.31, 0.60);
            if !settings_open && ui.front == crate::hive_ui::Front::Sides {
                if let Some(side) = crate::hive_ui::side_picker(ctx, vp, &mut ui) {
                    effects.menu_click(&ui.menu.audio, &covers, &audio);
                    ui.start_siege(side, &mut commands, &mut next);
                }
                return;
            }
            #[cfg(not(target_arch = "wasm32"))]
            if !settings_open && ui.front == crate::hive_ui::Front::Lobby {
                if let Some(side) = crate::hive_ui::lobby(ctx, vp, &mut ui) {
                    effects.menu_click(&ui.menu.audio, &covers, &audio);
                    ui.start_lan(side, false, &mut commands, &mut next);
                }
                return;
            }
            if !settings_open
                && let Some(action) = ui.menu.draw(ctx, vp, wordmark)
                && !ui.files.is_open()
            {
                effects.menu_click(&ui.menu.audio, &covers, &audio);
                match action {
                    MainMenuAction::SelectSide => {
                        ui.front = crate::hive_ui::Front::Sides;
                    }
                    #[cfg(not(target_arch = "wasm32"))]
                    MainMenuAction::Multiplayer => ui.front = crate::hive_ui::Front::Lobby,
                    MainMenuAction::Load => {
                        if let Some(battle) = ui.files.load(*window) {
                            ui.resume_campaign(battle, &mut commands, &mut next);
                        }
                    }
                    #[cfg(target_arch = "wasm32")]
                    MainMenuAction::LoadAutosave => match save::load_autosave() {
                        Ok(battle) => ui.resume_campaign(battle, &mut commands, &mut next),
                        Err(error) => ui.files.report("Could not load autosave", error),
                    },
                    #[cfg(target_arch = "wasm32")]
                    MainMenuAction::LoadBrowserSave(index) => {
                        match ui.menu.browser_saves[index].load() {
                            Ok(battle) => ui.resume_campaign(battle, &mut commands, &mut next),
                            Err(error) => ui.files.report("Could not load browser save", error),
                        }
                    }
                    MainMenuAction::Settings => ui.menu.settings_open = true,
                    #[cfg(not(target_arch = "wasm32"))]
                    MainMenuAction::Quit => {
                        exit.write(AppExit::Success);
                    }
                }
            }
        }
        Screen::Loading => {
            draw_loading(ctx, vp, menu, loading, wordmark, &ui, 1.);
            if ui.error.is_some() {
                egui::Area::new(Id::new("load-back"))
                    .order(egui::Order::Foreground)
                    .anchor(Align2::CENTER_BOTTOM, [0., -19.])
                    .show(ctx, |view| {
                        if action(view, "Back", true, false, 130., 34., 16.) {
                            ui.leave_match(&mut next);
                        }
                    });
            }
        }
        Screen::Playing => {
            if let Some(mut battle) = battle {
                if ui.reveal < 0.52 {
                    let clicked = if let Some(winner) = battle.winner() {
                        let done = crate::hive_ui::result(ctx, &battle, winner);
                        if done {
                            ui.leave_match(&mut next);
                        }
                        done
                    } else if battle.local_side == crate::hive::Side::Hive {
                        crate::hive_ui::play(ctx, vp, &mut battle, &mut ui);
                        ui.faction_game_menu(ctx, vp, &battle, &mut next)
                    } else {
                        hud::draw(ctx, vp, &mut battle, &mut ui, &mut next, &mut commands)
                    };
                    if clicked {
                        effects.menu_click(&ui.menu.audio, &covers, &audio);
                    }
                    if std::mem::take(&mut ui.save_requested) && !battle.lan {
                        ui.files.save(*window, &battle);
                    }
                    #[cfg(not(target_arch = "wasm32"))]
                    if battle.lan && !ui.lobby.connected && battle.winner().is_none() {
                        egui::Area::new(Id::new("lan-disconnected"))
                            .anchor(Align2::CENTER_CENTER, egui::Vec2::ZERO)
                            .order(egui::Order::Tooltip)
                            .show(ctx, |view| {
                                window_frame().show(view, |view| {
                                    view.heading("Connection lost");
                                    if let Some(error) = &ui.lobby.error {
                                        view.label(error);
                                    }
                                    if action(view, "Main Menu", true, true, 185., 38., 17.) {
                                        ui.leave_match(&mut next);
                                    }
                                });
                            });
                    }
                    if ui.placement.is_some()
                        && !ui.game_paused(battle.phase)
                        && !ui.enemy_overview_open
                    {
                        day_ui::placement_hint(ctx, &mut battle, &mut ui);
                    }
                }
                if ui.reveal > 0. {
                    draw_loading(ctx, vp, menu, loading, wordmark, &ui, smooth(ui.reveal));
                }
                if !ui.gameplay_blocked()
                    && !ui.enemy_overview_open
                    && ui.reveal <= 0.18
                    && battle.phase != Phase::Lost
                    && !ctx.is_pointer_over_egui()
                    && map_target_available(&battle, &ui)
                {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
            }
        }
    }
    let inspector_fills_screen = *screen.get() == Screen::Playing
        && crate::mobile::compact(vp)
        && (matches!(ui.selected, Some(FortTarget::Site(_))) || ui.enemy_overview_open)
        && !ui.gameplay_blocked();
    let autosave = ui.menu.autosave;
    if !inspector_fills_screen
        && !ui.files.is_open()
        && controls::draw(ctx, &mut ui.menu, settings_open)
    {
        effects.menu_click(&ui.menu.audio, &covers, &audio);
    }
    if autosave != ui.menu.autosave
        && let Err(error) = save::set_autosave(ui.menu.autosave)
    {
        ui.files.report("Could not store autosave setting", error);
    }
    ui.files.show_error(ctx);
    if *screen.get() == Screen::Playing && drag.panning && !ui.gameplay_blocked() {
        ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
    }
}

fn map_target_available(battle: &Battle, ui: &Interface) -> bool {
    match (ui.placement, ui.placement_preview) {
        (Some(trap), Some(point)) => battle.can_place_trap(trap, point),
        (Some(_), None) => false,
        (None, _) => match ui.hovered.filter(|target| target.accessible(battle)) {
            Some(FortTarget::Site(_) | FortTarget::Antenna | FortTarget::Repair(_)) => true,
            Some(
                FortTarget::Mount(_)
                | FortTarget::Searchlight(_)
                | FortTarget::WallBuild(_)
                | FortTarget::Watchtower(_),
            )
            | None => false,
        },
    }
}

fn theme(ctx: &egui::Context) {
    ctx.global_style_mut(|style| {
        style.visuals.interact_cursor = Some(egui::CursorIcon::PointingHand);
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

pub(crate) fn cover(
    painter: &egui::Painter,
    rect: Rect,
    art: Option<(egui::TextureId, Vec2)>,
    alpha: f32,
) {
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
    wordmark: Option<(egui::TextureId, egui::Vec2)>,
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
            paint_wordmark(
                painter,
                Pos2::new(x, y - 53. * scale),
                wordmark,
                egui::vec2((198. * scale).min(vp.width() * 0.5), 66. * scale),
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
            let message = painter.layout(
                message,
                FontId::proportional(15. * scale),
                INK,
                vp.width() - 2. * crate::mobile::INSET,
            );
            let center = Pos2::new(x, y + 22. * scale);
            painter.galley(center - message.size() / 2., message, INK);
        });
}

pub(crate) fn scrollbar_cursor(view: &egui::Ui, scroll: egui::scroll_area::ScrollAreaOutput<()>) {
    // Egui derives each scrollbar widget's ID from the scroll area and its axis.
    for axis in 0..2_usize {
        if scroll.content_size[axis] > scroll.inner_rect.size()[axis]
            && let Some(bar) = view.ctx().read_response(scroll.id.with(axis))
            && bar.enabled()
            && bar.sense.senses_click()
        {
            bar.on_hover_cursor(egui::CursorIcon::PointingHand);
        }
    }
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
    let (rect, response, fg) = action_surface(ui, enabled, primary, w, h);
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
    enabled && response.clicked()
}

pub(crate) fn action_surface(
    ui: &mut egui::Ui,
    enabled: bool,
    primary: bool,
    w: f32,
    h: f32,
) -> (egui::Rect, egui::Response, Color32) {
    let h = if crate::mobile::compact(ui.ctx().content_rect()) && enabled {
        h.max(crate::mobile::TAP_HEIGHT)
    } else {
        h
    };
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
    let (response, fg) = if enabled {
        (
            response.on_hover_cursor(egui::CursorIcon::PointingHand),
            INK,
        )
    } else {
        (response, Color32::from_rgb(119, 131, 124))
    };
    (rect, response, fg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expedition_report_appears_once_when_the_foot_crew_reaches_base() {
        let mut battle = Battle::new(false);
        assert!(battle.launch_expedition(Route::Scout));
        battle.expeditions.movements.clear();
        battle.start_night();
        battle.time = battle.duration;
        battle.tick(0.05);
        assert_eq!(battle.expeditions.returns.len(), 1);
        assert!(battle.phase == Phase::Day);

        let mut ui = Interface::default();
        ui.queue_expeditions(&mut battle);
        assert!(battle.expeditions.returns.is_empty());
        assert_eq!(ui.advance_expeditions(1.), Some(false));
        assert_eq!(ui.advance_expeditions(1.), None);
        assert!(!ui.update_expedition_toasts(Duration::from_secs(8)));
        assert!(ui.expedition_toasts.is_empty());

        assert_eq!(ui.advance_expeditions(5.), None);
        assert!(ui.expedition_animations.is_empty());
        assert!(ui.update_expedition_toasts(Duration::from_secs(13)));
        assert_eq!(ui.expedition_toasts.len(), 1);
        assert!(!ui.update_expedition_toasts(Duration::from_millis(22_999)));
        assert_eq!(ui.expedition_toasts.len(), 1);
        assert!(!ui.update_expedition_toasts(Duration::from_secs(23)));
        assert!(ui.expedition_toasts.is_empty());
    }

    #[test]
    fn beginning_the_next_night_ends_the_jeep_return_animation() {
        for animation_started in [false, true] {
            let mut battle = Battle::new(true);
            battle.research_points = 3;
            battle.complete_research(Research::Jeep);
            assert!(battle.launch_expedition(Route::Scout));
            battle.expeditions.movements.clear();
            battle.start_night();
            battle.time = battle.duration;
            battle.tick(1. / 60.);
            assert_eq!(battle.phase, Phase::Day);
            assert_eq!(battle.expeditions.returns.len(), 1);

            let mut ui = Interface::default();
            if animation_started {
                ui.queue_expeditions(&mut battle);
                assert_eq!(ui.advance_expeditions(1.), Some(true));
            }
            assert!(!ui.show_parked_jeep(&battle));

            ui.begin_night(&mut battle);
            assert_eq!(battle.phase, Phase::Night);
            assert!(ui.expedition_animations.is_empty());
            assert!(battle.expeditions.returns.is_empty());
            assert!(ui.show_parked_jeep(&battle));
            assert!(ui.update_expedition_toasts(Duration::ZERO));
            assert_eq!(ui.expedition_toasts.len(), 1);
        }
    }

    #[test]
    fn weapon_mounts_do_not_use_the_map_pointer_cursor() {
        let mut battle = Battle::new(false);
        let slot = battle
            .mounts
            .iter()
            .position(|mount| mount.gun.is_some())
            .unwrap();
        let ui = Interface {
            hovered: Some(FortTarget::Mount(slot)),
            ..Default::default()
        };

        assert!(!map_target_available(&battle, &ui));

        battle.mounts[slot].gun = None;
        assert!(!map_target_available(&battle, &ui));
    }

    #[test]
    fn dusk_uses_combat_time_and_dawn_uses_presentation_time() {
        let mut daylight = Daylight::default();
        let mut battle = Battle::new(false);
        let half = PHASE_TRANSITION.as_secs_f32() * 0.5;
        daylight.advance(&mut battle, 0.);

        battle.start_night();
        daylight.advance(&mut battle, 0.);
        assert_eq!(battle.light, 1.);
        battle.tick(f64::from(half));
        daylight.advance(&mut battle, half * 4.);
        assert_eq!(battle.light, 0.5);
        daylight.advance(&mut battle, half);
        assert_eq!(battle.light, 0.5);
        battle.tick(f64::from(half));
        daylight.advance(&mut battle, half / 8.);
        assert_eq!(battle.light, 0.);

        battle.phase = Phase::Day;
        daylight.advance(&mut battle, 0.);
        assert_eq!(battle.light, 0.);
        daylight.advance(&mut battle, half);
        assert_eq!(battle.light, 0.5);
        daylight.advance(&mut battle, half);
        assert_eq!(battle.light, 1.);
    }

    #[test]
    fn a_loaded_night_starts_dark_and_a_reversed_fade_keeps_its_brightness() {
        let mut daylight = Daylight::default();
        let mut battle = Battle::new(false);
        let half = PHASE_TRANSITION.as_secs_f32() * 0.5;
        battle.start_night();
        daylight.advance(&mut battle, 0.);
        assert_eq!(battle.light, 0.);
        battle.phase = Phase::Day;
        daylight.advance(&mut battle, half);
        assert_eq!(battle.light, 0.5);
        battle.start_night();
        daylight.advance(&mut battle, 0.);
        assert_eq!(battle.light, 0.5);
        battle.tick(f64::from(half));
        daylight.advance(&mut battle, half);
        assert_eq!(battle.light, 0.25);
        battle.phase = Phase::Lost;
        daylight.advance(&mut battle, half);
        assert_eq!(battle.light, 0.25);
    }
}

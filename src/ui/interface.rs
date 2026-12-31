use std::{cmp::Ordering, collections::VecDeque, io, time::Duration};

#[cfg(not(target_arch = "wasm32"))]
use bevy::app::AppExit;
use bevy::{
    ecs::system::NonSendMarker,
    prelude::*,
    state::state::StateTransitionSystems,
    tasks::{AsyncComputeTaskPool, Task, futures::check_ready},
    window::PrimaryWindow,
};
use bevy_egui::{
    EguiContexts, EguiTextureHandle, EguiUserTextures,
    egui::{self, Align2, Color32, CornerRadius, FontId, Id, Pos2, Rect, Stroke, StrokeKind},
};
use bevy_kira_audio::{Audio, AudioInstance};

use crate::utils::{math::smoothstep, paths::image_path};
use crate::{
    Screen,
    combat::{
        BarrierLine, BarrierLineStatus, BarrierSale, Battle, Gun, Job, Kind, Phase, Resupply,
        Sound, TrapKind, Workforce,
        orders::{FortOrder, PlayerOrder},
    },
    hive::{Evolution, ScavengePlan, ScavengeRoute, Side},
    outposts::{
        expeditions::{ExpeditionMovement, ExpeditionReturn, Route},
        fort::{FortTarget, Site},
        research::Research,
    },
    platform::save,
    ui::{
        assets::{
            Art, BROOD_PORTRAIT_COLUMNS, Covers, EngineeringArt, LOADING_COVERS, brood_portraits,
            hive_sprite, scavenger_cover,
        },
        audio::{EffectsPlayback, set_ui_click},
        controls, day,
        file_picker::{FilePicker, SaveConfirmation},
        hud,
        menu::{MainMenuAction, Menu, paint_wordmark},
        scene::{
            Drag,
            expedition::{self, ExpeditionAnimation},
        },
    },
};

pub(crate) const INK: Color32 = Color32::from_rgb(225, 228, 219);
pub(crate) const MUTED: Color32 = Color32::from_rgb(161, 172, 164);
pub(crate) const ACCENT: Color32 = Color32::from_rgb(206, 166, 105);
pub(crate) const BORDER: Color32 = Color32::from_rgba_premultiplied(87, 94, 89, 165);
pub(crate) const PANEL: Color32 = Color32::from_rgba_premultiplied(22, 27, 24, 247);
pub(crate) const RESULTS_READY: f32 = 0.56;
pub(crate) const RESULTS_MAX_SIZE: egui::Vec2 = egui::vec2(1080., 800.);
pub(crate) const PHASE_TRANSITION: Duration = Duration::from_millis(2800);
const HIVE_DAWN_FADE: f32 = 0.5;
const EXPEDITION_TOAST_DURATION: Duration = Duration::from_secs(10);
const LOADING_COVER_INTERVAL: f32 = 2.;
const LOADING_COVER_FADE: f32 = 0.45;
const LOADING_REVEAL: f32 = 0.35;
const MIN_SPEED_STEP: i8 = -2;
const MAX_SPEED_STEP: i8 = 3;
pub(crate) const SPEED_LEVELS: usize = (MAX_SPEED_STEP - MIN_SPEED_STEP + 1) as usize;

pub(crate) fn brood_portrait_uv(kind: Kind) -> Rect {
    const COLUMNS: usize = BROOD_PORTRAIT_COLUMNS;
    const ROWS: usize = 5;
    let index = kind.brood_index();
    let cell = egui::vec2(1. / COLUMNS as f32, 1. / ROWS as f32);
    Rect::from_min_size(
        Pos2::new(
            (index % COLUMNS) as f32 * cell.x,
            (index / COLUMNS) as f32 * cell.y,
        ),
        cell,
    )
}

pub(crate) fn shelter_portrait_uv(job: Job) -> Rect {
    let width = 1. / Job::ALL.len() as f32;
    let start = job as usize as f32 * width;
    Rect::from_min_size(egui::pos2(start, 0.), egui::vec2(width, 1.))
}

#[derive(Clone, Copy)]
pub(crate) enum MatchEnd {
    Results { elapsed: f32 },
    Spectating,
}

struct NightCheckpoint {
    night: u32,
    wave_seed: u64,
    snapshot: Vec<u8>,
}

pub(crate) struct ExpeditionToast {
    pub(crate) result: ExpeditionReturn,
    pub(crate) expires_at: Duration,
}

#[derive(Resource)]
pub struct Interface {
    pub(crate) menu: Menu,
    pub(crate) front: crate::ui::hive::Front,
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) lobby: crate::platform::lan::Lobby,
    pub(crate) side_art: [Option<(egui::TextureId, Vec2)>; 2],
    pub(crate) hovered_side: Option<crate::hive::Side>,
    pub(crate) chamber_art: [Option<egui::TextureId>; super::assets::HIVE_COLONY_ART.len()],
    pub(crate) hive_cave_sides: Option<egui::TextureId>,
    pub(crate) hive_culture_chamber: Option<egui::TextureId>,
    pub(crate) hive_queen: Option<egui::load::SizedTexture>,
    pub(crate) hive_egg: Option<egui::load::SizedTexture>,
    pub(crate) hive_worker: Option<egui::load::SizedTexture>,
    pub(crate) hive_brood: Option<egui::load::SizedTexture>,
    pub(crate) hive_heavy: Option<egui::load::SizedTexture>,
    pub(crate) result_art: [Option<(egui::TextureId, Vec2)>; Side::ALL.len()],
    pub(crate) result_wordmarks: [Option<(egui::TextureId, Vec2)>; Side::ALL.len()],
    pub(crate) brood_texture: Option<egui::TextureId>,
    pub(crate) hive_chamber: Option<crate::ui::hive::Chamber>,
    pub selected: Option<FortTarget>,
    shelter_draft: Option<Workforce>,
    pub hovered: Option<FortTarget>,
    pub(crate) mount_popover: Option<hud::MountPopover>,
    pub(crate) engineering_popover: Option<(FortTarget, Rect)>,
    pub(crate) antenna_popover: Option<Rect>,
    pub(crate) repair_popover: Option<(crate::outposts::fort::RepairTarget, Rect)>,
    pub hovered_enemy: Option<u64>,
    pub(crate) enemy_overview_open: bool,
    pub(crate) night_report_open: bool,
    pub(crate) report_night: Option<u32>,
    pub(crate) report_average: bool,
    pub(crate) touch_input: bool,
    pub(crate) tapped_mount: Option<usize>,
    pub(crate) selected_enemy: Option<u64>,
    pub(crate) recenter_map: bool,
    pub(crate) battle_controls_open: bool,
    pub(crate) resupply_times: [Option<f64>; Resupply::ALL.len()],
    pub(crate) dispatch_sound: Option<Side>,
    pub(crate) expedition_animations: VecDeque<ExpeditionAnimation>,
    expedition_arrivals: Vec<ExpeditionReturn>,
    pub(crate) expedition_toasts: Vec<ExpeditionToast>,
    pub expedition_textures: [Option<egui::TextureId>; Route::ALL.len()],
    pub map_center: Vec2,
    pub map_scale: f32,
    pub paused: bool,
    speed_step: i8,
    pub shelter_role_texture: Option<egui::TextureId>,
    pub(crate) infantry_portrait_texture: Option<egui::TextureId>,
    pub(crate) knife_portrait_texture: Option<egui::TextureId>,
    pub(crate) match_end: Option<MatchEnd>,
    night_checkpoint: Option<NightCheckpoint>,
    pub game_menu_open: bool,
    pub(crate) files: FilePicker,
    pub(crate) save_requested: bool,
    autosave_pending: bool,
    pub placement: Option<TrapKind>,
    pub(crate) barrier_sale: Option<BarrierSaleSelection>,
    pub barrier_start: Option<Vec2>,
    pub(crate) barrier_touch_end: Option<Vec2>,
    pub barrier_preview: Option<BarrierLine>,
    pub placement_preview: Option<Vec2>,
    pub placement_hint: &'static str,
    pub(super) loading_progress: f32,
    pub error: Option<String>,
    daylight: Daylight,
    hive_dawn: Option<f32>,
    pub(crate) hive_animation_time: f32,
    menu_texture: Option<egui::TextureId>,
    menu_wordmark_texture: Option<egui::TextureId>,
    loading_slideshow: Option<LoadingSlideshow>,
    pub gun_textures: [Option<egui::TextureHandle>; Gun::ALL.len()],
    pub engineering_textures: [Option<egui::load::SizedTexture>; EngineeringArt::COUNT],
    pub research_textures: [Option<egui::load::SizedTexture>; Research::ALL.len()],
    pub(crate) evolution_textures: [Option<egui::load::SizedTexture>; Evolution::SLOTS],
    pub(crate) hive_worker_portraits: [Option<egui::TextureId>; crate::hive::WorkerRole::ALL.len()],
    pub(crate) scavenger_textures: [Option<egui::TextureId>; ScavengeRoute::ALL.len()],
    pub(crate) scavenge_sent_at: Option<(u32, f32)>,
    pub(crate) scavenge_plan: ScavengePlan,
}

#[derive(Resource)]
struct LoadingOpeners([[LoadingCover; 2]; Side::ALL.len()]);

impl FromWorld for LoadingOpeners {
    fn from_world(world: &mut World) -> Self {
        let server = world.resource::<AssetServer>();
        Self(Side::ALL.map(|side| {
            let first = LoadingCover::pick(server, side, &[]);
            let second = LoadingCover::pick(server, side, &[first.index]);
            [first, second]
        }))
    }
}

#[derive(Clone)]
struct LoadingCover {
    index: usize,
    image: Handle<Image>,
    texture: Option<egui::TextureId>,
}

impl LoadingCover {
    fn pick(server: &AssetServer, side: Side, exclude: &[usize]) -> Self {
        let paths = LOADING_COVERS[side.index()];
        let choices = paths.len() - exclude.len();
        #[cfg(not(target_arch = "wasm32"))]
        let choice = fastrand::usize(..choices);
        #[cfg(target_arch = "wasm32")]
        let choice = (js_sys::Math::random() * choices as f64) as usize;
        let (index, path) = paths
            .into_iter()
            .enumerate()
            .filter(|(index, _)| !exclude.contains(index))
            .nth(choice)
            .expect("each faction has enough loading covers");
        Self {
            index,
            image: server.load(image_path(path)),
            texture: None,
        }
    }

    fn texture(
        &mut self,
        contexts: &mut EguiContexts,
        images: &Assets<Image>,
    ) -> Option<(egui::TextureId, Vec2)> {
        let image = images.get(&self.image)?;
        let id = *self
            .texture
            .get_or_insert_with(|| contexts.add_image(EguiTextureHandle::Weak(self.image.id())));
        Some((id, image.size_f32()))
    }
}

struct LoadingSlideshow {
    side: Side,
    covers: Vec<LoadingCover>,
    current: usize,
    started_at: Duration,
    elapsed: f32,
    rotate_at: f32,
    fade: Option<(f32, usize)>,
    displayed_progress: f32,
    reveal_elapsed: f32,
}

impl LoadingSlideshow {
    fn animate(&mut self, target: f32, dt: f32) {
        // Asset batches can finish between frames. Finish the bar over the running game,
        // then fade from a fully painted 100% frame, even after a slow first render.
        let dt = dt.min(1. / 30.);
        if self.displayed_progress < 1. {
            self.displayed_progress = (self.displayed_progress + dt * 7.).min(target);
        } else {
            self.reveal_elapsed += dt;
        }
    }

    fn advance(&mut self, elapsed: f32, images: &Assets<Image>) {
        if let Some((start, next)) = self.fade {
            if elapsed < start + LOADING_COVER_FADE {
                return;
            }
            self.current = next;
            self.fade = None;
        }
        if elapsed >= self.rotate_at {
            // A battlefield download can delay an illustration. Cycle through the
            // ready covers while the rest load instead of stopping the slideshow.
            let next = (1..self.covers.len())
                .map(|offset| (self.current + offset) % self.covers.len())
                .find(|&index| images.get(&self.covers[index].image).is_some());
            if let Some(next) = next {
                self.fade = Some((elapsed, next));
                self.rotate_at = elapsed + LOADING_COVER_INTERVAL;
            }
        }
    }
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
        battle.light = self.from + (target - self.from) * smoothstep(self.elapsed / duration);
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
            hovered_side: None,
            chamber_art: Default::default(),
            hive_cave_sides: None,
            hive_culture_chamber: None,
            hive_queen: None,
            hive_egg: None,
            hive_worker: None,
            hive_brood: None,
            hive_heavy: None,
            result_art: Default::default(),
            result_wordmarks: Default::default(),
            brood_texture: None,
            hive_chamber: None,
            selected: None,
            shelter_draft: None,
            hovered: None,
            mount_popover: None,
            engineering_popover: None,
            antenna_popover: None,
            repair_popover: None,
            hovered_enemy: None,
            enemy_overview_open: false,
            night_report_open: false,
            report_night: None,
            report_average: false,
            touch_input: crate::ui::mobile::touch_device(),
            tapped_mount: None,
            selected_enemy: None,
            recenter_map: false,
            battle_controls_open: false,
            resupply_times: [None; Resupply::ALL.len()],
            dispatch_sound: None,
            expedition_animations: VecDeque::new(),
            expedition_arrivals: Vec::new(),
            expedition_toasts: Vec::new(),
            expedition_textures: [None; Route::ALL.len()],
            map_center: Vec2::ZERO,
            map_scale: 1.,
            paused: false,
            speed_step: 0,
            shelter_role_texture: None,
            infantry_portrait_texture: None,
            knife_portrait_texture: None,
            match_end: None,
            night_checkpoint: None,
            game_menu_open: false,
            files: FilePicker::default(),
            save_requested: false,
            autosave_pending: false,
            placement: None,
            barrier_sale: None,
            barrier_start: None,
            barrier_touch_end: None,
            barrier_preview: None,
            placement_preview: None,
            placement_hint: "",
            loading_progress: 0.,
            error: None,
            daylight: Daylight::default(),
            hive_dawn: None,
            hive_animation_time: 0.,
            menu_texture: None,
            menu_wordmark_texture: None,
            loading_slideshow: None,
            gun_textures: std::array::from_fn(|_| None),
            engineering_textures: [None; EngineeringArt::COUNT],
            research_textures: [None; Research::ALL.len()],
            evolution_textures: [None; Evolution::SLOTS],
            hive_worker_portraits: Default::default(),
            scavenger_textures: [None; ScavengeRoute::ALL.len()],
            scavenge_sent_at: None,
            scavenge_plan: ScavengePlan::default(),
        }
    }
}

impl Interface {
    fn start_campaign(
        &mut self,
        battle: Battle,
        commands: &mut Commands,
        next: &mut NextState<Screen>,
    ) {
        self.front = Default::default();
        self.hive_chamber = None;
        self.autosave_pending = true;
        self.night_checkpoint = None;
        self.files.reset();
        commands.insert_resource(battle);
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
        self.autosave_pending = false;
        self.night_checkpoint = None;
        let saved = self.lobby.take_saved();
        if saved.is_none() {
            self.files.reset();
        }
        let mut battle = saved.unwrap_or_else(|| Battle::siege(side));
        battle.enable_siege(side);
        battle.lan = true;
        battle.lan_guest = guest;
        battle.lan_offline = false;
        if let Some(hive) = &mut battle.hive {
            hive.ready = [false; 2];
        }
        commands.insert_resource(battle);
        next.set(Screen::Loading);
    }

    pub(crate) fn leave_match(&mut self, next: &mut NextState<Screen>) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.lobby = Default::default();
        }
        self.front = Default::default();
        self.night_checkpoint = None;
        self.loading_slideshow = None;
        self.game_menu_open = false;
        self.files.reset();
        next.set(Screen::Menu);
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn resync_lan(&mut self, phase: Phase) {
        if phase != Phase::Lost {
            self.match_end = None;
        }
        self.daylight = Daylight::default();
        self.hive_dawn = None;
        self.hive_chamber = None;
        self.selected = None;
        self.shelter_draft = None;
        self.enemy_overview_open = false;
        self.night_report_open = false;
        self.clear_map_inspection();
        self.cancel_placement();
        self.expedition_animations.clear();
        self.expedition_arrivals.clear();
        self.expedition_toasts.clear();
    }

    pub(crate) fn faction_game_menu(
        &mut self,
        ctx: &egui::Context,
        vp: Rect,
        battle: &Battle,
        next: &mut NextState<Screen>,
    ) {
        use crate::ui::menu::{self, GameMenuAction};
        let phase = if battle.lan && battle.phase != Phase::Lost {
            Phase::Day
        } else {
            battle.phase
        };
        if self.menu.settings_open || !self.game_menu_open {
            return;
        }
        let Some(action) = menu::draw_game_menu(ctx, vp, self.touch_input, phase) else {
            return;
        };
        match action {
            GameMenuAction::Resume => {
                self.game_menu_open = false;
                set_ui_click(ctx, false);
            }
            GameMenuAction::Save => {
                self.game_menu_open = false;
                self.save_requested = true;
                set_ui_click(ctx, false);
            }
            GameMenuAction::Settings => self.menu.settings_open = true,
            GameMenuAction::MainMenu => self.leave_match(next),
        }
    }

    fn night_checkpoint(&self, battle: &Battle) -> Option<&NightCheckpoint> {
        self.night_checkpoint
            .as_ref()
            .filter(|checkpoint| !battle.lan && checkpoint.night == battle.night)
    }

    pub(crate) fn can_retry_night(&self, battle: &Battle) -> bool {
        self.night_checkpoint(battle).is_some()
    }

    pub(crate) fn retry_night(
        &mut self,
        battle: &Battle,
        commands: &mut Commands,
        next: &mut NextState<Screen>,
    ) {
        let Some(checkpoint) = self.night_checkpoint(battle) else {
            return;
        };
        match ciborium::from_reader::<Battle, _>(checkpoint.snapshot.as_slice()) {
            Ok(day) => {
                commands.insert_resource(day);
                next.set(Screen::Loading);
            }
            Err(error) => {
                self.night_checkpoint = None;
                self.files
                    .report("Could not retry the night", io::Error::other(error));
            }
        }
    }

    pub(crate) fn replay_solo(
        &mut self,
        battle: &Battle,
        commands: &mut Commands,
        next: &mut NextState<Screen>,
    ) {
        let new_battle = if battle.hive.is_some() {
            Battle::siege(battle.local_side)
        } else {
            Battle::new(battle.practice)
        };
        self.start_campaign(new_battle, commands, next);
    }

    fn resume_campaign(
        &mut self,
        mut battle: Battle,
        commands: &mut Commands,
        next: &mut NextState<Screen>,
    ) {
        if battle.lan {
            #[cfg(not(target_arch = "wasm32"))]
            {
                let mut lobby = crate::platform::lan::Lobby::menu();
                match lobby.host_saved(battle) {
                    Ok(()) => {
                        self.lobby = lobby;
                        self.front = crate::ui::hive::Front::Lobby;
                    }
                    Err(error) => self.files.report("Could not host saved game", error),
                }
            }
            #[cfg(target_arch = "wasm32")]
            self.files.report(
                "Could not load game",
                io::Error::other("Multiplayer saves require the desktop version."),
            );
            return;
        }
        self.autosave_pending = battle.phase == Phase::Night;
        self.hive_chamber = None;
        self.night_checkpoint = None;
        battle.enable_siege(battle.local_side);
        commands.insert_resource(battle);
        next.set(Screen::Loading);
    }

    fn take_dawn_autosave(&mut self, battle: &Battle) -> bool {
        if battle.phase == Phase::Night {
            return false;
        }
        std::mem::take(&mut self.autosave_pending)
            && battle.phase == Phase::Day
            && !battle.lan
            && self.menu.autosave
    }

    fn autosave_at_dawn(&mut self, battle: &Battle) {
        if !self.take_dawn_autosave(battle) {
            return;
        }
        match save::write_autosave(battle) {
            Ok(()) => {
                self.files.confirm_save(SaveConfirmation::Autosaved);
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

    fn advance_phase(&mut self, battle: &mut Battle, dt: f32) {
        if battle.local_side == Side::Hive && (battle.lan || !self.game_paused(battle.phase)) {
            self.hive_animation_time += dt;
        }
        let previous = self.daylight.phase;
        if previous == Some(Phase::Day) && battle.phase == Phase::Night {
            self.hive_chamber = None;
        }
        self.hive_dawn = if battle.local_side == Side::Hive && battle.phase == Phase::Day {
            match self.hive_dawn {
                _ if previous == Some(Phase::Night) => Some(0.),
                // Render a fully covered frame when switching to the underground view.
                Some(elapsed) if elapsed < HIVE_DAWN_FADE => {
                    Some((elapsed + dt).min(HIVE_DAWN_FADE))
                }
                Some(elapsed) if elapsed + dt < 2. * HIVE_DAWN_FADE => Some(elapsed + dt),
                _ => None,
            }
        } else {
            None
        };
        let light_dt = if self.hive_dawn_fading_out() { 0. } else { dt };
        self.daylight.advance(battle, light_dt);
    }

    pub(crate) fn hive_dawn_active(&self) -> bool {
        self.hive_dawn.is_some()
    }

    pub(crate) fn hive_dawn_fading_out(&self) -> bool {
        self.hive_dawn
            .is_some_and(|elapsed| elapsed < HIVE_DAWN_FADE)
    }

    fn draw_hive_dawn(&self, ctx: &egui::Context) {
        if let Some(elapsed) = self.hive_dawn {
            let viewport = ctx.viewport_rect();
            let opacity = smoothstep(1. - (elapsed / HIVE_DAWN_FADE - 1.).abs());
            let layer = egui::LayerId::new(egui::Order::TOP, Id::new("hive-dawn"));
            egui::Painter::new(ctx.clone(), layer, viewport).rect_filled(
                viewport,
                0,
                Color32::from_black_alpha((opacity * 255.).round() as u8),
            );
            ctx.request_repaint();
        }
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

    fn advance_expeditions(&mut self, dt: f32, sounds: &mut Vec<Sound>) -> Option<bool> {
        let animation = self.expedition_animations.front_mut()?;
        let next = animation.elapsed + dt;
        let crosses = |time| animation.elapsed <= time && next > time;
        if let Some((open, close)) = animation.garage_door_times() {
            for (time, opening) in [(open, true), (close, false)] {
                if crosses(time) {
                    sounds.push(Sound::Door { opening });
                }
            }
        }
        let travel_sound =
            crosses(animation.travel_start()).then(|| animation.movement.uses_jeep());
        animation.elapsed = next;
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
        if self.gameplay_blocked() || self.expedition_arrivals.is_empty() {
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
        self.cancel_placement();
        self.placement = Some(trap);
        self.placement_hint = if trap.is_barrier() && self.touch_input {
            "Drag to build, or tap the start and end."
        } else if trap.is_barrier() {
            "Click the start, then click the end. Right-click cancels."
        } else if self.touch_input {
            "Tap clear ground beyond the walls to place."
        } else {
            "Click visible, clear ground beyond the walls to place. Esc cancels."
        };
        self.selected = None;
        self.clear_map_inspection();
        self.mount_popover = None;
    }

    pub(crate) fn start_barrier_sale(&mut self, battle: &Battle, id: u64) {
        let Some(quote) = battle.barrier_sale(id, id) else {
            return;
        };
        self.cancel_placement();
        self.barrier_sale = Some(BarrierSaleSelection {
            start: id,
            end: id,
            locked: false,
            quote,
        });
        self.selected = None;
        self.clear_map_inspection();
        self.mount_popover = None;
    }

    pub(crate) fn editing_traps(&self) -> bool {
        self.placement.is_some() || self.barrier_sale.is_some()
    }

    pub(crate) fn cancel_placement(&mut self) -> bool {
        let active = self.editing_traps();
        self.placement = None;
        self.barrier_sale = None;
        self.barrier_start = None;
        self.barrier_touch_end = None;
        self.barrier_preview = None;
        self.placement_preview = None;
        active
    }

    pub(crate) fn clear_map_inspection(&mut self) {
        self.tapped_mount = None;
        self.selected_enemy = None;
        if matches!(
            self.selected,
            Some(
                FortTarget::Antenna
                    | FortTarget::Searchlight(_)
                    | FortTarget::Speaker(_)
                    | FortTarget::WallBuild(_)
                    | FortTarget::Watchtower(_)
                    | FortTarget::Repair(_)
                    | FortTarget::Trap(_)
            )
        ) {
            self.selected = None;
        }
    }

    pub fn gameplay_blocked(&self) -> bool {
        self.game_menu_open
            || self.files.is_open()
            || self.menu.settings_open
            || self.hive_dawn_active()
    }

    pub(crate) fn overview_open(&self) -> bool {
        self.enemy_overview_open || self.night_report_open
    }

    pub(crate) fn toggle_enemy_overview(&mut self) {
        self.enemy_overview_open = !self.enemy_overview_open;
        if self.enemy_overview_open {
            self.night_report_open = false;
            self.hive_chamber = None;
            self.selected = None;
            self.clear_map_inspection();
        }
    }

    pub(crate) fn toggle_night_report(&mut self) {
        self.night_report_open = !self.night_report_open;
        if self.night_report_open {
            self.enemy_overview_open = false;
            self.hive_chamber = None;
            self.report_night = None;
            self.selected = None;
            self.clear_map_inspection();
        }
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
        matches!(self.match_end, Some(MatchEnd::Spectating))
    }

    pub fn escape(&mut self, phase: Phase) {
        if self.menu.settings_open {
            self.menu.settings_open = false;
            return;
        }
        if self.files.is_open() {
            return;
        }
        if phase == Phase::Lost && std::mem::take(&mut self.night_report_open) {
            return;
        }
        if self.spectating() {
            self.match_end = Some(MatchEnd::Results {
                elapsed: RESULTS_READY,
            });
        } else if self.game_menu_open {
            self.game_menu_open = false;
        } else if phase != Phase::Lost
            && !std::mem::take(&mut self.enemy_overview_open)
            && !std::mem::take(&mut self.night_report_open)
            && !self.cancel_placement()
            && self.hive_chamber.take().is_none()
            && self.selected.take().is_none()
            && self.tapped_mount.take().is_none()
            && self.selected_enemy.take().is_none()
        {
            self.game_menu_open = true;
        }
    }

    pub(crate) fn shelter_workforce(&self, battle: &Battle) -> Workforce {
        self.shelter_draft.unwrap_or_else(|| battle.workforce())
    }

    pub(crate) fn edit_shelter(&mut self, battle: &mut Battle, job: Job, count: u32) {
        let draft = self.shelter_draft.get_or_insert_with(|| battle.workforce());
        draft.assign(battle, job, count);
        // A ready opponent must not start the night with our old assignments.
        if battle.lan && battle.hive.as_ref().unwrap().ready[battle.local_side.index()] {
            battle.issue(PlayerOrder::Ready(false));
        }
    }

    pub(crate) fn commit_closed_shelter(&mut self, battle: &mut Battle) {
        if self.selected == Some(FortTarget::Site(Site::Shelter)) {
            return;
        }
        let Some(draft) = self.shelter_draft.take() else {
            return;
        };
        // Free up specialists before filling other roles so transfers at the limit fit.
        for change in [Ordering::Less, Ordering::Greater] {
            for job in Job::ALL {
                let count = draft.assigned(battle, job);
                if job != Job::Soldiers && count.cmp(&battle.assigned(job)) == change {
                    battle.issue_fort(FortOrder::Assign(job, count));
                }
            }
        }
    }

    pub fn begin_night(&mut self, battle: &mut Battle) {
        if battle.phase == Phase::Day && !self.game_paused(battle.phase) {
            if !battle.lan && battle.hive_needs_brood() {
                return;
            }
            if self.selected == Some(FortTarget::Site(Site::Shelter)) {
                self.selected = None;
            }
            self.commit_closed_shelter(battle);
            if battle.lan {
                let ready = battle.hive.as_ref().unwrap().ready[battle.local_side.index()];
                battle.issue(PlayerOrder::Ready(!ready));
                return;
            }
            // Finish arrivals before closing the gates for combat.
            if let Some(animation) = self.expedition_animations.front()
                && animation.movement.returning()
                && animation.garage_door_times().is_some_and(|(open, close)| {
                    open < animation.elapsed && animation.elapsed <= close
                })
            {
                battle.sounds.push(Sound::Door { opening: false });
            }
            self.expedition_animations.retain(|animation| {
                if let ExpeditionMovement::Return(result) = animation.movement {
                    self.expedition_arrivals.push(result);
                    return false;
                }
                true
            });
            self.expedition_arrivals
                .append(&mut battle.expeditions.returns);
            // Capture both sides before dusk consumes the Hive's purchases and deploys the fort.
            let wave_seed = self
                .night_checkpoint(battle)
                .map_or_else(|| fastrand::u64(..), |checkpoint| checkpoint.wave_seed);
            let mut snapshot = Vec::new();
            match ciborium::into_writer(&*battle, &mut snapshot) {
                Ok(()) => {
                    self.night_checkpoint = Some(NightCheckpoint {
                        night: battle.night,
                        wave_seed,
                        snapshot,
                    });
                }
                Err(error) => {
                    self.night_checkpoint = None;
                    self.files
                        .report("Could not prepare night retry", io::Error::other(error));
                }
            }
            battle.start_night_with_rng(&mut fastrand::Rng::with_seed(wave_seed));
            self.autosave_pending = true;
            self.enemy_overview_open = false;
            self.night_report_open = false;
            self.hive_chamber = None;
            self.selected = None;
            self.hovered = None;
            self.mount_popover = None;
            self.engineering_popover = None;
            self.antenna_popover = None;
            self.repair_popover = None;
            self.clear_map_inspection();
            self.cancel_placement();
        }
    }
}

pub fn loading(app: &mut App) {
    fn requested(next: Res<NextState<Screen>>) -> bool {
        matches!(*next, NextState::Pending(Screen::Loading))
    }

    // Check readiness before Bevy applies the screen change so cached games skip Loading.
    app.init_resource::<LoadingOpeners>()
        .add_systems(
            StateTransition,
            (
                load_field.run_if(requested),
                prepare_hive_colony,
                update_loading,
            )
                .chain()
                .run_if(requested.or_else(in_state(Screen::Loading)))
                .before(StateTransitionSystems::DependentTransitions),
        )
        .add_systems(OnEnter(Screen::Loading), start_loading_slideshow)
        .add_systems(
            Update,
            (animate_loading, prepare_panel_art)
                .run_if(in_state(Screen::Loading).or_else(in_state(Screen::Playing))),
        );
}

fn start_loading_slideshow(
    time: Res<Time<Real>>,
    server: Res<AssetServer>,
    mut openers: ResMut<LoadingOpeners>,
    mut ui: ResMut<Interface>,
    battle: Res<Battle>,
) {
    let side = battle.local_side;
    let openers = &mut openers.0[side.index()];
    let mut covers = openers.to_vec();
    let mut chosen: Vec<_> = covers.iter().map(|cover| cover.index).collect();
    while covers.len() < LOADING_COVERS[side.index()].len() {
        let cover = LoadingCover::pick(&server, side, &chosen);
        chosen.push(cover.index);
        covers.push(cover);
    }
    // Keep the next two openers warm for another match as well.
    *openers = [covers[1].clone(), covers[2].clone()];
    ui.loading_slideshow = Some(LoadingSlideshow {
        side,
        covers,
        current: 0,
        started_at: time.elapsed(),
        elapsed: 0.,
        rotate_at: LOADING_COVER_INTERVAL,
        fade: None,
        displayed_progress: 0.,
        reveal_elapsed: 0.,
    });
}

fn animate_loading(time: Res<Time<Real>>, images: Res<Assets<Image>>, mut ui: ResMut<Interface>) {
    let target = ui.loading_progress;
    if let Some(slides) = &mut ui.loading_slideshow {
        slides.elapsed = (time.elapsed() - slides.started_at).as_secs_f32();
        slides.advance(slides.elapsed, &images);
        slides.animate(target, time.delta_secs());
        if slides.reveal_elapsed >= LOADING_REVEAL {
            ui.loading_slideshow = None;
        }
    }
}

// These panels aren't visible at startup. Build their mipmaps as the sources arrive
// without stalling the progress bar or the first frame of the game.
fn prepare_panel_art(
    art: Res<Art>,
    mut images: ResMut<Assets<Image>>,
    mut textures: ResMut<EguiUserTextures>,
    mut ui: ResMut<Interface>,
    mut portraits: Local<Option<Task<Option<Image>>>>,
    mut covers: Local<[Option<Task<Option<Image>>>; ScavengeRoute::ALL.len()]>,
) {
    let mut prepare = |texture: &mut Option<egui::TextureId>,
                       task: &mut Option<Task<Option<Image>>>,
                       handle: &Handle<Image>,
                       convert: fn(&Image) -> Option<Image>| {
        if texture.is_some() {
            return;
        }
        if let Some(pending) = task {
            if let Some(result) = check_ready(pending) {
                *task = None;
                if let Some(image) = result {
                    *texture =
                        Some(textures.add_image(EguiTextureHandle::Strong(images.add(image))));
                }
            }
        } else if let Some(image) = images.get(handle) {
            let source = image.clone();
            *task = Some(AsyncComputeTaskPool::get().spawn(async move { convert(&source) }));
        }
    };
    prepare(
        &mut ui.brood_texture,
        &mut portraits,
        &art.brood,
        brood_portraits,
    );
    if let Some(illustrations) = &art.scavenger_illustrations {
        for ((texture, task), handle) in ui
            .scavenger_textures
            .iter_mut()
            .zip(covers.iter_mut())
            .zip(illustrations)
        {
            prepare(texture, task, handle, scavenger_cover);
        }
    }
}

pub(super) fn load_field(
    mut commands: Commands,
    server: Res<AssetServer>,
    covers: Res<Covers>,
    mut ui: ResMut<Interface>,
    battle: Res<Battle>,
) {
    let hive_ui = battle.local_side == Side::Hive;
    let mut art = Art::load(&server, hive_ui);
    if hive_ui {
        art.track_colony(&covers);
    }
    commands.insert_resource(art);
    ui.loading_slideshow = None;
    ui.daylight = Daylight::default();
    ui.hive_dawn = None;
    ui.paused = false;
    ui.speed_step = 0;
    ui.match_end = None;
    ui.game_menu_open = false;
    ui.menu.settings_open = false;
    ui.selected = None;
    ui.shelter_draft = None;
    ui.hovered = None;
    ui.mount_popover = None;
    ui.engineering_popover = None;
    ui.antenna_popover = None;
    ui.repair_popover = None;
    ui.hovered_enemy = None;
    ui.enemy_overview_open = false;
    ui.night_report_open = false;
    ui.report_night = None;
    ui.report_average = false;
    ui.clear_map_inspection();
    ui.recenter_map = false;
    ui.battle_controls_open = false;
    ui.resupply_times.fill(None);
    ui.expedition_animations.clear();
    ui.expedition_arrivals.clear();
    ui.expedition_toasts.clear();
    ui.scavenge_sent_at = None;
    ui.scavenge_plan = ScavengePlan::default();
    ui.cancel_placement();
}

pub(super) fn update_loading(
    mut ui: ResMut<Interface>,
    art: Res<Art>,
    server: Res<AssetServer>,
    battle: Res<Battle>,
    mut next: ResMut<NextState<Screen>>,
) {
    let (mut loaded, mut total, error) = art.progress(&server);
    if battle.local_side == Side::Hive {
        let textures = ui.chamber_art.iter().map(Option::is_some).chain([
            ui.hive_cave_sides.is_some(),
            ui.hive_culture_chamber.is_some(),
            ui.hive_queen.is_some(),
            ui.hive_egg.is_some(),
            ui.hive_worker.is_some(),
            ui.hive_brood.is_some(),
            ui.hive_heavy.is_some(),
        ]);
        for ready in textures {
            total += 1;
            loaded += usize::from(ready);
        }
    }
    ui.loading_progress = loaded as f32 / total as f32;
    ui.error = error;
    if loaded == total && ui.error.is_none() {
        next.set(Screen::Playing);
    }
}

// Register the colony textures before checking whether the Hive is ready to play.
pub(super) fn prepare_hive_colony(
    battle: Res<Battle>,
    covers: Res<Covers>,
    mut images: ResMut<Assets<Image>>,
    mut textures: ResMut<EguiUserTextures>,
    mut ui: ResMut<Interface>,
) {
    if battle.local_side != Side::Hive {
        return;
    }

    let Interface {
        chamber_art,
        hive_cave_sides,
        hive_culture_chamber,
        hive_queen,
        hive_egg,
        hive_worker,
        hive_brood,
        hive_heavy,
        ..
    } = &mut *ui;
    for (texture, handle) in chamber_art.iter_mut().zip(&covers.chambers).chain([
        (hive_cave_sides, &covers.hive_cave_sides),
        (hive_culture_chamber, &covers.hive_culture_chamber),
    ]) {
        if texture.is_none() && images.get(handle).is_some() {
            *texture = Some(textures.add_image(EguiTextureHandle::Strong(handle.clone())));
        }
    }
    for (texture, handle) in [
        (hive_queen, &covers.hive_queen),
        (hive_egg, &covers.hive_egg),
        (hive_worker, &covers.hive_worker),
        (hive_brood, &covers.hive_brood),
        (hive_heavy, &covers.hive_heavy),
    ] {
        if texture.is_none()
            && let Some(sprite) = images.get(handle).and_then(hive_sprite)
        {
            let size = sprite.size_f32();
            let id = textures.add_image(EguiTextureHandle::Strong(images.add(sprite)));
            *texture = Some(egui::load::SizedTexture::new(id, [size.x, size.y]));
        }
    }
}

#[allow(clippy::too_many_arguments)]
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
    ui.autosave_at_dawn(&battle);
    ui.advance_phase(&mut battle, dt);
    ui.queue_expeditions(&mut battle);
    if let Some(jeep) = ui.advance_expeditions(dt, &mut battle.sounds) {
        effects.expedition(&ui.menu.audio, &art, &audio, jeep);
    }
    if battle.phase != Phase::Lost && ui.update_expedition_toasts(real_time.elapsed()) {
        effects.expedition_return(&ui.menu.audio, &art, &audio);
    }
    if battle.phase != Phase::Lost {
        return;
    }
    match &mut ui.match_end {
        None => {
            ui.match_end = Some(MatchEnd::Results { elapsed: 0. });
            ui.selected = None;
            ui.hovered = None;
            ui.mount_popover = None;
            ui.engineering_popover = None;
            ui.hovered_enemy = None;
            ui.enemy_overview_open = false;
            ui.night_report_open = false;
            ui.clear_map_inspection();
            ui.battle_controls_open = false;
            ui.cancel_placement();
            ui.game_menu_open = false;
            *drag = Drag::default();
            effects.match_result(&ui.menu.audio, &art, &audio, battle.local_side);
        }
        Some(MatchEnd::Results { elapsed }) => {
            *elapsed = (*elapsed + dt).min(RESULTS_READY);
        }
        Some(MatchEnd::Spectating) => {}
    }
}

#[allow(clippy::too_many_arguments)]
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
    #[cfg(not(target_arch = "wasm32"))] mut exit: MessageWriter<AppExit>,
    server: Res<AssetServer>,
    #[cfg(target_arch = "wasm32")] mut startup_dismissed: Local<bool>,
    (audio, mut audio_instances, mut effects): (
        Res<Audio>,
        ResMut<Assets<AudioInstance>>,
        ResMut<EffectsPlayback>,
    ),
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
        result_art,
        result_wordmarks,
        ..
    } = &mut *ui;
    for (texture, handle) in side_art
        .iter_mut()
        .zip(&covers.sides)
        .chain(result_art.iter_mut().zip(&covers.result_art))
        .chain(result_wordmarks.iter_mut().zip(&covers.result_wordmarks))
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
        let Interface {
            shelter_role_texture,
            infantry_portrait_texture,
            knife_portrait_texture,
            ..
        } = &mut *ui;
        for (texture, handle) in [
            (shelter_role_texture, &art.shelter_roles),
            (infantry_portrait_texture, &art.infantry_portraits),
            (knife_portrait_texture, &art.knife_portraits),
        ] {
            if texture.is_none() && images.get(handle).is_some() {
                *texture = Some(contexts.add_image(EguiTextureHandle::Strong(handle.clone())));
            }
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
        for (project, handle) in Evolution::ALL.into_iter().zip(illustrations) {
            let texture = &mut ui.evolution_textures[project as usize];
            if texture.is_none()
                && let Some(image) = images.get(handle)
            {
                let id = contexts.add_image(EguiTextureHandle::Strong(handle.clone()));
                *texture = Some(egui::load::SizedTexture::new(
                    id,
                    image.size_f32().to_array(),
                ));
            }
        }
    }
    if let Some(portraits) = art.and_then(|art| art.hive_worker_portraits.as_ref()) {
        for (texture, handle) in ui.hive_worker_portraits.iter_mut().zip(portraits) {
            if texture.is_none() && images.get(handle).is_some() {
                *texture = Some(contexts.add_image(EguiTextureHandle::Strong(handle.clone())));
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
    let menu = ui
        .menu_texture
        .zip(images.get(&covers.menu).map(Image::size_f32));
    let wordmark = ui
        .menu_wordmark_texture
        .zip(images.get(&covers.menu_wordmark).map(|image| {
            let size = image.size_f32();
            egui::vec2(size.x, size.y)
        }));
    let loading = ui
        .loading_slideshow
        .as_mut()
        .map_or([None; 2], |slideshow| {
            let current = slideshow.covers[slideshow.current].texture(&mut contexts, &images);
            let next = slideshow
                .fade
                .and_then(|(_, index)| slideshow.covers[index].texture(&mut contexts, &images));
            [current, next]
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
    ctx.input_mut(|input| input.smooth_scroll_delta *= 1.5);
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
    }
    // Keep the menu and settings from appearing together when a click changes the view.
    let settings_open = ui.menu.settings_open;
    match screen.get() {
        Screen::Menu => {
            let painter = ctx.layer_painter(egui::LayerId::background());
            painter.rect_filled(vp, 0, Color32::from_rgb(15, 20, 17));
            cover(&painter, vp, menu, 1.);
            shade(&painter, vp, 0.31, 0.60);
            let menu_ready = (menu.is_some() || server.load_state(covers.menu.id()).is_failed())
                && (wordmark.is_some() || server.load_state(covers.menu_wordmark.id()).is_failed());
            if !menu_ready {
                crate::ui::menu::draw_startup(ctx, vp);
                return;
            }
            #[cfg(target_arch = "wasm32")]
            if !*startup_dismissed {
                if let Some(startup) = web_sys::window()
                    .and_then(|window| window.document())
                    .and_then(|document| document.get_element_by_id("startup"))
                {
                    startup.remove();
                }
                *startup_dismissed = true;
            }
            if !settings_open && ui.front == crate::ui::hive::Front::Sides {
                let (selected, entered) = crate::ui::hive::side_picker(ctx, vp, &mut ui);
                if let Some(side) = selected {
                    ui.start_campaign(Battle::siege(side), &mut commands, &mut next);
                } else if let Some(side) = entered {
                    effects.side_hover(&ui.menu.audio, &covers, &audio, &mut audio_instances, side);
                }
                return;
            }
            #[cfg(not(target_arch = "wasm32"))]
            if !settings_open && ui.front == crate::ui::hive::Front::Lobby {
                if let Some(side) = crate::ui::hive::lobby(ctx, vp, &mut ui) {
                    ui.start_lan(side, false, &mut commands, &mut next);
                }
                if let Some((notice, first, remaining)) = ui.lobby.connection_notice() {
                    ctx.request_repaint_after(remaining);
                    draw_connection_notice(ctx, vp, None, notice);
                    if first {
                        effects.connection_notice(&ui.menu.audio, &covers, &audio, false);
                    }
                }
                return;
            }
            if !settings_open
                && let Some(action) = ui.menu.draw(ctx, vp, wordmark)
                && !ui.files.is_open()
            {
                match action {
                    MainMenuAction::SelectSide => {
                        ui.hovered_side = None;
                        ui.front = crate::ui::hive::Front::Sides;
                    }
                    #[cfg(not(target_arch = "wasm32"))]
                    MainMenuAction::Multiplayer => {
                        crate::ui::hive::open_lobby(&mut ui);
                    }
                    MainMenuAction::Load => {
                        if let Some(battle) = ui.files.load(*window) {
                            ui.resume_campaign(battle, &mut commands, &mut next);
                        }
                    }
                    #[cfg(target_arch = "wasm32")]
                    MainMenuAction::LoadAutosave => match save::load_autosave() {
                        Ok(battle) => {
                            ui.files.reset();
                            ui.resume_campaign(battle, &mut commands, &mut next);
                        }
                        Err(error) => ui.files.report("Could not load autosave", error),
                    },
                    #[cfg(target_arch = "wasm32")]
                    MainMenuAction::LoadBrowserSave(index) => {
                        let saved = &ui.menu.browser_saves[index];
                        match saved.load() {
                            Ok(battle) => {
                                let title = saved.title.clone();
                                ui.files.remember_title(&title);
                                ui.resume_campaign(battle, &mut commands, &mut next);
                            }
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
            draw_loading(ctx, vp, loading, wordmark, &ui, egui::LayerId::background());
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
                if battle.phase == Phase::Lost || battle.local_side == Side::Outpost {
                    hud::draw(ctx, vp, &mut battle, &mut ui, &mut next, &mut commands);
                } else {
                    crate::ui::hive::play(ctx, vp, &mut battle, &mut ui);
                    ui.faction_game_menu(ctx, vp, &battle, &mut next);
                }
                if let Some(side) = ui.dispatch_sound.take()
                    && let Some(art) = art
                {
                    set_ui_click(ctx, false);
                    effects.mission_dispatch(&ui.menu.audio, art, &audio, side);
                }
                if std::mem::take(&mut ui.save_requested) {
                    ui.files.save(*window, &battle);
                }
                #[cfg(not(target_arch = "wasm32"))]
                if battle.lan
                    && let Some((notice, first, remaining)) = ui.lobby.connection_notice()
                {
                    ctx.request_repaint_after(remaining);
                    draw_connection_notice(ctx, vp, Some(battle.local_side.other()), notice);
                    if first {
                        effects.connection_notice(
                            &ui.menu.audio,
                            &covers,
                            &audio,
                            notice == crate::platform::lan::ConnectionNotice::Reconnected,
                        );
                    }
                }
                if ui.editing_traps() && !ui.game_paused(battle.phase) && !ui.overview_open() {
                    day::placement_hint(ctx, &mut battle, &mut ui);
                }
                if !ui.gameplay_blocked()
                    && !ui.overview_open()
                    && battle.phase != Phase::Lost
                    && !ctx.is_pointer_over_egui()
                    && map_target_available(&battle, &ui)
                {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
            }
        }
    }
    let results_cover_controls = matches!(ui.match_end, Some(MatchEnd::Results { .. }))
        && !ui.night_report_open
        && vp.width() < RESULTS_MAX_SIZE.x + 2. * (controls::HUD_INSET + controls::HUD_SPACE)
        && vp.height() < RESULTS_MAX_SIZE.y + 2. * controls::HUD_BOTTOM;
    let inspector_fills_screen = crate::ui::mobile::compact(vp)
        && (matches!(ui.selected, Some(FortTarget::Site(_)))
            || ui.overview_open()
            || ui.hive_chamber.is_some());
    let panel_fills_screen = *screen.get() == Screen::Playing
        && (results_cover_controls || inspector_fills_screen)
        && !ui.gameplay_blocked();
    let autosave = ui.menu.autosave;
    if !panel_fills_screen && !ui.files.is_open() {
        controls::draw(ctx, &mut ui.menu, settings_open);
    }
    if autosave != ui.menu.autosave
        && let Err(error) = save::set_autosave(ui.menu.autosave)
    {
        ui.files.report("Could not store autosave setting", error);
    }
    ui.files.show_error(ctx);
    if ui.files.show_save_toast(ctx) {
        effects.save_success(&ui.menu.audio, &covers, &audio);
    }
    if *screen.get() == Screen::Playing && drag.panning && !ui.gameplay_blocked() {
        ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
    }
    if *screen.get() == Screen::Playing {
        ui.draw_hive_dawn(ctx);
        if ui.loading_slideshow.is_some() {
            let layer = egui::LayerId::new(egui::Order::TOP, Id::new("loading-reveal"));
            draw_loading(ctx, vp, loading, wordmark, &ui, layer);
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn draw_connection_notice(
    ctx: &egui::Context,
    vp: Rect,
    opponent: Option<Side>,
    notice: crate::platform::lan::ConnectionNotice,
) {
    use crate::platform::lan::ConnectionNotice;

    let (area, width) = hud::expedition::toast_area(Id::new("lan-connection-notice"), vp);
    let name = opponent.map_or("Opponent", Side::name);
    let (message, color) = match notice {
        ConnectionNotice::Reconnected => (
            format!("{name} reconnected"),
            Color32::from_rgb(150, 203, 140),
        ),
        ConnectionNotice::Disconnected => (format!("{name} disconnected"), ACCENT),
        ConnectionNotice::JoinFailed => {
            ("No connection could be made".to_owned(), Color32::LIGHT_RED)
        }
    };
    area.interactable(false).show(ctx, |view| {
        view.set_max_width(width);
        let frame = if notice == ConnectionNotice::JoinFailed {
            window_frame().stroke(Stroke::new(1., color.gamma_multiply(0.7)))
        } else {
            window_frame()
        };
        frame
            .inner_margin(egui::Margin::symmetric(16, 10))
            .show(view, |view| {
                view.label(egui::RichText::new(message).size(18.).strong().color(color));
            });
    });
}

fn map_target_available(battle: &Battle, ui: &Interface) -> bool {
    if ui.barrier_sale.is_some() {
        return ui.placement_preview.is_some();
    }
    match (ui.placement, ui.placement_preview) {
        (Some(kind), Some(_)) if kind.is_barrier() => ui
            .barrier_preview
            .as_ref()
            .is_some_and(|line| line.status == BarrierLineStatus::Clear),
        (Some(trap), Some(point)) => battle.can_place_trap(trap, point),
        (Some(_), None) => false,
        (None, _) => match ui.hovered.filter(|target| target.accessible(battle)) {
            Some(FortTarget::Site(_)) => true,
            Some(FortTarget::Trap(id)) => {
                battle.phase == Phase::Day
                    && battle.trap(id).is_some_and(|trap| trap.kind.is_barrier())
            }
            Some(
                FortTarget::Mount(_)
                | FortTarget::Antenna
                | FortTarget::WallBuild(_)
                | FortTarget::Watchtower(_)
                | FortTarget::Searchlight(_)
                | FortTarget::Speaker(_)
                | FortTarget::Repair(_),
            )
            | None => false,
        },
    }
}

pub(crate) struct BarrierSaleSelection {
    pub(crate) start: u64,
    pub(crate) end: u64,
    pub(crate) locked: bool,
    pub(crate) quote: BarrierSale,
}

impl BarrierSaleSelection {
    pub(crate) fn extend(&mut self, battle: &Battle, end: u64) -> bool {
        if self.end != end {
            let Some(quote) = battle.barrier_sale(self.start, end) else {
                return false;
            };
            self.end = end;
            self.quote = quote;
        }
        true
    }
}

fn theme(ctx: &egui::Context) {
    ctx.global_style_mut(|style| {
        style.interaction.selectable_labels = false;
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
    [current, next]: [Option<(egui::TextureId, Vec2)>; 2],
    wordmark: Option<(egui::TextureId, egui::Vec2)>,
    ui: &Interface,
    layer: egui::LayerId,
) {
    let Some(slides) = &ui.loading_slideshow else {
        return;
    };
    ctx.request_repaint();
    let mut painter = ctx.layer_painter(layer);
    painter.set_opacity(1. - smoothstep(slides.reveal_elapsed / LOADING_REVEAL));
    let painter = &painter;
    let current = current.or(ui.side_art[slides.side.index()]);
    if current.is_some() {
        cover(painter, vp, current, 1.);
    } else {
        painter.rect_filled(vp, 0, Color32::from_rgb(14, 17, 15));
    }
    if let Some((start, _)) = slides.fade {
        cover(
            painter,
            vp,
            next,
            smoothstep((slides.elapsed - start) / LOADING_COVER_FADE),
        );
    }
    shade(painter, vp, 0.13, 0.87);
    let scale = (vp.height() / 760.).clamp(0.7, 1.2);
    let x = vp.center().x;
    let y = vp.bottom() - 117. * scale;
    paint_wordmark(
        painter,
        Pos2::new(x, y - 53. * scale),
        "OUTPOST",
        wordmark,
        egui::vec2((198. * scale).min(vp.width() * 0.5), 66. * scale),
    );
    let bar = Rect::from_center_size(
        Pos2::new(x, y),
        egui::vec2((560. * scale).min(vp.width() - 50.), 6. * scale),
    );
    painter.rect_filled(bar, 3, Color32::from_rgb(53, 61, 55));
    let progress = slides.displayed_progress;
    if progress > 0. {
        let filled = Rect::from_min_size(bar.min, egui::vec2(bar.width() * progress, bar.height()));
        painter.rect_filled(filled, 3, ACCENT);
    }
    let message = if let Some(error) = &ui.error {
        format!("Loading interrupted · {error}")
    } else {
        format!(
            "Loading battlefield assets…  {:.0}%",
            (progress * 100.).floor()
        )
    };
    let message = painter.layout(
        message,
        FontId::proportional(15. * scale),
        INK,
        vp.width() - 2. * crate::ui::mobile::INSET,
    );
    let center = Pos2::new(x, y + 22. * scale);
    painter.galley(center - message.size() / 2., message, INK);
}

pub(crate) fn scrollbar_cursor<T>(view: &egui::Ui, scroll: egui::scroll_area::ScrollAreaOutput<T>) {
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
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, title));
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
    let h = if crate::ui::mobile::compact(ui.ctx().content_rect()) && enabled {
        h.max(crate::ui::mobile::TAP_HEIGHT)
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
    fn shelter_transfers_at_the_soldier_limit_keep_the_armory_quiet() {
        let mut battle = Battle::new(false);
        battle.assign(Job::Research, u32::MAX);
        for _ in 0..220 {
            battle.tick(0.05);
        }
        battle.sounds.clear();
        let mut ui = Interface {
            selected: Some(FortTarget::Site(Site::Shelter)),
            ..default()
        };
        let researchers = battle.assigned(Job::Research);
        let armorers = battle.assigned(Job::Armory);
        ui.edit_shelter(&mut battle, Job::Research, researchers - 2);
        ui.edit_shelter(&mut battle, Job::Armory, armorers + 2);
        ui.escape(Phase::Day);
        ui.commit_closed_shelter(&mut battle);
        assert_eq!(battle.assigned(Job::Research), researchers - 2);
        assert_eq!(battle.assigned(Job::Armory), armorers + 2);
        assert_eq!(battle.assigned(Job::Soldiers), 1);
        battle.tick(0.05);
        assert_eq!(battle.guards.len(), 1);
        assert_eq!(battle.armory_door_opening(), 0.);
        assert!(battle.sounds.is_empty());
    }

    #[test]
    fn shelter_commits_before_the_night_checkpoint_or_lan_ready_order() {
        for lan in [false, true] {
            let mut battle = Battle::siege(Side::Outpost);
            battle.lan = lan;
            battle.lan_guest = lan;
            let mut ui = Interface {
                selected: Some(FortTarget::Site(Site::Shelter)),
                ..default()
            };
            let soldiers = battle.assigned(Job::Soldiers);
            ui.edit_shelter(&mut battle, Job::Armory, 0);
            ui.edit_shelter(&mut battle, Job::Armory, 3);
            assert!(battle.pending_actions.is_empty());
            ui.begin_night(&mut battle);
            assert!(ui.selected.is_none());
            assert_eq!(battle.assigned(Job::Soldiers), soldiers + 1);
            if lan {
                assert!(matches!(
                    battle.pending_actions.as_slice(),
                    [
                        PlayerOrder::Outpost(FortOrder::Assign(Job::Armory, 3)),
                        PlayerOrder::Ready(true)
                    ]
                ));
            } else {
                assert_eq!(battle.guards.len(), (soldiers + 1) as usize);
                let checkpoint = ui.night_checkpoint(&battle).unwrap();
                let day: Battle = ciborium::from_reader(checkpoint.snapshot.as_slice()).unwrap();
                assert_eq!(day.assigned(Job::Soldiers), soldiers + 1);
            }
        }
    }

    #[test]
    fn loading_bar_finishes_over_the_cover_before_the_game_fades_in() {
        use bevy::{asset::AssetPlugin, ecs::system::RunSystemOnce};

        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_resource::<LoadingOpeners>()
            .init_resource::<Interface>()
            .insert_resource(Battle::siege(Side::Outpost));
        let world = app.world_mut();
        world.run_system_once(start_loading_slideshow).unwrap();
        let ctx = egui::Context::default();
        let viewport = Rect::from_min_size(Pos2::ZERO, egui::vec2(1200., 760.));
        let texture = egui::TextureId::User(1);
        let image = Some((texture, Vec2::new(1200., 760.)));
        let frame = |ui: &Interface| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(viewport),
                    ..default()
                },
                |view| {
                    draw_loading(
                        view.ctx(),
                        viewport,
                        [image, None],
                        None,
                        ui,
                        egui::LayerId::background(),
                    );
                },
            );
            output.textures_delta.clear();
            let width = output
                .shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::Shape::Rect(rect) if rect.fill == ACCENT => Some(rect.rect.width()),
                    _ => None,
                });
            let alpha = output
                .shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::Shape::Mesh(mesh) if mesh.texture_id == texture => {
                        Some(mesh.vertices[0].color.a())
                    }
                    _ => None,
                })
                .unwrap_or(0);
            (alpha, width)
        };

        assert_eq!(frame(world.resource::<Interface>()), (255, None));
        world
            .resource_mut::<Time<Real>>()
            .advance_by(Duration::from_millis(20));
        world.resource_mut::<Interface>().loading_progress = 0.3;
        for _ in 0..3 {
            world.run_system_once(animate_loading).unwrap();
        }
        assert_eq!(frame(world.resource::<Interface>()), (255, Some(168.)));
        world.resource_mut::<Interface>().loading_progress = 1.;
        world.run_system_once(animate_loading).unwrap();
        let (alpha, width) = frame(world.resource::<Interface>());
        assert_eq!(alpha, 255);
        assert!(width.is_some_and(|width| width > 168. && width < 560.));
        for _ in 0..5 {
            world.run_system_once(animate_loading).unwrap();
            if frame(world.resource::<Interface>()).1 == Some(560.) {
                break;
            }
        }
        assert_eq!(frame(world.resource::<Interface>()), (255, Some(560.)));
        for _ in 0..8 {
            world.run_system_once(animate_loading).unwrap();
        }
        assert!((1..255).contains(&frame(world.resource::<Interface>()).0));
        for _ in 0..10 {
            world.run_system_once(animate_loading).unwrap();
        }
        assert!(world.resource::<Interface>().loading_slideshow.is_none());
    }

    #[test]
    fn loading_covers_start_and_rotate_within_each_faction_without_repeating() {
        use bevy::{
            asset::{AssetApp, AssetPlugin},
            ecs::system::RunSystemOnce,
        };
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_resource::<LoadingOpeners>()
            .init_resource::<Interface>();

        let world = app.world_mut();
        let frame = |world: &mut World, millis| {
            world
                .resource_mut::<Time<Real>>()
                .advance_by(Duration::from_millis(millis));
            world.run_system_once(animate_loading).unwrap();
            let slides = world
                .resource::<Interface>()
                .loading_slideshow
                .as_ref()
                .unwrap();
            (slides.current, slides.fade)
        };
        for side in Side::ALL {
            world.insert_resource(Battle::siege(side));
            let mut last_opener = None;
            for _ in 0..2 {
                let preloaded = world.resource::<LoadingOpeners>().0[side.index()]
                    .each_ref()
                    .map(|cover| cover.image.id());
                world.run_system_once(start_loading_slideshow).unwrap();
                let slides = world
                    .resource::<Interface>()
                    .loading_slideshow
                    .as_ref()
                    .unwrap();
                assert_eq!(slides.side, side);
                assert_eq!(slides.current, 0);
                assert_eq!(slides.covers[0].image.id(), preloaded[0]);
                assert_eq!(slides.covers[1].image.id(), preloaded[1]);
                assert_ne!(Some(slides.covers[0].index), last_opener);
                last_opener = Some(slides.covers[0].index);
                let paths = LOADING_COVERS[side.index()];
                let mut indexes: Vec<_> = slides.covers.iter().map(|cover| cover.index).collect();
                indexes.sort_unstable();
                assert_eq!(indexes, (0..paths.len()).collect::<Vec<_>>());
                for cover in &slides.covers {
                    assert_eq!(
                        cover.image.path().unwrap().path(),
                        image_path(paths[cover.index])
                    );
                }
                let ids: Vec<_> = slides.covers.iter().map(|cover| cover.image.id()).collect();

                // Only the two preloaded covers have arrived. Keep rotating while
                // the remaining illustrations are waiting for the asset server.
                let mut images = world.resource_mut::<Assets<Image>>();
                for id in &ids {
                    images.remove(*id);
                }
                for id in &preloaded {
                    images.insert(*id, Image::default()).unwrap();
                }
                assert_eq!(frame(world, 1999), (0, None));
                assert_eq!(frame(world, 1), (0, Some((2., 1))));
                assert_eq!(frame(world, 450), (1, None));
                assert_eq!(frame(world, 1549), (1, None));
                assert_eq!(frame(world, 1), (1, Some((4., 0))));
                assert_eq!(frame(world, 450), (0, None));

                // When another cover arrives, it joins the rotation.
                world
                    .resource_mut::<Assets<Image>>()
                    .insert(ids[3], Image::default())
                    .unwrap();
                assert_eq!(frame(world, 1550), (0, Some((6., 1))));
                assert_eq!(frame(world, 450), (1, None));
                assert_eq!(frame(world, 1550), (1, Some((8., 3))));
                assert_eq!(frame(world, 450), (3, None));
            }
        }
    }

    #[test]
    fn expedition_garage_opens_and_closes_once_per_crew() {
        for jeep in [false, true] {
            for movement in [
                ExpeditionMovement::Departure {
                    route: Route::Scout,
                    jeep,
                },
                ExpeditionMovement::Return(ExpeditionReturn {
                    route: Route::Scout,
                    jeep,
                    crew: 2,
                    lost: 0,
                    ammo_spent: Route::Scout.spec().ammo,
                    fuel_spent: None,
                    recruits: 0,
                    resources: [0; 3],
                    technology: None,
                }),
            ] {
                let mut ui = Interface::default();
                ui.expedition_animations
                    .push_back(ExpeditionAnimation::new(movement));
                let opening = |ui: &Interface| {
                    ui.expedition_animations
                        .front()
                        .map_or(0., ExpeditionAnimation::garage_opening)
                };
                let mut sounds = Vec::new();
                assert_eq!(opening(&ui), 0.);
                let mut fully_open = false;
                for _ in 0..(12 * 60) {
                    ui.advance_expeditions(1. / 60., &mut sounds);
                    fully_open |= opening(&ui) == 1.;
                }
                assert!(fully_open);
                assert_eq!(opening(&ui), 0.);
                assert!(matches!(
                    sounds.as_slice(),
                    [
                        Sound::Door { opening: true },
                        Sound::Door { opening: false }
                    ]
                ));
            }
        }
    }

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
        assert_eq!(ui.advance_expeditions(1., &mut battle.sounds), Some(false));
        assert_eq!(ui.advance_expeditions(1., &mut battle.sounds), None);
        assert!(!ui.update_expedition_toasts(Duration::from_secs(8)));
        assert!(ui.expedition_toasts.is_empty());

        assert_eq!(ui.advance_expeditions(5., &mut battle.sounds), None);
        assert!(ui.expedition_animations.is_empty());
        assert!(ui.update_expedition_toasts(Duration::from_secs(13)));
        assert_eq!(ui.expedition_toasts.len(), 1);
        assert!(!ui.update_expedition_toasts(Duration::from_millis(22_999)));
        assert_eq!(ui.expedition_toasts.len(), 1);
        assert!(!ui.update_expedition_toasts(Duration::from_secs(23)));
        assert!(ui.expedition_toasts.is_empty());
    }

    #[test]
    fn retry_restores_the_preparation_day_and_replay_starts_a_fresh_campaign() {
        use bevy::ecs::world::CommandQueue;

        let mut ui = Interface::default();
        let mut battle = Battle::siege(Side::Outpost);
        ui.begin_night(&mut battle);
        let hive = battle.hive.as_mut().unwrap();
        hive.spawned = hive.wave.len();
        battle.time = battle.duration;
        battle.tick(crate::combat::MAX_STEP);
        assert_eq!((battle.phase, battle.night), (Phase::Day, 2));

        battle.scrap = 300;
        battle.build_fence();
        assert!(battle.fence.built);
        let supplies = (battle.ammo, battle.fuel, battle.scrap);
        ui.begin_night(&mut battle);
        let wave = battle.hive.as_ref().unwrap().wave.clone();
        battle.phase = Phase::Lost;
        battle.ammo = 0;
        battle.fence.built = false;

        let mut world = World::new();
        let mut queue = CommandQueue::default();
        let mut next = NextState::default();
        ui.retry_night(&battle, &mut Commands::new(&mut queue, &world), &mut next);
        assert!(matches!(next, NextState::Pending(Screen::Loading)));
        queue.apply(&mut world);
        let mut day = world.remove_resource::<Battle>().unwrap();
        assert_eq!((day.phase, day.night), (Phase::Day, 2));
        assert_eq!((day.ammo, day.fuel, day.scrap), supplies);
        assert!(day.fence.built);
        assert_eq!(day.night_reports().len(), 1);

        ui.begin_night(&mut day);
        assert_eq!(day.hive.as_ref().unwrap().wave, wave);
        day.phase = Phase::Lost;
        next = NextState::default();
        ui.replay_solo(&day, &mut Commands::new(&mut queue, &world), &mut next);
        assert!(matches!(next, NextState::Pending(Screen::Loading)));
        queue.apply(&mut world);
        let fresh = world.resource::<Battle>();
        assert_eq!((fresh.phase, fresh.night), (Phase::Day, 1));
        assert_eq!(fresh.local_side, Side::Outpost);
        assert!(fresh.hive.is_some());
        assert!(!fresh.fence.built);
        assert!(fresh.night_reports().is_empty());
        assert!(!ui.can_retry_night(&day));
    }

    #[test]
    fn hive_retry_restores_refundable_brood_and_replay_starts_a_new_colony() {
        use crate::hive::Order;
        use bevy::ecs::world::CommandQueue;

        let mut ui = Interface::default();
        let mut battle = Battle::siege(Side::Hive);
        ui.begin_night(&mut battle);
        let hive = battle.hive.as_mut().unwrap();
        hive.spawned = hive.wave.len();
        battle.time = battle.duration;
        battle.tick(crate::combat::MAX_STEP);
        assert_eq!((battle.phase, battle.night), (Phase::Day, 2));
        let hive = battle.hive.as_ref().unwrap();
        let supplies = hive.resources;
        let hatch = hive.hatch_for_purchase(Kind::DustMite);
        assert!(battle.issue(PlayerOrder::Hive(Order::AddBrood(hatch, 1))));
        let prepared = ron::to_string(&battle).unwrap();
        ui.begin_night(&mut battle);
        assert_eq!(
            battle.hive.as_ref().unwrap().refundable_brood(hatch.kind),
            0
        );
        battle.phase = Phase::Lost;

        let mut world = World::new();
        let mut queue = CommandQueue::default();
        let mut next = NextState::default();
        ui.retry_night(&battle, &mut Commands::new(&mut queue, &world), &mut next);
        assert!(matches!(next, NextState::Pending(Screen::Loading)));
        queue.apply(&mut world);
        let mut day = world.remove_resource::<Battle>().unwrap();
        assert_eq!(ron::to_string(&day).unwrap(), prepared);
        assert!(day.issue(PlayerOrder::Hive(Order::UndoBroodPurchases)));
        assert_eq!(day.hive.as_ref().unwrap().resources, supplies);

        next = NextState::default();
        ui.replay_solo(&battle, &mut Commands::new(&mut queue, &world), &mut next);
        assert!(matches!(next, NextState::Pending(Screen::Loading)));
        queue.apply(&mut world);
        let fresh = world.resource::<Battle>();
        assert_eq!(
            (fresh.local_side, fresh.phase, fresh.night),
            (Side::Hive, Phase::Day, 1)
        );
        assert_eq!(fresh.hive.as_ref().unwrap().army_kind(Kind::WoodAnt), 5);
        assert!(fresh.night_reports().is_empty());
        assert!(!ui.can_retry_night(&battle));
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
                assert_eq!(ui.advance_expeditions(1., &mut battle.sounds), Some(true));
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
    fn titles_use_the_arrow_and_interactive_widgets_keep_their_cursors() {
        use egui::{CursorIcon, Event, RawInput};

        let ctx = egui::Context::default();
        let mut address = String::new();
        let mut frame = |events| {
            let mut centers = [Pos2::ZERO; 4];
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(400., 400.))),
                    events,
                    ..Default::default()
                },
                |root| {
                    theme(root.ctx());
                    egui::Area::new(Id::new("cursor-test"))
                        .fixed_pos(Pos2::ZERO)
                        .show(root.ctx(), |view| {
                            centers = [
                                view.heading("Land mine").rect.center(),
                                view.label("Minimum trigger size")
                                    .on_hover_text("Applies to every mine")
                                    .rect
                                    .center(),
                                view.button("Sell").rect.center(),
                                view.text_edit_singleline(&mut address).rect.center(),
                            ];
                        });
                },
            );
            output.textures_delta.clear();
            (output.platform_output.cursor_icon, centers)
        };
        frame(vec![]);
        let (_, centers) = frame(vec![]);
        for (pos, expected) in centers.into_iter().zip([
            CursorIcon::Default,
            CursorIcon::Default,
            CursorIcon::PointingHand,
            CursorIcon::Text,
        ]) {
            assert_eq!(frame(vec![Event::PointerMoved(pos)]).0, expected);
        }
    }

    #[test]
    fn hover_only_equipment_does_not_use_the_map_pointer_cursor() {
        use crate::combat::WallEquipment;
        use crate::outposts::{fort::ANTENNA_POS, research::Research};

        let mut battle = Battle::new(false);
        let slot = battle
            .mounts
            .iter()
            .position(|mount| mount.gun.is_some())
            .unwrap();
        let mut ui = Interface {
            hovered: Some(FortTarget::Mount(slot)),
            ..Default::default()
        };

        assert!(!map_target_available(&battle, &ui));

        battle.mounts[slot].gun = None;
        assert!(!map_target_available(&battle, &ui));

        battle.scrap = 200;
        battle.mark_researched(Research::BroadcastAntenna);
        battle.mark_researched(Research::GuardTowers);
        battle.mark_researched(Research::SearchlightDesign);
        let mut tiles = WallEquipment::tiles();
        let tower_tile = tiles.next().unwrap();
        let light_tile = tiles.next().unwrap();
        assert!(battle.place_wall_equipment(WallEquipment::Watchtower, tower_tile));
        assert!(battle.place_wall_equipment(WallEquipment::Searchlight, light_tile));
        for (target, position) in [
            (FortTarget::Antenna, ANTENNA_POS),
            (
                FortTarget::Watchtower(tower_tile),
                WallEquipment::Watchtower.position(tower_tile),
            ),
            (
                FortTarget::Searchlight(light_tile),
                WallEquipment::Searchlight.position(light_tile),
            ),
        ] {
            ui.hovered = FortTarget::at(&battle, position, false);
            assert_eq!(ui.hovered, Some(target));
            assert!(!map_target_available(&battle, &ui));
        }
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
    fn begin_night_click_starts_both_factions_with_a_preparation_panel_open() {
        use crate::ui::hive::Chamber;

        for size in [[1360., 850.], [390., 740.]] {
            for side in Side::ALL {
                for overview in [false, true] {
                    let ctx = egui::Context::default();
                    let vp = Rect::from_min_size(Pos2::ZERO, size.into());
                    let mut battle = Battle::siege(side);
                    battle.hive.as_mut().unwrap().grant_brood(1);
                    let mut ui = Interface {
                        enemy_overview_open: overview,
                        selected: (!overview && side == Side::Outpost)
                            .then_some(FortTarget::Site(Site::Shelter)),
                        hive_chamber: (!overview && side == Side::Hive)
                            .then_some(Chamber::Hatchery),
                        ..Default::default()
                    };
                    let mut world = World::new();
                    let mut commands = world.commands();
                    let mut next = NextState::default();
                    let mut frame = |events| {
                        let mut output = ctx.run_ui(
                            egui::RawInput {
                                screen_rect: Some(vp),
                                events,
                                ..Default::default()
                            },
                            |view| match side {
                                Side::Outpost => {
                                    hud::draw(
                                        view.ctx(),
                                        vp,
                                        &mut battle,
                                        &mut ui,
                                        &mut next,
                                        &mut commands,
                                    );
                                }
                                Side::Hive => {
                                    crate::ui::hive::play(view.ctx(), vp, &mut battle, &mut ui)
                                }
                            },
                        );
                        output.textures_delta.clear();
                        (output.shapes, battle.phase)
                    };
                    frame(vec![]);
                    let (shapes, phase) = frame(vec![]);
                    assert_eq!(phase, Phase::Day);
                    let pos = shapes
                        .iter()
                        .find_map(|clipped| match &clipped.shape {
                            egui::Shape::Text(text) if text.galley.text() == "Begin Night" => {
                                Some(text.visual_bounding_rect().center())
                            }
                            _ => None,
                        })
                        .unwrap();
                    let pointer = |pressed| egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    };
                    frame(vec![egui::Event::PointerMoved(pos), pointer(true)]);
                    assert_eq!(
                        frame(vec![pointer(false)]).1,
                        Phase::Night,
                        "{side:?} {size:?} overview={overview}"
                    );
                    assert!(!ui.game_paused(Phase::Night));
                    assert!(
                        !ui.overview_open() && ui.selected.is_none() && ui.hive_chamber.is_none()
                    );
                }
            }
        }
    }

    #[test]
    fn an_empty_hive_army_must_recruit_before_beginning_the_night() {
        use crate::hive::Order;

        let mut ui = Interface::default();
        ui.menu.autosave = true;
        let mut battle = Battle::siege(Side::Hive);
        battle.hive = Some(Default::default());
        let ctx = egui::Context::default();
        let viewport = Rect::from_min_size(Pos2::ZERO, egui::vec2(390., 740.));
        let frame = |battle: &Battle, events| {
            let mut clicked = false;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(viewport),
                    events,
                    ..Default::default()
                },
                |view| clicked |= crate::ui::hud::night_button(view.ctx(), battle),
            );
            output.textures_delta.clear();
            (output, clicked)
        };
        let click_night = |battle: &Battle| {
            frame(battle, vec![]);
            let (output, _) = frame(battle, vec![]);
            let pos = output
                .shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::Shape::Text(text) if text.galley.text() == "Begin Night" => {
                        Some(text.visual_bounding_rect().center())
                    }
                    _ => None,
                })
                .unwrap();
            let event = |pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            frame(battle, vec![egui::Event::PointerMoved(pos), event(true)]);
            frame(battle, vec![event(false)]).1
        };
        frame(&battle, vec![]);
        let (output, _) = frame(&battle, vec![]);
        assert!(output.shapes.iter().any(|clipped| {
            matches!(&clipped.shape, egui::Shape::Text(text) if text.galley.text() == "Recruit at least one brood")
        }));
        assert!(!click_night(&battle));
        ui.advance_phase(&mut battle, 0.);
        ui.begin_night(&mut battle);
        assert_eq!((battle.phase, battle.night), (Phase::Day, 1));
        assert!(!ui.can_retry_night(&battle));
        assert!(!ui.take_dawn_autosave(&battle));

        let hatch = battle
            .hive
            .as_ref()
            .unwrap()
            .hatch_for_purchase(Kind::WoodAnt);
        assert!(battle.issue(PlayerOrder::Hive(Order::AddBrood(hatch, 1))));
        assert!(click_night(&battle));
        ui.begin_night(&mut battle);
        assert_eq!((battle.phase, battle.night), (Phase::Night, 1));
        let hive = battle.hive.as_mut().unwrap();
        assert_eq!(hive.wave.len(), 1);
        hive.spawned = hive.wave.len();
        battle.tick(crate::combat::MAX_STEP);
        assert_eq!((battle.phase, battle.night), (Phase::Day, 2));
        assert_eq!(battle.time, battle.duration);
        assert!(ui.take_dawn_autosave(&battle));
        assert!(!ui.take_dawn_autosave(&battle));
    }

    #[test]
    fn pausing_the_hive_freezes_colony_creatures_until_resume() {
        use crate::hive::animation::ColonySheet;
        use egui::{Shape, TextureId, load::SizedTexture};

        let ctx = egui::Context::default();
        let vp = Rect::from_min_size(Pos2::ZERO, egui::vec2(1360., 850.));
        let mut battle = Battle::siege(Side::Hive);
        battle.hive.as_mut().unwrap().grant_brood(1);
        let [worker, queen, egg, brood, heavy, pool] = [1, 2, 3, 4, 5, 6].map(TextureId::User);
        let mut ui = Interface {
            hive_worker: Some(SizedTexture::new(worker, [2304., 768.])),
            hive_queen: Some(SizedTexture::new(queen, [900., 450.])),
            hive_egg: Some(SizedTexture::new(egg, [96., 114.])),
            hive_culture_chamber: Some(pool),
            ..Default::default()
        };
        for (texture, sheet) in [(brood, ColonySheet::REGULAR), (heavy, ColonySheet::HEAVY)] {
            let count = if sheet.first == 0 {
                ColonySheet::HEAVY.first
            } else {
                crate::ui::assets::COLONY_BROOD_KINDS.len() - sheet.first
            };
            let (width, height) = sheet.dimensions(count);
            let sprite = Some(SizedTexture::new(texture, [width as f32, height as f32]));
            if sheet.first == 0 {
                ui.hive_brood = sprite;
            } else {
                ui.hive_heavy = sprite;
            }
        }

        let mut wall_time = 0.;
        let mut frame = |ui: &mut Interface, battle: &mut Battle, dt: f32| {
            wall_time += f64::from(dt);
            ui.advance_phase(battle, dt);
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(vp),
                    time: Some(wall_time),
                    ..default()
                },
                |view| crate::ui::hive::play(view.ctx(), vp, battle, ui),
            );
            output.textures_delta.clear();
            output
                .shapes
                .into_iter()
                .filter_map(|clipped| match clipped.shape {
                    Shape::Mesh(mesh)
                        if [worker, queen, egg, brood, heavy, pool].contains(&mesh.texture_id) =>
                    {
                        Some(mesh)
                    }
                    _ => None,
                })
                .collect::<Vec<_>>()
        };

        frame(&mut ui, &mut battle, 0.);
        // Pause while the queen and the colony are growing and the pool is opening.
        let hive = battle.hive.as_mut().unwrap();
        hive.nests = 3;
        hive.apply_cheat(true);
        frame(&mut ui, &mut battle, 0.05);
        let moving = frame(&mut ui, &mut battle, 0.05);
        let before = frame(&mut ui, &mut battle, 0.05);
        assert!(moving != before);
        for texture in [worker, queen, egg, brood, heavy, pool] {
            assert!(before.iter().any(|mesh| mesh.texture_id == texture));
        }

        ui.escape(Phase::Day);
        assert!(ui.game_paused(Phase::Day));
        for dt in [0.05, 2., 10.] {
            assert!(
                frame(&mut ui, &mut battle, dt) == before,
                "paused creatures moved"
            );
        }
        ui.escape(Phase::Day);
        assert!(!ui.game_paused(Phase::Day));
        assert!(frame(&mut ui, &mut battle, 0.) == before);
        assert!(frame(&mut ui, &mut battle, 0.05) != before);
        assert!((ui.hive_animation_time - 0.20).abs() < 0.0001);
    }

    #[test]
    fn hive_dawn_reveals_the_new_colony_with_its_queen_in_place() {
        let ctx = egui::Context::default();
        let vp = Rect::from_min_size(Pos2::ZERO, egui::vec2(1360., 850.));
        let mut battle = Battle::siege(Side::Hive);
        let mut ui = Interface::default();
        let [starter, growing, queen] = [1, 2, 3].map(egui::TextureId::User);
        ui.chamber_art[0] = Some(starter);
        ui.chamber_art[1] = Some(growing);
        ui.hive_queen = Some(egui::load::SizedTexture::new(queen, [900., 450.]));
        battle.night = 3;

        let frame = |ui: &mut Interface, battle: &mut Battle, dt| {
            ui.advance_phase(battle, dt);
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(vp),
                    ..default()
                },
                |view| {
                    crate::ui::hive::play(view.ctx(), vp, battle, ui);
                    ui.draw_hive_dawn(view.ctx());
                },
            );
            output.textures_delta.clear();
            output
        };
        let mesh_alpha = |frame: &egui::FullOutput, texture| {
            frame
                .shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::Shape::Mesh(mesh) if mesh.texture_id == texture => {
                        Some(mesh.vertices[0].color.a())
                    }
                    _ => None,
                })
        };
        let fade_alpha = |frame: &egui::FullOutput| {
            frame
                .shapes
                .last()
                .and_then(|clipped| match &clipped.shape {
                    egui::Shape::Rect(rect) if rect.rect == vp && rect.fill.r() == 0 => {
                        Some(rect.fill.a())
                    }
                    _ => None,
                })
        };
        let before_night = frame(&mut ui, &mut battle, 0.);
        assert_eq!(mesh_alpha(&before_night, starter), Some(255));
        assert_eq!(mesh_alpha(&before_night, queen), Some(255));
        assert_eq!(fade_alpha(&before_night), None);

        battle.start_night();
        let night = frame(&mut ui, &mut battle, 0.);
        assert_eq!(mesh_alpha(&night, queen), None);
        battle.hive.as_mut().unwrap().end_wave();
        battle.time = battle.duration;
        battle.tick(crate::combat::MAX_STEP);
        assert_eq!((battle.phase, battle.night), (Phase::Day, 4));

        frame(&mut ui, &mut battle, 0.);
        let fading_out = frame(&mut ui, &mut battle, HIVE_DAWN_FADE / 2.);
        assert_eq!(fade_alpha(&fading_out), Some(128));
        assert_eq!(mesh_alpha(&fading_out, queen), None);
        ui.begin_night(&mut battle);
        assert_eq!(battle.phase, Phase::Day);

        // Even a long frame switches views under a fully opaque cover.
        let covered = frame(&mut ui, &mut battle, HIVE_DAWN_FADE);
        assert_eq!(fade_alpha(&covered), Some(255));
        for dt in [HIVE_DAWN_FADE / 2.; 3] {
            let colony = frame(&mut ui, &mut battle, dt);
            assert_eq!(mesh_alpha(&colony, growing), Some(255));
            assert_eq!(mesh_alpha(&colony, queen), Some(255));
            assert_eq!(mesh_alpha(&colony, starter), None);
            assert_eq!(fade_alpha(&colony), ui.hive_dawn_active().then_some(128));
        }
        assert!(!ui.gameplay_blocked());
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

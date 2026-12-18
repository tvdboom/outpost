use bevy::{prelude::*, window::PrimaryWindow};
use bevy_egui::{EguiContext, EguiFullOutput, PrimaryEguiContext, egui};
use bevy_kira_audio::{
    Audio, AudioChannel, AudioControl, AudioEasing, AudioInstance, AudioSource, AudioTween,
    PlaybackState,
};
use std::time::Duration;

use crate::{
    Screen,
    combat::{Battle, Gun, Phase, Resupply, Sound},
    hive::{BROOD_SIZE_SCALE, Side},
    outposts::fort::ARMORY_DOORS,
    ui::{
        assets::{Art, Covers},
        interface::{Interface, PHASE_TRANSITION},
        scene::zoom_limits,
    },
    utils::math::smoothstep,
};

const MAX_EFFECT_VOICES: usize = 24;
const MAX_BATTLE_VOICES: usize = 16;
const MAX_MOVEMENT_VOICES: usize = 4;
const MAX_VOICES_PER_EFFECT: usize = 5;
const BATTLE_HEADROOM_DB: f32 = 6.;
const MIN_SPATIAL_LEVEL: f32 = 0.015;
const UI_CLICK_OVERRIDE: &str = "ui-click-override";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum UiClick {
    #[default]
    Silent,
    Normal,
    Muting,
}

#[derive(Resource)]
pub(crate) struct DayMusic;

#[derive(Resource)]
pub(crate) struct NightMusic;

#[derive(Resource)]
pub(crate) struct PhaseCue;

#[derive(Default)]
pub(crate) struct MusicPlayback {
    day_instance: Option<Handle<AudioInstance>>,
    night_instance: Option<Handle<AudioInstance>>,
    last_gain: Option<f32>,
    last_phase: Option<Phase>,
    last_cue_gain: Option<f32>,
    phase_crossfade: bool,
}

#[derive(Default, Resource)]
pub(crate) struct EffectsPlayback {
    voices: Vec<EffectVoice>,
}

struct EffectVoice {
    source: AssetId<AudioSource>,
    instance: Handle<AudioInstance>,
    base: f32,
    positioned: Option<PositionedEffect>,
    applied_gain: f32,
    applied_pan: f32,
    fixed_gain: bool,
}

#[derive(Clone, Copy)]
struct PositionedEffect {
    pos: Vec2,
    movement: bool,
}

struct SpatialMix {
    level: f32,
    pan: f32,
}

impl Default for SpatialMix {
    fn default() -> Self {
        Self { level: 1., pan: 0. }
    }
}

struct BattleListener {
    center: Vec2,
    range: f32,
    level: f32,
    half_width: f32,
}

impl BattleListener {
    fn new(center: Vec2, scale: f32, viewport: Vec2) -> Self {
        let (nearest, farthest) = zoom_limits(viewport);
        let wide = ((scale - nearest) / (farthest - nearest).max(f32::EPSILON)).clamp(0., 1.);
        Self {
            center,
            range: 520. + 2280. * wide,
            level: 1.24 * 0.25_f32.powf(wide),
            half_width: (viewport.x * scale * 0.5).max(1.),
        }
    }

    fn mix(&self, pos: Vec2) -> SpatialMix {
        let offset = pos - self.center;
        // Keep the focus area clear and taper quickly once a source leaves it.
        let falloff = smoothstep((offset.length() - 105.) / (self.range - 105.));
        SpatialMix {
            level: self.level * (1. - falloff).powi(2),
            pan: (offset.x / self.half_width).clamp(-1., 1.) * 0.68,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum AudioMode {
    Muted,
    #[default]
    Effects,
    Music,
}

pub(crate) struct AudioSettings {
    mode: AudioMode,
    unmuted_mode: AudioMode,
    master: f32,
    pub effects: f32,
    pub music: f32,
}

impl Default for AudioSettings {
    fn default() -> Self {
        let mode = if cfg!(not(target_arch = "wasm32"))
            && std::env::var_os("OUTPOST_MUTE").is_some_and(|value| value == "1")
        {
            AudioMode::Muted
        } else {
            AudioMode::default()
        };
        Self {
            mode,
            unmuted_mode: AudioMode::default(),
            master: 1.,
            effects: 0.58,
            music: 0.65,
        }
    }
}

impl AudioSettings {
    pub(crate) fn mode(&self) -> AudioMode {
        self.mode
    }

    pub(crate) fn set_mode(&mut self, mode: AudioMode) {
        self.mode = mode;
        if mode != AudioMode::Muted {
            self.unmuted_mode = mode;
        }
    }

    pub(crate) fn toggle_mute(&mut self) {
        self.set_mode(if self.mode == AudioMode::Muted {
            self.unmuted_mode
        } else {
            AudioMode::Muted
        });
    }

    pub(crate) fn master(&self) -> f32 {
        if self.mode == AudioMode::Muted {
            0.
        } else {
            self.master
        }
    }

    pub(crate) fn set_master(&mut self, volume: f32) {
        if volume == 0. {
            self.set_mode(AudioMode::Muted);
        } else {
            self.master = volume;
            self.set_mode(self.unmuted_mode);
        }
    }

    fn effects_level(&self) -> f32 {
        self.master() * self.effects
    }

    fn music_gain(&self) -> f32 {
        if self.mode != AudioMode::Music {
            -60.
        } else {
            gain(-10., self.master() * self.music)
        }
    }
}

fn gain(base: f32, level: f32) -> f32 {
    if level > 0. {
        (base + 20. * level.log10()).max(-60.)
    } else {
        -60.
    }
}

impl EffectsPlayback {
    pub(crate) fn save_success(
        &mut self,
        settings: &AudioSettings,
        covers: &Covers,
        audio: &Audio,
    ) {
        self.play(
            audio,
            &covers.save_success,
            -6.,
            settings.effects_level(),
            1.,
        );
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn connection_notice(
        &mut self,
        settings: &AudioSettings,
        covers: &Covers,
        audio: &Audio,
        connected: bool,
    ) {
        if connected {
            self.save_success(settings, covers, audio);
        } else {
            self.play(
                audio,
                &covers.connection_warning,
                -7.,
                settings.effects_level(),
                1.,
            );
        }
    }

    fn play(
        &mut self,
        audio: &Audio,
        source: &Handle<AudioSource>,
        base: f32,
        level: f32,
        rate: f64,
    ) {
        self.play_effect(audio, source, base, level, rate, None);
    }

    fn play_effect(
        &mut self,
        audio: &Audio,
        source: &Handle<AudioSource>,
        base: f32,
        level: f32,
        rate: f64,
        spatial: Option<(PositionedEffect, SpatialMix)>,
    ) {
        if level <= 0. || self.voices.len() >= MAX_EFFECT_VOICES {
            return;
        }
        let copies = self
            .voices
            .iter()
            .filter(|voice| voice.source == source.id())
            .count();
        if copies >= MAX_VOICES_PER_EFFECT {
            return;
        }

        // Soften additional copies of a clip as they stack up.
        let base = base - 10. * ((copies + 1) as f32).log10();
        let (positioned, mix) = spatial
            .map(|(positioned, mix)| (Some(positioned), mix))
            .unwrap_or_default();
        let applied_gain = gain(base, level * mix.level);
        let instance = audio
            .play(source.clone())
            .with_volume(applied_gain)
            .with_panning(mix.pan)
            .with_playback_rate(rate)
            .handle();
        self.voices.push(EffectVoice {
            source: source.id(),
            instance,
            base,
            positioned,
            applied_gain,
            applied_pan: mix.pan,
            fixed_gain: false,
        });
    }

    fn menu_click(
        &mut self,
        settings: &AudioSettings,
        covers: &Covers,
        audio: &Audio,
        click: UiClick,
    ) {
        let level = match click {
            UiClick::Silent => return,
            UiClick::Normal => settings.effects_level(),
            UiClick::Muting => settings.master * settings.effects,
        };
        let index = self.voices.len();
        self.play(audio, &covers.menu_click, -8., level, 1.);
        // Let the mute confirmation finish at the previous volume.
        if click == UiClick::Muting
            && let Some(voice) = self.voices.get_mut(index)
        {
            voice.fixed_gain = true;
        }
    }

    pub(crate) fn side_hover(
        &mut self,
        settings: &AudioSettings,
        covers: &Covers,
        audio: &Audio,
        instances: &mut Assets<AudioInstance>,
        side: Side,
    ) {
        // A new preview takes over when the pointer moves between cards.
        for voice in &self.voices {
            if covers
                .side_hover
                .iter()
                .any(|clip| clip.id() == voice.source)
                && let Some(mut instance) = instances.get_mut(&voice.instance)
                && matches!(instance.state(), PlaybackState::Playing { .. })
            {
                instance.stop(AudioTween::linear(Duration::from_millis(35)));
            }
        }
        self.play(
            audio,
            &covers.side_hover[side.index()],
            match side {
                Side::Outpost => -13.,
                Side::Hive => -10.,
            },
            settings.effects_level(),
            1.,
        );
    }

    pub(crate) fn match_result(
        &mut self,
        settings: &AudioSettings,
        art: &Art,
        audio: &Audio,
        side: Side,
    ) {
        self.play(
            audio,
            &art.result_cues[side.index()],
            -2.,
            settings.effects_level(),
            1.,
        );
    }

    pub(crate) fn mission_dispatch(
        &mut self,
        settings: &AudioSettings,
        art: &Art,
        audio: &Audio,
        side: Side,
    ) {
        self.play(
            audio,
            &art.mission_dispatch[side.index()],
            -5.,
            settings.effects_level(),
            1.,
        );
    }

    pub(crate) fn expedition(
        &mut self,
        settings: &AudioSettings,
        art: &Art,
        audio: &Audio,
        jeep: bool,
    ) {
        let source = if jeep {
            &art.expedition_jeep
        } else {
            &art.expedition_foot
        };
        self.play(audio, source, -3., settings.effects_level(), 1.);
    }

    pub(crate) fn expedition_return(&mut self, settings: &AudioSettings, art: &Art, audio: &Audio) {
        self.play(
            audio,
            &art.expedition_return,
            -6.,
            settings.effects_level(),
            1.,
        );
    }
}

pub(super) fn set_ui_click(ctx: &egui::Context, play: bool) {
    let click = if play {
        UiClick::Normal
    } else {
        UiClick::Silent
    };
    ctx.data_mut(|data| data.insert_temp(egui::Id::new(UI_CLICK_OVERRIDE), click));
}

pub(super) fn set_volume_toggle_click(ctx: &egui::Context, mode: AudioMode) {
    let click = if mode == AudioMode::Muted {
        UiClick::Muting
    } else {
        UiClick::Normal
    };
    ctx.data_mut(|data| data.insert_temp(egui::Id::new(UI_CLICK_OVERRIDE), click));
}

pub(super) fn volume_feedback(response: &egui::Response) {
    if response.drag_stopped() || (response.changed() && !response.dragged()) {
        set_ui_click(&response.ctx, true);
    }
}

fn ui_click_requested(ctx: &egui::Context, events: &[egui::output::OutputEvent]) -> UiClick {
    use egui::{Event, Key, WidgetType, output::OutputEvent};

    let override_click =
        ctx.data_mut(|data| data.remove_temp::<UiClick>(egui::Id::new(UI_CLICK_OVERRIDE)));
    if ctx.input(|input| {
        input.raw.events.iter().any(|event| {
            matches!(event, Event::Key {
                key: Key::R | Key::ArrowUp,
                pressed: true,
                modifiers,
                ..
            } if modifiers.ctrl)
        })
    }) {
        return UiClick::Silent;
    }
    override_click.unwrap_or_else(|| {
        if events.iter().any(|event| {
            matches!(event, OutputEvent::Clicked(info) if info.enabled && matches!(
                info.typ,
                WidgetType::Button
                    | WidgetType::SelectableLabel
                    | WidgetType::Checkbox
                    | WidgetType::RadioButton
                    | WidgetType::ComboBox
            ))
        }) {
            UiClick::Normal
        } else {
            UiClick::Silent
        }
    })
}

pub(crate) fn play_ui_click(
    mut contexts: Query<(&mut EguiContext, &EguiFullOutput), With<PrimaryEguiContext>>,
    ui: Res<Interface>,
    covers: Res<Covers>,
    audio: Res<Audio>,
    mut effects: ResMut<EffectsPlayback>,
) {
    if let Ok((mut context, output)) = contexts.single_mut()
        && let Some(output) = output.0.as_ref()
    {
        let click = ui_click_requested(context.get_mut(), &output.platform_output.events);
        effects.menu_click(&ui.menu.audio, &covers, &audio, click);
    }
}

pub(crate) fn update_effects_volume(
    ui: Res<Interface>,
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    audio: Res<Audio>,
    mut effects: ResMut<EffectsPlayback>,
    mut instances: ResMut<Assets<AudioInstance>>,
) {
    let level = ui.menu.audio.effects_level();
    let listener =
        window.map(|window| BattleListener::new(ui.map_center, ui.map_scale, window.size()));
    effects.voices.retain_mut(|voice| {
        let Some(mut instance) = instances.get_mut(&voice.instance) else {
            // Commands awaiting a loaded asset still occupy a voice slot.
            return audio.state(&voice.instance) == PlaybackState::Queued;
        };
        if instance.state() == PlaybackState::Stopped {
            return false;
        }
        if voice.fixed_gain {
            return true;
        }
        let mix = listener
            .as_ref()
            .zip(voice.positioned)
            .map_or_else(SpatialMix::default, |(listener, source)| {
                listener.mix(source.pos)
            });
        let target_gain = gain(voice.base, level * mix.level);
        let tween = || AudioTween::linear(Duration::from_millis(65));
        if (voice.applied_gain - target_gain).abs() >= 0.1 {
            instance.set_decibels(target_gain, tween());
            voice.applied_gain = target_gain;
        }
        if (voice.applied_pan - mix.pan).abs() >= 0.01 {
            instance.set_panning(mix.pan, tween());
            voice.applied_pan = mix.pan;
        }
        true
    });
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn update_music(
    screen: Res<State<Screen>>,
    covers: Res<Covers>,
    art: Option<Res<Art>>,
    ui: Res<Interface>,
    day_music: Res<AudioChannel<DayMusic>>,
    night_music: Res<AudioChannel<NightMusic>>,
    phase_cue: Res<AudioChannel<PhaseCue>>,
    sources: Res<Assets<AudioSource>>,
    mut instances: ResMut<Assets<AudioInstance>>,
    mut playback: Local<MusicPlayback>,
) {
    let phase = if *screen.get() == Screen::Playing {
        ui.presented_phase()
    } else {
        None
    };
    let day = *screen.get() == Screen::Menu || phase == Some(Phase::Day);
    let night = phase == Some(Phase::Night);
    let cue = art
        .as_deref()
        .and_then(|art| match (playback.last_phase, phase) {
            (Some(Phase::Day), Some(Phase::Night)) => Some(&art.dusk_cue),
            (None | Some(Phase::Night), Some(Phase::Day)) => Some(&art.dawn_cue),
            _ => None,
        });
    let cue_gain = gain(-5., ui.menu.audio.effects_level());
    if playback.last_cue_gain != Some(cue_gain) {
        phase_cue.set_volume(cue_gain);
        playback.last_cue_gain = Some(cue_gain);
    }
    if playback.last_phase != phase {
        phase_cue
            .stop()
            .fade_out(AudioTween::linear(Duration::from_millis(100)));
        if let Some(cue) = cue {
            phase_cue.play(cue.clone());
        }
        playback.phase_crossfade = cue.is_some();
        playback.last_phase = phase;
    }

    let gain = ui.menu.audio.music_gain();
    if playback.last_gain != Some(gain) {
        let tween = AudioTween::linear(Duration::from_millis(90));
        day_music.set_volume(gain).fade_in(tween.clone());
        night_music.set_volume(gain).fade_in(tween);
        playback.last_gain = Some(gain);
    }
    let crossfade = if playback.phase_crossfade {
        PHASE_TRANSITION
    } else {
        Duration::from_millis(700)
    };
    let night_fade_out = if phase == Some(Phase::Lost) {
        Duration::from_millis(160)
    } else {
        crossfade
    };
    update_music_track(
        &day_music,
        sources
            .contains(&covers.menu_music)
            .then_some(&covers.menu_music),
        day,
        &mut playback.day_instance,
        &mut instances,
        (crossfade, crossfade),
    );
    update_music_track(
        &night_music,
        sources
            .contains(&covers.night_music)
            .then_some(&covers.night_music),
        night,
        &mut playback.night_instance,
        &mut instances,
        (crossfade, night_fade_out),
    );
}

fn update_music_track<T: Resource>(
    channel: &AudioChannel<T>,
    track: Option<&Handle<AudioSource>>,
    active: bool,
    handle: &mut Option<Handle<AudioInstance>>,
    instances: &mut Assets<AudioInstance>,
    (fade_in, fade_out): (Duration, Duration),
) {
    // Ease the decibel ramps so both tracks stay audible through the crossfade.
    let fade_in = AudioTween::new(fade_in, AudioEasing::OutPowi(4));
    if let Some(mut instance) = handle.as_ref().and_then(|handle| instances.get_mut(handle))
        && let state = instance.state()
        && state != PlaybackState::Stopped
    {
        match (active, state) {
            (true, PlaybackState::Paused { .. } | PlaybackState::Pausing { .. }) => {
                instance.resume(fade_in);
            }
            (false, PlaybackState::Playing { .. } | PlaybackState::Resuming { .. }) => {
                instance.pause(AudioTween::new(fade_out, AudioEasing::InPowi(4)));
            }
            _ => {}
        }
        return;
    }

    if active
        && let Some(track) = track
        && handle
            .as_ref()
            .is_none_or(|handle| channel.state(handle) == PlaybackState::Stopped)
    {
        *handle = Some(
            channel
                .play(track.clone())
                .looped()
                .fade_in(fade_in)
                .handle(),
        );
    }
}

pub(crate) fn play_battle_sounds(
    mut battle: ResMut<Battle>,
    art: Res<Art>,
    ui: Res<Interface>,
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    audio: Res<Audio>,
    mut effects: ResMut<EffectsPlayback>,
) {
    let level = ui.menu.audio.effects_level();
    let night = battle.phase == Phase::Night;
    let outpost = battle.local_side == Side::Outpost;
    let hive_colony = battle.local_side == Side::Hive
        && ui.presented_phase().unwrap_or(battle.phase) == Phase::Day;
    let sounds = battle.sounds.drain(..);
    if level <= 0. {
        return;
    }
    let listener =
        window.map(|window| BattleListener::new(ui.map_center, ui.map_scale, window.size()));
    let mut cues = Vec::new();
    for event in sounds {
        let (source, base, rate, pos) = match event {
            Sound::Sale => {
                if outpost {
                    effects.play(&audio, &art.sale, -7., level, 1.);
                }
                continue;
            }
            Sound::Construction(construction) => {
                effects.play(
                    &audio,
                    art.construction.source(construction),
                    -7.,
                    level,
                    1.,
                );
                continue;
            }
            Sound::Resupply(supply) => {
                let source = match supply {
                    Resupply::Ammo => &art.resupply_ammo,
                    Resupply::Fuel => &art.resupply_fuel,
                };
                effects.play(&audio, source, -5., level, 1.);
                continue;
            }
            Sound::Door { .. } if hive_colony => continue,
            Sound::Door { opening } => {
                let source = if opening {
                    &art.door_open
                } else {
                    &art.door_close
                };
                let spatial = listener.as_ref().filter(|_| night).map(|listener| {
                    let pos = ARMORY_DOORS.center();
                    (
                        PositionedEffect {
                            pos,
                            movement: false,
                        },
                        listener.mix(pos),
                    )
                });
                effects.play_effect(&audio, source, -5., level, 1., spatial);
                continue;
            }
            Sound::Fire { gun, pos } => {
                let base = match gun {
                    Gun::MachineGun | Gun::HeavyMachineGun => -10.,
                    Gun::Cannon | Gun::Mortar | Gun::Missile => -8.,
                    Gun::Turret => -12.,
                    Gun::Flamethrower => -9.,
                    Gun::Artillery => -7.,
                };
                (
                    &art.gunshots[gun as usize],
                    base,
                    0.96 + fastrand::f64() * 0.08,
                    pos,
                )
            }
            Sound::Blast { pos } => (&art.explosion, -10., 1., pos),
            Sound::BroodEmerge { pos, size } => {
                let weight = brood_weight(size);
                (
                    &art.brood_sounds.emerge,
                    -10. + 5. * weight,
                    brood_pitch(weight),
                    pos,
                )
            }
            Sound::BroodMove {
                pos,
                size,
                movement,
            } => {
                let weight = brood_weight(size);
                (
                    art.brood_sounds.movement(movement),
                    -19. + 8. * weight,
                    brood_pitch(weight),
                    pos,
                )
            }
            Sound::WallImpact {
                pos,
                material,
                acid,
            } => (
                art.brood_sounds.wall_impact(material, acid),
                -7.,
                0.92 + fastrand::f64() * 0.16,
                pos,
            ),
        };
        let mix = listener
            .as_ref()
            .map_or_else(SpatialMix::default, |listener| listener.mix(pos));
        if mix.level >= MIN_SPATIAL_LEVEL {
            let positioned = PositionedEffect {
                pos,
                movement: matches!(event, Sound::BroodMove { .. }),
            };
            cues.push((source, base, rate, positioned, mix));
        }
    }

    // Let nearby action claim the available voices before distant or quieter cues.
    cues.sort_unstable_by(|a, b| gain(b.1, b.4.level).total_cmp(&gain(a.1, a.4.level)));
    let mut movement_voices = effects
        .voices
        .iter()
        .filter(|voice| voice.positioned.is_some_and(|source| source.movement))
        .count();
    for (source, base, rate, positioned, mix) in cues {
        // Keep space for essential combat sounds and interface cues when a swarm moves.
        if effects.voices.len() >= MAX_BATTLE_VOICES {
            break;
        }
        if positioned.movement && movement_voices >= MAX_MOVEMENT_VOICES {
            continue;
        }
        let before = effects.voices.len();
        effects.play_effect(
            &audio,
            source,
            base - BATTLE_HEADROOM_DB,
            level,
            rate,
            Some((positioned, mix)),
        );
        if positioned.movement && effects.voices.len() > before {
            movement_voices += 1;
        }
    }
}

fn brood_weight(size: f32) -> f32 {
    ((size / BROOD_SIZE_SCALE - 34.) / 155.).clamp(0., 1.)
}

fn brood_pitch(weight: f32) -> f64 {
    1.17 - 0.36 * f64::from(weight) + 0.12 * fastrand::f64()
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    #[test]
    fn a_close_view_focuses_on_the_local_wall_and_fades_the_opposite_wall() {
        use crate::combat::FORT;

        for viewport in [Vec2::new(1360., 850.), Vec2::new(390., 844.)] {
            let (nearest, farthest) = zoom_limits(viewport);
            let east_wall = Vec2::X * FORT;
            let west_wall = -east_wall;
            let focused = BattleListener::new(east_wall, nearest, viewport);
            let wide = BattleListener::new(Vec2::ZERO, farthest, viewport);

            assert!(focused.mix(east_wall).level >= 3. * wide.mix(east_wall).level);
            assert!(focused.mix(west_wall).level < MIN_SPATIAL_LEVEL);
            assert_eq!(wide.mix(east_wall).level, wide.mix(west_wall).level);
            assert!(wide.mix(east_wall).pan > 0.);
            assert_eq!(wide.mix(east_wall).pan, -wide.mix(west_wall).pan);
            assert!(
                BattleListener::new(west_wall, nearest, viewport)
                    .mix(west_wall)
                    .level
                    > 1.
            );
        }
    }

    #[test]
    fn mission_dispatch_uses_the_local_faction_cue_and_respects_mute() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<AudioSource>();
        let server = app.world().resource::<AssetServer>();
        let art = Art::load(server, true);
        let audio = Audio::default();
        let mut settings = AudioSettings::default();
        let mut effects = EffectsPlayback::default();
        for (side, path) in [
            (Side::Outpost, "audio/expedition-dispatch.ogg"),
            (Side::Hive, "audio/scavenger-dispatch.ogg"),
        ] {
            settings.set_mode(AudioMode::Muted);
            effects.mission_dispatch(&settings, &art, &audio, side);
            assert!(effects.voices.is_empty());

            settings.set_mode(AudioMode::Effects);
            effects.mission_dispatch(&settings, &art, &audio, side);
            assert_eq!(effects.voices.len(), 1);
            assert_eq!(
                effects.voices.pop().unwrap().source,
                server.load::<AudioSource>(path).id()
            );
        }
    }

    #[test]
    fn match_end_plays_the_local_result_cue_once_and_respects_mute() {
        use crate::ui::{interface::advance_presentation, scene::Drag};

        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<AudioSource>()
            .init_resource::<Audio>()
            .init_resource::<Drag>();
        let server = app.world().resource::<AssetServer>();
        let art = Art::load(server, true);
        let results = [
            (
                Side::Outpost,
                server.load::<AudioSource>("audio/defeat.ogg"),
            ),
            (Side::Hive, server.load::<AudioSource>("audio/victory.ogg")),
        ];
        app.insert_resource(art);
        let world = app.world_mut();

        for (side, expected) in results {
            for mode in [AudioMode::Muted, AudioMode::Effects] {
                let mut ui = Interface::default();
                ui.menu.audio.set_mode(mode);
                world.insert_resource(ui);
                world.insert_resource(Battle::siege(side));
                world.insert_resource(EffectsPlayback::default());

                world.run_system_once(advance_presentation).unwrap();
                assert!(world.resource::<EffectsPlayback>().voices.is_empty());

                world.resource_mut::<Battle>().phase = Phase::Lost;
                world.run_system_once(advance_presentation).unwrap();
                world.run_system_once(advance_presentation).unwrap();

                let voices = &world.resource::<EffectsPlayback>().voices;
                if mode == AudioMode::Muted {
                    assert!(voices.is_empty());
                } else {
                    assert_eq!(voices.len(), 1);
                    assert_eq!(voices[0].source, expected.id());
                }
            }
        }
    }

    #[test]
    fn armory_door_cues_are_silent_in_the_hive_colony() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<AudioSource>()
            .init_resource::<Interface>()
            .init_resource::<Audio>();
        let art = Art::load(app.world().resource::<AssetServer>(), true);
        let expected = [art.door_open.id(), art.door_close.id()];
        app.insert_resource(art);
        let world = app.world_mut();
        world.spawn((Window::default(), PrimaryWindow));
        world
            .resource_mut::<Interface>()
            .menu
            .audio
            .set_mode(AudioMode::Effects);

        for (side, phase, audible) in [
            (Side::Hive, Phase::Day, false),
            (Side::Outpost, Phase::Day, true),
            (Side::Hive, Phase::Night, true),
        ] {
            let mut battle = Battle::siege(side);
            battle.phase = phase;
            battle.sounds.extend([
                Sound::Door { opening: true },
                Sound::Door { opening: false },
            ]);
            world.insert_resource(battle);
            world.insert_resource(EffectsPlayback::default());
            world.run_system_once(play_battle_sounds).unwrap();

            let voices = &world.resource::<EffectsPlayback>().voices;
            let played: Vec<_> = voices.iter().map(|voice| voice.source).collect();
            assert_eq!(played.as_slice(), if audible { &expected[..] } else { &[] });
            assert!(world.resource::<Battle>().sounds.is_empty());
        }
    }

    #[test]
    fn ui_click_plays_once_on_enabled_activation_and_skips_dismissals() {
        use egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect};

        let ctx = egui::Context::default();
        let frame = |events| {
            let mut controls = [Pos2::ZERO; 4];
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(320., 200.))),
                    events,
                    ..Default::default()
                },
                |view| {
                    controls[0] = view.button("Open").rect.center();
                    controls[1] = view.selectable_label(false, "High").rect.center();
                    controls[2] = view
                        .add_enabled(false, egui::Button::new("Unavailable"))
                        .rect
                        .center();
                    let dismiss = view.button("Close");
                    controls[3] = dismiss.rect.center();
                    if dismiss.clicked() {
                        set_ui_click(view.ctx(), false);
                    }
                },
            );
            output.textures_delta.clear();
            (
                controls,
                ui_click_requested(&ctx, &output.platform_output.events) != UiClick::Silent,
            )
        };

        let (controls, clicked) = frame(Vec::new());
        assert!(!clicked);
        for (pos, audible) in controls.into_iter().zip([true, true, false, false]) {
            let pointer = |pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            assert!(!frame(vec![Event::PointerMoved(pos), pointer(true)]).1);
            assert_eq!(frame(vec![pointer(false)]).1, audible);
            assert!(!frame(Vec::new()).1);
        }
        set_ui_click(&ctx, true);
        assert!(frame(Vec::new()).1);
        assert!(!frame(Vec::new()).1);

        for (key, shift, repeat) in [
            (Key::R, false, false),
            (Key::R, false, true),
            (Key::ArrowUp, false, false),
            (Key::ArrowUp, true, false),
        ] {
            set_ui_click(&ctx, true);
            assert!(
                !frame(vec![Event::Key {
                    key,
                    physical_key: Some(key),
                    pressed: true,
                    repeat,
                    modifiers: Modifiers {
                        ctrl: true,
                        shift,
                        ..Modifiers::NONE
                    },
                }])
                .1
            );
            assert!(!frame(Vec::new()).1);
        }
    }

    #[test]
    fn toolbar_toggles_play_clicks_at_the_selected_volume() {
        use crate::ui::{controls, menu::Menu};
        use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect};

        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<AudioSource>()
            .init_resource::<Covers>();
        let covers = app.world().resource::<Covers>();
        let audio = Audio::default();
        let ctx = egui::Context::default();
        let mut menu = Menu::default();
        menu.audio.set_mode(AudioMode::Music);
        menu.audio.set_master(0.65);
        let expected_gain = gain(-8., menu.audio.effects_level());

        let frame = |menu: &mut Menu, events| {
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1360., 850.))),
                    events,
                    ..Default::default()
                },
                |view| controls::draw(view.ctx(), menu, menu.settings_open),
            );
            output.textures_delta.clear();
            let click = ui_click_requested(&ctx, &output.platform_output.events);
            let mut effects = EffectsPlayback::default();
            effects.menu_click(&menu.audio, covers, &audio, click);
            effects.voices.pop()
        };
        assert!(frame(&mut menu, vec![]).is_none());
        assert!(frame(&mut menu, vec![]).is_none());
        let toolbar = ctx
            .memory(|memory| memory.area_rect(egui::Id::new("game-controls")))
            .unwrap();
        let gear = toolbar.left_center() + egui::vec2(18., 0.);
        let speaker = toolbar.right_center() - egui::vec2(18., 0.);

        for (pos, open, mode, audible) in [
            (gear, true, AudioMode::Music, true),
            (gear, false, AudioMode::Music, true),
            (speaker, false, AudioMode::Muted, true),
            (gear, true, AudioMode::Muted, false),
            (gear, false, AudioMode::Muted, false),
            (speaker, false, AudioMode::Music, true),
        ] {
            let button = |pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            assert!(frame(&mut menu, vec![Event::PointerMoved(pos), button(true)]).is_none());
            let voice = frame(&mut menu, vec![button(false)]);
            assert_eq!(menu.settings_open, open);
            assert_eq!(menu.audio.mode(), mode);
            assert_eq!(voice.is_some(), audible);
            if let Some(voice) = voice {
                assert_eq!(voice.source, covers.menu_click.id());
                assert_eq!(voice.applied_gain, expected_gain);
                assert_eq!(voice.fixed_gain, mode == AudioMode::Muted);
            }
            assert!(frame(&mut menu, vec![]).is_none());
        }
        assert_eq!(menu.audio.master(), 0.65);
    }

    #[test]
    fn rapid_bazooka_launches_and_impacts_stay_within_their_voice_limits() {
        let mut world = World::new();
        world.init_resource::<Interface>();
        world.init_resource::<Audio>();
        world.init_resource::<Assets<AudioInstance>>();
        world.init_resource::<EffectsPlayback>();
        let sources = Assets::<AudioSource>::default();
        let launch = sources.reserve_handle();
        let impact = sources.reserve_handle();

        for _ in 0..10 {
            world.resource_scope(|world, mut effects: Mut<EffectsPlayback>| {
                let audio = world.resource::<Audio>();
                for _ in 0..10 {
                    effects.play(audio, &launch, -14., 1., 1.);
                    effects.play(audio, &impact, -16., 1., 1.);
                }
            });
            world.run_system_once(update_effects_volume).unwrap();
        }

        let effects = world.resource::<EffectsPlayback>();
        let audio = world.resource::<Audio>();
        for source in [launch, impact] {
            let voices: Vec<_> = effects
                .voices
                .iter()
                .filter(|voice| voice.source == source.id())
                .collect();
            assert_eq!(voices.len(), 5);
            assert!(voices.windows(2).all(|pair| pair[0].base > pair[1].base));
            assert!(
                voices
                    .iter()
                    .all(|voice| audio.state(&voice.instance) == PlaybackState::Queued)
            );
        }
    }

    #[test]
    fn distinct_effects_share_a_voice_limit() {
        let audio = Audio::default();
        let sources = Assets::<AudioSource>::default();
        let mut effects = EffectsPlayback::default();
        for _ in 0..100 {
            effects.play(&audio, &sources.reserve_handle(), -10., 1., 1.);
        }
        assert_eq!(effects.voices.len(), MAX_EFFECT_VOICES);
    }
}

use bevy::prelude::*;
use bevy_kira_audio::{
    Audio, AudioChannel, AudioControl, AudioEasing, AudioInstance, AudioSource, AudioTween,
    PlaybackState,
};
use std::time::Duration;

use crate::{
    Screen,
    assets::{Art, Covers},
    battle::{Battle, Gun, Phase, Resupply, Sound},
    interface::{Interface, PHASE_TRANSITION},
};

const MAX_EFFECT_VOICES: usize = 24;
const MAX_BATTLE_VOICES: usize = 16;
const MAX_VOICES_PER_EFFECT: usize = 5;
const BATTLE_HEADROOM_DB: f32 = 6.;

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
    applied_gain: f32,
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
        Self {
            mode: AudioMode::default(),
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
    fn play(
        &mut self,
        audio: &Audio,
        source: &Handle<AudioSource>,
        base: f32,
        level: f32,
        rate: f64,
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
        let applied_gain = gain(base, level);
        let instance = audio
            .play(source.clone())
            .with_volume(applied_gain)
            .with_playback_rate(rate)
            .handle();
        self.voices.push(EffectVoice {
            source: source.id(),
            instance,
            base,
            applied_gain,
        });
    }

    pub(crate) fn menu_click(&mut self, settings: &AudioSettings, covers: &Covers, audio: &Audio) {
        self.play(
            audio,
            &covers.menu_click,
            -11.,
            settings.effects_level(),
            1.,
        );
    }

    pub(crate) fn defeat(&mut self, settings: &AudioSettings, art: &Art, audio: &Audio) {
        self.play(audio, &art.defeat, -2., settings.effects_level(), 1.);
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

pub(crate) fn update_effects_volume(
    ui: Res<Interface>,
    audio: Res<Audio>,
    mut effects: ResMut<EffectsPlayback>,
    mut instances: ResMut<Assets<AudioInstance>>,
) {
    let level = ui.menu.audio.effects_level();
    effects.voices.retain_mut(|voice| {
        let Some(mut instance) = instances.get_mut(&voice.instance) else {
            // Commands awaiting a loaded asset still occupy a voice slot.
            return audio.state(&voice.instance) == PlaybackState::Queued;
        };
        if instance.state() == PlaybackState::Stopped {
            return false;
        }
        let target_gain = gain(voice.base, level);
        if voice.applied_gain != target_gain {
            instance.set_decibels(target_gain, AudioTween::default());
            voice.applied_gain = target_gain;
        }
        true
    });
}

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
            (Some(Phase::Night), Some(Phase::Day)) => Some(&art.dawn_cue),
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
    audio: Res<Audio>,
    mut effects: ResMut<EffectsPlayback>,
) {
    let level = ui.menu.audio.effects_level();
    let sounds = battle.sounds.drain(..);
    if level <= 0. {
        return;
    }
    for event in sounds {
        let (source, base, rate) = match event {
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
            // Leave room for purchase and menu cues during heavy combat.
            _ if effects.voices.len() >= MAX_BATTLE_VOICES => continue,
            Sound::Fire(gun) => {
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
                )
            }
            Sound::Blast => (&art.explosion, 20. * 0.32_f32.log10(), 1.),
        };
        effects.play(&audio, source, base - BATTLE_HEADROOM_DB, level, rate);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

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

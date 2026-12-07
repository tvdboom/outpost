use bevy::prelude::*;
use bevy_kira_audio::{
    Audio, AudioChannel, AudioControl, AudioEasing, AudioInstance, AudioSource, AudioTween,
    PlaybackState,
};
use std::time::Duration;

use crate::{
    Screen,
    assets::{Art, Covers},
    battle::{Battle, Gun, Phase, Sound},
    interface::Interface,
};

#[derive(Resource)]
pub(crate) struct Music;

#[derive(Default, Resource)]
pub(crate) struct EffectsPlayback(Vec<(Handle<AudioInstance>, f32)>);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum AudioMode {
    Muted,
    Effects,
    #[default]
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
            mode: AudioMode::Music,
            unmuted_mode: AudioMode::Music,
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
        if level > 0. {
            let handle = audio
                .play(source.clone())
                .with_volume(gain(base, level))
                .with_playback_rate(rate)
                .handle();
            self.0.push((handle, base));
        }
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
        self.play(audio, &art.defeat, -4., settings.effects_level(), 1.);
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
}

pub(crate) fn update_effects_volume(
    ui: Res<Interface>,
    mut effects: ResMut<EffectsPlayback>,
    mut instances: ResMut<Assets<AudioInstance>>,
    mut last_level: Local<f32>,
) {
    let level = ui.menu.audio.effects_level();
    effects.0.retain(|(handle, base)| {
        if !instances
            .get(handle)
            .is_some_and(|instance| instance.state() != PlaybackState::Stopped)
        {
            return false;
        }
        if *last_level != level
            && let Some(mut instance) = instances.get_mut(handle)
        {
            instance.set_decibels(gain(*base, level), AudioTween::default());
        }
        true
    });
    *last_level = level;
}

pub(crate) fn update_music(
    screen: Res<State<Screen>>,
    battle: Option<Res<Battle>>,
    covers: Res<Covers>,
    ui: Res<Interface>,
    music: Res<AudioChannel<Music>>,
    mut playing: Local<Option<AssetId<AudioSource>>>,
    mut last_gain: Local<Option<f32>>,
) {
    let phase = battle.as_deref().map(|battle| battle.phase);
    let track = match (screen.get(), phase) {
        (Screen::Menu, _) | (Screen::Playing, Some(Phase::Day)) => Some(&covers.menu_music),
        (Screen::Playing, Some(Phase::Night)) => Some(&covers.night_music),
        (Screen::Loading, _) | (Screen::Playing, Some(Phase::Lost) | None) => None,
    };
    let gain = ui.menu.audio.music_gain();
    let track_id = track.map(Handle::id);
    if *playing != track_id {
        let fade = Duration::from_millis(700);
        // Ease the decibel ramps so both tracks stay audible through the crossfade.
        if playing.is_some() {
            music
                .stop()
                .fade_out(AudioTween::new(fade, AudioEasing::InPowi(4)));
        }
        if let Some(track) = track {
            music
                .play(track.clone())
                .looped()
                .with_volume(gain)
                .fade_in(AudioTween::new(fade, AudioEasing::OutPowi(4)));
        }
        *playing = track_id;
    }
    if *last_gain != Some(gain) {
        music
            .set_volume(gain)
            .fade_in(AudioTween::linear(Duration::from_millis(90)));
        *last_gain = Some(gain);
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
    for event in battle.sounds.drain(..).take(6) {
        let (source, base, rate) = match event {
            Sound::Fire(gun) => {
                let base = match gun {
                    Gun::MachineGun | Gun::Flak => -10.,
                    Gun::Cannon | Gun::Mortar | Gun::Missile => -8.,
                    Gun::Rotary => -12.,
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
        effects.play(&audio, source, base, level, rate);
    }
}

mod combat;
mod hive;
mod outposts;
mod platform;
mod ui;
mod utils;

#[cfg(all(feature = "playtest", not(target_arch = "wasm32")))]
#[path = "../tests/playtest/mod.rs"]
mod playtest;

use bevy::{
    asset::{AssetMetaCheck, AssetTrackingSystems},
    prelude::*,
    window::{WindowResizeConstraints, WindowResolution},
};
use bevy_egui::{EguiPlugin, EguiPostUpdateSet, EguiPrimaryContextPass};
use bevy_kira_audio::{AudioApp, AudioPlugin, AudioSystemSet};

use crate::{
    combat::{Battle, Phase},
    platform::save,
    ui::{
        assets::Covers,
        audio::{self, DayMusic, NightMusic, PhaseCue},
        interface::{self, Interface},
        scene,
    },
    utils::paths::asset_path,
};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug, States)]
enum Screen {
    #[default]
    Menu,
    Loading,
    Playing,
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    #[cfg(feature = "playtest")]
    {
        let mut args = std::env::args().skip(1);
        if args.next().as_deref() == Some("--playtest") {
            if let Err(error) = playtest::run(args) {
                eprintln!("Playtest: {error}");
                std::process::exit(1);
            }
            return;
        }
    }
    run();
}

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn play_outpost() {
    run();
}

fn run() {
    let mut app = App::new();
    let mut interface = Interface::default();
    interface.menu.autosave = save::autosave_enabled();
    #[cfg(target_arch = "wasm32")]
    {
        interface.menu.has_autosave = save::has_autosave();
        interface.menu.browser_saves = save::legacy_saves();
    }
    app.insert_resource(ClearColor(Color::srgb(0.055, 0.067, 0.06)))
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Outpost".to_owned(),
                        resolution: WindowResolution::new(1360, 850),
                        resize_constraints: WindowResizeConstraints {
                            min_width: 300.,
                            min_height: 280.,
                            ..default()
                        },
                        #[cfg(target_arch = "wasm32")]
                        canvas: Some("#outpost".to_owned()),
                        #[cfg(target_arch = "wasm32")]
                        fit_canvas_to_parent: true,
                        ..default()
                    }),
                    ..default()
                })
                .set(ImagePlugin::default_linear())
                .set(AssetPlugin {
                    file_path: asset_path(),
                    meta_check: AssetMetaCheck::Never,
                    ..default()
                }),
        )
        .add_plugins((EguiPlugin::default(), AudioPlugin))
        .add_plugins((scene::moat::MoatPlugin, scene::terrain::TerrainPlugin))
        .add_audio_channel::<DayMusic>()
        .add_audio_channel::<NightMusic>()
        .add_audio_channel::<PhaseCue>()
        .init_resource::<audio::EffectsPlayback>()
        .init_state::<Screen>()
        .init_resource::<Covers>()
        .insert_resource(interface)
        .init_resource::<scene::DrawCache>()
        .init_resource::<scene::fog::Fog>()
        .init_resource::<scene::Drag>()
        .add_systems(Startup, scene::setup_camera)
        .add_systems(OnEnter(Screen::Menu), |mut commands: Commands| {
            commands.remove_resource::<Battle>();
        })
        .add_systems(OnEnter(Screen::Loading), interface::load_field)
        .add_systems(OnEnter(Screen::Playing), scene::reset_camera)
        .add_systems(OnExit(Screen::Playing), scene::clear)
        .add_systems(
            PreUpdate,
            interface::update_loading
                .after(AssetTrackingSystems)
                .run_if(in_state(Screen::Loading)),
        )
        .add_systems(
            Update,
            interface::prepare_hive_colony.run_if(in_state(Screen::Loading)),
        )
        .add_systems(
            Update,
            (
                scene::camera_input,
                simulate_battle,
                scene::reset_camera.run_if(scene::hive_night_begins),
                interface::advance_presentation,
                scene::draw_world,
            )
                .chain()
                .run_if(in_state(Screen::Playing)),
        )
        .add_systems(EguiPrimaryContextPass, interface::paint)
        .configure_sets(
            PostUpdate,
            AudioSystemSet::PlayTypedChannels.after(EguiPostUpdateSet::EndPass),
        )
        .add_systems(
            PostUpdate,
            audio::play_ui_click
                .after(EguiPostUpdateSet::EndPass)
                .before(EguiPostUpdateSet::ProcessOutput)
                .before(AudioSystemSet::PlayTypedChannels),
        )
        .add_systems(
            PostUpdate,
            audio::play_battle_sounds
                .after(EguiPostUpdateSet::EndPass)
                .before(AudioSystemSet::PlayTypedChannels)
                .run_if(in_state(Screen::Playing)),
        )
        .add_systems(
            PostUpdate,
            audio::update_music
                .after(EguiPostUpdateSet::EndPass)
                .before(AudioSystemSet::PlayTypedChannels),
        )
        .add_systems(
            PostUpdate,
            audio::update_effects_volume.after(AudioSystemSet::PlayTypedChannels),
        )
        .add_systems(
            PostUpdate,
            scene::apply_game_cursor.after(EguiPostUpdateSet::ProcessOutput),
        );

    #[cfg(windows)]
    app.add_systems(Startup, platform::window_icon::apply);
    #[cfg(not(target_arch = "wasm32"))]
    app.add_systems(PreUpdate, platform::lan::receive)
        .add_systems(
            PostUpdate,
            platform::lan::publish.before(audio::play_battle_sounds),
        );
    #[cfg(target_arch = "wasm32")]
    app.add_systems(First, ui::mobile::sync_canvas_resolution);

    app.run();
}

fn simulate_battle(time: Res<Time<Real>>, mut battle: ResMut<Battle>, ui: Res<Interface>) {
    if battle.lan_guest || battle.winner().is_some() || ui.loading_reveal_active() {
        return;
    }
    if battle.lan {
        #[cfg(not(target_arch = "wasm32"))]
        if !ui.lobby.connected {
            return;
        }
        battle.start_if_ready();
    } else if ui.game_paused(battle.phase) {
        return;
    }
    use crate::combat::MAX_STEP;
    let delta = time.delta_secs_f64();
    battle.guard_jeep = Some((
        ui.show_parked_jeep(&battle),
        ui.expedition_animations
            .front()
            .and_then(scene::expedition::jeep_bounds),
    ));
    if battle.phase != Phase::Night {
        battle.tick(delta.min(MAX_STEP));
        return;
    }
    // Keep movement and combat steps bounded even when the clock is sped up.
    let mut remaining = delta
        * if battle.lan {
            1.
        } else {
            ui.speed_multiplier()
        };
    while remaining > 0. && battle.phase == Phase::Night {
        let step = remaining.min(MAX_STEP);
        battle.tick(step);
        remaining -= step;
    }
}

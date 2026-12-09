mod assets;
mod audio;
mod battle;
mod controls;
mod day_ui;
mod expeditions;
mod file_picker;
mod fort;
mod hive;
mod hive_ui;
mod hud;
mod interface;
#[cfg(not(target_arch = "wasm32"))]
mod lan;
mod menu;
mod mobile;
mod save;
mod scene;
#[cfg(windows)]
mod window_icon;

use bevy::{
    asset::AssetMetaCheck,
    prelude::*,
    window::{WindowResizeConstraints, WindowResolution},
};
use bevy_egui::{EguiPlugin, EguiPostUpdateSet, EguiPrimaryContextPass};
use bevy_kira_audio::{AudioApp, AudioPlugin, AudioSystemSet};
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;

use crate::{
    assets::Covers,
    audio::{DayMusic, NightMusic, PhaseCue},
    interface::Interface,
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
            commands.remove_resource::<battle::Battle>();
        })
        .add_systems(OnEnter(Screen::Loading), interface::load_field)
        .add_systems(OnEnter(Screen::Playing), scene::reset_camera)
        .add_systems(OnExit(Screen::Playing), scene::clear)
        .add_systems(
            Update,
            interface::update_loading.run_if(in_state(Screen::Loading)),
        )
        .add_systems(
            Update,
            (
                scene::camera_input,
                scene::simulate,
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
    app.add_systems(Startup, window_icon::apply);
    #[cfg(not(target_arch = "wasm32"))]
    app.add_systems(PreUpdate, lan::receive)
        .add_systems(PostUpdate, lan::publish.before(audio::play_battle_sounds));
    #[cfg(target_arch = "wasm32")]
    app.add_systems(First, mobile::sync_canvas_resolution);

    app.run();
}

#[cfg(target_arch = "wasm32")]
fn asset_path() -> String {
    "assets".to_owned()
}

#[cfg(not(target_arch = "wasm32"))]
fn asset_path() -> String {
    let exe = std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(|directory| directory.to_path_buf()));
    [
        std::env::current_dir().ok(),
        exe,
        Some(PathBuf::from(env!("CARGO_MANIFEST_DIR"))),
    ]
    .into_iter()
    .flatten()
    .map(|directory| directory.join("assets"))
    .find(|path| path.join("art/menu.jpg").is_file())
    .map_or_else(
        || "assets".to_owned(),
        |path| path.to_string_lossy().into_owned(),
    )
}

mod assets;
mod audio;
mod battle;
mod controls;
mod day_ui;
mod expeditions;
mod fort;
mod hud;
mod interface;
mod menu;
mod save;
mod save_ui;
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
use std::path::PathBuf;

use crate::{assets::Covers, audio::Music, interface::Interface};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug, States)]
enum Screen {
    #[default]
    Menu,
    Loading,
    Playing,
}

fn main() {
    let mut app = App::new();
    app.insert_resource(ClearColor(Color::srgb(0.055, 0.067, 0.06)))
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Zombo".to_owned(),
                        resolution: WindowResolution::new(1360, 850),
                        resize_constraints: WindowResizeConstraints {
                            min_width: 760.,
                            min_height: 570.,
                            ..default()
                        },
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
        .add_audio_channel::<Music>()
        .init_resource::<audio::EffectsPlayback>()
        .init_state::<Screen>()
        .init_resource::<Covers>()
        .init_resource::<Interface>()
        .init_resource::<scene::DrawCache>()
        .init_resource::<scene::fog::Fog>()
        .init_resource::<scene::Drag>()
        .add_systems(Startup, scene::setup_camera)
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
                audio::play_battle_sounds,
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

    app.run();
}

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

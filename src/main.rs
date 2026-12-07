mod assets;
mod battle;
mod day_ui;
mod expeditions;
mod interface;
mod scene;

use bevy::{
    asset::AssetMetaCheck,
    prelude::*,
    window::{WindowResizeConstraints, WindowResolution},
};
use bevy_egui::{EguiPlugin, EguiPrimaryContextPass};
use bevy_kira_audio::{Audio, AudioControl, AudioPlugin};
use std::path::PathBuf;

use crate::{
    assets::{Art, Covers},
    battle::{Battle, Sound},
    interface::Interface,
};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug, States)]
enum Screen {
    #[default]
    Menu,
    Loading,
    Playing,
}

fn main() {
    App::new()
        .insert_resource(ClearColor(Color::srgb(0.055, 0.067, 0.06)))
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
        .init_state::<Screen>()
        .init_resource::<Covers>()
        .init_resource::<Interface>()
        .init_resource::<scene::DrawCache>()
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
                scene::draw_world,
                sound,
                interface::advance_reveal,
            )
                .chain()
                .run_if(in_state(Screen::Playing)),
        )
        .add_systems(EguiPrimaryContextPass, interface::paint)
        .run();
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

fn sound(mut battle: ResMut<Battle>, art: Res<Art>, ui: Res<Interface>, audio: Res<Audio>) {
    for (event, _) in battle.sounds.drain(..).zip(0..6) {
        if ui.volume <= 0. {
            continue;
        }
        let (index, volume) = match event {
            Sound::Shot => (0, 0.25),
            Sound::Heavy => (1, 0.29),
            Sound::Blast => (2, 0.32),
        };
        audio
            .play(art.sounds[index].clone())
            .with_volume(20. * (volume * ui.volume).log10());
    }
}

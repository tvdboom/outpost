use bevy::{
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
    sprite_render::{Material2d, Material2dPlugin},
};

use super::lighting;
use crate::{
    Screen,
    combat::{Battle, FIELD, LAND_HALF},
    ui::assets::Art,
};

pub(crate) struct TerrainPlugin;

impl Plugin for TerrainPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(Material2dPlugin::<TerrainMaterial>::default())
            .add_systems(OnEnter(Screen::Playing), spawn)
            .add_systems(
                Update,
                tint.after(crate::simulate_battle)
                    .run_if(in_state(Screen::Playing)),
            );
    }
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
struct TerrainMaterial {
    #[uniform(0)]
    surface: Surface,
    #[texture(1)]
    #[sampler(2)]
    field: Handle<Image>,
    #[texture(3)]
    #[sampler(4)]
    wilderness: Handle<Image>,
}

#[derive(Clone, Copy, ShaderType)]
struct Surface {
    tint: Vec4,
    field_half: f32,
    land_half: f32,
}

impl Material2d for TerrainMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/terrain.wgsl".into()
    }
}

pub(super) fn ground_tint(light: f32) -> Color {
    lighting(light, 0.54, 1.)
}

fn spawn(
    mut commands: Commands,
    art: Res<Art>,
    battle: Res<Battle>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<TerrainMaterial>>,
) {
    commands.spawn((
        Mesh2d(meshes.add(Rectangle::new(2. * LAND_HALF, 2. * LAND_HALF))),
        MeshMaterial2d(materials.add(TerrainMaterial {
            surface: Surface {
                tint: ground_tint(battle.light).to_linear().to_vec4(),
                field_half: FIELD,
                land_half: LAND_HALF,
            },
            field: art.terrain.clone(),
            wilderness: art.wilderness.clone(),
        })),
        Transform::from_xyz(0., 0., -21.),
        DespawnOnExit(Screen::Playing),
    ));
}

fn tint(
    battle: Res<Battle>,
    surface: Single<&MeshMaterial2d<TerrainMaterial>>,
    mut materials: ResMut<Assets<TerrainMaterial>>,
) {
    let tint = ground_tint(battle.light).to_linear().to_vec4();
    if materials
        .get(surface.id())
        .is_some_and(|material| material.surface.tint != tint)
    {
        materials.get_mut(surface.id()).unwrap().surface.tint = tint;
    }
}

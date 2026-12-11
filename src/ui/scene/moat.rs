use bevy::{
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
    sprite_render::{AlphaMode2d, Material2d, Material2dPlugin},
};

use super::lighting;
use crate::{
    Screen,
    combat::{Battle, FORT_SCALE},
    ui::assets::Art,
};

pub(crate) struct MoatPlugin;

impl Plugin for MoatPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(Material2dPlugin::<MoatMaterial>::default())
            .add_systems(
                Update,
                sync_surface
                    .after(crate::simulate_battle)
                    .run_if(in_state(Screen::Playing)),
            );
    }
}

#[derive(Clone, Copy, PartialEq, ShaderType)]
struct Surface {
    tint: Vec4,
    time: f32,
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
struct MoatMaterial {
    #[uniform(0)]
    surface: Surface,
    #[texture(1)]
    #[sampler(2)]
    image: Handle<Image>,
}

impl Material2d for MoatMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/moat.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

fn sync_surface(
    mut commands: Commands,
    battle: Res<Battle>,
    art: Res<Art>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<MoatMaterial>>,
    existing: Option<Single<(Entity, &MeshMaterial2d<MoatMaterial>)>>,
) {
    if !battle.moat {
        if let Some(sprite) = existing {
            commands.entity(sprite.0).despawn();
        }
        return;
    }

    let surface = Surface {
        tint: lighting(battle.light, 0.62, 1.).to_linear().to_vec4(),
        time: battle.total_time,
    };
    if let Some(existing) = existing {
        let id = existing.1.id();
        if materials
            .get(id)
            .is_some_and(|item| item.surface != surface)
        {
            materials.get_mut(id).unwrap().surface = surface;
        }
        return;
    }

    let size = 1024. * FORT_SCALE;
    commands.spawn((
        Mesh2d(meshes.add(Rectangle::new(size, size))),
        MeshMaterial2d(materials.add(MoatMaterial {
            surface,
            image: art.moat.clone(),
        })),
        Transform::from_xyz(0., 0., -16.8),
        DespawnOnExit(Screen::Playing),
    ));
}

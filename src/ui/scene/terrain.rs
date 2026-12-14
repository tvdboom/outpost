use bevy::{
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
    sprite_render::{Material2d, Material2dPlugin},
};

use super::lighting;
use crate::{
    Screen,
    combat::{
        Battle, LAND_HALF, MOAT_OUTER,
        scenery::{
            CLEARING_ART_SCALE, CLEARING_CENTER, CLEARING_GAP, CLEARING_HALF, CLEARING_REMAP,
            PropKind, clearing_distance, widen_clearing,
        },
    },
    outposts::fort::GATE_POS,
    ui::assets::Art,
    utils::math::smoothstep,
};

pub(crate) struct TerrainPlugin;

#[derive(Component)]
struct ApronDetail;

const LANDMARK_TEXTURE_SIZE: f32 = 1254.;
const LANDMARK_FIELD_WIDTH: f32 = 2. * CLEARING_HALF * CLEARING_ART_SCALE;
// Centers of the two towers and six wrecks in the original clearing artwork.
const LANDMARK_PIXELS: [(f32, f32); 8] = [
    (115., 103.),
    (332., 125.),
    (875., 133.),
    (1168., 422.),
    (64., 497.),
    (1174., 831.),
    (236., 1132.),
    (1147., 1084.),
];
const ROAD_JOIN_START: f32 = 585.;
const ROAD_JOIN_END: f32 = 940.;
const ROAD_SAMPLES: usize = 65;

// Road centerlines in world units. The first coordinate is distance from the
// fort along the approach. The second is the offset to the side of it.
const SOUTH_ROAD: &[(f32, f32)] = &[
    (817., 0.),
    (1110., 8.),
    (1190., 8.),
    (1270., -15.),
    (1350., -75.),
    (1430., -154.),
    (1505., -247.),
    (1585., -311.),
    (1665., -348.),
    (1735., -351.),
    (1806., -329.),
    (1886., -260.),
    (1944., -173.),
    (1993., -120.),
    (2113., -27.),
    (2247., 0.),
    (2412., -34.),
    (2581., -138.),
    (2755., -298.),
    (2928., -427.),
    (3102., -500.),
    (3271., -499.),
    (3445., -456.),
    (3619., -423.),
    (LAND_HALF, -412.),
];
const NORTH_ROAD: &[(f32, f32)] = &[
    (980., -8.),
    (1250., -19.),
    (1510., -51.),
    (1760., 21.),
    (2020., 190.),
    (2250., 320.),
    (2480., 369.),
    (2700., 410.),
    (2930., 575.),
    (3150., 770.),
    (3370., 897.),
    (3600., 869.),
    (LAND_HALF, 1000.),
];
const EAST_ROAD: &[(f32, f32)] = &[
    (930., 28.),
    (1200., 35.),
    (1450., 4.),
    (1660., -57.),
    (1860., -12.),
    (2090., -31.),
    (2300., -182.),
    (2510., -202.),
    (2780., -108.),
    (3090., -47.),
    (3430., -71.),
    (LAND_HALF, -115.),
];
const WEST_ROAD: &[(f32, f32)] = &[
    (930., 39.),
    (1230., 35.),
    (1460., -36.),
    (1650., -114.),
    (1850., -85.),
    (2130., 78.),
    (2370., 127.),
    (2620., 108.),
    (2900., 10.),
    (3160., -69.),
    (3420., -41.),
    (LAND_HALF, 84.),
];

pub(super) fn south_road_x(y: f32) -> f32 {
    let distance = -y;
    let join = 1. - smoothstep((distance - ROAD_JOIN_START) / (ROAD_JOIN_END - ROAD_JOIN_START));
    road_offset(SOUTH_ROAD, distance) + GATE_POS.x * join
}

fn road_offset(road: &[(f32, f32)], distance: f32) -> f32 {
    let index = road.partition_point(|&(along, _)| along < distance);
    if index == 0 {
        return road[0].1;
    }
    let (near, x_near) = road[index - 1];
    road.get(index).map_or(x_near, |&(far, x_far)| {
        x_near.lerp(x_far, (distance - near) / (far - near))
    })
}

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
    woodland: Handle<Image>,
    #[texture(3)]
    #[sampler(4)]
    detail: Handle<Image>,
    #[texture(5)]
    #[sampler(6)]
    gravel: Handle<Image>,
    #[texture(7)]
    #[sampler(8)]
    landmarks: Handle<Image>,
    #[texture(9)]
    #[sampler(10)]
    groves: Handle<Image>,
}

#[derive(Clone, Copy, ShaderType)]
struct Surface {
    tint: Vec4,
    land_half: f32,
    clearing_center: Vec2,
    road_join: Vec2,
    south_gate_x: f32,
    clearing_remap: Vec4,
    clearing_gap: f32,
    landmark_field_width: f32,
    landmark_positions: [Vec4; LANDMARK_PIXELS.len()],
    road_samples: [Vec4; ROAD_SAMPLES],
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
    let light = ground_tint(battle.light);
    let clearing_center = CLEARING_CENTER * Vec2::new(1., -1.);
    commands.spawn((
        Mesh2d(meshes.add(Rectangle::new(2. * LAND_HALF, 2. * LAND_HALF))),
        MeshMaterial2d(materials.add(TerrainMaterial {
            surface: Surface {
                tint: light.to_linear().to_vec4(),
                land_half: LAND_HALF,
                clearing_center,
                road_join: Vec2::new(ROAD_JOIN_START, ROAD_JOIN_END),
                south_gate_x: GATE_POS.x,
                clearing_remap: CLEARING_REMAP,
                clearing_gap: CLEARING_GAP,
                landmark_field_width: LANDMARK_FIELD_WIDTH,
                landmark_positions: LANDMARK_PIXELS.map(|(x, y)| {
                    let focal = Vec2::new(x, y) / LANDMARK_TEXTURE_SIZE - 0.5;
                    let original = clearing_center + focal * LANDMARK_FIELD_WIDTH;
                    let shifted = widen_clearing(original);
                    Vec4::new(shifted.x, shifted.y, original.x, original.y)
                }),
                road_samples: std::array::from_fn(|index| {
                    let distance = LAND_HALF * index as f32 / (ROAD_SAMPLES - 1) as f32;
                    Vec4::new(
                        south_road_x(-distance),
                        road_offset(NORTH_ROAD, distance),
                        road_offset(EAST_ROAD, distance),
                        road_offset(WEST_ROAD, distance),
                    )
                }),
            },
            woodland: art.woodland_ground.clone(),
            detail: art.woodland_detail.clone(),
            gravel: art.clearing_gravel.clone(),
            landmarks: art.landmark_terrain.clone(),
            groves: art.woodland_groves.clone(),
        })),
        Transform::from_xyz(0., 0., -21.),
        DespawnOnExit(Screen::Playing),
    ));

    spawn_apron_details(&mut commands, &art, light);
}

fn spawn_apron_details(commands: &mut Commands, art: &Art, color: Color) {
    let mut random = fastrand::Rng::with_seed(7451);
    for _ in 0..105 {
        let direction = Vec2::from_angle(random.f32() * std::f32::consts::TAU);
        let edge = MOAT_OUTER + 34. + 255. * random.f32().sqrt();
        let patch = direction * (edge / direction.abs().max_element());
        for _ in 0..random.u32(1..=4) {
            let spread = Vec2::new(random.f32() - 0.5, random.f32() - 0.5) * 62.;
            let pos = patch + spread;
            if pos.abs().max_element() < MOAT_OUTER + 20.
                || clearing_distance(pos) > 875.
                || pos.abs().min_element() < 49.
                || (pos.y < 0. && (pos.x - south_road_x(pos.y)).abs() < 35.)
            {
                continue;
            }
            let plant = random.u8(..5) < 2;
            let (handle, aspect, width) = if plant {
                (
                    &art.woodland[PropKind::Brush as usize],
                    187. / 288.,
                    10. + 16. * random.f32(),
                )
            } else {
                (
                    &art.woodland[PropKind::Boulder as usize],
                    220. / 288.,
                    5. + 10. * random.f32(),
                )
            };
            commands.spawn((
                Sprite {
                    image: handle.clone(),
                    custom_size: Some(Vec2::new(width, width * aspect)),
                    color,
                    ..default()
                },
                Transform::from_xyz(pos.x, pos.y, -18.3)
                    .with_rotation(Quat::from_rotation_z(random.f32() * std::f32::consts::TAU)),
                ApronDetail,
                DespawnOnExit(Screen::Playing),
            ));
        }
    }
}

fn tint(
    battle: Res<Battle>,
    surface: Single<&MeshMaterial2d<TerrainMaterial>>,
    mut materials: ResMut<Assets<TerrainMaterial>>,
    mut details: Query<&mut Sprite, With<ApronDetail>>,
) {
    let color = ground_tint(battle.light);
    let tint = color.to_linear().to_vec4();
    if materials
        .get(surface.id())
        .is_some_and(|material| material.surface.tint != tint)
    {
        materials.get_mut(surface.id()).unwrap().surface.tint = tint;
        for mut detail in &mut details {
            detail.color = color;
        }
    }
}

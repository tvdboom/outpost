use std::collections::{HashMap, HashSet};

use bevy::{input::ButtonState, prelude::*, window::WindowEvent};
use bevy_egui::EguiContexts;

use crate::{
    assets::Art,
    battle::{
        Battle, EnemyState, FENCE, FIELD, FORT, FxKind, Gun, HOME, Kind, LIGHT_POSITION,
        LIGHT_RANGE, Material, Perimeter, Phase, TrapKind,
    },
    interface::Interface,
};

#[derive(Component)]
pub struct FieldCamera;

#[derive(Default, Resource)]
pub struct Drag {
    last: Option<Vec2>,
    button: Option<MouseButton>,
    pending: Vec2,
    panning: bool,
}

#[derive(Component)]
pub struct Scenery;

#[derive(Default, Resource)]
pub struct DrawCache(HashMap<(u8, u64), Entity>);

pub fn setup_camera(mut commands: Commands) {
    commands.spawn((Camera2d, Msaa::Off, FieldCamera));
}

pub fn reset_camera(
    mut camera: Single<(&mut Transform, &mut Projection), With<FieldCamera>>,
    mut drag: ResMut<Drag>,
) {
    camera.0.translation.x = HOME.x;
    camera.0.translation.y = HOME.y;
    if let Projection::Orthographic(projection) = &mut *camera.1 {
        projection.scale = 1.07;
    }
    *drag = Drag::default();
}

pub fn clear(mut commands: Commands, mut cache: ResMut<DrawCache>) {
    for (_, entity) in cache.0.drain() {
        commands.entity(entity).despawn();
    }
}

pub fn camera_input(
    mut contexts: EguiContexts,
    mut window_camera: Single<
        (&Camera, &GlobalTransform, &mut Transform, &mut Projection),
        With<FieldCamera>,
    >,
    window: Single<&Window>,
    keyboard: Res<ButtonInput<KeyCode>>,
    mut events: MessageReader<WindowEvent>,
    time: Res<Time>,
    mut drag: ResMut<Drag>,
    mut ui: ResMut<Interface>,
    mut battle: ResMut<Battle>,
) {
    let (camera, global, transform, projection) = &mut *window_camera;
    let Projection::Orthographic(projection) = &mut **projection else {
        return;
    };
    let over_ui = contexts
        .ctx_mut()
        .is_ok_and(|ctx| ctx.is_pointer_over_egui());
    let dt = time.delta_secs();
    let mut position = transform.translation.truncate();
    if keyboard.just_pressed(KeyCode::Home) || std::mem::take(&mut ui.recenter) {
        position = HOME;
        projection.scale = 1.07;
    }
    if keyboard.just_pressed(KeyCode::Escape) && battle.phase != Phase::Lost {
        if ui.trap.take().is_none() {
            ui.paused = !ui.paused;
        }
    }
    if battle.phase != Phase::Day {
        ui.trap = None;
    }
    if ui.paused || ui.reveal > 0.18 {
        events.clear();
        *drag = Drag::default();
        return;
    }
    let direction = |keys| if keyboard.any_pressed(keys) { 1. } else { 0. };
    let x = direction([KeyCode::KeyD, KeyCode::ArrowRight])
        - direction([KeyCode::KeyA, KeyCode::ArrowLeft]);
    let y = direction([KeyCode::KeyW, KeyCode::ArrowUp])
        - direction([KeyCode::KeyS, KeyCode::ArrowDown]);
    position += Vec2::new(x, y).normalize_or_zero() * 480. * dt * projection.scale;

    // WindowEvent preserves cursor/button order even when a short drag fits in one frame.
    let mut pointer = drag.last.or_else(|| window.cursor_position());
    for event in events.read() {
        match event {
            WindowEvent::CursorMoved(event) => {
                if let Some(previous) = pointer
                    && drag.button.is_some()
                {
                    let delta = event.position - previous;
                    if drag.panning {
                        position += Vec2::new(-delta.x, delta.y) * projection.scale;
                    } else {
                        drag.pending += delta;
                        if drag.pending.length() >= 5. {
                            drag.panning = true;
                            position +=
                                Vec2::new(-drag.pending.x, drag.pending.y) * projection.scale;
                        }
                    }
                }
                pointer = Some(event.position);
            }
            WindowEvent::MouseButtonInput(event)
                if matches!(
                    event.button,
                    MouseButton::Left | MouseButton::Middle | MouseButton::Right
                ) =>
            {
                if event.state == ButtonState::Pressed && !over_ui {
                    drag.button = Some(event.button);
                    drag.pending = Vec2::ZERO;
                    drag.panning = false;
                } else if event.state == ButtonState::Released && drag.button == Some(event.button)
                {
                    if !drag.panning
                        && !over_ui
                        && event.button == MouseButton::Left
                        && let Some(pointer) = pointer
                        && let Ok(world) = camera.viewport_to_world_2d(global, pointer)
                    {
                        if let Some(trap) = ui.trap {
                            let placed = battle.place_trap(trap, world);
                            ui.trap_hint = if placed {
                                "Trap placed. Click another spot, or Esc to finish."
                            } else {
                                "Use clear ground outside the fort, away from other traps."
                            };
                        } else {
                            ui.selected = battle
                                .mounts
                                .iter()
                                .enumerate()
                                .map(|(index, mount)| (index, mount.pos.distance_squared(world)))
                                .filter(|&(_, distance)| distance < 44. * 44.)
                                .min_by(|a, b| a.1.total_cmp(&b.1))
                                .map(|(index, _)| index);
                        }
                    }
                    drag.button = None;
                    drag.panning = false;
                }
            }
            WindowEvent::MouseWheel(wheel) if !over_ui && wheel.y != 0. => {
                if let Some(pointer) = pointer
                    && let Ok(world) = camera.viewport_to_world_2d(global, pointer)
                {
                    let base = projection.scale;
                    projection.scale = (base * 1.13_f32.powf(-wheel.y.signum())).clamp(0.52, 2.45);
                    position += (world - position) * (1. - projection.scale / base);
                }
            }
            WindowEvent::CursorLeft(_) => {
                pointer = None;
                drag.button = None;
                drag.panning = false;
            }
            _ => {}
        }
    }
    drag.last = pointer;
    ui.trap_preview = if ui.trap.is_some() && !over_ui {
        pointer.and_then(|pointer| camera.viewport_to_world_2d(global, pointer).ok())
    } else {
        None
    };
    let screen = Vec2::new(window.width(), window.height()) * projection.scale;
    let limit = (Vec2::splat(FIELD + 75.) - screen * 0.37).max(Vec2::splat(75.));
    let bounded = position.clamp(-limit, limit);
    if drag.panning {
        position = bounded + (position - bounded).clamp(-screen * 0.16, screen * 0.16);
    } else {
        position = position.lerp(bounded, 1. - (-14. * dt).exp());
    }
    transform.translation.x = position.x;
    transform.translation.y = position.y;
}

struct Painter<'a, 'w, 's> {
    commands: &'a mut Commands<'w, 's>,
    cache: &'a mut DrawCache,
    used: HashSet<(u8, u64)>,
}

impl Painter<'_, '_, '_> {
    fn sprite(&mut self, group: u8, id: u64, sprite: Sprite, pos: Vec2, z: f32, angle: f32) {
        let key = (group, id);
        self.used.insert(key);
        let transform =
            Transform::from_translation(pos.extend(z)).with_rotation(Quat::from_rotation_z(angle));
        if let Some(&entity) = self.cache.0.get(&key) {
            self.commands.entity(entity).insert((sprite, transform));
        } else {
            let entity = self.commands.spawn((sprite, transform, Scenery)).id();
            self.cache.0.insert(key, entity);
        }
    }

    fn image(
        &mut self,
        group: u8,
        id: u64,
        image: &Handle<Image>,
        size: Vec2,
        pos: Vec2,
        z: f32,
        angle: f32,
        color: Color,
    ) {
        self.sprite(
            group,
            id,
            Sprite {
                image: image.clone(),
                custom_size: Some(size),
                color,
                ..default()
            },
            pos,
            z,
            angle,
        );
    }

    fn solid(&mut self, group: u8, id: u64, color: Color, size: Vec2, pos: Vec2, z: f32) {
        self.sprite(group, id, Sprite::from_color(color, size), pos, z, 0.);
    }

    fn expire(self) {
        self.cache.0.retain(|key, entity| {
            if self.used.contains(key) {
                true
            } else {
                self.commands.entity(*entity).despawn();
                false
            }
        });
    }
}

fn lighting(light: f32, min: f32, alpha: f32) -> Color {
    let v = min + (1. - min) * light;
    Color::srgba(
        v * (0.91 + 0.09 * light),
        v * (0.965 + 0.035 * light),
        v,
        alpha,
    )
}

fn north_angle(direction: Vec2) -> f32 {
    Vec2::Y.angle_to(direction)
}

fn rect(cell_x: u32, cell_y: u32, columns: u32, index: usize) -> Rect {
    let i = index as u32;
    let start = Vec2::new((i % columns * cell_x) as f32, (i / columns * cell_y) as f32);
    Rect::from_corners(start, start + Vec2::new(cell_x as f32, cell_y as f32))
}

pub fn draw_world(
    mut commands: Commands,
    mut cache: ResMut<DrawCache>,
    battle: Res<Battle>,
    art: Res<Art>,
    ui: Res<Interface>,
) {
    let mut p = Painter {
        commands: &mut commands,
        cache: &mut cache,
        used: HashSet::new(),
    };
    let ground = lighting(battle.light, 0.54, 1.);
    let detail = lighting(battle.light, 0.76, 1.);
    let (wall_art, post_art) = match battle.material {
        Material::Wood => (&art.wall, &art.post),
        Material::Stone => (&art.stone, &art.stone_post),
        Material::Metal => (&art.metal, &art.metal_post),
    };
    p.image(
        0,
        0,
        &art.terrain,
        Vec2::splat(FIELD * 2.),
        Vec2::ZERO,
        -20.,
        0.,
        ground,
    );
    for side in 0..4 {
        let dir = [Vec2::Y, Vec2::X, Vec2::NEG_Y, Vec2::NEG_X][side];
        let tangent = Vec2::new(dir.y, -dir.x);
        let out = dir * (FIELD - 4.);
        let border_dims = if side % 2 == 0 {
            Vec2::new(2. * FIELD, 3.)
        } else {
            Vec2::new(3., 2. * FIELD)
        };
        p.solid(
            0,
            2 + side as u64,
            Color::srgba(0.79, 0.79, 0.70, 0.39),
            border_dims,
            out,
            -19.,
        );
        for tile in 0..7 {
            let size = FORT * 2. / 7.;
            let pos = dir * FORT + tangent * ((tile as f32 + 0.5) * size - FORT);
            p.image(
                1,
                (side * 7 + tile) as u64,
                wall_art,
                Vec2::new(size + 0.8, 24.),
                pos,
                4.,
                north_angle(dir),
                detail,
            );
        }
        let pos = dir * FORT + tangent * FORT;
        p.image(
            2,
            side as u64,
            post_art,
            Vec2::splat(32.),
            pos,
            4.4,
            north_angle(dir),
            detail,
        );
        p.image(
            3,
            side as u64,
            &art.glow,
            Vec2::splat(157.),
            pos - dir * 20.,
            4.6,
            0.,
            Color::srgba(1., 0.68, 0.37, 0.08 + (1. - battle.light) * 0.27),
        );
        if battle.fence.built {
            let electrical = battle.fence.electric
                && battle.fuel >= 2
                && battle.fence.intact()
                && battle.phase == Phase::Night;
            let fence_health = battle.fence.health / Perimeter::HP;
            let fence_color = if electrical {
                Color::srgba(0.65, 0.84, 0.89, 0.96)
            } else {
                lighting(battle.light, 0.75, 0.28 + 0.72 * fence_health.sqrt())
            };
            for tile in 0..10 {
                let width = FENCE * 0.2;
                let pos = dir * FENCE + tangent * ((tile as f32 + 0.5) * width - FENCE);
                p.image(
                    22,
                    (side * 10 + tile) as u64,
                    &art.fence,
                    Vec2::new(width + 1., if battle.fence.intact() { 14. } else { 6. }),
                    pos,
                    3.8,
                    north_angle(dir),
                    fence_color,
                );
            }
        }
    }
    let camp = [
        (Vec2::new(-29., 11.), Vec2::new(141., 117.), -0.02),
        (Vec2::new(-72., -72.), Vec2::new(103., 41.), 0.04),
        (Vec2::new(72., -67.), Vec2::new(75., 51.), 0.10),
        (Vec2::new(61., 13.), Vec2::new(67., 54.), -0.03),
    ];
    for (i, (pos, dims, angle)) in camp.into_iter().enumerate() {
        p.image(
            21,
            i as u64 * 2,
            &art.shadow,
            dims * 1.14,
            pos - Vec2::new(4., 7.),
            0.21,
            angle,
            Color::srgba(0., 0., 0., 0.60),
        );
        p.image(
            21,
            i as u64 * 2 + 1,
            &art.props[i],
            dims,
            pos,
            0.85,
            angle,
            detail,
        );
    }
    p.image(
        21,
        12,
        &art.glow,
        Vec2::splat(145.),
        Vec2::new(65., 12.),
        0.7,
        0.,
        Color::srgba(1., 0.73, 0.47, 0.08 + (1. - battle.light) * 0.18),
    );
    if battle.tower {
        p.image(
            23,
            0,
            &art.shadow,
            Vec2::splat(108.),
            Vec2::new(-130., 99.),
            0.4,
            0.,
            Color::srgba(0., 0., 0., 0.59),
        );
        p.image(
            23,
            1,
            &art.tower,
            Vec2::splat(99.),
            Vec2::new(-129., 109.),
            2.0,
            0.,
            detail,
        );
    }
    if battle.searchlight {
        let angle = north_angle(battle.beam_aim);
        p.image(
            23,
            2,
            &art.searchlight,
            Vec2::splat(52.),
            LIGHT_POSITION,
            4.0,
            angle,
            detail,
        );
        if battle.beam {
            p.image(
                23,
                3,
                &art.beam,
                Vec2::new(370., LIGHT_RANGE),
                LIGHT_POSITION + battle.beam_aim * (LIGHT_RANGE * 0.5),
                2.4,
                angle,
                Color::srgba(1., 0.88, 0.68, 0.52),
            );
            p.image(
                23,
                4,
                &art.glow,
                Vec2::splat(84.),
                LIGHT_POSITION,
                4.2,
                0.,
                Color::srgba(1., 0.86, 0.65, 0.44),
            );
        }
    }
    for trap in &battle.traps {
        let (image, size) = trap_art(&art, trap.kind);
        p.image(
            24,
            trap.id,
            image,
            Vec2::splat(size),
            trap.pos,
            2.2,
            0.,
            detail,
        );
    }
    if let Some(kind) = ui.trap
        && let Some(pos) = ui.trap_preview
    {
        let (image, size) = trap_art(&art, kind);
        let color = if battle.can_place_trap(kind, pos) {
            Color::srgba(0.77, 0.94, 0.75, 0.84)
        } else {
            Color::srgba(0.99, 0.44, 0.35, 0.60)
        };
        p.image(
            25,
            0,
            &art.glow,
            Vec2::splat(size * 1.75),
            pos,
            2.5,
            0.,
            color.with_alpha(0.43),
        );
        p.image(25, 1, image, Vec2::splat(size), pos, 7.6, 0., color);
    }
    for (index, mount) in battle.mounts.iter().enumerate() {
        let id = index as u64;
        let selected = ui.selected == Some(index);
        if selected {
            p.image(
                4,
                id,
                &art.glow,
                Vec2::splat(90.),
                mount.pos,
                5.,
                0.,
                Color::srgba(1., 0.73, 0.38, 0.56),
            );
            p.solid(
                19,
                id,
                Color::srgb(0.93, 0.73, 0.45),
                Vec2::new(14., 2.),
                mount.pos - mount.outward * 23.,
                5.4,
            );
        }
        let color = if mount.gun.is_some() {
            detail
        } else {
            Color::srgba(0.79, 0.80, 0.78, 0.78)
        };
        p.image(
            5,
            id,
            &art.mount,
            Vec2::splat(42.),
            mount.pos,
            5.1,
            north_angle(mount.outward),
            color,
        );
        if let Some(gun) = mount.gun {
            let angle = north_angle(mount.aim);
            let dimensions = match gun {
                Gun::MachineGun => Vec2::new(47., 49.),
                Gun::Cannon => Vec2::new(36., 59.),
                Gun::Mortar => Vec2::new(48., 50.),
                _ => Vec2::new(49., 61.),
            };
            p.image(
                6,
                id,
                &art.guns[gun as usize],
                dimensions,
                mount.pos - mount.aim * mount.recoil * 5.2,
                6.,
                angle,
                detail,
            );
        } else {
            p.solid(
                20,
                id * 2,
                Color::srgba(0.82, 0.80, 0.71, 0.76),
                Vec2::new(11., 2.),
                mount.pos,
                5.3,
            );
            p.solid(
                20,
                id * 2 + 1,
                Color::srgba(0.82, 0.80, 0.71, 0.76),
                Vec2::new(2., 11.),
                mount.pos,
                5.3,
            );
        }
    }

    for enemy in &battle.enemies {
        let art_unit = &art.units[enemy.kind as usize];
        let spec = enemy.kind.spec();
        let size = spec.size * if enemy.boss { 1.16 } else { 1. };
        let base_angle = north_angle(enemy.facing);
        let (image, texture, dimensions, shift, angle, opacity, z) = match enemy.state {
            EnemyState::Advance => (
                &art_unit.movement,
                rect(
                    256,
                    256,
                    6,
                    ((enemy.age * art_unit.fps) as usize) % art_unit.frames,
                ),
                Vec2::splat(size),
                Vec2::ZERO,
                base_angle,
                1.,
                3.2,
            ),
            EnemyState::Attack { time, .. } => {
                let progress = (time / spec.interval).clamp(0., 0.999);
                let frame = (progress * 8.) as usize;
                (
                    &art_unit.actions,
                    rect(256, 256, 4, frame),
                    Vec2::splat(size),
                    enemy.facing
                        * (progress * std::f32::consts::PI).sin()
                        * if enemy.kind == Kind::Bear { 14. } else { 9. },
                    base_angle,
                    1.,
                    3.3,
                )
            }
            EnemyState::Dead(time) => {
                let frame = (time * 14.).min(7.) as usize + 8;
                let opacity = (1. - ((time - 2.15) / 1.05).clamp(0., 1.)).powf(1.05);
                p.image(
                    7,
                    enemy.id,
                    &art.stain,
                    Vec2::splat(size * 0.8),
                    enemy.pos,
                    0.5,
                    base_angle,
                    Color::srgba(0.62, 0.37, 0.32, opacity * 0.5),
                );
                (
                    &art_unit.actions,
                    rect(256, 256, 4, frame),
                    Vec2::splat(size),
                    -enemy.facing * (time * 19.).min(12.),
                    base_angle,
                    opacity,
                    1.2,
                )
            }
            EnemyState::Emerging(time) => {
                let t = (time / 1.12).clamp(0.01, 1.);
                let height = (t * t * (3. - 2. * t)).max(0.05);
                (
                    &art_unit.actions,
                    rect(256, 256, 4, (t * 6.) as usize),
                    Vec2::new(size * (0.73 + 0.27 * t), size * height),
                    -enemy.facing * (1. - height) * 16.,
                    base_angle,
                    t.min(0.83) / 0.83,
                    2.5,
                )
            }
        };
        let pos = enemy.pos + shift;
        p.image(
            8,
            enemy.id,
            &art.shadow,
            Vec2::new(size * 0.61, size * 0.49),
            pos - Vec2::new(3., 5.),
            z - 0.2,
            angle,
            Color::srgba(0., 0., 0., opacity * 0.57),
        );
        let color = if enemy.damage_flash > 0. {
            Color::srgba(1., 0.81, 0.67, opacity)
        } else {
            lighting(battle.light, 0.79, opacity)
        };
        p.sprite(
            9,
            enemy.id,
            Sprite {
                image: image.clone(),
                rect: Some(texture),
                custom_size: Some(dimensions),
                color,
                ..default()
            },
            pos,
            z,
            angle,
        );
        if enemy.life > 0. && enemy.life < enemy.max_life {
            let width = if enemy.boss {
                59.
            } else {
                (size * 0.53).clamp(27., 46.)
            };
            let fraction = enemy.life / enemy.max_life;
            let bar = enemy.pos + Vec2::new(0., size * 0.43 + 4.);
            p.solid(
                10,
                enemy.id,
                Color::srgba(0.07, 0.07, 0.065, 0.92),
                Vec2::new(width + 2., 6.),
                bar,
                12.,
            );
            p.solid(
                11,
                enemy.id,
                if enemy.boss {
                    Color::srgb(0.91, 0.54, 0.30)
                } else {
                    Color::srgb(0.74, 0.27, 0.23)
                },
                Vec2::new(width * fraction, 3.),
                bar + Vec2::new(-width * (1. - fraction) * 0.5, 0.),
                12.1,
            );
        }
    }

    for shot in &battle.shots {
        let (pos, height) = shot.position();
        let heading = (shot.end - shot.start).normalize_or_zero();
        let screen_pos = pos + Vec2::new(0., height * 0.55);
        let angle = heading.to_angle();
        if shot.arc > 0. {
            let size = 25. - height * 0.067;
            p.image(
                12,
                shot.id,
                &art.shadow,
                Vec2::new(size, size * 0.62),
                pos,
                7.1,
                0.,
                Color::srgba(0., 0., 0., 0.57 - height * 0.0016),
            );
        }
        let image = match shot.gun {
            Gun::Mortar => &art.grenade,
            Gun::Cannon | Gun::Artillery | Gun::Missile => &art.shell,
            Gun::Rotary | Gun::Flak => &art.burst,
            _ => &art.bullet,
        };
        p.image(
            13,
            shot.id,
            image,
            if shot.arc > 0. {
                Vec2::new(23. + height * 0.036, 12.)
            } else {
                Vec2::new(18., 5.)
            },
            screen_pos,
            9. + height * 0.03,
            angle,
            Color::WHITE,
        );
        if shot.arc > 0. || shot.gun == Gun::Missile {
            let past = (shot.elapsed / shot.duration - 0.08).max(0.);
            let tail = shot.start.lerp(shot.end, past)
                + Vec2::Y * shot.arc * 4. * past * (1. - past) * 0.55;
            let delta = screen_pos - tail;
            p.sprite(
                14,
                shot.id,
                Sprite::from_color(
                    Color::srgba(0.85, 0.77, 0.61, 0.46),
                    Vec2::new(delta.length().max(1.), 2.6),
                ),
                (tail + screen_pos) * 0.5,
                8.7 + height * 0.03,
                delta.to_angle(),
            );
        }
    }

    for fx in &battle.effects {
        let t = (fx.age / fx.life).clamp(0., 0.999);
        let (image, frame, opacity, angle) = match fx.kind {
            FxKind::Muzzle(Gun::Flamethrower) => (
                &art.flame,
                Some(rect(124, 50, 1, (t * 12.) as usize)),
                0.9,
                fx.facing.to_angle(),
            ),
            FxKind::Muzzle(_) => (
                &art.flashes,
                Some(rect(88, 100, 5, 25 + (t * 4.) as usize)),
                0.93,
                fx.facing.to_angle(),
            ),
            FxKind::Blast(Gun::Mortar) => (
                &art.explosions[0],
                Some(rect(256, 256, 8, (t * 44.) as usize)),
                0.96,
                0.,
            ),
            FxKind::Blast(Gun::Missile) => (
                &art.explosions[1],
                Some(rect(257, 251, 8, (t * 31.) as usize)),
                0.96,
                0.,
            ),
            FxKind::Blast(_) => (
                &art.explosions[2],
                Some(rect(181, 205, 4, (t * 16.) as usize)),
                0.96,
                0.,
            ),
            FxKind::Hit => (&art.glow, None, (1. - t) * 0.75, 0.),
            FxKind::Dirt => (&art.dirt, None, (1. - t) * 0.85, t * 1.1),
            FxKind::MineBlast => (
                &art.explosions[0],
                Some(rect(256, 256, 8, (t * 44.) as usize)),
                0.96,
                0.,
            ),
            FxKind::Shock => (&art.glow, None, (1. - t) * 0.94, 0.),
            FxKind::TrapFire => (
                &art.flame,
                Some(rect(124, 50, 1, ((fx.age * 22.) as usize) % 12)),
                0.77 * (1. - t * t),
                t * 10.,
            ),
        };
        if matches!(
            fx.kind,
            FxKind::Muzzle(_) | FxKind::Blast(_) | FxKind::MineBlast | FxKind::TrapFire
        ) {
            p.image(
                15,
                fx.id,
                &art.glow,
                Vec2::splat(fx.size * 1.57),
                fx.pos,
                7.7,
                0.,
                Color::srgba(1., 0.55, 0.18, (1. - t) * 0.4),
            );
        }
        let (pos, size) = if matches!(fx.kind, FxKind::Muzzle(Gun::Flamethrower)) {
            (
                fx.pos + fx.facing * 28.,
                Vec2::new(fx.size * 1.6, fx.size * 0.65),
            )
        } else if matches!(fx.kind, FxKind::Dirt) {
            (fx.pos, Vec2::splat(fx.size * (0.8 + t * 1.1)))
        } else {
            (fx.pos, Vec2::splat(fx.size))
        };
        p.sprite(
            16,
            fx.id,
            Sprite {
                image: image.clone(),
                rect: frame,
                custom_size: Some(size),
                color: if matches!(fx.kind, FxKind::Shock) {
                    Color::srgba(0.48, 0.86, 1., opacity)
                } else {
                    Color::srgba(1., 1., 1., opacity)
                },
                ..default()
            },
            pos,
            if matches!(fx.kind, FxKind::Dirt) {
                2.2
            } else {
                9.1
            },
            angle,
        );
    }
    p.expire();
}

fn trap_art(art: &Art, kind: TrapKind) -> (&Handle<Image>, f32) {
    match kind {
        TrapKind::Mine => (&art.mine, 35.),
        TrapKind::Pit => (&art.pit, 73.),
        TrapKind::Fire => (&art.fire_pot, 48.),
    }
}

pub fn simulate(time: Res<Time>, mut battle: ResMut<Battle>, ui: Res<Interface>) {
    if ui.paused {
        return;
    }
    battle.tick(time.delta_secs().min(0.05));
}

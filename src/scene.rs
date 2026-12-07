use std::collections::{HashMap, HashSet};

use bevy::{
    input::{ButtonState, mouse::MouseScrollUnit},
    prelude::*,
    window::{
        CursorIcon, CustomCursor, CustomCursorImage, PrimaryWindow, SystemCursorIcon, WindowEvent,
        WindowFocused,
    },
};
use bevy_egui::{EguiContexts, egui};

use crate::{
    assets::{Art, UnitArt},
    battle::{
        ATTACK_IMPACT, Battle, DeathOrigin, Enemy, EnemyState, FIELD, FORT, FxKind, GuardInput,
        Gun, HIT_TIME, HOME, Kind, LAND_HALF, Material, Phase, WALL_COLLAPSE_TIME, WALL_SIDES,
        WallEquipment,
    },
    fort::{FORT_GATE_CLOSE, FortTarget, JEEP_POS, JEEP_SIZE, Site},
    interface::{Interface, Placement},
};

mod enemy_death;
mod enemy_emergence;
mod engineering;
mod expedition;
pub(crate) mod fog;
mod guards;
mod trap_fire;
mod wall;
mod woodland;

#[derive(Component)]
pub struct FieldCamera;

#[derive(Default, Resource)]
pub struct Drag {
    last: Option<Vec2>,
    button: Option<MouseButton>,
    pending: Vec2,
    shooting: bool,
    pub(crate) panning: bool,
}

#[derive(Resource)]
pub(crate) struct GameCursors {
    arrow: CursorIcon,
    map_pan: CursorIcon,
}

#[derive(Component)]
pub struct Scenery;

#[derive(Default, Resource)]
pub struct DrawCache(HashMap<(u8, u64), Entity>);

fn farthest_zoom(viewport: Vec2) -> f32 {
    ((2. * LAND_HALF - 12.) / viewport.max_element().max(1.)).min(2.45)
}

fn fort_zoom(height: f32, phase: Phase) -> f32 {
    if phase == Phase::Day {
        (534. / (height - 150.).max(1.)).clamp(0.65, 1.30)
    } else {
        1.07
    }
}

fn world_point(pointer: Vec2, viewport: Vec2, center: Vec2, scale: f32) -> Vec2 {
    center + (pointer - viewport * 0.5) * Vec2::new(1., -1.) * scale
}

fn covered_center(position: Vec2, world_viewport: Vec2) -> Vec2 {
    let limit = (Vec2::splat(LAND_HALF - 4.) - world_viewport * 0.5).max(Vec2::ZERO);
    position.clamp(-limit, limit)
}

#[cfg(test)]
#[test]
fn maximum_zoom_keeps_every_viewport_corner_inside_the_terrain() {
    for viewport in [
        Vec2::new(1360., 850.),
        Vec2::new(7680., 4320.),
        Vec2::new(10240., 1440.),
        Vec2::new(1440., 7680.),
    ] {
        let world = viewport * farthest_zoom(viewport);
        let center = covered_center(Vec2::new(1400., -1500.), world);
        assert!((center.abs() + world * 0.5).max_element() < LAND_HALF);
    }
}

pub fn setup_camera(
    mut commands: Commands,
    assets: Res<AssetServer>,
    window: Single<Entity, With<PrimaryWindow>>,
) {
    commands.spawn((Camera2d, Msaa::Off, FieldCamera));
    let cursor = |path, hotspot| {
        CursorIcon::Custom(CustomCursor::Image(CustomCursorImage {
            handle: assets.load(path),
            hotspot,
            ..default()
        }))
    };
    let arrow = cursor("art/arrow-cursor.png", (1, 1));
    let map_pan = cursor("art/map-pan-cursor.png", (12, 12));
    commands.entity(*window).insert(arrow.clone());
    commands.insert_resource(GameCursors { arrow, map_pan });
}

pub(crate) fn apply_game_cursor(
    window: Option<Single<&mut CursorIcon, With<PrimaryWindow>>>,
    cursors: Res<GameCursors>,
) {
    let Some(mut cursor) = window else {
        return;
    };
    // Egui updates the window cursor when its requested icon changes.
    **cursor = match **cursor {
        CursorIcon::System(SystemCursorIcon::Default) => cursors.arrow.clone(),
        CursorIcon::System(SystemCursorIcon::Grabbing) => cursors.map_pan.clone(),
        _ => return,
    };
}

pub fn reset_camera(
    mut camera: Single<(&mut Transform, &mut Projection), With<FieldCamera>>,
    mut drag: ResMut<Drag>,
    window: Single<&Window>,
    battle: Res<Battle>,
) {
    camera.0.translation.x = HOME.x;
    camera.0.translation.y = HOME.y;
    if let Projection::Orthographic(projection) = &mut *camera.1 {
        projection.scale = fort_zoom(window.height(), battle.phase);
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
    mut window_camera: Single<(&mut Transform, &mut Projection), With<FieldCamera>>,
    window: Single<&Window>,
    keyboard: Res<ButtonInput<KeyCode>>,
    mut events: MessageReader<WindowEvent>,
    time: Res<Time>,
    mut drag: ResMut<Drag>,
    mut ui: ResMut<Interface>,
    mut battle: ResMut<Battle>,
) {
    let (transform, projection) = &mut *window_camera;
    let Projection::Orthographic(projection) = &mut **projection else {
        return;
    };
    let egui_context = contexts.ctx_mut().ok();
    let over_ui = |point: Vec2| {
        egui_context.as_ref().is_some_and(|ctx| {
            let point = point * window.scale_factor() / ctx.pixels_per_point();
            ctx.layer_id_at(egui::pos2(point.x, point.y))
                .is_some_and(|layer| layer.order != egui::Order::Background)
        })
    };
    let dt = time.delta_secs();
    battle.guard_input = None;
    if battle.phase != Phase::Night || battle.guards.is_empty() {
        ui.guard_control = false;
        drag.shooting = false;
    }
    let viewport = Vec2::new(window.width(), window.height());
    let farthest = farthest_zoom(viewport);
    let nearest = 0.52_f32.min(farthest);
    let mut position = transform.translation.truncate();
    projection.scale = projection.scale.clamp(nearest, farthest);
    if ui.reveal <= 0.18 {
        if keyboard.just_pressed(KeyCode::Escape) {
            ui.escape(battle.phase);
        } else if !ui.gameplay_blocked()
            && battle.phase == Phase::Night
            && keyboard.just_pressed(KeyCode::Space)
        {
            ui.paused = !ui.paused;
        } else if keyboard.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter]) {
            ui.begin_night(&mut battle);
        }
    }
    let cheat_shortcut = keyboard.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight])
        && keyboard.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let lost = battle.phase == Phase::Lost;
    let spectating = lost && ui.spectating();
    if !lost && cheat_shortcut && !ui.game_paused() && keyboard.just_pressed(KeyCode::ArrowUp) {
        battle.apply_cheat();
    }
    if battle.phase != Phase::Day {
        ui.placement = None;
    }
    if ui
        .selected
        .is_some_and(|target| !target.accessible(battle.phase))
    {
        ui.selected = None;
    }
    if ui.gameplay_blocked() || ui.reveal > 0.18 || (lost && !spectating) {
        events.clear();
        *drag = Drag::default();
        ui.hovered = None;
        ui.hovered_enemy = None;
        ui.placement_preview = None;
        let center = covered_center(position, viewport * projection.scale);
        transform.translation.x = center.x;
        transform.translation.y = center.y;
        ui.map_center = center;
        ui.map_scale = projection.scale;
        return;
    }
    if keyboard.just_pressed(KeyCode::Home) {
        position = HOME;
        projection.scale = fort_zoom(viewport.y, battle.phase);
    }
    if battle.phase == Phase::Night
        && !battle.guards.is_empty()
        && keyboard.just_pressed(KeyCode::KeyF)
    {
        ui.guard_control = !ui.guard_control;
        drag.button = None;
        drag.panning = false;
        drag.shooting = false;
        if ui.guard_control {
            ui.selected = None;
            position = HOME;
            projection.scale = fort_zoom(viewport.y, battle.phase);
        }
    }
    let direction = |keys| if keyboard.any_pressed(keys) { 1. } else { 0. };
    let x = direction([KeyCode::KeyD, KeyCode::ArrowRight])
        - direction([KeyCode::KeyA, KeyCode::ArrowLeft]);
    let move_up =
        keyboard.pressed(KeyCode::KeyW) || (!cheat_shortcut && keyboard.pressed(KeyCode::ArrowUp));
    let y = (if move_up { 1. } else { 0. }) - direction([KeyCode::KeyS, KeyCode::ArrowDown]);
    let movement = Vec2::new(x, y).normalize_or_zero();
    if !ui.guard_control {
        position += movement * 480. * dt * projection.scale;
    }

    // WindowEvent preserves cursor/button order even when a short drag fits in one frame.
    let mut pointer = drag.last.or_else(|| window.cursor_position());
    let mut fire_pressed = false;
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
                if ui.guard_control && event.button == MouseButton::Left =>
            {
                drag.shooting = event.state == ButtonState::Pressed
                    && pointer.is_some_and(|point| !over_ui(point));
                fire_pressed |= drag.shooting;
            }
            WindowEvent::MouseButtonInput(event)
                if matches!(
                    event.button,
                    MouseButton::Left | MouseButton::Middle | MouseButton::Right
                ) =>
            {
                if event.state == ButtonState::Pressed
                    && pointer.is_none_or(|point| !over_ui(point))
                {
                    drag.button = Some(event.button);
                    drag.pending = Vec2::ZERO;
                    drag.panning = false;
                } else if event.state == ButtonState::Released && drag.button == Some(event.button)
                {
                    if !lost
                        && !drag.panning
                        && event.button == MouseButton::Left
                        && let Some(pointer) = pointer
                        && !over_ui(pointer)
                    {
                        let world = world_point(pointer, viewport, position, projection.scale);
                        match ui.placement {
                            Some(Placement::Trap(trap)) => {
                                let placed = battle.place_trap(trap, world);
                                ui.placement_hint = if !battle.can_build_trap(trap) {
                                    "Out of supplies or trap slots. Press Esc to finish."
                                } else if placed {
                                    "Placed. Click another spot, or press Esc to finish."
                                } else {
                                    "Use dry, clear ground outside the fort, away from other traps."
                                };
                            }
                            Some(Placement::Wall(equipment)) => {
                                if WallEquipment::tile_at(world).is_some_and(|tile| {
                                    battle.place_wall_equipment(equipment, tile)
                                }) {
                                    ui.placement = None;
                                } else {
                                    ui.placement_hint = "Choose an open, intact slot on the wall.";
                                }
                            }
                            None => ui.selected = FortTarget::at(&battle, world),
                        }
                    }
                    drag.button = None;
                    drag.panning = false;
                }
            }
            WindowEvent::MouseWheel(wheel) if wheel.y != 0. => {
                if let Some(pointer) = pointer.filter(|&point| !over_ui(point)) {
                    let base = projection.scale;
                    let world = world_point(pointer, viewport, position, base);
                    let steps = match wheel.unit {
                        MouseScrollUnit::Line => wheel.y,
                        MouseScrollUnit::Pixel => wheel.y / 60.,
                    };
                    projection.scale =
                        (base * 1.13_f32.powf(-steps.clamp(-32., 32.))).clamp(nearest, farthest);
                    position += (world - position) * (1. - projection.scale / base);
                }
            }
            WindowEvent::CursorLeft(_)
            | WindowEvent::WindowFocused(WindowFocused { focused: false, .. }) => {
                pointer = None;
                drag.button = None;
                drag.panning = false;
                drag.shooting = false;
            }
            _ => {}
        }
    }
    drag.last = pointer;
    if let Some(departure) = ui.departures.front()
        && departure.elapsed < 0.95
        && !drag.panning
        && movement == Vec2::ZERO
        && !ui.guard_control
        && ui.selected.is_none()
    {
        let follow = 1. - (-6.5 * dt).exp();
        position = position.lerp(Vec2::new(53., -127.), follow);
        projection.scale += (fort_zoom(viewport.y, Phase::Day) - projection.scale) * follow;
    }
    let screen = viewport * projection.scale;
    let limit = (Vec2::splat(FIELD + 75.) - screen * 0.37).max(Vec2::splat(75.));
    let bounded = position.clamp(-limit, limit);
    if drag.panning {
        position = bounded + (position - bounded).clamp(-screen * 0.16, screen * 0.16);
    } else {
        position = position.lerp(bounded, 1. - (-14. * dt).exp());
    }
    let center = covered_center(position, screen);
    transform.translation.x = center.x;
    transform.translation.y = center.y;
    ui.map_center = center;
    ui.map_scale = projection.scale;
    let world = pointer
        .filter(|&point| !over_ui(point) && !drag.panning)
        .map(|point| world_point(point, viewport, center, projection.scale));
    if ui.guard_control && !ui.paused {
        battle.guard_input = Some(GuardInput {
            movement,
            aim: world,
            fire: fire_pressed || drag.shooting,
        });
    }
    ui.placement_preview = world.filter(|_| ui.placement.is_some());
    ui.hovered = world
        .filter(|_| ui.placement.is_none() && !ui.guard_control)
        .and_then(|point| {
            if spectating {
                FortTarget::weapon_at(&battle, point)
            } else {
                FortTarget::at(&battle, point)
            }
        });
    ui.hovered_enemy = world
        .filter(|_| !ui.guard_control)
        .filter(|_| battle.phase == Phase::Night || spectating)
        .and_then(|point| {
            battle
                .enemies
                .iter()
                .filter(|enemy| enemy.inspectable() && battle.can_see(enemy.pos))
                .filter_map(|enemy| {
                    let offset = (point - enemy.pos) / enemy.size();
                    let along = enemy.facing.dot(offset) / 0.43;
                    let across = enemy.facing.perp_dot(offset) / 0.31;
                    let distance = along * along + across * across;
                    (distance <= 1.).then_some((enemy.id, distance))
                })
                .min_by(|(_, a), (_, b)| a.total_cmp(b))
                .map(|(id, _)| id)
        });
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

fn enemy_depth(y: f32) -> f32 {
    (-y * 0.00006).clamp(-0.05, 0.05)
}

fn north_angle(direction: Vec2) -> f32 {
    Vec2::Y.angle_to(direction)
}

fn rect(cell_x: u32, cell_y: u32, columns: u32, index: usize) -> Rect {
    let i = index as u32;
    let start = Vec2::new((i % columns * cell_x) as f32, (i / columns * cell_y) as f32);
    Rect::from_corners(start, start + Vec2::new(cell_x as f32, cell_y as f32))
}

fn hit_frame(flash: f32) -> usize {
    12 + ((1. - flash / HIT_TIME) * 6.).clamp(0., 5.) as usize
}

fn attack_pose(enemy: &Enemy, time: f32) -> (usize, Vec2, f32, Vec2) {
    let progress = (time / enemy.kind.spec().interval).clamp(0., 0.999);
    let windup = 0.31;
    let pose = if progress < windup {
        -(progress / windup).powi(2)
    } else if progress < ATTACK_IMPACT {
        2.15 * ((progress - windup) / (ATTACK_IMPACT - windup)).powi(2) - 1.
    } else {
        1.15 * (1. - (progress - ATTACK_IMPACT) / 0.37).max(0.).powi(2)
    };
    let recoil = match enemy.kind {
        Kind::Spitter => 0.035,
        Kind::Hound | Kind::Ravager | Kind::Feral => 0.23,
        Kind::Bear | Kind::Ogre | Kind::Mauler => 0.16,
        _ => 0.14,
    };
    // The strike cels already extend the paws and hands to the contact point.
    // Limit added translation and stretch so the anchored body stays outside the wall.
    let reach = if pose < 0. {
        recoil
    } else {
        match enemy.kind {
            Kind::Bear | Kind::Ogre => 0.004,
            Kind::Hound | Kind::Ravager => 0.025,
            Kind::Spitter => 0.035,
            _ => 0.012,
        }
    };
    let swing = if enemy.id.is_multiple_of(2) { 1. } else { -1. };
    let offset = enemy.facing * enemy.size() * reach * pose;
    let turn = swing * pose * reach * 0.82;
    let scale = Vec2::new(1. - reach * pose * 0.22, 1. + reach * pose * 0.58);
    let frame = if progress < ATTACK_IMPACT {
        (progress / ATTACK_IMPACT * 6.) as usize
    } else {
        6 + ((progress - ATTACK_IMPACT) / (1. - ATTACK_IMPACT) * 6.) as usize
    };
    (frame, offset, turn, scale)
}

fn draw_enemy_death(
    p: &mut Painter,
    art: &Art,
    unit: &UnitArt,
    enemy: &Enemy,
    time: f32,
    light: f32,
) {
    let size = enemy.size();
    let facing = north_angle(enemy.facing);
    let moving = !matches!(enemy.death_origin, DeathOrigin::Attack(_));
    let pose = enemy_death::sample(enemy.kind, enemy.id, time, moving);
    let world_offset = |offset: Vec2| offset.rotate(Vec2::from_angle(facing)) * size;
    let mut pos = enemy.pos + world_offset(pose.offset);
    let mut angle = facing + pose.turn;
    let mut scale = pose.scale;
    let z = 3.2 - 2. * pose.fall;

    let source = match enemy.death_origin {
        DeathOrigin::Moving => (&unit.movement, (enemy.stride * 24.) as usize),
        DeathOrigin::Hit(flash) => (&unit.actions, hit_frame(flash)),
        DeathOrigin::Attack(time) => {
            let (frame, offset, turn, attack_scale) = attack_pose(enemy, time);
            let follow_through = 1. - enemy_death::smooth(pose.fall.sqrt());
            pos += offset * follow_through;
            angle += turn * follow_through;
            scale *= Vec2::ONE.lerp(attack_scale, follow_through);
            (&unit.actions, frame)
        }
    };

    if pose.impact_age > 0. {
        let spread = enemy_death::smooth(pose.impact_age / 0.95);
        p.image(
            7,
            enemy.id,
            &art.stain,
            Vec2::new(0.56, 0.80) * size * (0.50 + 0.50 * spread),
            enemy.pos + world_offset(pose.resting_offset),
            0.5,
            facing,
            Color::srgba(0.51, 0.29, 0.24, pose.opacity * 0.39 * spread),
        );
        if enemy.kind != Kind::Bloater && pose.impact_age < 0.30 {
            let dust = pose.impact_age / 0.30;
            let alpha = (dust * 6.).min(1.) * (1. - dust).powi(2);
            p.image(
                26,
                enemy.id,
                &art.dirt,
                Vec2::new(0.72, 0.64) * size * (0.62 + 0.59 * dust),
                enemy.pos + world_offset(pose.contact_offset),
                1.4,
                facing,
                Color::srgba(0.76, 0.70, 0.58, alpha * (size / 430.).min(0.34)),
            );
        }
    }

    p.image(
        8,
        enemy.id,
        &art.shadow,
        pose.shadow_scale * size,
        pos + pose.shadow_offset.rotate(Vec2::from_angle(angle)) * size
            - Vec2::new(3., 5.).lerp(Vec2::new(0., 1.), pose.fall),
        z - 0.2,
        angle,
        Color::srgba(0., 0., 0., pose.opacity * (0.57 - 0.04 * pose.fall)),
    );

    if pose.source_mix < 1. {
        p.sprite(
            9,
            enemy.id,
            Sprite {
                image: unit.actions.clone(),
                rect: Some(rect(256, 256, 6, pose.frame)),
                custom_size: Some(scale * size),
                color: lighting(light, 0.79, pose.opacity * (1. - pose.source_mix)),
                flip_x: pose.flip,
                ..default()
            },
            pos,
            z,
            angle,
        );
    }
    if pose.source_mix > 0. {
        p.sprite(
            27,
            enemy.id,
            Sprite {
                image: source.0.clone(),
                rect: Some(rect(256, 256, 6, source.1)),
                custom_size: Some(scale * size),
                color: lighting(light, 0.79, pose.opacity * pose.source_mix),
                ..default()
            },
            pos,
            z + 0.001,
            angle,
        );
    }
}

pub fn draw_world(
    mut commands: Commands,
    mut cache: ResMut<DrawCache>,
    battle: Res<Battle>,
    art: Res<Art>,
    mut images: ResMut<Assets<Image>>,
    ui: Res<Interface>,
    mut fog: ResMut<fog::Fog>,
) {
    let mut p = Painter {
        commands: &mut commands,
        cache: &mut cache,
        used: HashSet::new(),
    };
    let ground = lighting(battle.light, 0.54, 1.);
    let detail = lighting(battle.light, 0.76, 1.);
    let wall_art = wall::WallArt::new(&art, &images, battle.material);
    let post_art = match battle.material {
        Material::Wood => &art.post,
        Material::Stone => &art.stone_post,
        Material::Metal => &art.metal_post,
    };
    p.image(
        0,
        0,
        &art.wilderness,
        Vec2::splat(LAND_HALF * 2.),
        Vec2::ZERO,
        -21.,
        0.,
        ground,
    );
    p.image(
        0,
        1,
        &art.terrain,
        Vec2::splat(FIELD * 2.),
        Vec2::ZERO,
        -20.,
        0.,
        ground,
    );
    p.image(
        0,
        2,
        &art.apron,
        Vec2::splat(FORT * 2. + 44.),
        Vec2::ZERO,
        -18.,
        0.,
        ground,
    );
    p.image(
        0,
        3,
        &art.clearing,
        Vec2::splat(crate::battle::scenery::CLEARING_HALF * 2.),
        crate::battle::scenery::CLEARING_CENTER,
        -19.,
        0.,
        ground,
    );
    woodland::draw(&mut p, &art, &images, &battle);
    engineering::draw(&mut p, &art, &battle, &ui, detail);
    let departure = ui.departures.front();
    let gate_open = departure.map_or(0., |departure| departure.gate_open(FORT_GATE_CLOSE));
    expedition::approach(&mut p, &art, &battle, detail);
    wall_art.draw(&mut p, &art, &battle, detail, gate_open);
    for (side, dir) in WALL_SIDES.into_iter().enumerate() {
        let tangent = Vec2::new(dir.y, -dir.x);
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
    }
    let camp = [
        (Vec2::new(-97., -168.), Vec2::new(65., 23.), 0.04),
        (Vec2::new(176., -98.), Vec2::new(39., 27.), 0.10),
        (Vec2::new(-169., 49.), Vec2::new(35., 28.), -0.03),
        (Vec2::new(-179., -133.), Vec2::new(42., 37.), 0.13),
        (Vec2::new(-165., 153.), Vec2::new(31., 27.), -0.12),
        (Vec2::new(171., 154.), Vec2::new(43., 30.), 0.09),
        (Vec2::new(-183., 2.), Vec2::new(48., 47.), 0.02),
        (Vec2::new(41., 19.), Vec2::new(42., 33.), 0.04),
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
    for (index, building) in Site::ALL.into_iter().chain([Site::Garage]).enumerate() {
        let jeep = index == Site::ALL.len();
        if jeep
            && battle.expeditions.jeeps > 0
            && (battle.expeditions.available_jeeps() == 0
                || departure.is_some_and(|departure| departure.jeep && departure.elapsed < 1.2))
        {
            continue;
        }
        let (pos, dims, sprite) = if jeep {
            (JEEP_POS, JEEP_SIZE, &art.jeep)
        } else {
            let (pos, dims) = building.layout();
            (pos, dims, &art.buildings[index])
        };
        let id = index as u64;
        let target = FortTarget::Site(building);
        let highlighted = ui.hovered == Some(target) || ui.selected == Some(target);
        p.image(
            32,
            id,
            &art.shadow,
            dims * Vec2::new(1.13, 1.24),
            pos - Vec2::new(3., 9.),
            0.28,
            0.,
            Color::srgba(0.06, 0.05, 0.04, 0.83),
        );
        if highlighted {
            p.image(
                33,
                id,
                &art.glow,
                dims * Vec2::new(1.3, 0.9),
                pos - Vec2::Y * dims.y * 0.29,
                0.51,
                0.,
                Color::srgba(1., 0.66, 0.33, 0.36),
            );
        }
        p.image(
            34,
            id,
            if highlighted {
                &sprite.lit
            } else {
                &sprite.idle
            },
            dims,
            pos,
            1.05,
            if jeep { std::f32::consts::PI } else { 0. },
            detail,
        );
    }
    if let Some(departure) = departure {
        expedition::draw(&mut p, &art, departure, detail);
    }
    p.image(
        21,
        20,
        &art.glow,
        Vec2::splat(145.),
        Vec2::new(65., 12.),
        0.7,
        0.,
        Color::srgba(1., 0.73, 0.47, 0.08 + (1. - battle.light) * 0.18),
    );
    for (index, mount) in battle.mounts.iter().enumerate() {
        let id = index as u64;
        let support = mount.wall_tile().map(|tile| battle.wall_section(tile));
        if support.is_some_and(|section| section.open()) {
            continue;
        }
        let fall = support
            .filter(|section| section.integrity == 0.)
            .map_or(0., |section| 1. - section.collapse / WALL_COLLAPSE_TIME);
        let in_camp = support.is_none();
        let pos = mount.pos - mount.outward * (fall * 31.);
        let detail = detail.with_alpha((1. - fall).powi(2));
        let target = FortTarget::Mount(index);
        if in_camp {
            p.image(
                5,
                id * 2 + 1,
                &art.dirt,
                Vec2::splat(62.),
                pos,
                1.15,
                north_angle(mount.outward),
                ground,
            );
        }
        if fall == 0. && (ui.hovered == Some(target) || ui.selected == Some(target)) {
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
            Color::srgba(0.79, 0.80, 0.78, 0.78 * (1. - fall))
        };
        p.image(
            5,
            id * 2,
            &art.mount,
            Vec2::splat(if in_camp { 50. } else { 42. }),
            pos,
            5.1,
            north_angle(mount.outward) + fall * 0.45,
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
                pos - mount.aim * mount.recoil * 5.2,
                6.,
                angle + fall * 0.6,
                detail,
            );
        } else if fall == 0. {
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

    guards::draw(&mut p, &art, &battle, ui.guard_control);
    for enemy in &battle.enemies {
        if !battle.can_see(enemy.pos) {
            continue;
        }
        let art_unit = &art.units[enemy.kind as usize];
        let size = enemy.size();
        let mut angle = north_angle(enemy.facing);
        let mut pos = enemy.pos;
        let mut dimensions = Vec2::splat(size);
        let (image, frame, opacity, z) = match enemy.state {
            EnemyState::Advance | EnemyState::Breach { .. } if enemy.damage_flash > 0. => {
                (&art_unit.actions, hit_frame(enemy.damage_flash), 1., 3.2)
            }
            EnemyState::Advance | EnemyState::Breach { .. } => {
                (&art_unit.movement, (enemy.stride * 24.) as usize, 1., 3.2)
            }
            EnemyState::Attack { time, .. } => {
                let (frame, offset, turn, scale) = attack_pose(enemy, time);
                pos += offset;
                angle += turn;
                dimensions *= scale;
                (&art_unit.actions, frame, 1., 3.3)
            }
            EnemyState::Dead(time) => {
                draw_enemy_death(&mut p, &art, art_unit, enemy, time, battle.light);
                continue;
            }
            EnemyState::Emerging(time) => {
                enemy_emergence::draw(&mut p, &art, art_unit, enemy, time, battle.light);
                continue;
            }
        };
        let z = z + enemy_depth(enemy.pos.y);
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
        let lit = battle.searchlight_clarity(enemy.pos).is_some();
        let light = if lit { 1. } else { battle.light };
        let color = if enemy.damage_flash > 0. && enemy.life > 0. {
            let level = lighting(light, 0.79, 1.).to_srgba().red;
            let hit = enemy.damage_flash / HIT_TIME;
            Color::srgba(
                (level + 0.23 * hit).min(1.),
                level - 0.12 * hit,
                level - 0.16 * hit,
                opacity,
            )
        } else if lit {
            Color::srgba(1., 0.94, 0.80, opacity)
        } else {
            lighting(light, 0.79, opacity)
        };
        p.sprite(
            9,
            enemy.id,
            Sprite {
                image: image.clone(),
                rect: Some(rect(256, 256, 6, frame)),
                custom_size: Some(dimensions),
                color,
                ..default()
            },
            pos,
            z,
            angle,
        );
        if enemy.burn > 0. {
            trap_fire::draw_burning_enemy(&mut p, &art, enemy, pos, z, battle.total_time);
        }
        if enemy.available()
            && (enemy.life < enemy.max_life || ui.hovered_enemy == Some(enemy.id) || enemy.boss)
        {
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
                } else if enemy.kind.armor() > 0. {
                    Color::srgb(0.46, 0.68, 0.82)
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
        let (screen_pos, angle) = shot.screen_flight(0.);
        let image = match shot.gun {
            Gun::Mortar => &art.mortar_round,
            Gun::Cannon | Gun::Artillery | Gun::Missile => &art.shell,
            Gun::Rotary | Gun::Flak => &art.burst,
            _ => &art.bullet,
        };
        p.image(
            13,
            shot.id,
            image,
            if shot.arc > 0. {
                Vec2::new(23., 11.)
            } else {
                Vec2::new(18., 5.)
            },
            screen_pos,
            9.,
            angle,
            Color::WHITE,
        );
        if shot.gun == Gun::Missile {
            let (tail, _) = shot.screen_flight(0.08);
            let delta = screen_pos - tail;
            p.sprite(
                14,
                shot.id,
                Sprite::from_color(
                    Color::srgba(0.85, 0.77, 0.61, 0.46),
                    Vec2::new(delta.length().max(1.), 2.6),
                ),
                (tail + screen_pos) * 0.5,
                8.7,
                delta.to_angle(),
            );
        }
    }

    for fx in &battle.effects {
        if !battle.can_see(fx.pos) {
            continue;
        }
        let t = (fx.age / fx.life).clamp(0., 0.999);
        let (image, frame, opacity, angle) = match fx.kind {
            FxKind::RifleTrace(end) => {
                let delta = end - fx.pos;
                p.sprite(
                    16,
                    fx.id,
                    Sprite::from_color(
                        Color::srgba(1., 0.83, 0.52, (1. - t) * 0.75),
                        Vec2::new(delta.length(), 1.65),
                    ),
                    (end + fx.pos) * 0.5,
                    8.7,
                    delta.to_angle(),
                );
                continue;
            }
            FxKind::DisturbedGround => {
                enemy_emergence::draw_settling_ground(&mut p, &art, fx, battle.light);
                continue;
            }
            FxKind::WallImpact { collapse } => {
                wall_art.impact(&mut p, &art, fx, collapse, detail);
                continue;
            }
            FxKind::TrapFire => {
                trap_fire::draw(&mut p, &art, fx);
                continue;
            }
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
            FxKind::Spit => (&art.glow, None, 0.73, 0.),
            FxKind::Rupture => (&art.dirt, None, (1. - t) * 0.81, t * 1.4),
        };
        if matches!(
            fx.kind,
            FxKind::Muzzle(_) | FxKind::Blast(_) | FxKind::MineBlast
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
        } else if matches!(fx.kind, FxKind::Spit) {
            (
                fx.pos - fx.facing * fx.size * (1. - t),
                Vec2::splat(22. - t * 7.),
            )
        } else if matches!(fx.kind, FxKind::Dirt | FxKind::Rupture) {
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
                color: match fx.kind {
                    FxKind::Shock => Color::srgba(0.48, 0.86, 1., opacity),
                    FxKind::Spit | FxKind::Rupture => Color::srgba(0.62, 0.78, 0.29, opacity),
                    _ => Color::srgba(1., 1., 1., opacity),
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
    fog.draw(&mut p, &battle, &mut images);
    p.expire();
}

pub fn simulate(time: Res<Time>, mut battle: ResMut<Battle>, ui: Res<Interface>) {
    if ui.game_paused() || ui.reveal > 0.18 {
        return;
    }
    battle.tick(time.delta_secs().min(0.05));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn camera_app() -> App {
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<bevy_egui::EguiUserTextures>()
            .init_resource::<Time>()
            .init_resource::<Drag>()
            .init_resource::<Interface>()
            .insert_resource(Battle::new("Test".into(), false))
            .add_message::<WindowEvent>()
            .add_systems(Update, camera_input);
        app.world_mut().spawn(Window::default());
        app.world_mut().spawn((Camera2d, FieldCamera));
        app
    }

    #[test]
    fn soldier_mode_routes_movement_and_a_quick_click_to_the_guard() {
        use crate::battle::Job;
        use bevy::{input::mouse::MouseButtonInput, window::CursorMoved};

        let mut app = camera_app();
        let world = app.world_mut();
        let mut battle = world.resource_mut::<Battle>();
        battle.assign(Job::Soldiers, 1);
        battle.start_night();
        world
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyF);
        app.update();
        assert!(app.world().resource::<Interface>().guard_control);
        let world = app.world_mut();
        let mut keyboard = world.resource_mut::<ButtonInput<KeyCode>>();
        keyboard.clear();
        keyboard.press(KeyCode::KeyD);
        let window = world
            .query_filtered::<Entity, With<Window>>()
            .single(world)
            .unwrap();
        world.write_message(WindowEvent::CursorMoved(CursorMoved {
            window,
            position: Vec2::new(380., 270.),
            delta: None,
        }));
        for state in [ButtonState::Pressed, ButtonState::Released] {
            world.write_message(WindowEvent::MouseButtonInput(MouseButtonInput {
                window,
                button: MouseButton::Left,
                state,
            }));
        }
        app.update();
        let orders = app.world().resource::<Battle>().guard_input.unwrap();
        assert_eq!(orders.movement, Vec2::X);
        assert!(orders.fire && orders.aim.is_some());
        assert!(app.world().resource::<Interface>().selected.is_none());
    }

    #[test]
    fn engineering_places_wall_structures_and_repeats_ground_placement() {
        use crate::battle::TrapKind;
        use bevy::{input::mouse::MouseButtonInput, window::CursorMoved};

        let mut app = camera_app();
        app.update();
        let click = |app: &mut App, pos: Vec2| {
            let world = app.world_mut();
            let ui = world.resource::<Interface>();
            let offset = (pos - ui.map_center) * Vec2::new(1., -1.) / ui.map_scale;
            let (window, size) = world
                .query::<(Entity, &Window)>()
                .single(world)
                .map(|(entity, window)| (entity, Vec2::new(window.width(), window.height())))
                .unwrap();
            world.write_message(WindowEvent::CursorMoved(CursorMoved {
                window,
                position: size * 0.5 + offset,
                delta: None,
            }));
            for state in [ButtonState::Pressed, ButtonState::Released] {
                world.write_message(WindowEvent::MouseButtonInput(MouseButtonInput {
                    window,
                    button: MouseButton::Left,
                    state,
                }));
            }
            app.update();
        };

        let tower = WallEquipment::Watchtower;
        let tile = WallEquipment::tiles().next().unwrap();
        app.world_mut()
            .resource_mut::<Interface>()
            .start_placement(Placement::Wall(tower));
        click(&mut app, Vec2::ZERO);
        assert!(app.world().resource::<Interface>().placement == Some(Placement::Wall(tower)));
        click(&mut app, tile.center());
        assert!(app.world().resource::<Battle>().watchtower_tile() == Some(tile));
        assert!(app.world().resource::<Interface>().placement.is_none());

        app.world_mut()
            .resource_mut::<Interface>()
            .start_placement(Placement::Trap(TrapKind::Mine));
        for x in [-68., 68.] {
            click(&mut app, Vec2::new(x, FORT + 66.));
        }
        assert_eq!(app.world().resource::<Battle>().traps.len(), 2);
        assert!(app.world().resource::<Interface>().placement.is_some());
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Escape);
        app.update();
        assert!(app.world().resource::<Interface>().placement.is_none());
        assert!(!app.world().resource::<Interface>().game_menu_open);
    }

    #[test]
    fn spectators_can_inspect_and_pan_a_frozen_battlefield() {
        use crate::interface::DefeatView;

        let mut app = camera_app();
        app.add_systems(Update, simulate.after(camera_input));
        let (slot, weapon) = {
            let mut battle = app.world_mut().resource_mut::<Battle>();
            battle.start_night();
            battle.phase = Phase::Lost;
            battle.enemies.push(Enemy {
                id: 20,
                pos: Vec2::ZERO,
                facing: Vec2::X,
                life: 24.,
                max_life: 24.,
                kind: Kind::Walker,
                boss: false,
                stride: 0.,
                approach: Vec2::NEG_X,
                damage_flash: 0.,
                slow: 0.,
                burn: 0.,
                state: EnemyState::Advance,
                death_origin: DeathOrigin::default(),
            });
            battle.effects.push(crate::battle::Fx {
                id: 21,
                kind: FxKind::Hit,
                pos: Vec2::ZERO,
                facing: Vec2::X,
                age: 0.1,
                life: 0.2,
                size: 20.,
            });
            let (slot, mount) = battle
                .mounts
                .iter()
                .enumerate()
                .find(|(_, m)| m.gun.is_some())
                .unwrap();
            (slot, mount.pos)
        };
        let point = |app: &mut App, world_point: Vec2| {
            let world = app.world_mut();
            let ui = world.resource::<Interface>();
            let offset = (world_point - ui.map_center) * Vec2::new(1., -1.) / ui.map_scale;
            let mut windows = world.query::<&mut Window>();
            let mut window = windows.single_mut(world).unwrap();
            let center = Vec2::new(window.width(), window.height()) / 2.;
            window.set_cursor_position(Some(center + offset));
            world.resource_mut::<Drag>().last = None;
        };
        app.update();
        point(&mut app, weapon);
        app.update();
        assert!(app.world().resource::<Interface>().hovered.is_none());

        app.world_mut().resource_mut::<Interface>().defeat = Some(DefeatView::Spectating);
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs(1));
        let snapshot = |app: &App| ron::to_string(app.world().resource::<Battle>()).unwrap();
        let final_battle = snapshot(&app);
        app.update();
        let ui = app.world().resource::<Interface>();
        assert_eq!(ui.hovered, Some(FortTarget::Mount(slot)));
        assert!(ui.selected.is_none());
        let center = ui.map_center;

        point(&mut app, Vec2::ZERO);
        app.update();
        assert_eq!(app.world().resource::<Interface>().hovered_enemy, Some(20));

        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        for key in [
            KeyCode::ControlLeft,
            KeyCode::ShiftLeft,
            KeyCode::ArrowUp,
            KeyCode::KeyD,
        ] {
            keys.press(key);
        }
        app.update();
        assert!(app.world().resource::<Interface>().map_center.x > center.x);
        assert_eq!(snapshot(&app), final_battle);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Escape);
        app.update();
        assert!(matches!(
            app.world().resource::<Interface>().defeat,
            Some(DefeatView::Results { .. })
        ));
    }

    #[test]
    fn escape_dismisses_the_inspector_before_opening_the_game_menu() {
        let mut app = camera_app();
        app.world_mut().resource_mut::<Interface>().selected =
            Some(FortTarget::Site(Site::Workshop));

        let press = |app: &mut App, key| {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.reset_all();
            keys.press(key);
            app.update();
        };

        press(&mut app, KeyCode::Escape);
        assert!(app.world().resource::<Interface>().selected.is_none());
        assert!(!app.world().resource::<Interface>().game_menu_open);

        press(&mut app, KeyCode::Escape);
        let ui = app.world().resource::<Interface>();
        assert!(ui.game_menu_open);
        assert!(!ui.paused);
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.world().resource::<Battle>().phase, Phase::Day);

        app.world_mut()
            .resource_mut::<Interface>()
            .menu
            .settings_open = true;
        press(&mut app, KeyCode::Escape);
        let ui = app.world().resource::<Interface>();
        assert!(!ui.menu.settings_open);
        assert!(ui.game_menu_open);

        press(&mut app, KeyCode::Escape);
        assert!(!app.world().resource::<Interface>().game_menu_open);
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.world().resource::<Battle>().phase, Phase::Night);
    }

    #[test]
    fn space_freezes_night_time_and_resumes_it_on_the_next_press() {
        let mut app = camera_app();
        app.add_systems(Update, simulate.after(camera_input));

        let press = |app: &mut App, key| {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.reset_all();
            keys.press(key);
            app.update();
        };
        let night_time = |app: &App| app.world().resource::<Battle>().time;
        press(&mut app, KeyCode::Space);
        assert!(!app.world().resource::<Interface>().paused);

        let world = app.world_mut();
        let center = world.resource::<Interface>().map_center;
        let mut query = world.query::<&mut Window>();
        let mut window = query.single_mut(world).unwrap();
        let cursor = Vec2::new(window.width(), window.height()) / 2.;
        window.set_cursor_position(Some(cursor));
        let mut battle = world.resource_mut::<Battle>();
        battle.start_night();
        battle.enemies.push(Enemy {
            id: 21,
            pos: center,
            facing: Vec2::X,
            life: 24.,
            max_life: 24.,
            kind: Kind::Walker,
            boss: false,
            stride: 0.,
            approach: Vec2::NEG_X,
            damage_flash: 0.,
            slow: 0.,
            burn: 0.,
            state: EnemyState::Advance,
            death_origin: DeathOrigin::default(),
        });
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_millis(40));
        press(&mut app, KeyCode::Space);
        let ui = app.world().resource::<Interface>();
        assert!(ui.paused);
        assert_eq!(ui.hovered_enemy, Some(21));
        assert_eq!(night_time(&app), 0.);

        let center = app.world().resource::<Interface>().map_center;
        press(&mut app, KeyCode::KeyD);
        assert!(app.world().resource::<Interface>().map_center.x > center.x);
        assert_eq!(night_time(&app), 0.);

        press(&mut app, KeyCode::Escape);
        assert!(app.world().resource::<Interface>().game_menu_open);
        press(&mut app, KeyCode::Escape);
        let ui = app.world().resource::<Interface>();
        assert!(!ui.game_menu_open);
        assert!(ui.paused);
        assert_eq!(night_time(&app), 0.);

        press(&mut app, KeyCode::Space);
        assert!(!app.world().resource::<Interface>().paused);
        assert!(night_time(&app) > 0.);
    }

    #[test]
    fn cheat_shortcut_requires_both_modifiers_and_activates_once_per_press() {
        let mut app = camera_app();
        let battle_values = |app: &App| {
            let battle = app.world().resource::<Battle>();
            (
                [battle.ammo, battle.fuel, battle.scrap, battle.population],
                battle.night,
            )
        };
        for modifier in [KeyCode::ControlLeft, KeyCode::ShiftRight] {
            let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keyboard.reset_all();
            keyboard.press(modifier);
            keyboard.press(KeyCode::ArrowUp);
            app.update();
            assert_eq!(battle_values(&app), ([330, 80, 103, 16], 1));
        }

        let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keyboard.reset_all();
        keyboard.press(KeyCode::ControlLeft);
        keyboard.press(KeyCode::ShiftRight);
        keyboard.press(KeyCode::ArrowUp);
        app.update();
        assert_eq!(battle_values(&app), ([10_330, 10_080, 10_103, 116], 2));

        let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keyboard.clear();
        keyboard.press(KeyCode::ArrowUp);
        app.update();
        assert_eq!(battle_values(&app), ([10_330, 10_080, 10_103, 116], 2));
    }
}

use crate::combat::orders::FortOrder;
use crate::utils::{math::smoothstep, paths::image_path};
mod brood;
mod brood_abilities;
use std::collections::{HashMap, HashSet};

use bevy::{
    input::{ButtonState, mouse::MouseScrollUnit},
    prelude::*,
    time::Real,
    window::{
        CursorIcon, CustomCursor, CustomCursorImage, PrimaryWindow, SystemCursorIcon, WindowEvent,
        WindowFocused,
    },
};
use bevy_egui::{EguiContexts, egui};

use crate::{
    combat::{
        Battle, Enemy, EnemyLeap, EnemySize, EnemyState, FORT, FORT_SCALE, FxKind, Gun, HOME,
        LAND_HALF, MISSILE_LAUNCHER_SPRITE, MORTAR_SPRITE, MOUNT_RECOIL_DISTANCE,
        MOUNT_WEAPON_SCALE, Mount, Phase, Shot, TrapKind, WALL_COLLAPSE_TIME, moat_clearance,
    },
    hive::Side,
    outposts::fort::{
        ANTENNA_FOOTING, ANTENNA_FOOTING_SIZE, ANTENNA_POS, ANTENNA_SIZE, CAMP_PROPS, CampProp,
        FORT_GATE_CLOSE, FortTarget, JEEP_POS, JEEP_SIZE, Site,
    },
    ui::{assets::Art, audio::set_ui_click, interface::Interface},
};

mod enemy_emergence;
mod enemy_water;
mod engineering;
pub(crate) mod expedition;
mod flamethrower;
pub(crate) mod fog;
mod guards;
pub(crate) mod moat;
pub(crate) mod terrain;
mod touch;
mod trap_fire;

use touch::{Gesture, MapTouch};
mod wall;
mod wall_fracture;
mod woodland;

const MOUNT_MARKER_ZOOM: f32 = 1.40;
const MOUNT_PLATFORM_DEPTH: f32 = 5.1;
// Keep the marker above the platform and below walking soldiers.
const MOUNT_MARKER_DEPTH: f32 = 5.12;
const MOUNT_BASE_GROUP: u8 = 37;
const MOUNT_BASE_DEPTH: f32 = 5.2;
const MOUNT_WEAPON_DEPTH: f32 = 6.;
// Below soldiers even as they pass through the armory doors.
const CORPSE_DEPTH: f32 = 1.;

#[derive(Component)]
pub struct FieldCamera;

#[derive(Default, Resource)]
pub struct Drag {
    last: Option<Vec2>,
    button: Option<MouseButton>,
    pending: Vec2,
    started_barrier: Option<u64>,
    pub(crate) panning: bool,
    touch: MapTouch,
    viewport: Vec2,
}

#[derive(Resource)]
pub(crate) struct GameCursors {
    arrow: CursorIcon,
    click: CursorIcon,
    map_pan: CursorIcon,
}

#[derive(Component)]
pub struct Scenery;

#[derive(Default, Resource)]
pub struct DrawCache {
    entities: HashMap<(u8, u64), Entity>,
    brood_details: brood::DetailSheets,
    guard_traffic: crate::utils::avoidance::Crowd<usize>,
}

fn farthest_zoom(viewport: Vec2) -> f32 {
    let max = if crate::ui::mobile::compact_size(viewport.x, viewport.y) {
        4.25
    } else {
        2.45
    };
    ((2. * LAND_HALF - 12.) / viewport.max_element().max(1.)).min(max)
}

pub(crate) fn zoom_limits(viewport: Vec2) -> (f32, f32) {
    let farthest = farthest_zoom(viewport);
    (0.52_f32.min(farthest), farthest)
}

fn fort_zoom(viewport: Vec2, phase: Phase) -> f32 {
    if crate::ui::mobile::compact_size(viewport.x, viewport.y) {
        let usable = viewport.x - 26.;
        let usable = usable
            .min(viewport.y - 115. - 2. * home_offset(viewport))
            .max(125.);
        ((FORT * 2. + wall::DEPTH + 20.) / usable)
            .max(0.65)
            .min(farthest_zoom(viewport))
    } else if phase == Phase::Day {
        ((FORT * 2. + wall::DEPTH) / (viewport.y - 150.).max(1.)).clamp(0.65, 1.30)
    } else {
        1.07
    }
}

fn home_zoom(viewport: Vec2, battle: &Battle) -> f32 {
    let scale = fort_zoom(viewport, battle.phase);
    if battle.local_side == Side::Hive && battle.phase == Phase::Night {
        (scale * 1.25).min(farthest_zoom(viewport))
    } else {
        scale
    }
}

fn home_offset(viewport: Vec2) -> f32 {
    if viewport.x < crate::ui::mobile::STATUS_STACK_WIDTH && viewport.y < 500. {
        25.
    } else {
        0.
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
            handle: assets.load(image_path(path)),
            hotspot,
            ..default()
        }))
    };
    let arrow = cursor("art/arrow-cursor.png", (1, 1));
    let click = cursor("art/click-cursor.png", (8, 1));
    let map_pan = cursor("art/map-pan-cursor.png", (12, 12));
    commands.entity(*window).insert(arrow.clone());
    commands.insert_resource(GameCursors {
        arrow,
        click,
        map_pan,
    });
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
        CursorIcon::System(SystemCursorIcon::Pointer) => cursors.click.clone(),
        CursorIcon::System(SystemCursorIcon::Grabbing) => cursors.map_pan.clone(),
        _ => return,
    };
}

pub(crate) fn hive_night_begins(battle: Option<Res<Battle>>, ui: Res<Interface>) -> bool {
    battle.is_some_and(|battle| {
        battle.local_side == Side::Hive
            && battle.phase == Phase::Night
            && ui.presented_phase() == Some(Phase::Day)
    })
}

pub fn reset_camera(
    mut camera: Single<(&mut Transform, &mut Projection), With<FieldCamera>>,
    mut drag: ResMut<Drag>,
    mut ui: ResMut<Interface>,
    window: Single<&Window>,
    battle: Res<Battle>,
) {
    let (transform, projection) = &mut *camera;
    let Projection::Orthographic(projection) = &mut **projection else {
        return;
    };
    let viewport = window.size();
    let (nearest, farthest) = zoom_limits(viewport);
    let scale = home_zoom(viewport, &battle).clamp(nearest, farthest);
    let center = covered_center(
        HOME + Vec2::Y * home_offset(viewport) * scale,
        viewport * scale,
    );
    projection.scale = scale;
    transform.translation.x = center.x;
    transform.translation.y = center.y;
    ui.map_center = center;
    ui.map_scale = scale;
    *drag = Drag::default();
}

pub fn clear(mut commands: Commands, mut cache: ResMut<DrawCache>) {
    for (_, entity) in cache.entities.drain() {
        commands.entity(entity).despawn();
    }
    cache.brood_details.clear();
    cache.guard_traffic = Default::default();
}

#[allow(clippy::too_many_arguments)]
pub fn camera_input(
    mut contexts: EguiContexts,
    mut window_camera: Single<(&mut Transform, &mut Projection), With<FieldCamera>>,
    window: Single<&Window>,
    keyboard: Res<ButtonInput<KeyCode>>,
    mut events: MessageReader<WindowEvent>,
    time: Res<Time>,
    mut drag: ResMut<Drag>,
    mut s_used_to_close: Local<bool>,
    mut ui: ResMut<Interface>,
    mut battle: ResMut<Battle>,
) {
    if ui.hive_dawn_active() {
        events.clear();
        *drag = Drag::default();
        return;
    }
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
    let viewport = Vec2::new(window.width(), window.height());
    let (nearest, farthest) = zoom_limits(viewport);
    let mut position = transform.translation.truncate();
    projection.scale = projection.scale.clamp(nearest, farthest);
    *s_used_to_close &= keyboard.pressed(KeyCode::KeyS);
    let close_overview = ui.enemy_overview_open && keyboard.just_pressed(KeyCode::KeyS);
    if keyboard.just_pressed(KeyCode::Escape) {
        let menu_was_open = ui.game_menu_open;
        ui.escape(battle.phase);
        if !menu_was_open
            && ui.game_menu_open
            && let Some(ctx) = &egui_context
        {
            set_ui_click(ctx, true);
        }
    } else if !ui.gameplay_blocked()
        && battle.phase != Phase::Lost
        && (keyboard.just_pressed(KeyCode::KeyE) || close_overview)
    {
        ui.toggle_enemy_overview();
        *s_used_to_close |= close_overview;
    } else if !ui.gameplay_blocked()
        && matches!(battle.phase, Phase::Day | Phase::Lost)
        && keyboard.just_pressed(KeyCode::KeyR)
    {
        ui.toggle_night_report();
    } else if !ui.gameplay_blocked()
        && !ui.enemy_overview_open
        && battle.phase == Phase::Night
        && !battle.lan
        && keyboard.just_pressed(KeyCode::Space)
    {
        ui.paused = !ui.paused;
    } else if keyboard.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter])
        && !ui.overview_open()
        && ui.selected.is_none()
        && ui.hive_chamber.is_none()
        && ui.tapped_mount.is_none()
        && ui.mount_popover.is_none()
        && ui.engineering_popover.is_none()
        && ui.antenna_popover.is_none()
        && ui.repair_popover.is_none()
        && !ui.editing_traps()
        && !egui_context
            .as_ref()
            .is_some_and(|ctx| ctx.text_edit_focused())
    {
        ui.begin_night(&mut battle);
    }
    let control = keyboard.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    let lost = battle.phase == Phase::Lost;
    if !lost && control && !ui.game_paused(battle.phase) && keyboard.just_pressed(KeyCode::ArrowUp)
    {
        let shift = keyboard.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
        battle.apply_cheat(shift);
    }
    if battle.local_side == Side::Hive && battle.phase == Phase::Day {
        return;
    }
    let speed_shortcut = control && battle.phase == Phase::Night && !battle.lan;
    let spectating = lost && ui.spectating();
    if battle.phase != Phase::Day && ui.editing_traps() {
        ui.cancel_placement();
    }
    if ui
        .selected
        .is_some_and(|target| !target.accessible(&battle))
    {
        ui.selected = None;
    }
    let map_available = !ui.gameplay_blocked() && (!lost || spectating);
    if speed_shortcut && map_available && !ui.enemy_overview_open {
        if keyboard.just_pressed(KeyCode::ArrowLeft) {
            ui.change_speed(-1);
        } else if keyboard.just_pressed(KeyCode::ArrowRight) {
            ui.change_speed(1);
        }
    }
    if !map_available || ui.overview_open() {
        events.clear();
        *drag = Drag::default();
        ui.hovered = None;
        ui.hovered_enemy = None;
        ui.placement_preview = None;
        ui.barrier_preview = None;
        let center = covered_center(position, viewport * projection.scale);
        transform.translation.x = center.x;
        transform.translation.y = center.y;
        ui.map_center = center;
        ui.map_scale = projection.scale;
        return;
    }
    let resized = drag.viewport != Vec2::ZERO && drag.viewport != viewport;
    let previous_home_scale = home_zoom(drag.viewport, &battle);
    if keyboard.just_pressed(KeyCode::Home)
        || std::mem::take(&mut ui.recenter_map)
        || (resized && (projection.scale - previous_home_scale).abs() < 0.02)
    {
        projection.scale = home_zoom(viewport, &battle).clamp(nearest, farthest);
        position = HOME + Vec2::Y * home_offset(viewport) * projection.scale;
    }
    if resized {
        drag.touch = MapTouch::default();
    }
    drag.viewport = viewport;
    let right = keyboard.pressed(KeyCode::KeyD)
        || (!speed_shortcut && keyboard.pressed(KeyCode::ArrowRight));
    let left = keyboard.pressed(KeyCode::KeyA)
        || (!speed_shortcut && keyboard.pressed(KeyCode::ArrowLeft));
    let x = f32::from(u8::from(right)) - f32::from(u8::from(left));
    let move_up =
        keyboard.pressed(KeyCode::KeyW) || (!control && keyboard.pressed(KeyCode::ArrowUp));
    let move_down = (!*s_used_to_close && keyboard.pressed(KeyCode::KeyS))
        || keyboard.pressed(KeyCode::ArrowDown);
    let y = f32::from(u8::from(move_up)) - f32::from(u8::from(move_down));
    let movement = Vec2::new(x, y).normalize_or_zero();
    position += movement * 600. * dt * projection.scale;

    // WindowEvent preserves cursor/button order even when a short drag fits in one frame.
    let mut pointer = drag.last.or_else(|| window.cursor_position());
    for event in events.read() {
        match event {
            WindowEvent::TouchInput(event) => {
                ui.touch_input = true;
                pointer = None;
                drag.button = None;
                drag.started_barrier = None;
                drag.panning = false;
                let draw_line = ui.placement.is_some_and(|kind| kind.is_barrier());
                match drag.touch.update(event, over_ui(event.position), draw_line) {
                    Gesture::None => {}
                    Gesture::Tap(point) => {
                        let world = world_point(point, viewport, position, projection.scale);
                        activate_map(&mut battle, &mut ui, world, true);
                    }
                    Gesture::PlaceLine { from, to } => {
                        if let Some(kind) = ui.placement.filter(|kind| kind.is_barrier()) {
                            let center = covered_center(position, viewport * projection.scale);
                            let start = world_point(from, viewport, center, projection.scale);
                            let end = world_point(to, viewport, center, projection.scale);
                            let start = battle.barrier_start(start);
                            build_barrier(&mut battle, &mut ui, kind, start, end, true);
                        }
                    }
                    Gesture::Move { from, to, factor } => {
                        let anchor = world_point(from, viewport, position, projection.scale);
                        projection.scale = (projection.scale * factor).clamp(nearest, farthest);
                        position =
                            anchor - (to - viewport * 0.5) * Vec2::new(1., -1.) * projection.scale;
                        ui.clear_map_inspection();
                    }
                }
            }
            WindowEvent::CursorMoved(event) => {
                if ui.touch_input {
                    ui.touch_input = false;
                    ui.clear_map_inspection();
                }
                if let Some(previous) = pointer
                    && drag.button.is_some()
                    && !(drag.button == Some(MouseButton::Left)
                        && ui.barrier_sale.as_ref().is_some_and(|sale| !sale.locked))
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
                if event.button == MouseButton::Right
                    && event.state == ButtonState::Pressed
                    && (ui.placement.is_some_and(|kind| kind.is_barrier())
                        || ui.barrier_sale.is_some()) =>
            {
                ui.cancel_placement();
                drag.button = None;
                drag.started_barrier = None;
                drag.panning = false;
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
                    drag.started_barrier = None;
                    if event.button == MouseButton::Left
                        && battle.phase == Phase::Day
                        && ui.placement.is_none()
                        && ui.barrier_sale.as_ref().is_none_or(|sale| sale.locked)
                        && let Some(point) = pointer
                        && let Some(id) = battle.barrier_at(world_point(
                            point,
                            viewport,
                            position,
                            projection.scale,
                        ))
                    {
                        ui.start_barrier_sale(&battle, id);
                        drag.started_barrier = Some(id);
                    }
                } else if event.state == ButtonState::Released && drag.button == Some(event.button)
                {
                    let started_barrier = drag.started_barrier.take();
                    if (!lost || spectating)
                        && event.button == MouseButton::Left
                        && !drag.panning
                        && let Some(pointer) = pointer
                        && !over_ui(pointer)
                    {
                        let world = world_point(pointer, viewport, position, projection.scale);
                        if started_barrier.is_none_or(|start| {
                            battle.barrier_at(world).is_some_and(|end| end != start)
                        }) {
                            activate_map(&mut battle, &mut ui, world, false);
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
                drag.started_barrier = None;
                if matches!(event, WindowEvent::WindowFocused(_)) {
                    drag.touch = MapTouch::default();
                }
                drag.panning = false;
            }
            _ => {}
        }
    }
    drag.last = pointer;
    if battle.local_side == Side::Outpost
        && let Some(animation) = ui.expedition_animations.front()
        && (if animation.movement.returning() {
            (1.55..2.5).contains(&animation.path_time(animation.elapsed))
        } else {
            animation.elapsed < 0.95
        })
        && !ui.gameplay_blocked()
        && !drag.panning
        && !drag.touch.moving()
        && movement == Vec2::ZERO
        && ui.selected.is_none()
        && !ui.editing_traps()
        && !ui.overview_open()
    {
        let follow = 1. - (-6.5 * dt).exp();
        position = position.lerp(Vec2::new(53., -127.), follow);
        projection.scale += (fort_zoom(viewport, Phase::Day) - projection.scale) * follow;
    }
    let screen = viewport * projection.scale;
    let limit = (Vec2::splat(fog::pan_extent(&battle)) - screen * 0.37).max(Vec2::splat(75.));
    let bounded = position.clamp(-limit, limit);
    if drag.panning || drag.touch.moving() {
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
        .filter(|&point| !ui.touch_input && !over_ui(point) && !drag.panning)
        .map(|point| world_point(point, viewport, center, projection.scale));
    let barrier_target = world
        .filter(|_| ui.barrier_sale.is_some())
        .and_then(|point| battle.barrier_at(point));
    if let Some(sale) = ui.barrier_sale.as_mut().filter(|sale| !sale.locked)
        && let Some(id) = barrier_target
    {
        sale.extend(&battle, id);
    }
    let touch_line = drag
        .touch
        .line_preview()
        .filter(|_| ui.touch_input && ui.placement.is_some_and(|kind| kind.is_barrier()))
        .filter(|&(_, end)| !over_ui(end))
        .map(|(start, end)| {
            let point = |pos| world_point(pos, viewport, center, projection.scale);
            (point(start), point(end))
        });
    ui.placement_preview = if ui.barrier_sale.is_some() {
        world.filter(|_| barrier_target.is_some())
    } else if ui.touch_input {
        touch_line.map(|(_, end)| end).or(ui.barrier_touch_end)
    } else {
        world.filter(|_| ui.placement.is_some())
    };
    ui.barrier_preview = ui
        .placement
        .filter(|kind| kind.is_barrier())
        .and_then(|kind| {
            let end = ui.placement_preview?;
            let start = touch_line.map(|(start, _)| start).or(ui.barrier_start);
            battle.barrier_line(kind, start.unwrap_or(end), end)
        });
    ui.hovered = world.filter(|_| !ui.editing_traps()).and_then(|point| {
        if spectating {
            FortTarget::weapon_at(&battle, point)
        } else {
            FortTarget::at(&battle, point, ui.show_parked_jeep(&battle))
        }
    });
    ui.hovered_enemy = if ui.touch_input {
        ui.hovered = ui.tapped_mount.map(FortTarget::Mount);
        None
    } else {
        world
            .filter(|_| battle.phase == Phase::Night || spectating)
            .and_then(|point| enemy_at(&battle, point))
    };
}

fn activate_map(battle: &mut Battle, ui: &mut Interface, world: Vec2, touch: bool) {
    ui.clear_map_inspection();
    ui.battle_controls_open = false;
    if battle.phase == Phase::Day && ui.placement.is_none() {
        if let Some(id) = battle.barrier_at(world) {
            if let Some(sale) = ui.barrier_sale.as_mut().filter(|sale| !sale.locked)
                && sale.extend(battle, id)
            {
                sale.locked = true;
            } else {
                ui.start_barrier_sale(battle, id);
            }
            return;
        }
        if ui.barrier_sale.is_some() {
            ui.cancel_placement();
        }
    }
    match ui.placement {
        Some(kind) if kind.is_barrier() => {
            if let Some(start) = ui.barrier_start {
                build_barrier(battle, ui, kind, start, world, touch);
            } else {
                ui.barrier_start = Some(battle.barrier_start(world));
                ui.placement_hint = if touch {
                    "Tap the end, or drag to start a new line."
                } else {
                    "Move to preview. Click to build. Right-click cancels."
                };
            }
        }
        Some(trap) => {
            let placed = battle.issue_fort(FortOrder::PlaceTrap(trap, world));
            ui.placement_hint = if !battle.can_build_trap(trap) {
                if touch {
                    "Out of supplies or trap slots."
                } else {
                    "Out of supplies or trap slots. Press Esc to finish."
                }
            } else if placed {
                if touch {
                    "Placed. Tap another spot to place again."
                } else {
                    "Placed. Click another spot, or press Esc to finish."
                }
            } else {
                "Use visible, dry ground. Keep gates, the bridge, and other defenses clear."
            };
        }
        None => {
            if battle.phase != Phase::Day
                && let Some(id) = enemy_at(battle, world)
            {
                ui.selected = None;
                ui.selected_enemy = Some(id);
                return;
            }
            let target = if battle.phase == Phase::Lost {
                FortTarget::weapon_at(battle, world)
            } else {
                FortTarget::at(battle, world, ui.show_parked_jeep(battle))
            };
            let selected = target.filter(|target| match target {
                FortTarget::Site(_) => true,
                FortTarget::Antenna
                | FortTarget::WallBuild(_)
                | FortTarget::Watchtower(_)
                | FortTarget::Searchlight(_)
                | FortTarget::Speaker(_)
                | FortTarget::Repair(_)
                | FortTarget::Trap(_) => touch,
                FortTarget::Mount(_) => false,
            });
            ui.selected = selected;
            if touch && let Some(FortTarget::Mount(slot)) = target {
                ui.tapped_mount = Some(slot);
            }
        }
    }
}

fn build_barrier(
    battle: &mut Battle,
    ui: &mut Interface,
    kind: TrapKind,
    start: Vec2,
    end: Vec2,
    touch: bool,
) {
    if battle.issue_fort(FortOrder::PlaceBarrierLine(kind, start, end)) {
        ui.barrier_start = None;
        ui.barrier_touch_end = None;
        ui.placement_hint = if touch {
            "Placed. Drag or tap to build another line."
        } else {
            "Placed. Click to start another line. Right-click cancels."
        };
    } else if touch {
        ui.barrier_start = Some(start);
        ui.barrier_touch_end = Some(end);
        ui.placement_hint = "Try another end, or drag to start a new line.";
    }
}

pub(super) fn visible_to_player(battle: &Battle, pos: Vec2) -> bool {
    battle.local_side == Side::Hive || battle.can_see(pos)
}

fn enemy_at(battle: &Battle, point: Vec2) -> Option<u64> {
    battle
        .enemies
        .iter()
        .filter(|enemy| enemy.inspectable() && visible_to_player(battle, enemy.pos))
        .filter_map(|enemy| {
            let visual_pos = match enemy.state {
                EnemyState::Leap(leap) => enemy.pos + leap_pose(enemy, leap).0,
                _ => enemy.pos,
            };
            let offset = (point - visual_pos) / enemy.size();
            let along = enemy.facing.dot(offset) / 0.43;
            let across = enemy.facing.perp_dot(offset) / 0.31;
            let distance = along * along + across * across;
            (distance <= 1.).then_some((enemy.id, distance))
        })
        .min_by(|(_, a), (_, b)| a.total_cmp(b))
        .map(|(id, _)| id)
}

struct Painter<'a, 'w, 's> {
    commands: &'a mut Commands<'w, 's>,
    cache: &'a mut DrawCache,
    used: HashSet<(u8, u64)>,
    armed_mount_bounds: Vec<Rect>,
}

impl Painter<'_, '_, '_> {
    fn sprite(&mut self, group: u8, id: u64, sprite: Sprite, pos: Vec2, z: f32, angle: f32) {
        let key = (group, id);
        self.used.insert(key);
        let transform =
            Transform::from_translation(pos.extend(z)).with_rotation(Quat::from_rotation_z(angle));
        if let Some(&entity) = self.cache.entities.get(&key) {
            self.commands.entity(entity).insert((sprite, transform));
        } else {
            let entity = self.commands.spawn((sprite, transform, Scenery)).id();
            self.cache.entities.insert(key, entity);
        }
    }

    #[allow(clippy::too_many_arguments)]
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

    fn brood_body(
        &mut self,
        enemy: &Enemy,
        sprite: Sprite,
        pos: Vec2,
        mut z: f32,
        angle: f32,
    ) -> f32 {
        if matches!(enemy.state, EnemyState::Dead(_)) {
            z = CORPSE_DEPTH + enemy_depth(enemy.pos.y);
        } else if !self.armed_mount_bounds.is_empty() {
            let bounds = sprite_bounds(pos, sprite.custom_size.unwrap(), angle);
            if self
                .armed_mount_bounds
                .iter()
                .any(|mount| !mount.intersect(bounds).is_empty())
            {
                // Keep the normal scenery depth until the brood reaches an armed mount.
                let offset = enemy_depth(pos.y);
                z = if enemy.kind.size_class(enemy.boss) >= EnemySize::Large {
                    z.max(MOUNT_WEAPON_DEPTH + 0.1 + offset)
                } else {
                    (MOUNT_PLATFORM_DEPTH + MOUNT_BASE_DEPTH) * 0.5 + offset * 0.5
                };
            }
        }
        self.sprite(9, enemy.id, sprite, pos, z, angle);
        z
    }

    fn enemy_health(&mut self, enemy: &Enemy, position: Vec2, scale: f32, hovered: bool) {
        if !enemy.available() || enemy.life <= 0. || (enemy.life >= enemy.max_life && !hovered) {
            return;
        }

        let width = (enemy.size() * 0.49).clamp(35., 54.).max(24. * scale);
        let height = 4. * scale;
        let fill = width * (enemy.life / enemy.max_life).clamp(0., 1.);
        let z = fog::FOG_Z + 1. + enemy_depth(position.y) + if hovered { 0.2 } else { 0. };
        self.solid(
            10,
            enemy.id,
            Color::BLACK,
            Vec2::new(width + 2. * scale, height + 2. * scale),
            position,
            z,
        );
        self.solid(
            11,
            enemy.id,
            Color::srgb_u8(34, 20, 22),
            Vec2::new(width, height),
            position,
            z + 0.001,
        );
        self.solid(
            12,
            enemy.id,
            Color::srgb_u8(249, 86, 73),
            Vec2::new(fill, height),
            position - Vec2::X * ((width - fill) * 0.5),
            z + 0.002,
        );
    }

    fn slot_glow(&mut self, group: u8, id: u64, art: &Art, pos: Vec2) {
        self.image(
            group,
            id,
            &art.glow,
            Vec2::splat(90.),
            pos,
            5.,
            0.,
            Color::srgba(1., 0.73, 0.38, 0.56),
        );
    }

    fn slot_plus(&mut self, group: u8, id: u64, pos: Vec2) {
        let color = Color::srgba(0.82, 0.80, 0.71, 0.76);
        self.solid(
            group,
            id,
            color,
            Vec2::new(11., 2.),
            pos,
            MOUNT_MARKER_DEPTH,
        );
        self.solid(
            group,
            id + 1,
            color,
            Vec2::new(2., 11.),
            pos,
            MOUNT_MARKER_DEPTH,
        );
    }

    fn expire(self) {
        self.cache.entities.retain(|key, entity| {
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

pub(super) fn sprite_bounds(pos: Vec2, size: Vec2, angle: f32) -> Rect {
    let axis = Vec2::from_angle(angle);
    Rect::from_center_size(pos, axis.abs() * size.x + axis.perp().abs() * size.y)
}

fn north_angle(direction: Vec2) -> f32 {
    Vec2::Y.angle_to(direction)
}

pub(super) fn mount_platform(mount: Mount) -> (Vec2, f32) {
    let size = Vec2::splat(if mount.in_camp() { 50. } else { 42. });
    let angle = north_angle(mount.outward);
    let angle = if mount.in_field() {
        angle + std::f32::consts::FRAC_PI_4
    } else {
        angle
    };
    (size, angle)
}

fn rect(cell_x: u32, cell_y: u32, columns: u32, index: usize) -> Rect {
    let i = index as u32;
    let start = Vec2::new((i % columns * cell_x) as f32, (i / columns * cell_y) as f32);
    Rect::from_corners(start, start + Vec2::new(cell_x as f32, cell_y as f32))
}

fn leap_pose(enemy: &Enemy, leap: EnemyLeap) -> (Vec2, Vec2) {
    let height = leap.height();
    let windup =
        smoothstep(leap.progress / 0.12) * (1. - smoothstep((leap.progress - 0.12) / 0.12));
    let landing =
        smoothstep((leap.progress - 0.74) / 0.1) * (1. - smoothstep((leap.progress - 0.84) / 0.16));
    let crouch = windup + landing;
    let scale = Vec2::new(
        1. + 0.08 * crouch + 0.04 * height,
        1. - 0.12 * crouch + 0.06 * height,
    );
    (Vec2::Y * (height * enemy.size() * 0.42), scale)
}

fn draw_projectile_trail(
    p: &mut Painter,
    art: &Art,
    shot: &Shot,
    pos: Vec2,
    angle: f32,
    size: Vec2,
) {
    const MAX_PUFFS: u64 = 6;
    let missile = shot.gun == Gun::Missile && shot.arc > 0.;
    let puff_count = if missile { MAX_PUFFS } else { 3 };
    let id = shot.id * (MAX_PUFFS + 1);
    let rear = size.x * 0.5;
    let flicker = 0.85 + 0.15 * (shot.elapsed * 85. + (shot.id % 7) as f32).sin();
    let glow_size = if shot.gun == Gun::MachineGun {
        size.y
    } else {
        size.y.max(6.)
    };
    let flame = glow_size * flicker;
    p.image(
        14,
        id,
        &art.glow,
        Vec2::new(2.1, 1.) * flame,
        pos - Vec2::from_angle(angle) * (rear + flame * 0.45),
        8.8,
        angle,
        Color::srgba(1., 0.59, 0.22, 0.9),
    );

    let interval = if missile {
        0.045
    } else if shot.arc > 0. {
        0.04
    } else {
        0.014
    };
    let newest_age = shot.elapsed % interval;
    for puff in 0..puff_count {
        let age = newest_age + puff as f32 * interval;
        if age >= shot.elapsed {
            break;
        }
        let (point, heading) = shot.screen_flight(age / shot.duration);
        let progress = age / (puff_count as f32 * interval);
        let width = glow_size * (0.75 + progress * 1.15);
        p.image(
            14,
            id + 1 + puff,
            &art.glow,
            Vec2::splat(width),
            point - Vec2::from_angle(heading) * rear + Vec2::Y * (age * 24.),
            8.7 - puff as f32 * 0.01,
            0.,
            Color::srgba(0.68, 0.65, 0.61, 0.55 * (1. - progress).powi(2)),
        );
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw_world(
    mut commands: Commands,
    mut cache: ResMut<DrawCache>,
    battle: Res<Battle>,
    art: Res<Art>,
    server: Res<AssetServer>,
    time: Res<Time<Real>>,
    mut images: ResMut<Assets<Image>>,
    ui: Res<Interface>,
    mut fog: ResMut<fog::Fog>,
    mut wall_fractures: Local<wall_fracture::Fractures>,
    window: Single<&Window>,
) {
    let mut p = Painter {
        commands: &mut commands,
        cache: &mut cache,
        used: HashSet::new(),
        armed_mount_bounds: Vec::new(),
    };
    let ground = terrain::ground_tint(battle.light);
    let detail = lighting(battle.light, 0.76, 1.);
    let wall_art = wall::WallArt::new(&art, &images, battle.material);
    let apron = wall_fractures.apron_texture(&mut images, &art.apron, &battle);
    p.image(
        0,
        2,
        &apron,
        Vec2::splat(wall_fracture::APRON_SIZE),
        Vec2::ZERO,
        -18.,
        0.,
        ground,
    );
    woodland::draw(&mut p, &art, &images, &battle);
    engineering::draw(
        &mut p,
        &art,
        &battle,
        &ui,
        detail,
        &mut images,
        &mut wall_fractures,
    );
    let travel = ui.expedition_animations.front();
    let gate_open = travel.map_or(0., |animation| animation.gate_open(FORT_GATE_CLOSE));
    expedition::approach(&mut p, &art, &battle, detail);
    wall_art.draw(
        &mut p,
        &art,
        &battle,
        &mut images,
        &mut wall_fractures,
        detail,
        gate_open,
    );
    wall_art.corners(&mut p, &art, &battle, detail);
    for (i, CampProp { pos, size, angle }) in CAMP_PROPS.into_iter().enumerate() {
        p.image(
            21,
            i as u64 * 2,
            &art.shadow,
            size * 1.14,
            pos - Vec2::new(4., 7.),
            0.21,
            angle,
            Color::srgba(0., 0., 0., 0.60),
        );
        p.image(
            21,
            i as u64 * 2 + 1,
            &art.props[i],
            size,
            pos,
            0.85,
            angle,
            detail,
        );
    }
    for (index, building) in Site::ALL.into_iter().chain([Site::Garage]).enumerate() {
        let jeep = index == Site::ALL.len();
        if jeep && !ui.show_parked_jeep(&battle) {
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
        let image = if highlighted {
            &sprite.lit
        } else {
            &sprite.idle
        };
        if building == Site::Armory {
            let opening = battle.armory_door_opening();
            if opening > 0. {
                guards::draw_open_armory(&mut p, image, detail, opening);
                continue;
            }
        }
        p.image(
            34,
            id,
            image,
            dims,
            pos,
            1.05,
            if jeep { std::f32::consts::PI } else { 0. },
            detail,
        );
        if building == Site::Garage && !jeep {
            let opening = travel.map_or(0., expedition::ExpeditionAnimation::garage_opening);
            guards::draw_garage_doors(&mut p, &art, highlighted, detail, opening);
        }
    }
    if battle.has_broadcast_antenna() {
        let id = (Site::ALL.len() + 1) as u64;
        p.image(
            32,
            id,
            &art.shadow,
            ANTENNA_FOOTING_SIZE * 1.65,
            ANTENNA_FOOTING - Vec2::new(1., 3.),
            0.28,
            0.,
            Color::srgba(0.06, 0.05, 0.04, 0.83),
        );
        if ui.hovered == Some(FortTarget::Antenna)
            || ui.selected == Some(FortTarget::Antenna)
            || ui.antenna_popover.is_some()
        {
            p.image(
                33,
                id,
                &art.glow,
                ANTENNA_FOOTING_SIZE * 2.2,
                ANTENNA_FOOTING,
                0.51,
                0.,
                Color::srgba(1., 0.66, 0.33, 0.55),
            );
        }
        p.image(
            34,
            id,
            &art.broadcast_antenna,
            ANTENNA_SIZE,
            ANTENNA_POS,
            1.05,
            0.,
            detail,
        );
        if battle.phase != Phase::Lost {
            engineering::draw_antenna_spark(
                &mut p,
                &art,
                battle.broadcast_power(),
                time.elapsed_secs_f64(),
            );
        }
    }
    if let Some(animation) = travel {
        expedition::draw(&mut p, &art, animation, detail, fog::south_edge(&battle));
    }
    p.image(
        21,
        20,
        &art.glow,
        Vec2::splat(145.),
        Vec2::new(65., 12.) * FORT_SCALE,
        0.7,
        0.,
        Color::srgba(1., 0.73, 0.47, 0.08 + (1. - battle.light) * 0.18),
    );
    let boxed_mount_markers = battle.local_side == Side::Outpost
        && battle.phase == Phase::Day
        && !ui.gameplay_blocked()
        && !ui.overview_open()
        && !ui.editing_traps()
        && (ui.touch_input || ui.map_scale <= MOUNT_MARKER_ZOOM);
    for (index, mount) in battle.mounts.iter().enumerate() {
        if !mount.visible_in(&battle) {
            continue;
        }
        let id = index as u64;
        let support = mount.wall_tile().map(|tile| battle.wall_section(tile));
        if support.is_some_and(|section| section.open()) {
            continue;
        }
        let fall = support
            .filter(|section| section.integrity == 0.)
            .map_or(0., |section| 1. - section.collapse / WALL_COLLAPSE_TIME);
        let ground_mount = support.is_none();
        let pos = mount.pos - mount.outward * (fall * 31.);
        let detail = detail.with_alpha((1. - fall).powi(2));
        let target = FortTarget::Mount(index);
        if ground_mount {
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
            p.slot_glow(4, id, &art, mount.pos);
        }
        let (platform_size, platform_angle) = mount_platform(*mount);
        let platform_angle = platform_angle + fall * 0.45;
        let platform_color = if mount.gun.is_some() {
            detail
        } else {
            Color::srgba(0.79, 0.80, 0.78, 0.78 * (1. - fall))
        };
        p.image(
            5,
            id * 2,
            &art.mount,
            platform_size,
            pos,
            MOUNT_PLATFORM_DEPTH,
            platform_angle,
            platform_color,
        );
        if let Some(gun) = mount.gun {
            let angle = north_angle(mount.aim) + fall * 0.6;
            // The offsets place each weapon's pivot over the center of the platform.
            let (dimensions, offset) = match gun {
                Gun::MachineGun => (Vec2::new(39., 41.), Vec2::new(0., 10.5)),
                Gun::Cannon => (Vec2::new(33., 55.), Vec2::new(0., 15.)),
                Gun::Flamethrower => (Vec2::new(39., 47.), Vec2::new(0., 5.65)),
                // Center the housing on the ring while keeping the barrel tip aligned with the shot.
                Gun::Artillery => (Vec2::new(24., 48.), Vec2::new(0., 12.)),
                Gun::HeavyMachineGun => (Vec2::new(25., 57.), Vec2::new(3.5, 14.)),
                Gun::Mortar => MORTAR_SPRITE,
                Gun::Missile => MISSILE_LAUNCHER_SPRITE,
                Gun::Turret => (Vec2::new(36., 60.), Vec2::new(0., 12.5)),
            };
            let weapon_size = dimensions * MOUNT_WEAPON_SCALE;
            let pivot_offset = offset * MOUNT_WEAPON_SCALE;
            let recoil = mount.aim * (mount.recoil * MOUNT_RECOIL_DISTANCE * MOUNT_WEAPON_SCALE);
            let weapon_pos = pos + Vec2::from_angle(angle).rotate(pivot_offset) - recoil;
            p.armed_mount_bounds.extend([
                sprite_bounds(pos, platform_size, platform_angle),
                sprite_bounds(weapon_pos, weapon_size, angle),
            ]);
            let weapon = if let Some(layers) = &art.mounted_guns[gun as usize] {
                let (base_size, base_offset) = match gun {
                    Gun::Artillery => (platform_size * 0.82, Vec2::ZERO),
                    Gun::HeavyMachineGun => (platform_size * 0.86, Vec2::ZERO),
                    Gun::Missile => (Vec2::splat(43.), Vec2::ZERO),
                    _ => (weapon_size, pivot_offset),
                };
                let base_pos = pos + Vec2::from_angle(platform_angle).rotate(base_offset);
                p.armed_mount_bounds
                    .push(sprite_bounds(base_pos, base_size, platform_angle));
                p.image(
                    MOUNT_BASE_GROUP,
                    id,
                    &layers.base,
                    base_size,
                    base_pos,
                    MOUNT_BASE_DEPTH,
                    platform_angle,
                    detail,
                );
                &layers.top
            } else {
                &art.guns[gun as usize]
            };
            p.image(
                6,
                id,
                weapon,
                weapon_size,
                weapon_pos,
                MOUNT_WEAPON_DEPTH,
                angle,
                detail,
            );
        } else if boxed_mount_markers && battle.mount_supported(mount) {
            p.image(
                20,
                id * 2,
                &art.mount_add,
                Vec2::splat(17. * ui.map_scale),
                mount.pos,
                MOUNT_MARKER_DEPTH,
                0.,
                Color::WHITE,
            );
        } else if fall == 0. {
            p.slot_plus(20, id * 2, mount.pos);
        }
    }

    guards::draw(&mut p, &art, &battle);
    // Start loading during emergence, even if the brood is still outside night vision.
    let brood_details = p.cache.brood_details.ready(
        &server,
        &battle.enemies,
        window.scale_factor() / ui.map_scale,
    );
    let fermenting = battle.fermenting();
    for enemy in &battle.enemies {
        if enemy.ability_state.consumed
            || !visible_to_player(&battle, brood::visible_position(enemy))
        {
            continue;
        }
        if fermenting && let Some(stage) = battle.bloom_stage(enemy) {
            brood_abilities::spores(&mut p, &art, enemy, stage, battle.total_time);
        }
        brood::draw(
            &mut p,
            &art,
            &battle,
            enemy,
            &brood_details[enemy.kind.brood_index()],
            ui.map_scale,
            ui.hovered_enemy == Some(enemy.id),
        );
    }

    for shot in &battle.shots {
        if shot.elapsed < 0. {
            continue;
        }
        let (image, size) = match shot.gun {
            Gun::Flamethrower => {
                if visible_to_player(&battle, shot.start) {
                    flamethrower::draw_shot(&mut p, &art, shot);
                }
                continue;
            }
            Gun::MachineGun => (&art.bullet, Vec2::new(9., 2.5)),
            Gun::Missile if shot.arc > 0. => (&art.salvo_rocket, Vec2::new(22., 6.75)),
            Gun::Mortar => (&art.mortar_round, Vec2::new(23., 11.)),
            Gun::Artillery => (&art.bullet, Vec2::new(9., 2.5)),
            Gun::Cannon | Gun::Missile => (&art.shell, Vec2::new(18., 5.)),
            Gun::Turret => (&art.burst, Vec2::new(23., 7.)),
            Gun::HeavyMachineGun => (&art.bullet, Vec2::new(20., 6.)),
        };
        let (screen_pos, angle) = shot.screen_flight(0.);
        p.image(
            13,
            shot.id,
            image,
            size,
            screen_pos,
            9.,
            angle,
            Color::WHITE,
        );
        if shot.gun != Gun::Artillery {
            draw_projectile_trail(&mut p, &art, shot, screen_pos, angle, size);
        }
    }

    for fx in &battle.effects {
        if !visible_to_player(&battle, fx.pos)
            && !matches!(
                fx.kind,
                FxKind::FlameImpact { start, .. } | FxKind::TunnelPassage { entry: start }
                    if visible_to_player(&battle, start)
            )
        {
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
                if moat_clearance(battle.moat, fx.pos).is_none() {
                    let light = if battle.searchlight_clarity(fx.pos).is_some() {
                        1.
                    } else {
                        battle.light
                    };
                    enemy_emergence::draw_mark(&mut p, &art, fx, light, battle.moat);
                }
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
            FxKind::FlameImpact { start, travel } => {
                flamethrower::draw_impact(&mut p, &art, fx, start, travel);
                continue;
            }
            FxKind::Muzzle(Gun::Flamethrower) => continue, // From an older save.
            FxKind::Muzzle(_) => (
                &art.flashes,
                Some(rect(88, 100, 5, 25 + (t * 4.) as usize)),
                0.93,
                fx.facing.to_angle(),
            ),
            FxKind::Blast(Gun::Cannon | Gun::Missile) => (
                &art.explosions[1],
                Some(rect(257, 251, 8, (t * 31.) as usize)),
                0.96,
                0.,
            ),
            FxKind::Blast(_) | FxKind::MineBlast => (
                &art.explosions[0],
                Some(rect(256, 256, 8, (t * 44.) as usize)),
                0.96,
                0.,
            ),
            FxKind::Hit => (&art.glow, None, (1. - t) * 0.75, 0.),
            FxKind::Dirt => (&art.dirt, None, (1. - t) * 0.85, t * 1.1),
            FxKind::Shock => (
                &art.shock_burst,
                Some(rect(181, 205, 4, (t * 16.) as usize)),
                0.96,
                0.,
            ),
            FxKind::Spit
            | FxKind::AcidLob
            | FxKind::ShellImpact
            | FxKind::NeedleVolley
            | FxKind::NeedleSuppression
            | FxKind::EtchingSpit
            | FxKind::Corrosion
            | FxKind::SporeCloud
            | FxKind::CulturePulse(_)
            | FxKind::ScaleCloud
            | FxKind::TunnelPassage { .. } => {
                brood_abilities::draw(&mut p, &art, fx, t);
                continue;
            }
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
        let size = if matches!(fx.kind, FxKind::Dirt) {
            Vec2::splat(fx.size * (0.8 + t * 1.1))
        } else {
            Vec2::splat(fx.size)
        };
        p.sprite(
            16,
            fx.id,
            Sprite {
                image: image.clone(),
                rect: frame,
                custom_size: Some(size),
                color: Color::WHITE.with_alpha(opacity),
                ..default()
            },
            fx.pos,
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat::{DeathOrigin, Kind};
    use crate::outposts::research::Research;
    use crate::simulate_battle;

    #[test]
    fn mounted_weapon_bases_stay_on_the_platform_when_the_weapon_turns_and_recoils() {
        use bevy::asset::{AssetApp, AssetPlugin};
        use bevy_kira_audio::AudioSource;

        let battle = Battle::siege(Side::Outpost);
        let wall = battle
            .mounts
            .iter()
            .position(|mount| mount.outward == Vec2::X && mount.gun.is_some())
            .unwrap();
        let camp = battle
            .mounts
            .iter()
            .position(|mount| mount.in_camp())
            .unwrap();

        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<AudioSource>()
            .init_resource::<DrawCache>()
            .init_resource::<fog::Fog>()
            .init_resource::<Interface>()
            .insert_resource(battle)
            .add_systems(Update, draw_world);
        let art = Art::load(app.world().resource::<AssetServer>(), false);
        app.insert_resource(art);
        app.world_mut().spawn(Window::default());

        let transform = |app: &App, group, id| {
            let world = app.world();
            let entity = world.resource::<DrawCache>().entities[&(group, id)];
            *world.get::<Transform>(entity).unwrap()
        };
        for (slot, gun) in [
            (wall, Gun::MachineGun),
            (wall, Gun::Flamethrower),
            (wall, Gun::Artillery),
            (wall, Gun::HeavyMachineGun),
            (camp, Gun::Mortar),
            (camp, Gun::Missile),
        ] {
            let mut battle = app.world_mut().resource_mut::<Battle>();
            let mount = &mut battle.mounts[slot];
            mount.gun = Some(gun);
            mount.aim = mount.outward;
            mount.recoil = 0.;
            app.update();

            let id = slot as u64;
            let platform = transform(&app, 5, id * 2);
            let base = transform(&app, MOUNT_BASE_GROUP, id);
            let raised = transform(&app, 6, id);
            assert_eq!(base.rotation, platform.rotation);
            assert_eq!(raised.rotation, base.rotation);
            assert!(platform.translation.z < base.translation.z);
            assert!(base.translation.z < raised.translation.z);

            let mut battle = app.world_mut().resource_mut::<Battle>();
            let mount = &mut battle.mounts[slot];
            mount.aim = mount.outward.perp();
            mount.recoil = 1.;
            app.update();

            assert_eq!(transform(&app, MOUNT_BASE_GROUP, id), base);
            let turned = transform(&app, 6, id);
            assert_ne!(turned.rotation, raised.rotation);
            assert_ne!(turned.translation, raised.translation);
        }
    }

    #[test]
    fn overlapping_brood_draws_above_the_platform_and_layers_by_size() {
        use bevy::asset::{AssetApp, AssetPlugin};
        use bevy_kira_audio::AudioSource;

        let mut battle = Battle::siege(Side::Outpost);
        battle.start_night();
        battle.tick(crate::hive::Hive::FIRST_HATCH);
        battle.light = 1.;
        let mount_index = battle
            .mounts
            .iter()
            .position(|mount| mount.outward == Vec2::X && mount.gun.is_some())
            .unwrap();
        for mount in &mut battle.mounts {
            mount.gun = None;
        }
        let mount = &mut battle.mounts[mount_index];
        mount.gun = Some(Gun::Flamethrower);
        mount.aim = Vec2::X;
        let near_mount = mount.pos + Vec2::X * 28.;
        let enemy = &mut battle.enemies[0];
        enemy.state = EnemyState::Advance;
        enemy.facing = Vec2::NEG_X;
        let id = enemy.id;

        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<AudioSource>()
            .init_resource::<DrawCache>()
            .init_resource::<fog::Fog>()
            .init_resource::<Interface>()
            .insert_resource(battle)
            .add_systems(Update, draw_world);
        let art = Art::load(app.world().resource::<AssetServer>(), false);
        app.insert_resource(art);
        app.world_mut().spawn(Window::default());

        let depth = |app: &App, key| {
            let world = app.world();
            let entity = world.resource::<DrawCache>().entities[&key];
            world.get::<Transform>(entity).unwrap().translation.z
        };
        let mount_id = mount_index as u64;
        for (kind, boss, size) in [
            (Kind::DustMite, false, EnemySize::Tiny),
            (Kind::WoodAnt, false, EnemySize::Small),
            (Kind::FireWasp, false, EnemySize::Small),
            (Kind::RedScorpion, false, EnemySize::Medium),
            (Kind::RedScorpion, true, EnemySize::Large),
            (Kind::CrownTarantula, false, EnemySize::Huge),
        ] {
            assert_eq!(kind.size_class(boss), size);
            {
                let mut battle = app.world_mut().resource_mut::<Battle>();
                battle.mounts[mount_index].gun = Some(Gun::Flamethrower);
                let enemy = &mut battle.enemies[0];
                enemy.kind = kind;
                enemy.boss = boss;
                enemy.pos = near_mount;
            }
            app.update();
            let body = depth(&app, (9, id));
            let platform = depth(&app, (5, mount_id * 2));
            assert!(platform < body, "{kind:?} ({size:?})");
            assert!(depth(&app, (8, id * 2)) < platform, "{kind:?} ({size:?})");
            if size >= EnemySize::Large {
                assert!(depth(&app, (6, mount_id)) < body, "{kind:?} ({size:?})");
            } else {
                assert!(
                    body < depth(&app, (MOUNT_BASE_GROUP, mount_id)),
                    "{kind:?} ({size:?})"
                );
            }

            app.world_mut().resource_mut::<Battle>().enemies[0].pos = near_mount + Vec2::X * 220.;
            app.update();
            let regular_depth = depth(&app, (9, id));
            assert_ne!(body, regular_depth, "{kind:?} ({size:?})");

            let mut battle = app.world_mut().resource_mut::<Battle>();
            battle.enemies[0].pos = near_mount;
            battle.mounts[mount_index].gun = None;
            app.update();
            assert_eq!(depth(&app, (9, id)), regular_depth, "{kind:?} ({size:?})");
        }
    }

    #[test]
    fn corpses_draw_below_walking_soldiers() {
        use bevy::asset::{AssetApp, AssetPlugin};
        use bevy_kira_audio::AudioSource;

        let mut battle = Battle::siege(Side::Outpost);
        for _ in 0..180 {
            battle.tick(1. / 30.);
        }
        battle.start_night();
        battle.tick(crate::hive::Hive::FIRST_HATCH);
        battle.light = 1.;

        let mount = &mut battle.mounts[crate::combat::WALL_MOUNT_COUNT];
        mount.gun = Some(Gun::Mortar);
        let position = mount.pos;
        let (soldier, guard) = battle
            .guards
            .iter_mut()
            .enumerate()
            .find(|(_, guard)| !guard.in_armory_doorway() && guard.walk_phase().is_some())
            .unwrap();
        guard.pos = position;
        let enemy = &mut battle.enemies[0];
        enemy.pos = position;
        let id = enemy.id;

        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<AudioSource>()
            .init_resource::<DrawCache>()
            .init_resource::<fog::Fog>()
            .init_resource::<Interface>()
            .insert_resource(battle)
            .add_systems(Update, draw_world);
        let art = Art::load(app.world().resource::<AssetServer>(), false);
        app.insert_resource(art);
        app.world_mut().spawn(Window::default());

        let depth = |app: &App, key| {
            let world = app.world();
            let entity = world.resource::<DrawCache>().entities[&key];
            world.get::<Transform>(entity).unwrap().translation.z
        };
        for kind in [Kind::WoodAnt, Kind::FireWasp] {
            {
                let mut battle = app.world_mut().resource_mut::<Battle>();
                let enemy = &mut battle.enemies[0];
                enemy.kind = kind;
                enemy.life = enemy.max_life;
                enemy.state = EnemyState::Advance;
            }
            app.update();
            let soldier_depth = depth(&app, (42, soldier as u64));
            let living_depth = depth(&app, (9, id));

            {
                let mut battle = app.world_mut().resource_mut::<Battle>();
                let enemy = &mut battle.enemies[0];
                enemy.life = 0.;
                enemy.state = EnemyState::Dead(0.);
            }
            app.update();
            let corpse_depth = depth(&app, (9, id));
            assert!(corpse_depth < soldier_depth, "{kind:?}");
            assert!(corpse_depth < living_depth, "{kind:?}");
            assert!(depth(&app, (8, id * 2)) < corpse_depth, "{kind:?}");
        }
    }

    #[test]
    fn gravecoil_dive_crops_the_head_and_previews_the_exit() {
        use crate::combat::{EMERGE_TIME, EnemyBurrow, FIELD, MOAT_OUTER};
        use bevy::asset::{AssetApp, AssetPlugin};
        use bevy_kira_audio::AudioSource;

        let mut battle = Battle::siege(Side::Outpost);
        battle.dig_moat();
        battle.start_night();
        battle.tick(crate::hive::Hive::FIRST_HATCH);
        battle.local_side = Side::Hive;
        let enemy = &mut battle.enemies[0];
        enemy.kind = Kind::SlateCentipede;
        enemy.facing = Vec2::NEG_Y;
        enemy.pos = Vec2::Y * (MOAT_OUTER + 28.);
        let id = enemy.id;
        let landing = Vec2::Y * (FORT + 65.);
        let dive = |progress| EnemyState::Burrowing(EnemyBurrow { landing, progress });
        enemy.state = dive(0.);

        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<AudioSource>()
            .init_resource::<DrawCache>()
            .init_resource::<fog::Fog>()
            .init_resource::<Interface>()
            .insert_resource(battle)
            .add_systems(Update, draw_world);
        let art = Art::load(app.world().resource::<AssetServer>(), false);
        app.insert_resource(art);
        app.world_mut().spawn(Window::default());

        let sprite_rect = |app: &App, group| {
            let world = app.world();
            let entity = world.resource::<DrawCache>().entities[&(group, id)];
            world.get::<Sprite>(entity).unwrap().rect.unwrap()
        };
        app.update();
        let full = sprite_rect(&app, 9);
        app.world_mut().resource_mut::<Battle>().enemies[0].state = dive(0.44);
        app.update();
        assert!(sprite_rect(&app, 9).height() < full.height() * 0.6);

        {
            let mut battle = app.world_mut().resource_mut::<Battle>();
            battle.local_side = Side::Outpost;
            battle.enemies[0].pos = Vec2::Y * FIELD;
            battle.enemies[0].state = dive(0.999);
        }
        app.update();
        assert!(
            !app.world()
                .resource::<DrawCache>()
                .entities
                .contains_key(&(9, id))
        );
        let preview = sprite_rect(&app, 43);
        {
            let mut battle = app.world_mut().resource_mut::<Battle>();
            battle.enemies[0].pos = landing;
            battle.enemies[0].state = EnemyState::Emerging(EMERGE_TIME * EnemyBurrow::EXIT_PREVIEW);
        }
        app.update();
        assert_eq!(sprite_rect(&app, 43), preview);
    }

    #[test]
    fn empty_camp_mount_markers_draw_under_patrolling_soldiers() {
        use bevy::asset::{AssetApp, AssetPlugin};
        use bevy_kira_audio::AudioSource;

        let mut battle = Battle::new(false);
        let index = crate::combat::WALL_MOUNT_COUNT;
        let mount = battle.mounts[index];
        for _ in 0..180 {
            battle.tick(1. / 30.);
        }
        let (soldier, guard) = battle
            .guards
            .iter_mut()
            .enumerate()
            .find(|(_, guard)| !guard.inside_armory() && !guard.in_armory_doorway())
            .unwrap();
        guard.pos = mount.pos;

        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<AudioSource>()
            .init_resource::<DrawCache>()
            .init_resource::<fog::Fog>()
            .init_resource::<Interface>()
            .insert_resource(battle)
            .add_systems(Update, draw_world);
        let art = Art::load(app.world().resource::<AssetServer>(), false);
        let boxed_marker = art.mount_add.clone();
        app.insert_resource(art);
        app.world_mut().spawn(Window::default());

        for (map_scale, touch_input, boxed) in
            [(0.8, false, true), (2., false, false), (2., true, true)]
        {
            let mut ui = app.world_mut().resource_mut::<Interface>();
            ui.map_scale = map_scale;
            ui.touch_input = touch_input;
            app.update();

            let world = app.world();
            let cache = &world.resource::<DrawCache>().entities;
            let depth = |entity| world.get::<Transform>(entity).unwrap().translation.z;
            let id = index as u64 * 2;
            let platform_depth = depth(cache[&(5, id)]);
            let soldier_depth = depth(cache[&(42, soldier as u64)]);
            let marker = cache[&(20, id)];
            assert!(platform_depth < depth(marker) && depth(marker) < soldier_depth);
            let sprite = world.get::<Sprite>(marker).unwrap();
            if boxed {
                assert_eq!(sprite.image, boxed_marker);
                assert_eq!(sprite.custom_size, Some(Vec2::splat(17. * map_scale)));
                assert!(!cache.contains_key(&(20, id + 1)));
            } else {
                assert_ne!(sprite.image, boxed_marker);
                let arm_depth = depth(cache[&(20, id + 1)]);
                assert!(platform_depth < arm_depth && arm_depth < soldier_depth);
            }
        }
    }

    #[test]
    fn enemy_health_bars_follow_hover_and_damage() {
        use bevy::asset::{AssetApp, AssetPlugin};
        use bevy_kira_audio::AudioSource;

        let mut battle = Battle::siege(Side::Outpost);
        battle.start_night();
        battle.tick(crate::hive::Hive::FIRST_HATCH);
        battle.light = 1.;
        let enemy = &mut battle.enemies[0];
        enemy.pos = Vec2::Y * (FORT + 65.);
        enemy.state = EnemyState::Advance;
        let id = enemy.id;

        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<AudioSource>()
            .init_resource::<DrawCache>()
            .init_resource::<fog::Fog>()
            .init_resource::<Interface>()
            .insert_resource(battle)
            .add_systems(Update, draw_world);
        let art = Art::load(app.world().resource::<AssetServer>(), false);
        app.insert_resource(art);
        app.world_mut().spawn(Window::default());

        let check_bar = |app: &mut App, visible| {
            app.update();
            let cache = &app.world().resource::<DrawCache>().entities;
            assert!(cache.contains_key(&(9, id)));
            for group in [10, 11, 12] {
                assert_eq!(cache.contains_key(&(group, id)), visible);
            }
        };
        for (kind, boss) in [(Kind::WoodAnt, false), (Kind::CrownTarantula, true)] {
            {
                let mut battle = app.world_mut().resource_mut::<Battle>();
                let enemy = &mut battle.enemies[0];
                enemy.kind = kind;
                enemy.boss = boss;
                enemy.max_life = kind.stats(boss).health;
                enemy.life = enemy.max_life;
            }
            app.world_mut().resource_mut::<Interface>().selected_enemy = None;
            check_bar(&mut app, false);

            app.world_mut().resource_mut::<Interface>().hovered_enemy = Some(id);
            check_bar(&mut app, true);

            let mut ui = app.world_mut().resource_mut::<Interface>();
            ui.hovered_enemy = None;
            ui.selected_enemy = Some(id);
            check_bar(&mut app, false);

            {
                let mut battle = app.world_mut().resource_mut::<Battle>();
                let enemy = &mut battle.enemies[0];
                enemy.life -= 1.;
            }
            app.world_mut().resource_mut::<Interface>().selected_enemy = None;
            check_bar(&mut app, true);

            {
                let mut battle = app.world_mut().resource_mut::<Battle>();
                let enemy = &mut battle.enemies[0];
                enemy.life = enemy.max_life;
            }
            check_bar(&mut app, false);
        }
    }

    #[test]
    fn enemy_health_is_readable_above_fog_at_wide_zoom() {
        use bevy::ecs::world::CommandQueue;

        let mut battle = Battle::siege(crate::hive::Side::Outpost);
        battle.start_night();
        battle.tick(crate::hive::Hive::FIRST_HATCH);
        battle.tick(f64::from(crate::combat::EMERGE_TIME));
        let enemy = &mut battle.enemies[0];
        enemy.life = enemy.max_life / 2.;

        let mut world = World::new();
        let mut queue = CommandQueue::default();
        let mut commands = Commands::new(&mut queue, &world);
        let mut cache = DrawCache::default();
        let scale = 4.25;
        Painter {
            commands: &mut commands,
            cache: &mut cache,
            used: HashSet::new(),
            armed_mount_bounds: Vec::new(),
        }
        .enemy_health(enemy, Vec2::ZERO, scale, false);
        queue.apply(&mut world);

        let track = cache.entities[&(11, enemy.id)];
        let fill = cache.entities[&(12, enemy.id)];
        let track_size = world.get::<Sprite>(track).unwrap().custom_size.unwrap();
        let fill_size = world.get::<Sprite>(fill).unwrap().custom_size.unwrap();
        let fill_pos = world.get::<Transform>(fill).unwrap().translation;
        assert!(world.get::<Transform>(track).unwrap().translation.z > fog::FOG_Z);
        assert_eq!(track_size / scale, Vec2::new(24., 4.));
        assert_eq!(fill_size, Vec2::new(track_size.x / 2., track_size.y));
        assert_eq!(fill_pos.x - fill_size.x / 2., -track_size.x / 2.);
    }

    fn camera_app() -> App {
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<bevy_egui::EguiUserTextures>()
            .init_resource::<Time>()
            .init_resource::<Time<Real>>()
            .init_resource::<Drag>()
            .init_resource::<Interface>()
            .insert_resource(Battle::new(false))
            .add_message::<WindowEvent>()
            .add_systems(Update, camera_input);
        app.world_mut().spawn(Window::default());
        app.world_mut().spawn((Camera2d, FieldCamera));
        app
    }

    #[test]
    fn enter_leaves_preparation_panels_open_and_starts_the_night_after_they_close() {
        for side in Side::ALL {
            let mut app = camera_app();
            let mut battle = Battle::siege(side);
            battle.hive.as_mut().unwrap().grant_brood(1);
            app.insert_resource(battle);
            {
                let mut ui = app.world_mut().resource_mut::<Interface>();
                match side {
                    Side::Outpost => ui.selected = Some(FortTarget::Site(Site::Shelter)),
                    Side::Hive => ui.hive_chamber = Some(crate::ui::hive::Chamber::Hatchery),
                }
            }

            let press = |app: &mut App, key| {
                let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
                keys.reset_all();
                keys.press(key);
                app.update();
            };
            for key in [KeyCode::Enter, KeyCode::NumpadEnter] {
                press(&mut app, key);
                assert_eq!(app.world().resource::<Battle>().phase, Phase::Day);
                let ui = app.world().resource::<Interface>();
                assert!(ui.selected.is_some() || ui.hive_chamber.is_some());
            }
            press(&mut app, KeyCode::Escape);
            press(&mut app, KeyCode::Enter);
            assert_eq!(app.world().resource::<Battle>().phase, Phase::Night);
        }
    }

    #[test]
    fn enter_confirms_numeric_edit_before_starting_the_night() {
        use bevy_egui::{EguiContext, PrimaryEguiContext};

        for key in [KeyCode::Enter, KeyCode::NumpadEnter] {
            let mut app = camera_app();
            let context = app.world_mut().spawn(PrimaryEguiContext).id();
            let ctx = app
                .world_mut()
                .get_mut::<EguiContext>(context)
                .unwrap()
                .get_mut()
                .clone();
            let frame = |value: &mut u32, events| {
                let mut rect = egui::Rect::NOTHING;
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        events,
                        ..default()
                    },
                    |view| {
                        rect = view
                            .add(egui::DragValue::new(value).update_while_editing(false))
                            .rect;
                    },
                );
                output.textures_delta.clear();
                rect
            };
            let mut value = 2;
            let point = frame(&mut value, vec![]).center();
            let pointer = |pressed| egui::Event::PointerButton {
                pos: point,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            frame(
                &mut value,
                vec![egui::Event::PointerMoved(point), pointer(true)],
            );
            frame(&mut value, vec![pointer(false)]);
            frame(&mut value, vec![egui::Event::Text("7".to_owned())]);
            assert!(ctx.text_edit_focused());
            assert_eq!(value, 2);

            // Camera input runs before the egui pass that commits the edit.
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(key);
            app.update();
            assert_eq!(app.world().resource::<Battle>().phase, Phase::Day);
            frame(
                &mut value,
                vec![egui::Event::Key {
                    key: egui::Key::Enter,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
            assert_eq!(value, 7);
            assert!(!ctx.text_edit_focused());

            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.reset_all();
            keys.press(key);
            app.update();
            assert_eq!(app.world().resource::<Battle>().phase, Phase::Night);
        }
    }

    #[test]
    fn hive_night_condition_is_false_without_a_battle() {
        let mut world = World::new();
        world.init_resource::<Interface>();

        assert!(!world.run_system_cached(hive_night_begins).unwrap());
    }

    #[test]
    fn hive_dusk_widens_the_camera_and_reveals_brood_beyond_outpost_sight() {
        use crate::{
            hive::{Approach, Hatch, Hive, Order},
            ui::{audio::EffectsPlayback, interface},
        };
        use bevy::asset::{AssetApp, AssetPlugin};
        use bevy_kira_audio::{Audio, AudioSource};

        for side in Side::ALL {
            let mut battle = Battle::siege(side);
            if side == Side::Hive {
                assert!(battle.apply_order(
                    side,
                    crate::combat::orders::PlayerOrder::Hive(Order::AddBrood(
                        Hatch {
                            kind: Kind::WoodAnt,
                            approach: Approach::East,
                        },
                        1,
                    )),
                ));
            }
            let mut app = camera_app();
            app.add_plugins((MinimalPlugins, AssetPlugin::default()))
                .init_asset::<Image>()
                .init_asset::<AudioSource>()
                .init_resource::<Audio>()
                .init_resource::<EffectsPlayback>()
                .init_resource::<DrawCache>()
                .init_resource::<fog::Fog>()
                .insert_resource(battle)
                .add_systems(Startup, reset_camera)
                .add_systems(
                    Update,
                    (
                        reset_camera.run_if(hive_night_begins),
                        interface::advance_presentation,
                        draw_world,
                    )
                        .chain()
                        .after(camera_input),
                );
            let art = Art::load(app.world().resource::<AssetServer>(), true);
            app.insert_resource(art);
            app.update();
            let day_scale = app.world().resource::<Interface>().map_scale;

            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(KeyCode::Enter);
            app.update();
            let world = app.world_mut();
            let night_scale = world.resource::<Interface>().map_scale;
            if side == Side::Hive {
                assert!(night_scale > day_scale);
            } else {
                assert_eq!(night_scale, day_scale);
            }
            let mut battle = world.resource_mut::<Battle>();
            assert_eq!(battle.phase, Phase::Night);
            assert_eq!(battle.light, 1.);
            battle.tick(Hive::FIRST_HATCH);
            battle.tick(f64::from(crate::combat::EMERGE_TIME));
            let enemy = &mut battle.enemies[0];
            enemy.pos = Vec2::X * 800.;
            enemy.state = EnemyState::Advance;
            let id = enemy.id;
            battle.time = interface::PHASE_TRANSITION.as_secs_f64();

            app.update();
            let world = app.world();
            let battle = world.resource::<Battle>();
            let cache = &world.resource::<DrawCache>().entities;
            let hive_view = side == Side::Hive;
            assert_eq!(battle.light, 0.);
            assert!(!battle.can_see(Vec2::X * 800.));
            assert_eq!(enemy_at(battle, Vec2::X * 800.), hive_view.then_some(id));
            assert_eq!(cache.contains_key(&(9, id)), hive_view);
            assert_eq!(cache.contains_key(&(fog::FOG_GROUP, 0)), !hive_view);
        }
    }

    #[test]
    fn building_panels_open_from_map_selections() {
        let mut battle = Battle::new(false);
        let mut ui = Interface::default();

        for touch in [false, true] {
            for site in Site::ALL {
                let center = site.layout().0;
                activate_map(&mut battle, &mut ui, center, touch);
                assert_eq!(ui.selected, Some(FortTarget::Site(site)));
            }

            ui.escape(Phase::Day);
            assert_eq!(ui.selected, None);
            activate_map(&mut battle, &mut ui, Site::Engineers.layout().0, touch);
            assert_eq!(ui.selected, Some(FortTarget::Site(Site::Engineers)));
        }

        battle.start_night();
        activate_map(&mut battle, &mut ui, Site::Shelter.layout().0, false);
        assert_eq!(ui.selected, None);
    }

    #[test]
    fn equipment_and_repair_details_follow_hover_and_only_select_on_touch() {
        use crate::combat::{FENCE, FencePanel, WallEquipment};
        use crate::outposts::fort::RepairTarget;
        use bevy::{input::mouse::MouseButtonInput, window::CursorMoved};

        let mut app = camera_app();
        let mut tiles = WallEquipment::tiles();
        let light_tile = tiles.next().unwrap();
        let tower_tile = tiles.next().unwrap();
        let fence_panel = FencePanel::at_contact(Vec2::X * FENCE);
        {
            let mut battle = app.world_mut().resource_mut::<Battle>();
            battle.scrap = 200;
            battle.fence.built = true;
            battle.mark_researched(Research::SearchlightDesign);
            battle.mark_researched(Research::GuardTowers);
            battle.mark_researched(Research::BroadcastAntenna);
            assert!(battle.place_wall_equipment(WallEquipment::Searchlight, light_tile));
            assert!(battle.place_wall_equipment(WallEquipment::Watchtower, tower_tile));
        }
        app.update();
        let point_at = |app: &mut App, pos: Vec2, click: bool| {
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
            if click {
                for state in [ButtonState::Pressed, ButtonState::Released] {
                    world.write_message(WindowEvent::MouseButtonInput(MouseButtonInput {
                        window,
                        button: MouseButton::Left,
                        state,
                    }));
                }
            }
            app.update();
        };
        for (target, position) in [
            (FortTarget::Antenna, ANTENNA_POS),
            (
                FortTarget::Searchlight(light_tile),
                WallEquipment::Searchlight.position(light_tile),
            ),
            (
                FortTarget::Watchtower(tower_tile),
                WallEquipment::Watchtower.position(tower_tile),
            ),
            (
                FortTarget::Repair(RepairTarget::Fence(fence_panel)),
                fence_panel.center(),
            ),
        ] {
            point_at(&mut app, position, false);
            assert_eq!(app.world().resource::<Interface>().hovered, Some(target));
            point_at(&mut app, position, true);
            let ui = app.world().resource::<Interface>();
            assert_eq!(ui.hovered, Some(target));
            assert!(ui.selected.is_none());
            point_at(&mut app, Vec2::ZERO, false);
            let ui = app.world().resource::<Interface>();
            assert_ne!(ui.hovered, Some(target));
            assert!(ui.selected.is_none());

            app.world_mut()
                .resource_scope(|world, mut battle: Mut<Battle>| {
                    let mut ui = world.resource_mut::<Interface>();
                    activate_map(&mut battle, &mut ui, position, true);
                    assert_eq!(ui.selected, Some(target));
                    ui.clear_map_inspection();
                    assert!(ui.selected.is_none());
                });
        }
    }

    #[test]
    fn overview_shortcuts_switch_panels_and_preserve_manual_pause() {
        let mut app = camera_app();
        app.add_systems(Update, simulate_battle.after(camera_input));
        app.world_mut()
            .resource_mut::<Time<Real>>()
            .advance_by(std::time::Duration::from_millis(40));

        let press = |app: &mut App, key| {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.reset_all();
            keys.press(key);
            app.update();
        };
        let night_time = |app: &App| app.world().resource::<Battle>().time;

        press(&mut app, KeyCode::KeyE);
        let ui = app.world().resource::<Interface>();
        assert!(ui.enemy_overview_open);
        assert!(!ui.game_paused(Phase::Day));
        press(&mut app, KeyCode::KeyR);
        let ui = app.world().resource::<Interface>();
        assert!(ui.night_report_open);
        assert!(!ui.enemy_overview_open);
        press(&mut app, KeyCode::KeyR);
        assert!(!app.world().resource::<Interface>().night_report_open);

        app.world_mut().resource_mut::<Battle>().start_night();
        press(&mut app, KeyCode::KeyR);
        assert!(!app.world().resource::<Interface>().night_report_open);
        for close in [KeyCode::KeyE, KeyCode::KeyS, KeyCode::Escape] {
            let before = night_time(&app);
            press(&mut app, KeyCode::KeyE);
            let ui = app.world().resource::<Interface>();
            assert!(ui.enemy_overview_open);
            assert!(ui.game_paused(Phase::Night));
            assert_eq!(night_time(&app), before);

            press(&mut app, close);
            assert!(!app.world().resource::<Interface>().enemy_overview_open);
            assert!(night_time(&app) > before);
        }

        press(&mut app, KeyCode::Space);
        let before = night_time(&app);
        press(&mut app, KeyCode::KeyE);
        press(&mut app, KeyCode::Space);
        press(&mut app, KeyCode::KeyE);
        assert!(app.world().resource::<Interface>().paused);
        assert_eq!(night_time(&app), before);
    }

    #[test]
    fn old_soldier_inputs_leave_the_battle_and_camera_controls_available() {
        use bevy::{input::mouse::MouseButtonInput, window::CursorMoved};

        let mut app = camera_app();
        app.world_mut().resource_mut::<Battle>().start_night();
        app.update();
        let guard = app.world().resource::<Battle>().guards[2].pos;
        let click = |app: &mut App, point: Vec2, button| {
            let world = app.world_mut();
            let ui = world.resource::<Interface>();
            let offset = (point - ui.map_center) * Vec2::new(1., -1.) / ui.map_scale;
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
                    button,
                    state,
                }));
            }
            app.update();
        };
        let snapshot = ron::to_string(app.world().resource::<Battle>()).unwrap();
        let center = app.world().resource::<Interface>().map_center;
        click(&mut app, guard, MouseButton::Left);
        click(&mut app, Vec2::Y * 180., MouseButton::Right);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyF);
        app.update();
        assert_eq!(app.world().resource::<Interface>().map_center, center);
        assert!(app.world().resource::<Interface>().selected.is_none());
        assert_eq!(
            ron::to_string(app.world().resource::<Battle>()).unwrap(),
            snapshot
        );

        let world = app.world_mut();
        world
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_millis(40));
        world
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyD);
        app.update();
        let ui = app.world().resource::<Interface>();
        let pixels_panned = (ui.map_center.x - center.x) / ui.map_scale;
        assert!((pixels_panned - 24.).abs() < 0.01);
    }

    #[test]
    fn touch_barriers_preview_and_build_a_line_after_a_blocked_attempt() {
        use bevy::input::touch::{TouchInput, TouchPhase};

        let mut app = camera_app();
        app.update();
        app.world_mut().resource_mut::<Battle>().scrap = 1_000;
        app.world_mut()
            .resource_mut::<Interface>()
            .start_placement(TrapKind::Stakes);

        let touch = |app: &mut App, point: Vec2, phase| {
            let world = app.world_mut();
            let ui = world.resource::<Interface>();
            let offset = (point - ui.map_center) * Vec2::new(1., -1.) / ui.map_scale;
            let (window, size) = world
                .query::<(Entity, &Window)>()
                .single(world)
                .map(|(entity, window)| (entity, Vec2::new(window.width(), window.height())))
                .unwrap();
            world.write_message(WindowEvent::TouchInput(TouchInput {
                window,
                position: size * 0.5 + offset,
                phase,
                id: 0,
                force: None,
            }));
            app.update();
        };
        let tap = |app: &mut App, point| {
            touch(app, point, TouchPhase::Started);
            touch(app, point, TouchPhase::Ended);
        };
        tap(&mut app, Vec2::ZERO);
        let ui = app.world().resource::<Interface>();
        assert!(ui.barrier_start.is_some());
        assert!(ui.barrier_preview.is_none());
        tap(&mut app, Vec2::X * 16.);
        let ui = app.world().resource::<Interface>();
        assert!(ui.barrier_touch_end.is_some());
        assert!(ui.barrier_preview.is_some());
        assert!(app.world().resource::<Battle>().traps.is_empty());

        let center = ui.map_center;
        let start = Vec2::new(-96., -(FORT + 66.));
        let end = start + Vec2::X * 90.;
        touch(&mut app, start, TouchPhase::Started);
        touch(&mut app, end, TouchPhase::Moved);
        let ui = app.world().resource::<Interface>();
        assert_eq!(ui.map_center, center);
        assert_eq!(ui.barrier_preview.as_ref().unwrap().segments.len(), 2);
        assert!(app.world().resource::<Battle>().traps.is_empty());

        touch(&mut app, end, TouchPhase::Ended);
        let ui = app.world().resource::<Interface>();
        assert!(ui.barrier_start.is_none() && ui.barrier_touch_end.is_none());
        assert_eq!(app.world().resource::<Battle>().traps.len(), 2);

        let start = Vec2::new(-96., FORT + 66.);
        tap(&mut app, start);
        tap(&mut app, start + Vec2::X * 90.);
        assert_eq!(app.world().resource::<Battle>().traps.len(), 4);
    }

    #[test]
    fn engineering_repeats_traps_and_confirms_or_cancels_barrier_lines() {
        use crate::combat::TrapKind;
        use bevy::{input::mouse::MouseButtonInput, window::CursorMoved};

        let mut app = camera_app();
        app.update();
        let move_and_buttons =
            |app: &mut App, pos: Vec2, buttons: &[(MouseButton, ButtonState)]| {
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
                for &(button, state) in buttons {
                    world.write_message(WindowEvent::MouseButtonInput(MouseButtonInput {
                        window,
                        button,
                        state,
                    }));
                }
                app.update();
            };
        let move_and_click = |app: &mut App, pos: Vec2, button: Option<MouseButton>| {
            if let Some(button) = button {
                move_and_buttons(
                    app,
                    pos,
                    &[
                        (button, ButtonState::Pressed),
                        (button, ButtonState::Released),
                    ],
                );
            } else {
                move_and_buttons(app, pos, &[]);
            }
        };

        {
            let mut battle = app.world_mut().resource_mut::<Battle>();
            battle.scrap = 1_000;
        }
        app.world_mut()
            .resource_mut::<Interface>()
            .start_placement(TrapKind::Pit);
        for x in [-68., 68.] {
            move_and_click(&mut app, Vec2::new(x, FORT + 66.), Some(MouseButton::Left));
        }
        assert_eq!(app.world().resource::<Battle>().traps.len(), 2);
        assert!(app.world().resource::<Interface>().placement.is_some());
        app.world_mut()
            .resource_mut::<Interface>()
            .start_placement(TrapKind::Stakes);
        let east = Vec2::new(FORT + 66., 0.);
        move_and_click(&mut app, east, None);
        let ui = app.world().resource::<Interface>();
        let first = ui.barrier_preview.as_ref().unwrap().segments[0];
        assert!(first.pos.distance(east) < 0.1);
        assert_eq!(first.angle, std::f32::consts::FRAC_PI_2);
        let start = Vec2::new(-96., -(FORT + 66.));
        let end = start + Vec2::X * 90.;
        move_and_click(&mut app, start, Some(MouseButton::Left));
        move_and_click(&mut app, end, None);
        let ui = app.world().resource::<Interface>();
        assert!(ui.barrier_start.unwrap().distance(start) < 0.1);
        assert!(ui.placement_preview.unwrap().distance(end) < 0.1);
        assert_eq!(app.world().resource::<Battle>().traps.len(), 2);

        move_and_click(&mut app, end, Some(MouseButton::Left));
        let battle = app.world().resource::<Battle>();
        assert_eq!(battle.traps.len(), 4);
        assert!(
            battle.traps[2..]
                .iter()
                .all(|trap| trap.kind == TrapKind::Stakes && trap.barrier_angle == Some(0.))
        );
        let id = battle.traps[3].id;
        let pos = battle.traps[3].pos;
        move_and_click(&mut app, start, Some(MouseButton::Left));
        move_and_click(&mut app, pos, Some(MouseButton::Right));
        assert!(app.world().resource::<Interface>().placement.is_none());
        assert!(app.world().resource::<Interface>().barrier_start.is_none());
        assert!(!app.world().resource::<Interface>().game_menu_open);
        assert_eq!(app.world().resource::<Battle>().traps.len(), 4);
        assert_eq!(
            app.world().resource::<Interface>().hovered,
            Some(FortTarget::Trap(id))
        );
        move_and_click(&mut app, start, Some(MouseButton::Left));
        let selected = |app: &App| {
            app.world()
                .resource::<Interface>()
                .barrier_sale
                .as_ref()
                .map(|sale| (sale.quote.ids.clone(), sale.locked))
        };
        let first = app.world().resource::<Battle>().traps[2].id;
        assert_eq!(selected(&app), Some((vec![first], false)));
        move_and_click(&mut app, pos, None);
        assert_eq!(selected(&app), Some((vec![first, id], false)));
        move_and_click(&mut app, pos, Some(MouseButton::Left));
        move_and_click(&mut app, start, None);
        assert_eq!(selected(&app), Some((vec![first, id], true)));
        assert_eq!(app.world().resource::<Battle>().traps.len(), 4);
        move_and_click(&mut app, pos, Some(MouseButton::Right));
        assert!(!app.world().resource::<Interface>().editing_traps());
        assert_eq!(app.world().resource::<Battle>().traps.len(), 4);

        move_and_buttons(
            &mut app,
            start,
            &[(MouseButton::Left, ButtonState::Pressed)],
        );
        move_and_click(&mut app, pos, None);
        assert_eq!(selected(&app), Some((vec![first, id], false)));
        move_and_buttons(&mut app, pos, &[(MouseButton::Left, ButtonState::Released)]);
        assert_eq!(selected(&app), Some((vec![first, id], true)));
        move_and_click(&mut app, pos, Some(MouseButton::Right));
        app.world_mut()
            .resource_scope(|world, mut battle: Mut<Battle>| {
                let mut ui = world.resource_mut::<Interface>();
                activate_map(&mut battle, &mut ui, start, true);
                activate_map(&mut battle, &mut ui, pos, true);
                let funds = battle.scrap;
                let ctx = egui::Context::default();
                let mut frame = |events| {
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(
                                egui::Pos2::ZERO,
                                egui::vec2(760., 570.),
                            )),
                            events,
                            ..default()
                        },
                        |root| crate::ui::day::placement_hint(root.ctx(), &mut battle, &mut ui),
                    );
                    output.textures_delta.clear();
                    output
                };
                frame(vec![]);
                let output = frame(vec![]);
                assert!(output.shapes.iter().any(|clipped| {
                    matches!(&clipped.shape, egui::Shape::Text(text) if text.galley.text() == "8")
                }));
                let point = output
                    .shapes
                    .iter()
                    .find_map(|clipped| match &clipped.shape {
                        egui::Shape::Text(text) if text.galley.text() == "Sell" => {
                            Some(text.visual_bounding_rect().center())
                        }
                        _ => None,
                    })
                    .unwrap();
                frame(vec![egui::Event::PointerMoved(point)]);
                for pressed in [true, false] {
                    frame(vec![egui::Event::PointerButton {
                        pos: point,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    }]);
                }
                assert_eq!(battle.traps.len(), 2);
                assert_eq!(battle.scrap, funds + 8);
            });
    }

    #[test]
    fn spectators_can_inspect_and_pan_a_frozen_battlefield() {
        check_spectator_controls(Battle::new(true));
        check_spectator_controls(Battle::siege(Side::Outpost));
        check_spectator_controls(Battle::siege(Side::Hive));
        let mut lan = Battle::siege(Side::Outpost);
        lan.lan = true;
        check_spectator_controls(lan);
    }

    fn check_spectator_controls(battle: Battle) {
        use crate::{
            combat::{MOAT_INNER, MOAT_OUTER},
            ui::interface::{MatchEnd, RESULTS_READY},
        };
        use bevy::{
            input::{
                mouse::{MouseButtonInput, MouseWheel},
                touch::{TouchInput, TouchPhase},
            },
            window::CursorMoved,
        };

        let mut app = camera_app();
        app.insert_resource(battle)
            .add_systems(Update, simulate_battle.after(camera_input));
        let enemy_position = Vec2::X * (MOAT_INNER + MOAT_OUTER) * 0.5;
        let (slot, weapon) = {
            let mut battle = app.world_mut().resource_mut::<Battle>();
            battle.moat = true;
            battle.start_night();
            battle.phase = Phase::Lost;
            battle.enemies.push(Enemy {
                id: 20,
                spawn_night: 0,
                solo_damage: None,
                pos: enemy_position,
                facing: Vec2::X,
                life: 24.,
                max_life: 24.,
                kind: Kind::WoodAnt,
                mutation: 1,
                adaptations: Default::default(),
                assault_bonus: Default::default(),
                ability_state: Default::default(),
                shielded: false,
                empowered: false,
                haste: false,
                split_released: false,
                boss: false,
                stride: 0.,
                approach: Vec2::NEG_X,
                detour: None,
                barrier_detour: None,
                damage_flash: 0.,
                slow: 0.,
                burn: 0.,
                fence_contact_time: 0.,
                confusion: None,
                state: EnemyState::Advance,
                death_origin: DeathOrigin::default(),
            });
            battle.effects.push(crate::combat::Fx {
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
            let mut windows = world.query::<(Entity, &Window)>();
            let (entity, window) = windows.single(world).unwrap();
            let center = Vec2::new(window.width(), window.height()) / 2.;
            (entity, center + offset)
        };
        let hover = |app: &mut App, world_point| {
            let (window, position) = point(app, world_point);
            app.world_mut()
                .write_message(WindowEvent::CursorMoved(CursorMoved {
                    window,
                    position,
                    delta: None,
                }));
        };
        app.world_mut().resource_mut::<Interface>().match_end = Some(MatchEnd::Results {
            elapsed: RESULTS_READY,
        });
        app.update();
        hover(&mut app, weapon);
        app.update();
        assert!(app.world().resource::<Interface>().hovered.is_none());

        app.world_mut().resource_mut::<Interface>().match_end = Some(MatchEnd::Spectating);
        let snapshot = |app: &App| ron::to_string(app.world().resource::<Battle>()).unwrap();
        let final_battle = snapshot(&app);
        hover(&mut app, weapon);
        app.update();
        let ui = app.world().resource::<Interface>();
        assert_eq!(ui.hovered, Some(FortTarget::Mount(slot)));
        assert!(ui.selected.is_none());
        let center = ui.map_center;
        let scale = ui.map_scale;

        hover(&mut app, enemy_position);
        app.update();
        assert_eq!(app.world().resource::<Interface>().hovered_enemy, Some(20));

        let (window, _) = point(&mut app, enemy_position);
        for state in [ButtonState::Pressed, ButtonState::Released] {
            app.world_mut()
                .write_message(WindowEvent::MouseButtonInput(MouseButtonInput {
                    window,
                    button: MouseButton::Left,
                    state,
                }));
        }
        app.update();
        hover(&mut app, weapon);
        app.update();
        let ui = app.world().resource::<Interface>();
        assert_eq!(ui.selected_enemy, Some(20));
        assert!(ui.hovered_enemy.is_none());

        hover(&mut app, enemy_position);
        app.update();
        let (window, position) = point(&mut app, enemy_position);
        app.world_mut()
            .write_message(WindowEvent::MouseWheel(MouseWheel {
                window,
                unit: MouseScrollUnit::Line,
                x: 0.,
                y: 1.,
                phase: TouchPhase::Moved,
            }));
        app.update();
        assert!(app.world().resource::<Interface>().map_scale < scale);

        let drag_button = |state| {
            WindowEvent::MouseButtonInput(MouseButtonInput {
                window,
                button: MouseButton::Left,
                state,
            })
        };
        let world = app.world_mut();
        world.write_message(drag_button(ButtonState::Pressed));
        world.write_message(WindowEvent::CursorMoved(CursorMoved {
            window,
            position: position + Vec2::Y * 64.,
            delta: None,
        }));
        world.write_message(drag_button(ButtonState::Released));
        app.update();
        assert!(app.world().resource::<Interface>().map_center.y > center.y);

        let tap = |app: &mut App, world_point| {
            let (window, position) = point(app, world_point);
            for phase in [TouchPhase::Started, TouchPhase::Ended] {
                app.world_mut()
                    .write_message(WindowEvent::TouchInput(TouchInput {
                        phase,
                        position,
                        window,
                        force: None,
                        id: 0,
                    }));
            }
            app.update();
        };
        tap(&mut app, weapon);
        assert_eq!(
            app.world().resource::<Interface>().hovered,
            Some(FortTarget::Mount(slot))
        );
        tap(&mut app, enemy_position);
        assert_eq!(app.world().resource::<Interface>().selected_enemy, Some(20));

        let world = app.world_mut();
        let delta = std::time::Duration::from_millis(1_500);
        world.resource_mut::<Time>().advance_by(delta);
        world.resource_mut::<Time<Real>>().advance_by(delta);
        let mut keys = world.resource_mut::<ButtonInput<KeyCode>>();
        for key in [
            KeyCode::ControlLeft,
            KeyCode::ShiftLeft,
            KeyCode::ArrowUp,
            KeyCode::KeyD,
        ] {
            keys.press(key);
        }
        app.update();
        assert!(app.world().resource::<Interface>().map_center.x > MOAT_OUTER);
        assert_eq!(snapshot(&app), final_battle);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Escape);
        app.update();
        assert!(matches!(
            app.world().resource::<Interface>().match_end,
            Some(MatchEnd::Results { .. })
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
    fn escape_dismisses_the_hive_chamber_before_opening_the_game_menu() {
        let mut app = camera_app();
        app.insert_resource(Battle::siege(crate::hive::Side::Hive));
        app.world_mut().resource_mut::<Interface>().hive_chamber =
            Some(crate::ui::hive::Chamber::Hatchery);

        for expected_menu in [false, true] {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.reset_all();
            keys.press(KeyCode::Escape);
            app.update();
            let ui = app.world().resource::<Interface>();
            assert!(ui.hive_chamber.is_none());
            assert_eq!(ui.game_menu_open, expected_menu);
        }
    }

    #[test]
    fn space_freezes_night_time_and_resumes_it_on_the_next_press() {
        let mut app = camera_app();
        app.add_systems(Update, simulate_battle.after(camera_input));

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
            spawn_night: 0,
            solo_damage: None,
            pos: center,
            facing: Vec2::X,
            life: 24.,
            max_life: 24.,
            kind: Kind::WoodAnt,
            mutation: 1,
            adaptations: Default::default(),
            assault_bonus: Default::default(),
            ability_state: Default::default(),
            shielded: false,
            empowered: false,
            haste: false,
            split_released: false,
            boss: false,
            stride: 0.,
            approach: Vec2::NEG_X,
            detour: None,
            barrier_detour: None,
            damage_flash: 0.,
            slow: 0.,
            burn: 0.,
            fence_contact_time: 0.,
            confusion: None,
            state: EnemyState::Advance,
            death_origin: DeathOrigin::default(),
        });
        let delta = std::time::Duration::from_millis(40);
        let world = app.world_mut();
        world.resource_mut::<Time>().advance_by(delta);
        world.resource_mut::<Time<Real>>().advance_by(delta);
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
    fn speed_shortcuts_scale_combat_time_and_reserve_the_horizontal_arrows() {
        let mut app = camera_app();
        app.add_systems(Update, simulate_battle.after(camera_input));
        let world = app.world_mut();
        world.resource_mut::<Battle>().start_night();
        let delta = std::time::Duration::from_secs_f64(0.04);
        world.resource_mut::<Time>().advance_by(delta);
        world.resource_mut::<Time<Real>>().advance_by(delta);
        let center = world.resource::<Interface>().map_center;

        let mut elapsed = 0.;
        for (control, arrow, multiplier) in [
            (KeyCode::ControlLeft, KeyCode::ArrowLeft, 0.5),
            (KeyCode::ControlRight, KeyCode::ArrowLeft, 0.25),
            (KeyCode::ControlLeft, KeyCode::ArrowLeft, 0.25),
            (KeyCode::ControlRight, KeyCode::ArrowRight, 0.5),
            (KeyCode::ControlLeft, KeyCode::ArrowRight, 1.),
            (KeyCode::ControlLeft, KeyCode::ArrowRight, 2.),
            (KeyCode::ControlLeft, KeyCode::ArrowRight, 4.),
            (KeyCode::ControlLeft, KeyCode::ArrowRight, 8.),
            (KeyCode::ControlLeft, KeyCode::ArrowRight, 8.),
        ] {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.reset_all();
            keys.press(control);
            keys.press(arrow);
            app.update();
            elapsed += delta.as_secs_f64() * multiplier;
            let ui = app.world().resource::<Interface>();
            assert_eq!(ui.speed_multiplier(), multiplier);
            assert_eq!(ui.map_center.x, center.x);
            assert!((app.world().resource::<Battle>().time - elapsed).abs() < 1e-9);
        }
    }

    fn press_up(app: &mut App, modifiers: &[KeyCode]) {
        let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keyboard.reset_all();
        for &modifier in modifiers {
            keyboard.press(modifier);
        }
        keyboard.press(KeyCode::ArrowUp);
        app.update();
    }

    #[test]
    fn outpost_cheat_shortcuts_grant_resources_and_shift_maxes_research_and_armory() {
        use crate::combat::MAX_GUN_LEVEL;

        let mut app = camera_app();
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_millis(40));
        let battle_values = |app: &App| {
            let battle = app.world().resource::<Battle>();
            (
                [
                    battle.ammo,
                    battle.fuel,
                    battle.scrap,
                    battle.research_points,
                    battle.population,
                ],
                battle.night,
            )
        };
        for modifiers in [&[][..], &[KeyCode::ShiftRight][..]] {
            press_up(&mut app, modifiers);
            assert_eq!(battle_values(&app), ([330, 80, 103, 0, 16], 1));
        }
        let center = app.world().resource::<Interface>().map_center;

        press_up(&mut app, &[KeyCode::ControlLeft]);
        assert_eq!(
            battle_values(&app),
            ([10_330, 10_080, 10_103, 10_000, 26], 2)
        );
        assert_eq!(app.world().resource::<Interface>().map_center, center);
        let battle = app.world().resource::<Battle>();
        assert!(
            Research::ALL
                .into_iter()
                .filter(|&project| project != Research::MachineGunBlueprints)
                .all(|project| !battle.researched(project))
        );
        for gun in Gun::ALL {
            assert_eq!(battle.gun_level(gun), 1, "{gun:?}");
        }

        press_up(&mut app, &[KeyCode::ControlLeft, KeyCode::ShiftRight]);
        assert_eq!(
            battle_values(&app),
            ([20_330, 20_080, 20_103, 20_000, 28], 3)
        );
        let battle = app.world().resource::<Battle>();
        for project in Research::ALL {
            assert_eq!(
                battle.researched(project),
                project.available_in_workshop() || project == Research::MachineGunBlueprints
            );
        }
        for gun in Gun::ALL {
            assert!(battle.gun_unlocked(gun), "{gun:?}");
            assert_eq!(battle.gun_level(gun), MAX_GUN_LEVEL, "{gun:?}");
        }

        app.world_mut().resource_mut::<Battle>().start_night();
        let guards = app.world().resource::<Battle>().guards.len();
        press_up(&mut app, &[KeyCode::ControlRight, KeyCode::ShiftLeft]);
        assert_eq!(
            battle_values(&app),
            ([30_330, 30_080, 30_103, 30_000, 30], 3)
        );
        assert_eq!(app.world().resource::<Interface>().map_center, center);
        let battle = app.world().resource::<Battle>();
        assert_eq!(battle.guards.len(), guards + 2);

        let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keyboard.clear();
        keyboard.press(KeyCode::ArrowUp);
        app.update();
        assert_eq!(
            battle_values(&app),
            ([30_330, 30_080, 30_103, 30_000, 30], 3)
        );

        let mut battle = app.world_mut().resource_mut::<Battle>();
        battle.time = battle.duration;
        battle.tick(1. / 60.);
        assert_eq!((battle.phase, battle.night), (Phase::Day, 5));
    }

    #[test]
    fn hive_cheat_shortcuts_grant_resources_workers_and_brood() {
        use crate::hive::{Evolution, WorkerRole};

        let mut app = camera_app();
        app.insert_resource(Battle::siege(Side::Hive));

        press_up(&mut app, &[KeyCode::ControlLeft]);
        let battle = app.world().resource::<Battle>();
        let hive = battle.hive.as_ref().unwrap();
        assert_eq!(hive.resources, [10_060, 10_025, 10_008]);
        assert_eq!(
            (hive.population(), hive.assigned(WorkerRole::Queen)),
            (11, 4)
        );
        assert_eq!(battle.night, 1);
        assert_eq!(hive.army_size(), 5);
        assert!(
            Evolution::ALL
                .into_iter()
                .all(|project| !hive.researched(project))
        );

        press_up(&mut app, &[KeyCode::ControlRight, KeyCode::ShiftLeft]);
        let battle = app.world().resource::<Battle>();
        let hive = battle.hive.as_ref().unwrap();
        assert_eq!(hive.resources, [20_060, 20_025, 20_008]);
        assert_eq!(
            (hive.population(), hive.assigned(WorkerRole::Queen)),
            (14, 7)
        );
        assert_eq!(battle.night, 2);
        assert!(
            Evolution::ALL
                .into_iter()
                .all(|project| hive.researched(project))
        );
        for kind in Kind::HIVE {
            assert_eq!(
                hive.army_kind(kind),
                10 + usize::from(kind == Kind::WoodAnt) * 5,
                "{kind:?}"
            );
            assert_eq!(hive.refundable_brood(kind), 0, "{kind:?}");
        }
        assert_eq!(hive.breeding_used(), 0);
        assert_eq!((battle.scrap, battle.research_points), (103, 0));

        app.world_mut().resource_mut::<Battle>().start_night();
        press_up(&mut app, &[KeyCode::ControlLeft]);
        press_up(&mut app, &[KeyCode::ControlLeft, KeyCode::ShiftRight]);
        let mut battle = app.world_mut().resource_mut::<Battle>();
        assert_eq!(battle.night, 2);
        let hive = battle.hive.as_mut().unwrap();
        assert_eq!(hive.resources, [40_060, 40_025, 40_008]);
        assert_eq!(
            (hive.population(), hive.assigned(WorkerRole::Queen)),
            (20, 13)
        );
        for kind in Kind::HIVE {
            assert_eq!(
                hive.army_kind(kind),
                20 + usize::from(kind == Kind::WoodAnt) * 5,
                "{kind:?}"
            );
        }
        assert_eq!(hive.wave.len(), Kind::HIVE.len() * 10 + 5);
        hive.spawned = hive.wave.len();
        battle.time = battle.duration;
        battle.tick(1. / 60.);
        assert!(battle.phase == Phase::Day);
        assert_eq!(battle.night, 4);

        battle.start_night();
        let hive = battle.hive.as_ref().unwrap();
        assert_eq!(hive.wave.len(), Kind::HIVE.len() * 20 + 5);
    }
}

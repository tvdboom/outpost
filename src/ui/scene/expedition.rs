use bevy::{math::bounding::Aabb2d, prelude::*};

use super::{Painter, north_angle, terrain::south_road_x};
use crate::{
    combat::{
        Battle, FIELD, FORT_SCALE, LAND_HALF, MOAT_BRIDGE_CENTER, MOAT_BRIDGE_SIZE, Material,
        WALL_TILE_WIDTH,
    },
    outposts::{
        expeditions::ExpeditionMovement,
        fort::{DOOR_TRAVEL_TIME, GATE_POS, JEEP_POS, JEEP_SIZE, garage_doorway},
    },
    ui::assets::Art,
    utils::math::smoothstep,
};

const GATE_GROUP: u8 = 66;
const EXPEDITION_GROUP: u8 = 67;
const GATE_SLIDE_FRACTION: f32 = 0.92;
const JEEP_START_TIME: f32 = 0.48;
const JEEP_ROAD_TIME: f32 = 1.47;
const JEEP_EXIT_SPEED: f32 = 600.;
const JEEP_FIELD_END: f32 = -FIELD - JEEP_SIZE.y;
const JEEP_DUST_SAMPLES: u64 = 7;
const JEEP_DUST_INTERVAL: f32 = 0.075;
const JEEP_CREW_COUNT: u64 = 2;
const JEEP_CREW_STAGGER: f32 = 0.25;
const GARAGE_CLEAR_TIME: f32 = 0.45;
const SCOUT_SIZE: Vec2 = Vec2::new(19., 22.);
const SCOUT_LANE_OFFSET: f32 = 11.;

pub(crate) struct ExpeditionAnimation {
    pub(crate) movement: ExpeditionMovement,
    pub(crate) elapsed: f32,
}

impl ExpeditionAnimation {
    pub(crate) const JEEP_DRIVE_DURATION: f32 = 5.2;
    const JEEP_BOARDING_DURATION: f32 = 2.15;
    const SCOUT_RETURN_PATH_TIME: f32 = 6.0;

    pub(crate) fn new(movement: ExpeditionMovement) -> Self {
        Self {
            movement,
            elapsed: 0.,
        }
    }

    fn boarding_duration(&self) -> f32 {
        if self.movement.uses_jeep() {
            Self::JEEP_BOARDING_DURATION
        } else {
            0.
        }
    }

    pub(crate) fn scout_age(&self, scout: u32) -> f32 {
        let stagger = scout_delay(scout);
        if self.movement.returning() {
            self.path_time(self.elapsed) + stagger
        } else {
            self.path_time(self.elapsed) - stagger
        }
    }

    pub(crate) fn scout_y(age: f32) -> f32 {
        let road_start = -161. * FORT_SCALE;
        if age < GARAGE_CLEAR_TIME {
            return garage_walk_start()
                .y
                .lerp(road_start, age / GARAGE_CLEAR_TIME);
        }
        road_start - (age - GARAGE_CLEAR_TIME) * (364. / 2.9) * FORT_SCALE
    }

    pub(crate) fn travel_start(&self) -> f32 {
        if self.movement.returning() {
            0.
        } else {
            DOOR_TRAVEL_TIME + self.boarding_duration()
        }
    }

    pub(crate) fn path_time(&self, elapsed: f32) -> f32 {
        match self.movement {
            ExpeditionMovement::Departure { .. } => elapsed - self.travel_start(),
            ExpeditionMovement::Return(result) if result.jeep => {
                Self::JEEP_DRIVE_DURATION - elapsed
            }
            ExpeditionMovement::Return(_) => Self::SCOUT_RETURN_PATH_TIME - elapsed,
        }
    }

    pub(crate) fn jeep_crew_time(&self) -> f32 {
        self.path_time(self.elapsed) + self.boarding_duration()
    }

    pub(crate) fn garage_door_times(&self) -> Option<(f32, f32)> {
        let last = self.movement.soldiers().checked_sub(1)?;
        let jeep = self.movement.uses_jeep();
        let stagger = if jeep {
            u64::from(last).min(JEEP_CREW_COUNT - 1) as f32 * JEEP_CREW_STAGGER
        } else {
            scout_delay(last)
        };
        let (first_at_door, last_clear) = match (self.movement.returning(), jeep) {
            (false, _) => (
                DOOR_TRAVEL_TIME,
                DOOR_TRAVEL_TIME + stagger + GARAGE_CLEAR_TIME,
            ),
            (true, true) => {
                let home = Self::JEEP_DRIVE_DURATION + self.boarding_duration();
                (home - stagger - GARAGE_CLEAR_TIME, home)
            }
            (true, false) => (
                Self::SCOUT_RETURN_PATH_TIME - GARAGE_CLEAR_TIME,
                Self::SCOUT_RETURN_PATH_TIME + stagger,
            ),
        };
        Some((first_at_door - DOOR_TRAVEL_TIME, last_clear))
    }

    pub(crate) fn garage_opening(&self) -> f32 {
        self.garage_door_times().map_or(0., |(open, close)| {
            let opening = (self.elapsed - open) / DOOR_TRAVEL_TIME;
            let closing = (close + DOOR_TRAVEL_TIME - self.elapsed) / DOOR_TRAVEL_TIME;
            smoothstep(opening.min(closing))
        })
    }

    pub(crate) fn gate_open(&self, close_at: f32) -> f32 {
        let time = self.path_time(self.elapsed);
        let progress = (time / 0.63)
            .min(1. - (time - close_at) / 0.63)
            .clamp(0., 1.);
        progress * progress * (3. - 2. * progress)
    }
}

struct JeepCrewPose {
    position: Vec2,
    facing: Vec2,
    age: f32,
    boarding: f32,
}

pub(super) fn gate(
    p: &mut Painter,
    art: &Art,
    material: Material,
    center: Vec2,
    texture: (&Handle<Image>, Vec2),
    opening: f32,
    tint: Color,
) {
    let post = match material {
        Material::Wood => &art.post,
        Material::Stone => &art.stone_post,
        Material::Metal => &art.metal_post,
    };
    let (image, texture_size) = texture;
    let leaf = WALL_TILE_WIDTH * 0.5;
    for (index, side) in [-1., 1.].into_iter().enumerate() {
        let id = (index as u64) * 3;
        let left = index as f32 * texture_size.x * 0.5;
        p.sprite(
            GATE_GROUP,
            id,
            Sprite {
                image: image.clone(),
                rect: Some(Rect::from_corners(
                    Vec2::new(left, 0.),
                    Vec2::new(left + texture_size.x * 0.5, texture_size.y),
                )),
                custom_size: Some(Vec2::new(leaf + 0.2, super::wall::DEPTH)),
                color: tint,
                ..default()
            },
            center + Vec2::new(side * leaf * (0.5 + opening * GATE_SLIDE_FRACTION), 0.),
            3.92,
            0.,
        );
        let pillar = center + Vec2::X * side * (leaf + 0.5);
        p.image(
            GATE_GROUP,
            id + 1,
            post,
            Vec2::new(20., 37.),
            pillar,
            4.35,
            0.,
            tint,
        );
        p.image(
            GATE_GROUP,
            id + 2,
            &art.glow,
            Vec2::splat(22.),
            pillar + Vec2::new(0., -7.),
            4.36,
            0.,
            Color::srgba(1., 0.6, 0.25, 0.28 + opening * 0.38),
        );
    }
}

pub(super) fn approach(p: &mut Painter, art: &Art, battle: &Battle, tint: Color) {
    p.image(
        GATE_GROUP,
        6,
        &art.dirt,
        Vec2::new(66., 282. * FORT_SCALE),
        GATE_POS - Vec2::Y * (90. * FORT_SCALE),
        -17.5,
        0.,
        tint.with_alpha(0.52),
    );
    if battle.moat {
        p.image(
            GATE_GROUP,
            7,
            &art.shadow,
            MOAT_BRIDGE_SIZE + Vec2::new(18., 21.),
            MOAT_BRIDGE_CENTER + Vec2::new(4., -3.),
            -16.6,
            0.,
            Color::srgba(0.04, 0.035, 0.025, 0.78),
        );
        p.image(
            GATE_GROUP,
            8,
            &art.moat_bridge,
            MOAT_BRIDGE_SIZE,
            MOAT_BRIDGE_CENTER,
            -15.9,
            0.,
            tint,
        );
    }
}

pub(crate) fn finished(animation: &ExpeditionAnimation) -> bool {
    if animation.movement.returning() {
        return animation
            .garage_door_times()
            .is_none_or(|(_, close)| animation.elapsed >= close + DOOR_TRAVEL_TIME);
    }
    if animation.movement.uses_jeep() {
        let time = animation.path_time(animation.elapsed);
        let oldest_dust = (JEEP_DUST_SAMPLES - 1) as f32 * JEEP_DUST_INTERVAL;
        // The trail can still be on screen after the Jeep has crossed the edge.
        return jeep_position(time - oldest_dust, false).y + JEEP_SIZE.y < -LAND_HALF;
    }

    let age = animation.scout_age(animation.movement.soldiers().saturating_sub(1));
    // Account for the walking sprite, its bob, and its tilt.
    let sprite_margin = SCOUT_SIZE.y * 0.75;
    ExpeditionAnimation::scout_y(age) + sprite_margin < -LAND_HALF
}

fn travel_opacity(y: f32, fog_edge: Option<f32>, returning: bool) -> f32 {
    let (Some(fog_edge), true) = (fog_edge, returning) else {
        return 1.;
    };
    let t = ((y - fog_edge.max(JEEP_FIELD_END + 60.)) / 140.).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

pub(super) fn draw(
    p: &mut Painter,
    art: &Art,
    animation: &ExpeditionAnimation,
    tint: Color,
    fog_edge: Option<f32>,
) {
    let returning = animation.movement.returning();
    let opacity_at = |y| travel_opacity(y, fog_edge, returning);
    if animation.movement.uses_jeep() {
        let (pos, angle) = jeep_pose(animation);
        let opacity = opacity_at(pos.y);
        for trail in 0..JEEP_DUST_SAMPLES {
            let age = trail as f32 * JEEP_DUST_INTERVAL;
            let past = animation.elapsed - age;
            let trail_time = animation.path_time(past);
            if past < 0. || trail_time < JEEP_START_TIME {
                continue;
            }
            let dust = jeep_position(trail_time, returning);
            p.image(
                EXPEDITION_GROUP,
                trail,
                &art.dirt,
                Vec2::new(27. + age * 38., 21. + age * 25.),
                dust,
                3.2,
                angle,
                Color::srgba(
                    0.78,
                    0.67,
                    0.48,
                    (0.43 - age * 0.71) * opacity_at(dust.y) * opacity,
                ),
            );
        }
        p.image(
            EXPEDITION_GROUP,
            7,
            &art.shadow,
            JEEP_SIZE * 1.15,
            pos + Vec2::new(3., -6.),
            3.3,
            angle,
            Color::srgba(0.08, 0.06, 0.04, 0.85 * opacity),
        );
        p.image(
            EXPEDITION_GROUP,
            8,
            &art.jeep.idle,
            JEEP_SIZE,
            pos,
            3.5,
            angle,
            tint.with_alpha(opacity),
        );
        let forward = Vec2::from_angle(angle).rotate(Vec2::Y);
        for (index, offset) in [-9., 9.].into_iter().enumerate() {
            p.image(
                EXPEDITION_GROUP,
                9 + index as u64,
                &art.glow,
                Vec2::new(25., 49.),
                pos + forward * 39. + forward.perp() * offset,
                3.4,
                angle,
                Color::srgba(1., 0.85, 0.54, 0.29 * opacity),
            );
        }
        draw_jeep_crew(p, art, animation, pos, angle, tint.with_alpha(opacity));
    } else {
        let direction = if returning { -1. } else { 1. };
        for scout in 0..animation.movement.soldiers() {
            let offset = if scout % 2 == 0 {
                -SCOUT_LANE_OFFSET
            } else {
                SCOUT_LANE_OFFSET
            };
            let age = animation.scout_age(scout);
            if age < 0. {
                continue;
            }
            let step = (age * 20.).sin();
            let y = ExpeditionAnimation::scout_y(age);
            let pos = Vec2::new(scout_x(y) + offset, y);
            let facing = Vec2::new(scout_x(y - 1.) - scout_x(y + 1.), -2.);
            draw_walker(
                p,
                art,
                u64::from(scout),
                pos,
                3.5,
                north_angle(facing * direction),
                step,
                1.,
                tint.with_alpha((age * 5.).min(1.) * opacity_at(y)),
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_walker(
    p: &mut Painter,
    art: &Art,
    id: u64,
    pos: Vec2,
    depth: f32,
    angle: f32,
    step: f32,
    scale: f32,
    color: Color,
) {
    let axis = Vec2::from_angle(angle);
    let hips = pos + axis.rotate(Vec2::new(0.55 * step, -1.65)) * scale;
    // The scout carries a pack. Use the extended boot on both sides, pivoting
    // under the hem so the pack keeps its shape through a stride.
    for (foot, side) in [-1., 1.].into_iter().enumerate() {
        let reach = 7. + side * step * 2.5;
        p.sprite(
            EXPEDITION_GROUP,
            20 + id * 2 + foot as u64,
            Sprite {
                image: art.expedition_scout.clone(),
                rect: Some(Rect::new(29., 90., 51., 148.)),
                custom_size: Some(Vec2::new(5.1, reach) * scale),
                flip_x: side < 0.,
                color,
                ..default()
            },
            hips + axis.rotate(Vec2::new(side * 2.25, -reach * 0.5)) * scale,
            depth - 0.01,
            angle + side * 0.065,
        );
    }
    p.sprite(
        EXPEDITION_GROUP,
        id,
        Sprite {
            image: art.expedition_scout.clone(),
            rect: Some(Rect::new(0., 0., 66., 93.)),
            custom_size: Some(Vec2::new(SCOUT_SIZE.x, 14.) * scale),
            color,
            ..default()
        },
        hips + axis.perp() * ((5.9 + step * step * 0.52) * scale),
        depth,
        angle + step * 0.07,
    );
}

fn draw_jeep_crew(
    p: &mut Painter,
    art: &Art,
    animation: &ExpeditionAnimation,
    jeep: Vec2,
    angle: f32,
    tint: Color,
) {
    let elapsed = animation.jeep_crew_time();
    let direction = if animation.movement.returning() {
        -1.
    } else {
        1.
    };
    for index in 0..JEEP_CREW_COUNT.min(u64::from(animation.movement.soldiers())) {
        let Some(pose) = jeep_crew_pose(index, elapsed) else {
            continue;
        };
        if pose.boarding < 1. {
            let step = (pose.age * 20.).sin() * (1. - pose.boarding);
            draw_walker(
                p,
                art,
                11 + index,
                pose.position,
                3.6,
                north_angle(pose.facing * direction),
                step,
                1. - 0.32 * pose.boarding,
                tint.with_alpha(tint.alpha() * (pose.age * 6.).min(1.) * (1. - pose.boarding)),
            );
        }
        if pose.boarding > 0. {
            // The sides of the Jeep hide the seated soldiers below the shoulders.
            p.sprite(
                EXPEDITION_GROUP,
                13 + index,
                Sprite {
                    image: art.expedition_scout.clone(),
                    rect: Some(Rect::new(0., 0., 66., 61.)),
                    custom_size: Some(Vec2::new(8.5, 8.)),
                    color: tint.with_alpha(tint.alpha() * pose.boarding),
                    ..default()
                },
                jeep + Vec2::from_angle(angle).rotate(jeep_seat_offset(index)),
                3.61,
                angle,
            );
        }
    }
}

fn jeep_seat_offset(index: u64) -> Vec2 {
    Vec2::new((2. * index as f32 - 1.) * 5.2, -0.5)
}

fn jeep_crew_pose(index: u64, elapsed: f32) -> Option<JeepCrewPose> {
    const WALK_SPEED: f32 = 148.;
    const CLIMB_TIME: f32 = 0.28;

    let age = elapsed - index as f32 * JEEP_CREW_STAGGER;
    if age < 0. {
        return None;
    }

    let side = if index == 0 { 1. } else { -1. };
    let start = garage_walk_start() + Vec2::X * (5. * side);
    let seat = JEEP_POS - jeep_seat_offset(index);
    let door = Vec2::new(JEEP_POS.x + 21. * side, seat.y);
    // The first soldier walks around the hood to reach the far seat.
    let path = if index == 0 {
        let front = JEEP_POS.y - 46.;
        [
            start,
            Vec2::new(start.x, front),
            Vec2::new(JEEP_POS.x + 27., front),
            door,
        ]
    } else {
        [
            start,
            Vec2::new(start.x, JEEP_POS.y - 26.),
            JEEP_POS + Vec2::new(-27., -23.),
            door,
        ]
    };

    let mut distance = age * WALK_SPEED;
    for segment in path.windows(2) {
        let offset = segment[1] - segment[0];
        let length = offset.length();
        if distance < length {
            let facing = offset / length;
            return Some(JeepCrewPose {
                position: segment[0] + facing * distance,
                facing,
                age,
                boarding: 0.,
            });
        }
        distance -= length;
    }

    let boarding = (distance / (WALK_SPEED * CLIMB_TIME)).min(1.);
    Some(JeepCrewPose {
        position: door.lerp(seat, boarding),
        facing: Vec2::X * -side,
        age,
        boarding,
    })
}

pub(crate) fn jeep_bounds(animation: &ExpeditionAnimation) -> Option<Aabb2d> {
    if !animation.movement.uses_jeep() {
        return None;
    }
    let (position, angle) = jeep_pose(animation);
    let (sin, cos) = angle.sin_cos();
    let width = Vec2::new(cos.abs(), sin.abs()) * JEEP_SIZE.x;
    let length = Vec2::new(sin.abs(), cos.abs()) * JEEP_SIZE.y;
    Some(Aabb2d::new(position, (width + length) * 0.5))
}

fn jeep_pose(animation: &ExpeditionAnimation) -> (Vec2, f32) {
    let time = animation.path_time(animation.elapsed);
    let returning = animation.movement.returning();
    let position_at = |time| jeep_position(time, returning);
    let motion = position_at(time + 0.025) - position_at(time - 0.025);
    let mut angle = north_angle(motion.try_normalize().unwrap_or(Vec2::NEG_Y));
    if returning {
        let turn = (time / JEEP_START_TIME).clamp(0., 1.);
        angle += std::f32::consts::PI * turn * turn * (3. - 2. * turn);
    }
    (position_at(time), angle)
}

fn jeep_position(time: f32, returning: bool) -> Vec2 {
    let turn = ((time - JEEP_START_TIME) / (JEEP_ROAD_TIME - JEEP_START_TIME)).clamp(0., 1.);
    let ease = turn * turn * (3. - 2. * turn);
    let road = ((time - JEEP_ROAD_TIME)
        / (ExpeditionAnimation::JEEP_DRIVE_DURATION - JEEP_ROAD_TIME))
        .clamp(0., 1.);
    let approach = GATE_POS + Vec2::Y * (19. * FORT_SCALE);
    let distance = road * (0.34 + 0.66 * road.powi(2));
    let x = JEEP_POS.x.lerp(approach.x, ease);
    let mut y = JEEP_POS
        .y
        .lerp(approach.y, turn)
        .lerp(JEEP_FIELD_END, distance);
    if !returning {
        y -= (time - ExpeditionAnimation::JEEP_DRIVE_DURATION).max(0.) * JEEP_EXIT_SPEED;
    }
    Vec2::new(x + (south_road_x(y) - GATE_POS.x), y)
}

fn garage_walk_start() -> Vec2 {
    let doorway = garage_doorway();
    doorway.center() - Vec2::Y * doorway.height() * 0.25
}

fn scout_delay(index: u32) -> f32 {
    (index / 2) as f32 * 0.19 + (index % 2) as f32 * 0.08
}

fn scout_x(y: f32) -> f32 {
    let road_start = -161. * FORT_SCALE;
    let from_garage = smoothstep((road_start - y) / 47.);
    garage_walk_start().x.lerp(south_road_x(y), from_garage)
}

#[test]
fn the_jeep_and_scouts_follow_the_same_road_beyond_the_bridge() {
    for time in [4.8, ExpeditionAnimation::JEEP_DRIVE_DURATION] {
        for returning in [false, true] {
            let jeep = jeep_position(time, returning);
            assert!(jeep.y < -800.);
            assert!((jeep.x - scout_x(jeep.y)).abs() < 0.01);
        }
    }
    let bend = jeep_position(ExpeditionAnimation::JEEP_DRIVE_DURATION + 0.5, false);
    assert!(bend.x < -200.);
    assert!((bend.x - scout_x(bend.y)).abs() < 0.01);
}

#[test]
fn the_last_scout_walks_past_the_southern_map_edge() {
    use crate::outposts::expeditions::Route;

    for route in Route::ALL {
        let mut animation =
            ExpeditionAnimation::new(ExpeditionMovement::Departure { route, jeep: false });
        let last = route.spec().crew - 1;
        let scout_y = |animation: &ExpeditionAnimation| {
            ExpeditionAnimation::scout_y(animation.scout_age(last))
        };
        animation.elapsed = 12.;
        assert!(scout_y(&animation) < -FIELD);
        assert!(!finished(&animation));

        while !finished(&animation) && animation.elapsed < 30. {
            animation.elapsed += 0.05;
        }
        assert!(finished(&animation));
        assert!(scout_y(&animation) + SCOUT_SIZE.y * 0.5 < -LAND_HALF);
    }
}

#[test]
fn departing_jeep_stays_visible_until_it_drives_off_the_map() {
    use crate::outposts::expeditions::Route;

    let mut animation = ExpeditionAnimation::new(ExpeditionMovement::Departure {
        route: Route::Scout,
        jeep: true,
    });
    animation.elapsed = animation.travel_start() + ExpeditionAnimation::JEEP_DRIVE_DURATION;
    let on_road = jeep_pose(&animation).0;
    assert_eq!(on_road.y, JEEP_FIELD_END);
    assert_eq!(travel_opacity(on_road.y, Some(-900.), false), 1.);
    assert!(!finished(&animation));

    while jeep_pose(&animation).0.y > -LAND_HALF && animation.elapsed < 15. {
        animation.elapsed += 0.01;
    }
    assert!(jeep_pose(&animation).0.y <= -LAND_HALF);
    assert!(!finished(&animation));
    while !finished(&animation) && animation.elapsed < 15. {
        animation.elapsed += 0.01;
    }
    assert!(finished(&animation));
    let oldest_dust = animation.elapsed - (JEEP_DUST_SAMPLES - 1) as f32 * JEEP_DUST_INTERVAL;
    let dust = jeep_position(animation.path_time(oldest_dust), false);
    assert!(dust.y + JEEP_SIZE.y * 0.5 < -LAND_HALF);
}

#[cfg(test)]
#[test]
fn both_soldiers_board_before_the_jeep_moves() {
    use crate::outposts::expeditions::Route;
    use crate::outposts::fort::Site;

    let mut animation = ExpeditionAnimation::new(ExpeditionMovement::Departure {
        route: Route::Scout,
        jeep: true,
    });
    let after_exiting = 0.4;
    let (garage, size) = Site::Garage.layout();
    assert_ne!(jeep_seat_offset(0), jeep_seat_offset(1));
    for index in 0..JEEP_CREW_COUNT {
        let soldier = jeep_crew_pose(index, after_exiting).unwrap();
        assert!(soldier.position.y < garage.y - size.y * 0.5);
        assert_eq!(soldier.boarding, 0.);
        let seated = jeep_crew_pose(index, animation.boarding_duration()).unwrap();
        assert_eq!(seated.boarding, 1.);
        assert_eq!(seated.position, JEEP_POS - jeep_seat_offset(index));
    }
    animation.elapsed = animation.travel_start();
    assert_eq!(jeep_pose(&animation).0, JEEP_POS);
    assert_eq!(
        animation.gate_open(crate::outposts::fort::FORT_GATE_CLOSE),
        0.
    );
    animation.elapsed += JEEP_ROAD_TIME;
    assert_ne!(jeep_pose(&animation).0, JEEP_POS);
}

#[cfg(test)]
#[test]
fn jeep_fits_through_both_gates_on_departure_and_return() {
    use crate::{
        combat::FENCE,
        outposts::{
            expeditions::{ExpeditionReturn, Route},
            fort::{FENCE_GATE_CLOSE, FENCE_GATE_HALF_GAP, FORT_GATE_CLOSE},
        },
    };

    for movement in [
        ExpeditionMovement::Departure {
            route: Route::Scout,
            jeep: true,
        },
        ExpeditionMovement::Return(ExpeditionReturn {
            route: Route::Scout,
            jeep: true,
            crew: 2,
            lost: 0,
            ammo_spent: Route::Scout.spec().ammo,
            fuel_spent: Some(Route::Scout.spec().fuel),
            recruits: 0,
            resources: [0; 3],
            technology: None,
        }),
    ] {
        let mut animation = ExpeditionAnimation::new(movement);
        let duration = ExpeditionAnimation::JEEP_DRIVE_DURATION + animation.travel_start();
        let start = jeep_position(animation.path_time(0.), movement.returning());
        let end = jeep_position(animation.path_time(duration), movement.returning());
        let (parked, away) = if movement.returning() {
            (end, start)
        } else {
            (start, end)
        };
        assert_eq!(parked, JEEP_POS);
        assert!(away.y + JEEP_SIZE.y / 2. < -FIELD);
        for (gate_y, close_at, half_gap) in [
            (
                GATE_POS.y,
                FORT_GATE_CLOSE,
                WALL_TILE_WIDTH * 0.5 * GATE_SLIDE_FRACTION,
            ),
            (-FENCE, FENCE_GATE_CLOSE, FENCE_GATE_HALF_GAP),
        ] {
            animation.elapsed = 0.;
            assert_eq!(animation.gate_open(close_at), 0.);
            let mut crossed = false;
            for frame in 0..(duration * 60.).ceil() as u32 {
                animation.elapsed = frame as f32 / 60.;
                let jeep = jeep_pose(&animation).0;
                if (jeep.y - gate_y).abs() <= JEEP_SIZE.y / 2. {
                    crossed = true;
                    let gap = half_gap * animation.gate_open(close_at);
                    assert!((jeep.x - GATE_POS.x).abs() + JEEP_SIZE.x * 0.5 <= gap);
                }
            }
            assert!(crossed);
            animation.elapsed = duration;
            assert_eq!(animation.gate_open(close_at), 0.);
        }
    }
}

#[test]
fn surviving_scouts_walk_north_through_both_gates_before_the_return_ends() {
    use crate::{
        combat::FENCE,
        outposts::{
            expeditions::{ExpeditionReturn, Route},
            fort::{FENCE_GATE_CLOSE, FENCE_GATE_HALF_GAP, FORT_GATE_CLOSE},
        },
    };

    let mut animation = ExpeditionAnimation::new(ExpeditionMovement::Return(ExpeditionReturn {
        route: Route::Recon,
        jeep: false,
        crew: 6,
        lost: 1,
        ammo_spent: Route::Recon.spec().ammo,
        fuel_spent: Some(Route::Recon.spec().fuel),
        recruits: 0,
        resources: [0; 3],
        technology: None,
    }));
    let survivors = animation.movement.soldiers();
    assert_eq!(survivors, 5);
    for scout in 0..survivors {
        animation.elapsed = 0.;
        let mut crossed = [false; 2];
        let mut previous_y = ExpeditionAnimation::scout_y(animation.scout_age(scout));
        while !finished(&animation) {
            animation.elapsed += 1. / 60.;
            let y = ExpeditionAnimation::scout_y(animation.scout_age(scout));
            assert!(y >= previous_y);
            previous_y = y;
            for (index, (gate_y, close_at, half_gap)) in [
                (
                    GATE_POS.y,
                    FORT_GATE_CLOSE,
                    WALL_TILE_WIDTH * 0.5 * GATE_SLIDE_FRACTION,
                ),
                (-FENCE, FENCE_GATE_CLOSE, FENCE_GATE_HALF_GAP),
            ]
            .into_iter()
            .enumerate()
            {
                if (y - gate_y).abs() <= 10. {
                    crossed[index] = true;
                    assert!(half_gap * animation.gate_open(close_at) >= 16.);
                }
            }
        }
        assert_eq!(crossed, [true; 2]);
        assert!(previous_y > GATE_POS.y);
    }
}

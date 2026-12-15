use bevy::prelude::*;

use crate::{
    combat::{Battle, Guard, GuardWeapon, Kick},
    outposts::fort::{ARMORY_DOORS, ARMORY_TEXTURE_SIZE, Site, armory_door_point, garage_doorway},
    ui::assets::Art,
    utils::math::smoothstep,
};

use super::{Painter, brood_abilities::web, lighting, north_angle, rect};

const ARMORY_INTERIOR_DEPTH: f32 = 1.05;
const ARMORY_EXIT_DEPTH: f32 = 1.10;
const DOOR_DEPTH: f32 = 1.12;
const GROUND_SCALE: f32 = 52.;
const GUARD_FRAME_SIDE: u32 = 128;
// Foreshorten the sprite along its facing so the shoulders read from overhead.
const RIFLE_MARINE_SIZE: Vec2 = Vec2::new(1.24 * GROUND_SCALE, 0.76 * GROUND_SCALE);

pub(super) fn draw_open_armory(p: &mut Painter, art: &Handle<Image>, tint: Color, opening: f32) {
    const ARMORY: u8 = 73;
    let position = |rect: Rect| armory_door_point(rect.center());
    let size = |rect: Rect| (armory_door_point(rect.max) - armory_door_point(rect.min)).abs();
    p.solid(
        ARMORY,
        0,
        Color::srgb(0.055, 0.046, 0.035).mix(&tint, 0.025),
        size(ARMORY_DOORS),
        position(ARMORY_DOORS),
        ARMORY_INTERIOR_DEPTH,
    );

    let Rect { min, max } = ARMORY_DOORS;
    let Vec2 {
        x: width,
        y: height,
    } = ARMORY_TEXTURE_SIZE;
    // The roof and jambs hide the parts of a departing soldier outside the opening.
    let mut draw_section = |id, source: Rect, depth| {
        p.sprite(
            ARMORY,
            id,
            Sprite {
                image: art.clone(),
                rect: Some(source),
                custom_size: Some(size(source)),
                color: tint,
                ..default()
            },
            position(source),
            depth,
            0.,
        );
    };
    for (id, section) in [
        Rect::new(0., 0., width, min.y),
        Rect::new(0., min.y, min.x, height),
        Rect::new(max.x, min.y, width, height),
    ]
    .into_iter()
    .enumerate()
    {
        draw_section(id as u64 + 1, section, DOOR_DEPTH);
    }
    draw_section(
        4,
        Rect::new(min.x, max.y, max.x, height),
        ARMORY_INTERIOR_DEPTH,
    );

    let doorway = Rect::from_corners(armory_door_point(min), armory_door_point(max));
    draw_door_leaves(p, (ARMORY, 5), art, tint, doorway, opening);
}

pub(super) fn draw_garage_doors(
    p: &mut Painter,
    art: &Art,
    highlighted: bool,
    tint: Color,
    opening: f32,
) {
    let armory = &art.buildings[Site::Armory as usize];
    let metal = if highlighted {
        &armory.lit
    } else {
        &armory.idle
    };
    draw_door_leaves(p, (76, 0), metal, tint, garage_doorway(), opening);
}

fn draw_door_leaves(
    p: &mut Painter,
    (group, id): (u8, u64),
    image: &Handle<Image>,
    tint: Color,
    doorway: Rect,
    opening: f32,
) {
    let middle = ARMORY_DOORS.center().x;
    let slide = opening * 0.93;
    let width = ARMORY_DOORS.width() * 0.5 * (1. - slide);
    let size = Vec2::new(doorway.width() * 0.5 * (1. - slide), doorway.height());
    for (index, side) in [-1., 1.].into_iter().enumerate() {
        let edge = middle + side * width;
        p.sprite(
            group,
            id + index as u64,
            Sprite {
                image: image.clone(),
                rect: Some(Rect::new(
                    middle.min(edge),
                    ARMORY_DOORS.min.y,
                    middle.max(edge),
                    ARMORY_DOORS.max.y,
                )),
                custom_size: Some(size),
                color: tint,
                ..default()
            },
            doorway.center() + Vec2::X * side * (doorway.width() - size.x) * 0.5,
            DOOR_DEPTH,
            0.,
        );
    }
}

pub(super) fn draw(p: &mut Painter, art: &Art, battle: &Battle) {
    let uniforms = lighting(battle.light, 0.88, 1.);
    let guards = battle.guard_poses(&mut p.cache.guard_traffic);
    for (id, guard) in guards.into_iter().enumerate() {
        draw_guard(p, art, battle, id, guard, uniforms);
    }
}

fn draw_guard(p: &mut Painter, art: &Art, battle: &Battle, id: usize, guard: Guard, color: Color) {
    let id = id as u64;
    if guard.inside_armory() {
        return;
    }
    let position = guard.pos;
    let tower = battle.guard_tower_height(guard);
    let web = guard.webbed_by().and_then(|source| {
        battle
            .enemies
            .iter()
            .find(|enemy| enemy.id == source)?
            .web_attack()
    });
    let layer = if guard.in_armory_doorway() {
        ARMORY_EXIT_DEPTH
    } else if let Some(height) = tower {
        5.4 + height * 0.7
    } else {
        5.2
    };
    let depth = layer - position.y * 0.0001;
    let scale = GROUND_SCALE + (43. - GROUND_SCALE) * tower.unwrap_or(0.);
    let mut angle = north_angle(guard.facing);
    // Match shoulder width and helmet-to-boot length across the atlases.
    let (image, proportions) = match (guard.marine, guard.weapon) {
        (false, GuardWeapon::Rifle) => (&art.guard, Vec2::new(0.82, 0.91)),
        (false, GuardWeapon::Bazooka) => (&art.bazooka_guard, Vec2::new(0.93, 0.97)),
        (true, GuardWeapon::Rifle) => (&art.rifle_marine, Vec2::ONE),
        (true, GuardWeapon::Bazooka) => (&art.bazooka_marine, Vec2::new(0.88, 0.97)),
    };
    let mut size = RIFLE_MARINE_SIZE * proportions * (scale / GROUND_SCALE);
    let sway = guard.walk_phase().map_or(0., |phase| {
        -(phase * std::f32::consts::TAU).sin() * scale * 0.025
    });
    let right = Vec2::new(guard.facing.y, -guard.facing.x);
    let mut body_pos = position + guard.facing * (scale * 0.075) + right * sway;
    let frame = if let Some(attack) = web {
        angle += web::struggle(attack, position);
        size *= web::victim_scale(attack) * Vec2::new(0.90, 0.91);
        body_pos = position + web::victim_lift(attack);
        1 + ((attack.time * 17.) as usize + id as usize) % 2
    } else {
        guard.frame()
    };
    p.image(
        41,
        id,
        &art.shadow,
        Vec2::new(28., 27.) * web.map_or(1., web::victim_scale),
        position - Vec2::new(1.5, 2.),
        depth - 0.15,
        angle,
        Color::srgba(0., 0., 0., 0.63),
    );
    if let Some(kick) = guard.kick.filter(|kick| kick.time < KICK_END) {
        draw_kick(p, id, image, size, color, position, depth, angle, kick.time);
    } else {
        p.sprite(
            42,
            id,
            Sprite {
                image: image.clone(),
                rect: Some(rect(GUARD_FRAME_SIDE, GUARD_FRAME_SIDE, 4, frame)),
                custom_size: Some(size),
                color,
                ..default()
            },
            body_pos,
            depth,
            angle,
        );
    }
    let health = guard.health_fraction();
    if health < 1. && web.is_none() {
        let bar = position + Vec2::Y * 26.;
        let width = 25.;
        p.solid(
            74,
            id,
            Color::srgba(0.07, 0.07, 0.065, 0.92),
            Vec2::new(width + 2., 4.),
            bar,
            12.,
        );
        p.solid(
            75,
            id,
            Color::srgb_u8(134, 196, 130),
            Vec2::new(width * health, 2.),
            bar + Vec2::X * (width * (health - 1.) * 0.5),
            12.1,
        );
    }
}

const KICK_END: f32 = 0.72;

#[allow(clippy::too_many_arguments)]
fn draw_kick(
    p: &mut Painter,
    id: u64,
    image: &Handle<Image>,
    size: Vec2,
    color: Color,
    position: Vec2,
    depth: f32,
    angle: f32,
    time: f32,
) {
    let ease = |start, end| smoothstep((time - start) / (end - start));
    let lift = ease(0., 0.19) - ease(0.45, KICK_END);
    let extend = ease(0.16, Kick::IMPACT) - ease(Kick::IMPACT + 0.06, 0.51);
    let axis = Vec2::from_angle(angle);
    let world = |local| position + axis.rotate(local);
    let pixel = size / GUARD_FRAME_SIDE as f32;
    let part = |source: Rect, dims| Sprite {
        image: image.clone(),
        rect: Some(source),
        custom_size: Some(dims),
        color,
        ..default()
    };

    // The four idle frames share a belt line and knees. Anchor the left boot
    // and turn the shoulders aside while the right knee comes up, then unfolds.
    let belt = GROUND_SCALE * 0.075 - 20. * pixel.y;
    let hips = Vec2::new(-1.6 * lift, belt - 1.4 * lift + 5.3 * extend);
    let stance = 7. * pixel.x;
    let knee = Vec2::new(stance, belt - 12. * pixel.y)
        .lerp(Vec2::new(7., 1.), lift)
        .lerp(Vec2::new(4., 8.5), extend);
    // Swing the boot around the knee so the shin stays visible in profile.
    let swing = 0.43 * lift + std::f32::consts::PI * extend;
    let shin = (15. * pixel.y + 0.6 * lift).lerp(8.3, extend);
    let boot = knee + Vec2::from_angle(swing).rotate(Vec2::NEG_Y) * shin;
    let mut leg = |group, source: Rect, from: Vec2, to: Vec2, z| {
        let bone = to - from;
        let dims = Vec2::new(source.width() * pixel.x, bone.length() + 1.5);
        p.sprite(
            group,
            id,
            part(source, dims),
            world((from + to) * 0.5),
            depth + z,
            angle + Vec2::NEG_Y.angle_to(bone),
        );
    };
    leg(
        90,
        Rect::new(48., 82., 64., 112.),
        hips - Vec2::X * stance,
        Vec2::new(-stance, belt - 27. * pixel.y),
        -0.003,
    );
    leg(
        91,
        Rect::new(64., 82., 80., 98.),
        hips + Vec2::new(stance - 0.6 * lift, 1.6 * lift),
        knee,
        -0.002,
    );
    leg(92, Rect::new(64., 94., 80., 112.), knee, boot, -0.001);

    let turn = 0.43 * lift + 0.58 * extend;
    let torso = Rect::new(0., 0., 128., 86.);
    let center = hips + Vec2::from_angle(turn).rotate(Vec2::Y * (41. * pixel.y));
    p.sprite(
        42,
        id,
        part(torso, torso.size() * pixel),
        world(center),
        depth,
        angle + turn,
    );
}

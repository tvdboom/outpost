use bevy::prelude::*;

use crate::{
    combat::{Battle, Guard, GuardWeapon, KnifeStrike, Phase},
    outposts::fort::{ARMORY_DOORS, ARMORY_TEXTURE_SIZE, Site, armory_door_point, garage_doorway},
    ui::assets::Art,
};

use super::{Painter, brood_abilities::web, lighting, north_angle, rect, smoothstep};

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
        let spider = battle.enemies.iter().find(|enemy| enemy.id == source)?;
        let attack = spider.web_attack()?;
        Some((attack, web::victim(spider, guard, attack)))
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
    let knife = battle.phase != Phase::Day && guard.knife_drawn(battle.ammo);
    let (image, proportions) = match (guard.marine, guard.weapon) {
        (false, _) if knife => (&art.knife_infantry, Vec2::new(0.82, 0.91)),
        (true, _) if knife => (&art.knife_infantry, Vec2::ONE),
        (false, GuardWeapon::Rifle) => (&art.guard, Vec2::new(0.82, 0.91)),
        (false, GuardWeapon::Bazooka) => (&art.bazooka_guard, Vec2::new(0.93, 0.97)),
        (true, GuardWeapon::Rifle) => (&art.rifle_marine, Vec2::ONE),
        (true, GuardWeapon::Bazooka) => (&art.bazooka_marine, Vec2::new(0.88, 0.97)),
    };
    let mut size = RIFLE_MARINE_SIZE * proportions * (scale / GROUND_SCALE);
    let right = Vec2::new(guard.facing.y, -guard.facing.x);
    let mut body_pos = position + guard.facing * (scale * 0.075);
    let mut shadow_pos = position;
    let mut shadow_scale = 1.;
    let frame = if let Some((attack, pose)) = &web {
        if pose.scale <= 0. {
            return;
        }
        angle += pose.rotation;
        size *= pose.scale * Vec2::new(0.90, 0.91);
        body_pos = pose.center;
        shadow_pos = pose.center - Vec2::Y * 9. * (attack.pull() * std::f32::consts::PI).sin();
        shadow_scale = pose.scale;
        1 + ((attack.time * 17.) as usize + id as usize) % 2
    } else {
        if let Some(phase) = guard.walk_phase() {
            let step = (phase * std::f32::consts::TAU).sin();
            body_pos -= right * (step * scale * 0.025);
            body_pos += Vec2::Y * (step * step * scale * 0.017);
            angle += 0.042 * step;
        } else if let Some(t) = guard.recoil_progress() {
            // A quick kick into the shoulder, then a slower return to aim.
            let kick = smoothstep(t / 0.19) * (1. - smoothstep((t - 0.19) / 0.81));
            let heavy = guard.weapon == GuardWeapon::Bazooka;
            body_pos -= guard.facing * (scale * kick * if heavy { 0.046 } else { 0.028 });
            angle += kick * if heavy { 0.075 } else { 0.038 };
        } else if knife && let Some(strike) = guard.melee {
            let t = strike.time / KnifeStrike::IMPACT;
            let load = smoothstep(t / 0.57);
            let thrust = smoothstep((t - 0.57) / 0.43);
            let settle = smoothstep((t - 1.) / 1.54);
            body_pos +=
                guard.facing * scale * (0.064 * (thrust - settle) - 0.021 * (load - thrust));
        }
        guard.frame()
    };
    p.image(
        41,
        id,
        &art.shadow,
        Vec2::new(28., 27.) * shadow_scale,
        shadow_pos - Vec2::new(1.5, 2.),
        depth - 0.15,
        angle,
        Color::srgba(0., 0., 0., 0.63),
    );
    let (columns, frame) = if knife {
        // Each uniform has three patrol poses followed by a 21-frame strike.
        let pose = guard.melee.map_or(frame, |strike| {
            let frame = (strike.time * 7. / KnifeStrike::IMPACT).round() as usize;
            3 + frame.min(20)
        });
        (8, usize::from(guard.marine) * 24 + pose)
    } else {
        (4, frame)
    };
    p.sprite(
        42,
        id,
        Sprite {
            image: image.clone(),
            rect: Some(rect(GUARD_FRAME_SIDE, GUARD_FRAME_SIDE, columns, frame)),
            custom_size: Some(size),
            color,
            ..default()
        },
        body_pos,
        depth,
        angle,
    );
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

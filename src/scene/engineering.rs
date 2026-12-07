use bevy::prelude::*;

use super::{Painter, lighting, north_angle};
use crate::{
    assets::Art,
    battle::{
        Battle, FENCE, FenceTier, MOAT_INNER, MOAT_OUTER, Phase, TrapKind, WALL_SIDES,
        WallEquipment,
    },
    fort::{FENCE_GATE_CLOSE, FENCE_GATE_HALF_GAP, GATE_POS},
    interface::{Interface, Placement},
};

const FENCE_GROUP: u8 = 22;
const EQUIPMENT_GROUP: u8 = 23;
const TRAP_GROUP: u8 = 24;
const PREVIEW_GROUP: u8 = 25;
const MOAT_GROUP: u8 = 60;
const VALID: Color = Color::srgba(0.69, 0.96, 0.73, 0.87);
const INVALID: Color = Color::srgba(0.99, 0.44, 0.35, 0.68);

pub(super) fn draw(p: &mut Painter, art: &Art, battle: &Battle, ui: &Interface, tint: Color) {
    if battle.moat {
        draw_moat(p, art, battle);
    }
    if battle.fence.built {
        let opening = ui
            .departures
            .front()
            .map_or(0., |departure| departure.gate_open(FENCE_GATE_CLOSE));
        draw_fence(p, art, battle, opening);
    }
    draw_equipment(p, art, battle, tint);
    for trap in &battle.traps {
        let (sprite, angle) = trap_sprite(art, trap.kind, trap.pos, tint);
        p.sprite(TRAP_GROUP, trap.id, sprite, trap.pos, 2.2, angle);
    }
    if ui.game_paused() {
        return;
    }
    match (ui.placement, ui.placement_preview) {
        (Some(Placement::Wall(equipment)), pointer) => {
            draw_wall_slots(p, art, battle, equipment, pointer);
        }
        (Some(Placement::Trap(kind)), Some(pos)) => {
            let color = if battle.can_place_trap(kind, pos) {
                VALID
            } else {
                INVALID
            };
            let (sprite, angle) = trap_sprite(art, kind, pos, color);
            p.image(
                PREVIEW_GROUP,
                0,
                &art.glow,
                Vec2::splat(88.),
                pos,
                2.5,
                0.,
                color.with_alpha(0.52),
            );
            p.sprite(PREVIEW_GROUP, 1, sprite, pos, 7.6, angle);
        }
        _ => {}
    }
}

fn draw_fence(p: &mut Painter, art: &Art, battle: &Battle, opening: f32) {
    let fence = &battle.fence;
    let electrical =
        fence.electric && fence.intact() && battle.fuel >= 2 && battle.phase != Phase::Day;
    let health = (fence.health / fence.max_health()).clamp(0., 1.);
    let tint = if electrical {
        Color::srgba(0.65, 0.84, 0.89, 0.96)
    } else {
        lighting(battle.light, 0.75, 0.28 + 0.72 * health.sqrt())
    };
    let height = if !fence.intact() {
        6.
    } else {
        match fence.tier {
            FenceTier::Simple => 14.,
            FenceTier::Tall => 23.,
            FenceTier::Reinforced => 30.,
        }
    };
    let width = FENCE * 0.2;
    for (side, outward) in WALL_SIDES.into_iter().enumerate() {
        let tangent = Vec2::new(outward.y, -outward.x);
        let angle = north_angle(outward);
        for panel in 0..10 {
            let id = (side * 10 + panel) as u64 * 3;
            let pos = outward * FENCE + tangent * ((panel as f32 + 0.5) * width - FENCE);
            let at_gate = outward == Vec2::NEG_Y && (pos.x - GATE_POS.x).abs() < width;
            let gap = if at_gate {
                FENCE_GATE_HALF_GAP * opening
            } else {
                0.
            };
            let section = width - gap;
            let pos = pos + Vec2::X * (pos.x - GATE_POS.x).signum() * gap * 0.5;
            p.image(
                FENCE_GROUP,
                id,
                &art.fence,
                Vec2::new(section + 1., height),
                pos,
                3.8,
                angle,
                tint,
            );
            if fence.intact() && fence.tier == FenceTier::Reinforced {
                p.image(
                    FENCE_GROUP,
                    id + 1,
                    &art.metal,
                    Vec2::new(section + 1., 16.),
                    pos - outward * 5.,
                    3.81,
                    angle,
                    tint,
                );
            }
            if fence.intact() && fence.tier != FenceTier::Simple {
                p.image(
                    FENCE_GROUP,
                    id + 2,
                    &art.metal_post,
                    Vec2::new(9., height + 5.),
                    pos - tangent * section * 0.5,
                    3.82,
                    angle,
                    tint,
                );
            }
        }
    }
}

fn draw_moat(p: &mut Painter, art: &Art, battle: &Battle) {
    let shade = lighting(battle.light, 0.64, 1.).to_srgba().red;
    let soil = Color::srgb(0.21 * shade, 0.17 * shade, 0.12 * shade);
    let bank = Color::srgb(0.12 * shade, 0.17 * shade, 0.16 * shade);
    let water = Color::srgb(0.16 * shade, 0.29 * shade, 0.30 * shade);
    for (side, outward) in WALL_SIDES.into_iter().enumerate() {
        let id = side as u64 * 100;
        let tangent = outward.perp();
        let angle = north_angle(outward);
        for (layer, (margin, color)) in [(10., soil), (4., bank), (0., water)]
            .into_iter()
            .enumerate()
        {
            let inner = MOAT_INNER - margin;
            let outer = MOAT_OUTER + margin;
            let length = 2. * if outward.y != 0. { outer } else { inner };
            let sprite = Sprite::from_color(color, Vec2::new(length, outer - inner));
            p.sprite(
                MOAT_GROUP,
                id + layer as u64,
                sprite,
                outward * (inner + outer) * 0.5,
                -16.8 + layer as f32 * 0.1,
                angle,
            );
        }
        for i in 0..15 {
            let phase = i as f32 * 4.12 + side as f32 * 1.62;
            let along = -MOAT_INNER + 29. + i as f32 * 56. + phase.sin() * 18.;
            let edge = if i % 2 == 0 { MOAT_INNER } else { MOAT_OUTER };
            let shore = outward * edge + tangent * along;
            p.image(
                MOAT_GROUP,
                id + 10 + i,
                &art.dirt,
                Vec2::new(65., 21.),
                shore,
                -16.45,
                angle,
                Color::srgba(0.34 * shade, 0.30 * shade, 0.22 * shade, 0.54),
            );
            let drift = (battle.total_time * 0.84 + phase).sin();
            let surface =
                outward * (MOAT_INNER + 12. + (i % 3) as f32 * 12. + drift * 2.) + tangent * along;
            let ripple = Sprite::from_color(
                Color::srgba(
                    0.38 * shade,
                    0.54 * shade,
                    0.51 * shade,
                    0.28 + 0.12 * drift,
                ),
                Vec2::new(20. + 10. * phase.cos(), 1.7),
            );
            p.sprite(MOAT_GROUP, id + 30 + i, ripple, surface, -16.4, angle);
        }
    }
}

fn draw_equipment(p: &mut Painter, art: &Art, battle: &Battle, tint: Color) {
    if let Some(tile) = battle.active_watchtower_tile() {
        let equipment = WallEquipment::Watchtower;
        let pos = equipment.position(tile);
        let (image, size) = equipment_art(art, equipment);
        let angle = north_angle(tile.outward());
        p.image(
            EQUIPMENT_GROUP,
            0,
            &art.shadow,
            size * 1.25,
            pos - Vec2::new(3., 6.),
            0.35,
            angle,
            Color::srgba(0., 0., 0., 0.59),
        );
        p.image(EQUIPMENT_GROUP, 1, image, size, pos, 5.2, angle, tint);
    }
    for light in battle.searchlights() {
        if battle.wall_section(light.tile).integrity == 0. {
            continue;
        }
        let (image, size) = equipment_art(art, WallEquipment::Searchlight);
        let id = 2 + light.tile.index() as u64 * 3;
        let pos = light.position();
        let angle = north_angle(light.aim);
        p.image(EQUIPMENT_GROUP, id, image, size, pos, 5.2, angle, tint);
        if light.active {
            let range = light.range();
            let clarity = light.clarity().slow as f32;
            p.image(
                EQUIPMENT_GROUP,
                id + 1,
                &art.beam,
                Vec2::new(range * 0.68, range),
                pos + light.aim * (range * 0.5),
                0.1,
                angle,
                Color::srgba(1., 0.88, 0.68, 0.34 + 0.009 * clarity),
            );
            p.image(
                EQUIPMENT_GROUP,
                id + 2,
                &art.glow,
                Vec2::splat(68.),
                pos,
                5.3,
                0.,
                Color::srgba(1., 0.86, 0.65, 0.35 + 0.006 * clarity),
            );
        }
    }
}

fn draw_wall_slots(
    p: &mut Painter,
    art: &Art,
    battle: &Battle,
    equipment: WallEquipment,
    pointer: Option<Vec2>,
) {
    let hovered = pointer.and_then(WallEquipment::tile_at);
    for tile in WallEquipment::tiles() {
        let valid = battle.can_place_wall_equipment(equipment, tile);
        if !valid && hovered != Some(tile) {
            continue;
        }
        let id = tile.index() as u64 * 2;
        let color = if valid { VALID } else { INVALID };
        let pos = equipment.position(tile);
        p.image(
            PREVIEW_GROUP,
            id,
            &art.glow,
            Vec2::splat(78.),
            tile.center(),
            7.5,
            0.,
            color,
        );
        let (image, size) = equipment_art(art, equipment);
        if hovered == Some(tile) {
            p.image(
                PREVIEW_GROUP,
                id + 1,
                image,
                size,
                pos,
                7.6,
                north_angle(tile.outward()),
                color,
            );
        }
    }
}

fn equipment_art(art: &Art, equipment: WallEquipment) -> (&Handle<Image>, Vec2) {
    match equipment {
        WallEquipment::Watchtower => (&art.tower, Vec2::new(51., 71.)),
        WallEquipment::Searchlight => (&art.searchlight, Vec2::new(35., 45.)),
    }
}

fn trap_sprite(art: &Art, kind: TrapKind, pos: Vec2, color: Color) -> (Sprite, f32) {
    let (image, size, rect, angle) = match kind {
        TrapKind::Mine => (&art.mine, Vec2::splat(35.), None, 0.),
        TrapKind::Pit => (&art.pit, Vec2::splat(73.), None, 0.),
        TrapKind::Fire => (&art.fire_pot, Vec2::splat(48.), None, 0.),
        TrapKind::Shock => (&art.props[2], Vec2::new(54., 44.), None, 0.),
        TrapKind::Stakes => {
            let side = WALL_SIDES
                .into_iter()
                .max_by(|a, b| pos.dot(*a).total_cmp(&pos.dot(*b)))
                .unwrap();
            (
                &art.wall,
                Vec2::new(61., 24.),
                Some(Rect::new(1., 0., 197., 49.)),
                north_angle(side),
            )
        }
    };
    (
        Sprite {
            image: image.clone(),
            custom_size: Some(size),
            rect,
            color,
            ..default()
        },
        angle,
    )
}

use bevy::prelude::*;

use super::{Painter, lighting, north_angle};
use crate::{
    combat::{
        Battle, BroadcastPower, FENCE_PANEL_WIDTH, FencePanel, FenceTier, Material, Searchlight,
        TrapKind, WALL_SIDES, WallEquipment, Watchtower,
    },
    outposts::fort::{ANTENNA_POS, FENCE_GATE_CLOSE, FENCE_GATE_HALF_GAP, FortTarget, GATE_POS},
    ui::{assets::Art, interface::Interface},
};

const FENCE_GROUP: u8 = 22;
const EQUIPMENT_GROUP: u8 = 23;
const TRAP_GROUP: u8 = 24;
const PREVIEW_GROUP: u8 = 25;
const ANTENNA_SPARK_GROUP: u8 = 36;
const VALID: Color = Color::srgba(0.69, 0.96, 0.73, 0.87);
const INVALID: Color = Color::srgba(0.99, 0.44, 0.35, 0.68);
const SEARCHLIGHT_LENS_OFFSET: f32 = 26.;
// Project the beam onto the moat below the bridge and its shadow.
const SEARCHLIGHT_BEAM_Z: f32 = -16.7;

pub(super) fn draw(p: &mut Painter, art: &Art, battle: &Battle, ui: &Interface, tint: Color) {
    if battle.fence.built {
        let opening = ui
            .expedition_animations
            .front()
            .map_or(0., |animation| animation.gate_open(FENCE_GATE_CLOSE));
        draw_fence(p, art, battle, opening);
    }
    draw_equipment(p, art, battle, ui, tint);
    for trap in &battle.traps {
        let (sprite, angle) = trap_sprite(
            art,
            trap.kind,
            trap.pos,
            tint.with_alpha(0.52 + 0.48 * trap.condition()),
        );
        p.sprite(TRAP_GROUP, trap.id, sprite, trap.pos, 2.2, angle);
    }
    if ui.game_paused(battle.phase) {
        return;
    }
    if let (Some(kind), Some(pos)) = (ui.placement, ui.placement_preview) {
        let kind = battle.trap_for_construction(kind);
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
            Vec2::splat(match kind {
                TrapKind::Stakes | TrapKind::MetalBarrier => 60.,
                _ => 88.,
            }),
            pos,
            2.5,
            0.,
            color.with_alpha(0.52),
        );
        p.sprite(PREVIEW_GROUP, 1, sprite, pos, 7.6, angle);
    }
}

fn draw_fence(p: &mut Painter, art: &Art, battle: &Battle, opening: f32) {
    let fence = &battle.fence;
    let electrical = battle.fence_powered();
    let height = fence.panel_height() + 4.;
    let rail = Color::srgb(0.36, 0.40, 0.38).mix(&Color::srgb(0.53, 0.53, 0.49), battle.light);
    let (rail, rail_opacity) = if electrical {
        (rail.mix(&Color::srgb(0.30, 0.72, 0.86), 0.65), 0.74)
    } else {
        (rail, 0.55)
    };
    for panel in FencePanel::all() {
        let integrity = fence.panel_integrity(panel);
        if integrity == 0. {
            continue;
        }
        let condition = 0.68 + 0.32 * integrity;
        let tint = lighting(battle.light, 0.92, condition);
        let id = panel.index() as u64 * 9;
        let outward = panel.outward();
        let tangent = panel.tangent();
        let angle = north_angle(outward);
        let pos = panel.center();
        let at_gate = outward == Vec2::NEG_Y && (pos.x - GATE_POS.x).abs() < FENCE_PANEL_WIDTH;
        let gap = if at_gate {
            FENCE_GATE_HALF_GAP * opening
        } else {
            0.
        };
        let section = FENCE_PANEL_WIDTH - gap;
        let pos = pos + Vec2::X * (pos.x - GATE_POS.x).signum() * gap * 0.5;
        let size = Vec2::new(section + 1., height);
        // Back the translucent mesh with the same texture to give the wires more contrast.
        p.image(
            FENCE_GROUP,
            id + 8,
            &art.fence,
            size,
            pos,
            3.79,
            angle,
            tint.with_alpha(0.45 * integrity),
        );
        p.image(FENCE_GROUP, id, &art.fence, size, pos, 3.8, angle, tint);
        if fence.tier == FenceTier::Reinforced {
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
        if fence.tier != FenceTier::Simple {
            p.image(
                FENCE_GROUP,
                id + 2,
                &art.metal_corner,
                Vec2::new(9., height + 5.),
                pos - tangent * section * 0.5,
                3.82,
                angle,
                tint,
            );
        }
        let rail_pos = pos + outward * height * 0.18;
        p.sprite(
            FENCE_GROUP,
            id + 7,
            Sprite::from_color(
                rail.with_alpha(condition * rail_opacity),
                Vec2::new(section, 1.15),
            ),
            rail_pos,
            3.815,
            angle,
        );
        if electrical && panel.slot() % 2 == 0 {
            let phase = (battle.total_time * 1.65
                + panel.side() as f32 * 0.38
                + panel.slot() as f32 * 0.17)
                .fract();
            if phase < 0.48 {
                let progress = phase / 0.48;
                let center = rail_pos + tangent * ((progress - 0.5) * (section - 20.).max(0.));
                let alpha = (progress * std::f32::consts::PI).sin();
                draw_electric_arc(p, art, FENCE_GROUP, id + 3, center, tangent, alpha, 3.84);
            }
        }
    }
}

pub(super) fn draw_antenna_spark(p: &mut Painter, art: &Art, power: BroadcastPower, time: f64) {
    let interval = match power {
        BroadcastPower::Off => return,
        BroadcastPower::Low => 1.55,
        BroadcastPower::Medium => 1.16,
        BroadcastPower::High => 0.84,
    };
    const BURST_DURATION: f64 = 0.31;
    let phase = time % interval;
    if phase >= BURST_DURATION {
        return;
    }

    let progress = (phase / BURST_DURATION) as f32;
    // Trace the upper arm from the mast toward the right-hand tip.
    let center = ANTENNA_POS + Vec2::new(1., 28.).lerp(Vec2::new(14., 32.5), progress);
    let flutter = (progress * std::f32::consts::TAU * 2.).sin();
    let tangent = Vec2::from_angle(0.33 + 0.19 * flutter);
    let alpha = (progress * std::f32::consts::PI).sin() * (0.85 + 0.15 * flutter);
    draw_electric_arc(p, art, ANTENNA_SPARK_GROUP, 0, center, tangent, alpha, 1.10);
}

#[allow(clippy::too_many_arguments)]
fn draw_electric_arc(
    p: &mut Painter,
    art: &Art,
    group: u8,
    id: u64,
    pos: Vec2,
    tangent: Vec2,
    alpha: f32,
    depth: f32,
) {
    p.image(
        group,
        id,
        &art.glow,
        Vec2::new(27., 12.),
        pos,
        depth - 0.01,
        tangent.to_angle(),
        Color::srgba(0.32, 0.79, 1., 0.62 * alpha),
    );
    let outward = tangent.perp();
    let points = [
        pos - tangent * 8. - outward * 2.,
        pos - tangent * 2. + outward * 2.,
        pos + tangent * 2. - outward * 1.5,
        pos + tangent * 8. + outward * 1.5,
    ];
    for (index, edge) in points.windows(2).enumerate() {
        let span = edge[1] - edge[0];
        p.sprite(
            group,
            id + 1 + index as u64,
            Sprite::from_color(
                Color::srgba(0.70, 0.94, 1., alpha),
                Vec2::new(span.length() + 1., 1.6),
            ),
            (edge[0] + edge[1]) * 0.5,
            depth,
            span.to_angle(),
        );
    }
}

fn draw_equipment(p: &mut Painter, art: &Art, battle: &Battle, ui: &Interface, tint: Color) {
    let highlighted = |target| {
        ui.hovered == Some(target)
            || ui.selected == Some(target)
            || ui
                .engineering_popover
                .is_some_and(|(open, _)| open == target)
    };
    for tower in battle.active_watchtowers() {
        let tile = tower.tile;
        let id = (tile.index() as u64 + 1) << 16;
        let pos = battle.watchtower_position(tile);
        let (image, size) = equipment_art(art, WallEquipment::Watchtower);
        let angle = north_angle(tile.outward());
        if highlighted(FortTarget::Watchtower(tile)) {
            p.slot_glow(EQUIPMENT_GROUP, id + 3, art, pos);
        }
        p.image(
            EQUIPMENT_GROUP,
            id,
            &art.shadow,
            size * 1.25,
            pos - Vec2::new(3., 6.),
            0.35,
            angle,
            Color::srgba(0., 0., 0., 0.59),
        );
        let (foundation, tower_tint) = match battle.material {
            Material::Wood => (None, tint),
            Material::Metal => (
                Some(&art.metal),
                tint.mix(&Color::srgb(0.53, 0.68, 0.71), 0.55),
            ),
            Material::Stone => (
                Some(&art.stone),
                tint.mix(&Color::srgb(0.77, 0.77, 0.68), 0.55),
            ),
        };
        if let Some(foundation) = foundation {
            p.image(
                EQUIPMENT_GROUP,
                id + 2,
                foundation,
                Vec2::new(48., 22.),
                pos - tile.outward() * 13.,
                5.15,
                angle,
                tint,
            );
        }
        p.image(
            EQUIPMENT_GROUP,
            id + 1,
            image,
            size,
            pos,
            5.2,
            angle,
            tower_tint,
        );
    }
    for light in battle.searchlights() {
        if battle.wall_section(light.tile).integrity == 0. {
            continue;
        }
        let (image, size) = equipment_art(art, WallEquipment::Searchlight);
        let id = 2 + light.tile.index() as u64 * 4;
        let pos = light.position();
        let angle = north_angle(light.aim);
        if highlighted(FortTarget::Searchlight(light.tile)) {
            p.slot_glow(EQUIPMENT_GROUP, id + 3, art, pos);
        }
        p.image(EQUIPMENT_GROUP, id, image, size, pos, 5.2, angle, tint);
        if light.active {
            let range = light.range();
            let lens = pos + light.aim * SEARCHLIGHT_LENS_OFFSET;
            let beam_length = range - SEARCHLIGHT_LENS_OFFSET;
            let clarity = light.clarity().slow as f32;
            let intensity = light.power.range_multiplier();
            p.image(
                EQUIPMENT_GROUP,
                id + 1,
                &art.beam,
                Vec2::new(range * 0.68, beam_length),
                lens + light.aim * (beam_length * 0.5),
                SEARCHLIGHT_BEAM_Z,
                angle,
                Color::srgba(1., 0.88, 0.68, (0.25 + 0.009 * clarity) * intensity),
            );
            p.image(
                EQUIPMENT_GROUP,
                id + 2,
                &art.glow,
                Vec2::new(43., 29.),
                lens,
                5.3,
                angle,
                Color::srgba(1., 0.86, 0.65, (0.35 + 0.006 * clarity) * intensity),
            );
        }
    }
}

fn equipment_art(art: &Art, equipment: WallEquipment) -> (&Handle<Image>, Vec2) {
    match equipment {
        WallEquipment::Watchtower => (&art.tower, Watchtower::SIZE),
        WallEquipment::Searchlight => (&art.searchlight_overhead, Searchlight::SIZE),
    }
}

fn trap_sprite(art: &Art, kind: TrapKind, pos: Vec2, color: Color) -> (Sprite, f32) {
    let (image, size, angle) = match kind {
        TrapKind::Mine => (&art.mine, Vec2::splat(35.), 0.),
        TrapKind::Pit => (&art.pit, Vec2::splat(73.), 0.),
        TrapKind::Fire => (&art.fire_pot, Vec2::splat(48.), 0.),
        TrapKind::Shock => (&art.shock_trap, Vec2::splat(52.), 0.),
        TrapKind::Stakes | TrapKind::MetalBarrier => {
            let side = WALL_SIDES
                .into_iter()
                .max_by(|a, b| pos.dot(*a).total_cmp(&pos.dot(*b)))
                .unwrap();
            let (image, size) = if kind == TrapKind::Stakes {
                (&art.stakes, Vec2::new(44., 22.))
            } else {
                (&art.metal_barrier, Vec2::new(48., 15.))
            };
            (image, size, north_angle(side))
        }
    };
    (
        Sprite {
            image: image.clone(),
            custom_size: Some(size),
            color,
            ..default()
        },
        angle,
    )
}

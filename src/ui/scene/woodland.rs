use bevy::prelude::*;

use super::{Painter, enemy_depth, lighting};
use crate::{
    combat::{
        Battle, FIELD, LAND_HALF,
        scenery::{self, Prop, PropKind},
    },
    ui::assets::Art,
};

const WOODLAND_GROUP: u8 = 34;
const SHADOW_GROUP: u8 = 35;
const OUTSKIRTS_ID_START: usize = u64::BITS as usize;

type Grove = ((f32, f32), (f32, f32), usize);

// Uneven stands reach across the texture transition and open into larger gaps farther out.
// Each entry gives the center, spread along each axis, and number of props.
const GROVES: &[Grove] = &[
    ((-820., 770.), (280., 250.), 13),
    ((-1090., 495.), (320., 310.), 19),
    ((-530., 1200.), (260., 275.), 12),
    ((-1540., 1010.), (480., 420.), 29),
    ((-2250., 1310.), (560., 500.), 27),
    ((-1960., 290.), (455., 275.), 19),
    ((640., 1060.), (340., 300.), 17),
    ((1010., 850.), (290., 210.), 13),
    ((1030., 535.), (255., 270.), 13),
    ((1470., 415.), (560., 310.), 28),
    ((1750., 1580.), (490., 440.), 26),
    ((2570., 925.), (580., 410.), 28),
    ((-1000., -630.), (350., 325.), 20),
    ((-530., -1020.), (260., 220.), 11),
    ((-1450., -850.), (405., 480.), 30),
    ((-2030., -580.), (570., 300.), 28),
    ((-1280., -1670.), (620., 490.), 27),
    ((470., -1170.), (260., 345.), 16),
    ((930., -850.), (270., 240.), 14),
    ((1280., -550.), (360., 335.), 20),
    ((1920., -1100.), (575., 500.), 33),
    ((1130., -1880.), (490., 580.), 29),
    ((2715., -500.), (580., 340.), 27),
    // Stands behind the old perimeter, with brush reaching the ruins and road shoulders.
    ((-795., 730.), (215., 290.), 24),
    ((630., 875.), (285., 215.), 21),
    ((960., 740.), (235., 245.), 18),
    ((-790., -740.), (285., 230.), 24),
    ((-460., -890.), (245., 168.), 14),
    ((760., -805.), (260., 275.), 26),
    // Continue the woodland into the far corners, with gaps between the stands.
    ((-3370., 690.), (460., 440.), 28),
    ((-2870., 2130.), (630., 550.), 32),
    ((-2110., 2980.), (730., 520.), 34),
    ((-690., 3140.), (440., 510.), 29),
    ((630., 2460.), (410., 550.), 24),
    ((1460., 3340.), (600., 430.), 29),
    ((2715., 2550.), (690., 710.), 40),
    ((3350., 1700.), (470., 410.), 22),
    ((-3120., -1470.), (620., 600.), 34),
    ((-2320., -2830.), (780., 590.), 36),
    ((-690., -2960.), (475., 680.), 29),
    ((640., -3170.), (455., 635.), 28),
    ((1870., -2730.), (595., 665.), 33),
    ((3070., -2150.), (540., 780.), 38),
];

pub(crate) struct Outskirts(Vec<Prop>);

impl Default for Outskirts {
    fn default() -> Self {
        let mut rng = fastrand::Rng::with_seed(21);
        let mut props: Vec<Prop> = Vec::new();
        for &((x, y), (spread_x, spread_y), count) in GROVES {
            let center = Vec2::new(x, y);
            let spread = Vec2::new(spread_x, spread_y);
            let target = props.len() + count;
            for _ in 0..count * 4 {
                if props.len() == target {
                    break;
                }
                let offset = Vec2::from_angle(rng.f32() * std::f32::consts::TAU) * rng.f32().sqrt();
                let pos = center + offset * spread;
                let (kind, min_width, max_width) = match rng.u8(0..10) {
                    0..=2 => (PropKind::Spruce, 76., 140.),
                    3..=4 => (PropKind::Pine, 60., 121.),
                    5 => (PropKind::Boulder, 35., 93.),
                    _ => (PropKind::Brush, 25., 85.),
                };
                let width = min_width + (max_width - min_width) * rng.f32();
                let ground_cover = matches!(kind, PropKind::Brush);

                // Let brush and small pines reach the old perimeter while keeping
                // larger props farther back and the painted wrecks clear.
                let inner = match kind {
                    PropKind::Brush => 800.,
                    PropKind::Pine => 1030.,
                    _ => FIELD + 50.,
                };
                let bend = ((pos.abs() - Vec2::splat(FIELD)).max(Vec2::ZERO) / 540.).sin();
                let track = pos - Vec2::new(bend.y * 108., -bend.x * 85.);
                let road_clearance = if ground_cover { 115. } else { 155. };
                if pos.length_squared() < inner * inner
                    || pos.abs().max_element() > LAND_HALF - 180.
                    || track.abs().min_element() < road_clearance
                    || scenery::overlaps(0, pos, width * 0.18)
                    || props.iter().any(|prop| {
                        let spacing = (prop.width + width) * 0.30;
                        prop.pos.distance_squared(pos) < spacing * spacing
                    })
                {
                    continue;
                }
                props.push(Prop {
                    kind,
                    pos,
                    width,
                    radius: 0.,
                    angle: (rng.f32() - 0.5) * if ground_cover { 3. } else { 0.28 },
                });
            }
        }
        Self(props)
    }
}

pub(super) fn draw(
    p: &mut Painter,
    art: &Art,
    images: &Assets<Image>,
    battle: &Battle,
    outskirts: &Outskirts,
    view: Rect,
) {
    let foliage = lighting(battle.light, 0.62, 1.);
    let visible = view.inflate(240.);
    let outer_props = outskirts
        .0
        .iter()
        .enumerate()
        .filter(|(_, prop)| visible.contains(prop.pos))
        .map(|(index, prop)| (OUTSKIRTS_ID_START + index, prop));
    let inner_props =
        scenery::props(battle.hidden_scenery).map(|(index, prop)| (index, prop as &Prop));
    for (index, prop) in inner_props.chain(outer_props) {
        let id = index as u64;
        let handle = &art.woodland[prop.kind as usize];
        let Some(image) = images.get(handle) else {
            continue;
        };
        let size = image.size_f32() * (prop.width / image.width() as f32);
        let tree = matches!(prop.kind, PropKind::Spruce | PropKind::Pine);
        let ground_cover = matches!(prop.kind, PropKind::Brush);
        let sway = if tree {
            (battle.total_time * 0.9 + index as f32 * 2.4).sin() * 0.022
        } else {
            0.
        };
        let angle = prop.angle + sway;
        let pos = if tree {
            // Pivot at the trunk so sway never moves the collision footprint.
            prop.pos + Vec2::from_angle(angle).perp() * size.y * 0.43
        } else {
            prop.pos
        };
        if !ground_cover {
            p.image(
                SHADOW_GROUP,
                id,
                &art.shadow,
                Vec2::new(prop.width * 1.10, size.y * if tree { 0.50 } else { 1.10 }),
                prop.pos + Vec2::new(9., if tree { size.y * 0.15 } else { -4. }),
                0.15,
                -0.32,
                Color::srgba(0.06, 0.07, 0.04, 0.58),
            );
        }
        let z = if ground_cover {
            -17.
        } else if index >= OUTSKIRTS_ID_START {
            // The outskirts are decorative scenery below units and traps.
            1.5 - prop.pos.y * 0.00006
        } else {
            3.2 + enemy_depth(prop.pos.y)
        };
        p.sprite(
            WOODLAND_GROUP,
            id,
            Sprite {
                image: handle.clone(),
                custom_size: Some(size),
                color: foliage,
                flip_x: index % 3 == 1,
                ..default()
            },
            pos,
            z,
            angle,
        );
    }
}

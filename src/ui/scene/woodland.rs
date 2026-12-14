use bevy::prelude::*;

use super::{Painter, enemy_depth, lighting};
use crate::{
    combat::{
        Battle,
        scenery::{self, PropKind},
    },
    ui::assets::Art,
};

const WOODLAND_GROUP: u8 = 34;
const SHADOW_GROUP: u8 = 35;

pub(super) fn draw(p: &mut Painter, art: &Art, images: &Assets<Image>, battle: &Battle) {
    let foliage = lighting(battle.light, 0.62, 1.);
    for (index, prop) in scenery::props(battle.hidden_scenery) {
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

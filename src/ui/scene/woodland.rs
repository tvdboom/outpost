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
        let ground_cover = matches!(prop.kind, PropKind::Brush);
        if !ground_cover {
            p.image(
                SHADOW_GROUP,
                id,
                &art.shadow,
                Vec2::new(prop.width * 1.10, size.y * 1.10),
                prop.pos + Vec2::new(9., -4.),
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
            prop.pos,
            z,
            prop.angle,
        );
    }
}

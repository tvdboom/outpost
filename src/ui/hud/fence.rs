use crate::combat::orders::FortOrder;
use bevy_egui::egui::{self, Atom, Color32, Pos2, RichText, Stroke, StrokeKind, vec2};

use super::{battle_tooltip, control_title};
use crate::{
    combat::{Battle, FENCE_FUEL_PER_SECOND},
    ui::{
        interface::{ACCENT, INK, MUTED},
        mobile,
    },
};

pub(super) fn draw(view: &mut egui::Ui, battle: &mut Battle) {
    const TITLE: &str = "Night power";
    control_title(
        view,
        TITLE,
        &format!("Uses {FENCE_FUEL_PER_SECOND} fuel per second when powered."),
    );

    let enabled = battle.fence_power_enabled();
    let switch = view.make_persistent_id("power-switch");
    let height = view.spacing().interact_size.y;
    let width = if height >= mobile::TAP_HEIGHT {
        mobile::TAP_HEIGHT
    } else {
        35.
    };
    let row = egui::AtomLayout::new((
        RichText::new(if enabled { "On" } else { "Off" })
            .size(12.)
            .color(INK),
        Atom::grow(),
        Atom::custom(switch, vec2(width, height)),
    ))
    .fallback_font(egui::TextStyle::Button)
    .min_size(vec2(view.available_width(), 0.))
    .show(view);

    let Some(hitbox) = row.rect(switch) else {
        return;
    };
    let toggle = view
        .interact(hitbox, switch, egui::Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let toggle = battle_tooltip(
        toggle,
        if enabled {
            "Turn off power to the electric fence."
        } else {
            "Turn on power to the electric fence."
        },
    );
    let painter = view.painter();
    let rect = egui::Rect::from_center_size(hitbox.center(), vec2(35., 18.));
    let position = view.ctx().animate_bool(switch, enabled);
    let x = egui::lerp(rect.left() + 9. ..=rect.right() - 9., position);
    painter.rect_filled(rect, 9, Color32::from_rgb(55, 66, 59));
    painter.circle_filled(
        Pos2::new(x, rect.center().y),
        6.,
        if enabled { ACCENT } else { MUTED },
    );
    if toggle.hovered() || toggle.has_focus() {
        painter.rect_stroke(rect, 9, Stroke::new(1., ACCENT), StrokeKind::Inside);
    }
    if toggle.clicked() {
        battle.issue_fort(FortOrder::FencePower);
    }
    toggle.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::Button,
            view.is_enabled(),
            battle.fence_power_enabled(),
            TITLE,
        )
    });
}

#[cfg(test)]
#[test]
fn electric_fence_only_appears_at_night_under_utility_above_resupply() {
    use bevy::prelude::{NextState, Vec2, World};
    use egui::{Id, Rect, epaint::ClippedShape};

    use crate::{
        combat::{FENCE, Phase, Resupply},
        outposts::fort::FortTarget,
        ui::interface::Interface,
    };

    let ctx = egui::Context::default();
    let viewport = Rect::from_min_size(Pos2::ZERO, vec2(760., 570.));
    let mut battle = Battle::new(true);
    let mut ui = Interface::default();
    ui.map_scale = 2.;
    let fence = viewport.center() - vec2(0., FENCE / ui.map_scale);
    let mut next = NextState::default();
    let mut world = World::new();
    let mut commands = world.commands();
    let mut frame = |battle: &mut Battle, events| {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(viewport),
                events,
                ..Default::default()
            },
            |root| {
                super::draw(
                    root.ctx(),
                    viewport,
                    battle,
                    &mut ui,
                    &mut next,
                    &mut commands,
                );
            },
        );
        output.textures_delta.clear();
        output.shapes
    };
    let positions = |shapes: &[ClippedShape], label: &str| {
        shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) if text.galley.text() == label => {
                    Some(text.visual_bounding_rect().center())
                }
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let click = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };

    battle.build_fence();
    battle.electrify();
    assert_eq!(FortTarget::at(&battle, Vec2::Y * FENCE, false), None);
    frame(&mut battle, vec![]);
    let day = frame(&mut battle, vec![]);
    assert!(positions(&day, "Electric fence").is_empty());
    assert!(!battle.fence_powered());

    battle.start_night();
    frame(&mut battle, vec![egui::Event::PointerMoved(fence)]);
    let night = frame(&mut battle, vec![]);
    let labels = positions(&night, "Electric fence");
    assert_eq!(labels.len(), 1);
    let label = labels[0];
    let weapon = positions(&night, "Machine gun")[0];
    assert!(weapon.y < label.y);
    let utility = positions(&night, "Utility")[0];
    let power = positions(&night, "Night power")[0];
    let off = positions(&night, "Off")[0];
    assert!(weapon.y < utility.y && utility.y < label.y && label.y < power.y && power.y < off.y);
    assert!(label.x > viewport.center().x);
    for label in ["Emergency resupply", "Powered · 1 fuel/s"] {
        assert!(positions(&night, label).is_empty());
    }
    let resupply = positions(&night, &format!("+{}", Resupply::AMOUNT));
    assert_eq!(resupply.len(), 2);
    let first_row_y = resupply[0].y.min(resupply[1].y);
    assert!(night.iter().any(|clipped| matches!(
        &clipped.shape,
        egui::Shape::LineSegment { points, .. }
            if points[0].y == points[1].y
                && points[0].y > label.y
                && points[0].y < first_row_y
                && points[0].x <= label.x
                && points[1].x >= resupply[0].x
    )));
    let panel_layer = egui::LayerId::new(egui::Order::Foreground, Id::new("battle-controls"));
    let scale = super::hud_transform(viewport).scaling;
    assert_eq!(ctx.layer_id_at(label), Some(panel_layer));
    for row in resupply {
        assert_eq!(ctx.layer_id_at(row), Some(panel_layer));
    }

    let toggle_track = |shapes: &[ClippedShape]| {
        shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(track)
                    if (track.rect.size() - vec2(35., 18.) * scale)
                        .abs()
                        .max_elem()
                        <= 0.1
                        && (track.rect.center().y - off.y).abs() < 3. =>
                {
                    Some((track.rect, track.fill))
                }
                _ => None,
            })
            .unwrap()
    };
    let (toggle, off_color) = toggle_track(&night);
    let gap = off.lerp(toggle.left_center(), 0.8);
    for pos in [off, gap] {
        frame(&mut battle, vec![egui::Event::PointerMoved(pos)]);
        frame(&mut battle, vec![click(pos, true)]);
        frame(&mut battle, vec![click(pos, false)]);
        assert!(!battle.fence_power_enabled());
    }

    let pos = toggle.center();
    frame(&mut battle, vec![egui::Event::PointerMoved(pos)]);
    frame(&mut battle, vec![click(pos, true)]);
    frame(&mut battle, vec![click(pos, false)]);
    assert!(battle.fence_powered());
    let powered = frame(&mut battle, vec![]);
    assert_eq!(toggle_track(&powered), (toggle, off_color));
    assert_eq!(positions(&powered, "On").len(), 1);

    frame(&mut battle, vec![click(pos, true)]);
    frame(&mut battle, vec![click(pos, false)]);
    assert!(!battle.fence_power_enabled());

    battle.phase = Phase::Day;
    let dawn = frame(&mut battle, vec![]);
    assert!(positions(&dawn, "Electric fence").is_empty());
}

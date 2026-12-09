use bevy_egui::egui::{self, RichText};

use super::{Glyph, defense_option_row, mount_option};
use crate::{
    battle::{Battle, EnemySize, MineTrigger},
    interface::INK,
    mobile,
};

pub(crate) fn draw(view: &mut egui::Ui, battle: &mut Battle, touch_input: bool) {
    view.add(
        egui::Label::new(RichText::new("Mines").size(14.).strong().color(INK)).selectable(false),
    )
    .on_hover_text("Applies to all placed mines.");
    defense_option_row(view, |view| {
        if touch_input {
            view.spacing_mut().interact_size.y = mobile::TAP_HEIGHT;
        }
        for trigger in MineTrigger::ALL {
            let icon = match trigger {
                MineTrigger::Never => Glyph::Pause,
                MineTrigger::AtLeast(size) => Glyph::EnemySize(size),
            };
            let description = match trigger {
                MineTrigger::Never => "Mines will stay inactive.",
                MineTrigger::AtLeast(EnemySize::Tiny) => "Any ground enemy can trigger a mine.",
                MineTrigger::AtLeast(EnemySize::Small) => {
                    "Small and larger ground enemies trigger mines."
                }
                MineTrigger::AtLeast(EnemySize::Medium) => {
                    "Medium and large enemies trigger mines."
                }
                MineTrigger::AtLeast(EnemySize::Large) => "Only large enemies trigger mines.",
            };
            if mount_option(
                view,
                trigger.name(),
                description,
                icon,
                battle.mine_trigger == trigger,
            )
            .clicked()
            {
                battle.issue_fort(crate::battle::orders::FortOrder::Mine(trigger));
            }
        }
    });
}

#[cfg(test)]
#[test]
fn the_trigger_can_be_changed_with_touch_during_mine_placement() {
    use crate::{battle::TrapKind, day_ui, interface::Interface};
    use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect};

    let ctx = egui::Context::default();
    let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(320., 560.));
    let mut battle = Battle::new(true);
    let mut ui = Interface::default();
    ui.touch_input = true;
    ui.start_placement(TrapKind::Mine);
    let mut frame = |events| {
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            },
            |root| day_ui::placement_hint(root.ctx(), &mut battle, &mut ui),
        );
        output.textures_delta.clear();
        output
    };
    frame(vec![]);
    let output = frame(vec![]);
    let mut buttons = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape)
                if shape.rect.height() == mobile::TAP_HEIGHT && shape.rect.width() < 78. =>
            {
                assert!(shape.rect.width() >= mobile::TAP_HEIGHT);
                assert!(
                    screen.contains_rect(shape.rect) && clipped.clip_rect.contains_rect(shape.rect)
                );
                Some(shape.rect.center())
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    buttons.sort_by(|a, b| a.x.total_cmp(&b.x));
    assert_eq!(buttons.len(), MineTrigger::ALL.len());
    assert!(buttons.iter().all(|button| button.y == buttons[0].y));
    let pos = buttons[2];
    frame(vec![Event::PointerMoved(pos)]);
    for pressed in [true, false] {
        frame(vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }]);
    }
    assert_eq!(battle.mine_trigger, MineTrigger::AtLeast(EnemySize::Medium));
    assert!(matches!(ui.placement, Some(TrapKind::Mine)));
}

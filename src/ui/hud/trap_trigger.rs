use bevy_egui::egui::{self, RichText};

use super::{Glyph, battle_tooltip, control_title, defense_option_row, mount_option};
use crate::{
    combat::{Battle, EnemySize, TrapKind, TrapTrigger, orders::FortOrder},
    ui::{interface::INK, mobile},
};

pub(super) fn group_name(kind: TrapKind) -> &'static str {
    match kind {
        TrapKind::Mine => "Mines",
        TrapKind::Fire => "Fire traps",
        TrapKind::Shock => "Shock traps",
        _ => kind.name(),
    }
}

pub(crate) fn draw(view: &mut egui::Ui, battle: &mut Battle, kind: TrapKind, touch_input: bool) {
    let Some(current) = battle.trap_trigger(kind) else {
        return;
    };
    let name = group_name(kind);
    let label = view
        .add(egui::Label::new(RichText::new(name).size(14.).strong().color(INK)).selectable(false));
    battle_tooltip(label, "Applies to every trap of this type.");
    if let Some(trigger) = options(view, current, touch_input, false) {
        battle.issue_fort(FortOrder::TrapTrigger(kind, trigger));
    }
}

pub(super) fn trigger_controls(
    view: &mut egui::Ui,
    current: TrapTrigger,
    touch_input: bool,
) -> Option<TrapTrigger> {
    control_title(
        view,
        "Minimum trigger size",
        "Sets the minimum ground enemy size for every trap of this type.",
    );
    options(view, current, touch_input, true)
}

fn options(
    view: &mut egui::Ui,
    current: TrapTrigger,
    touch_input: bool,
    show_labels: bool,
) -> Option<TrapTrigger> {
    defense_option_row(view, |view| {
        if touch_input {
            view.spacing_mut().interact_size.y = mobile::TAP_HEIGHT;
        }
        let mut setting = None;
        for trigger in TrapTrigger::ALL {
            let icon = match trigger {
                TrapTrigger::Never => Glyph::Pause,
                TrapTrigger::AtLeast(size) => Glyph::EnemySize(size),
            };
            let description = match trigger {
                TrapTrigger::Never => "These traps stay inactive.",
                TrapTrigger::AtLeast(EnemySize::Tiny) => {
                    "Any ground enemy can trigger these traps."
                }
                TrapTrigger::AtLeast(EnemySize::Small) => {
                    "Small and larger ground enemies can trigger these traps."
                }
                TrapTrigger::AtLeast(EnemySize::Medium) => {
                    "Medium and larger ground enemies can trigger these traps."
                }
                TrapTrigger::AtLeast(EnemySize::Large) => {
                    "Large and huge ground enemies can trigger these traps."
                }
                TrapTrigger::AtLeast(EnemySize::Huge) => {
                    "Only huge ground enemies can trigger these traps."
                }
            };
            if mount_option(
                view,
                trigger.name(),
                description,
                icon,
                current == trigger,
                show_labels,
            )
            .clicked()
            {
                setting = Some(trigger);
            }
        }
        setting
    })
}

#[cfg(test)]
#[test]
fn the_trigger_can_be_changed_with_touch_during_trap_placement() {
    for kind in TrapKind::WITH_TRIGGER_OPTIONS {
        tap_trigger_during_placement(kind);
    }
}

#[cfg(test)]
fn tap_trigger_during_placement(kind: TrapKind) {
    use crate::ui::{day, interface::Interface};
    use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect};

    let ctx = egui::Context::default();
    let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(320., 560.));
    let mut battle = Battle::new(true);
    let mut ui = Interface::default();
    ui.touch_input = true;
    ui.start_placement(kind);
    let mut frame = |events| {
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            },
            |root| day::placement_hint(root.ctx(), &mut battle, &mut ui),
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
    assert_eq!(buttons.len(), TrapTrigger::ALL.len());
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
    assert_eq!(
        battle.trap_trigger(kind),
        Some(TrapTrigger::AtLeast(EnemySize::Medium))
    );
    assert!(ui.placement == Some(kind));
}

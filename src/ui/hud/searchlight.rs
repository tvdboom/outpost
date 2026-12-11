use crate::combat::orders::FortOrder;
use bevy_egui::egui::{self, Id};

use super::defense_slider_row;
use crate::combat::{Battle, SearchlightPower, WallTile};

pub(super) fn description(battle: &Battle) -> String {
    format!(
        "Reveals and slows enemies. At standard power, uses 1 fuel every {:.0}s.",
        battle.searchlight_fuel_interval(),
    )
}

pub(super) fn power_controls(
    view: &mut egui::Ui,
    battle: &mut Battle,
    tile: Option<WallTile>,
    label: Id,
) {
    let mut lights = battle
        .searchlights()
        .filter(|light| tile.is_none_or(|tile| light.tile == tile));
    let Some(first) = lights.next() else { return };
    let mixed = lights.any(|light| light.power != first.power);
    let choices = SearchlightPower::ALL;
    let mut index = first.power as u8;
    if defense_slider_row(
        view,
        &mut index,
        mixed,
        |view, index| {
            view.add(egui::Slider::new(index, 0..=choices.len() as u8 - 1).show_value(false))
                .labelled_by(label)
                .on_hover_cursor(egui::CursorIcon::PointingHand)
        },
        true,
        |index, mixed| {
            let intensity = if mixed {
                "Mixed"
            } else {
                choices[usize::from(index)].name()
            };
            (intensity.to_owned(), "Searchlight intensity".to_owned())
        },
    ) {
        battle.issue_fort(FortOrder::Searchlight(tile, choices[usize::from(index)]));
    }
}

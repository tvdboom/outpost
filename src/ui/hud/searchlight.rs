use crate::combat::orders::FortOrder;
use bevy_egui::egui;

use super::{control_title, defense_slider_row};
use crate::combat::{Battle, Searchlight, SearchlightPower, WallTile};

pub(super) const DESCRIPTION: &str =
    "Reveals and slows enemies at night. Automatically tracks enemies in range.";
pub(super) const INTENSITY_TITLE: &str = "Searchlight intensity";
pub(super) const INTENSITY_HINT: &str = "Higher intensity extends the beam and uses more fuel. Lower intensity reduces range and saves fuel.";

pub(super) fn power_controls(view: &mut egui::Ui, battle: &mut Battle, tile: Option<WallTile>) {
    let mut lights = battle
        .searchlights()
        .filter(|light| tile.is_none_or(|tile| light.tile == tile));
    let Some(first) = lights.next() else { return };
    let mixed = lights.any(|light| light.power != first.power);
    let title = control_title(view, INTENSITY_TITLE, INTENSITY_HINT);
    let choices = SearchlightPower::ALL;
    let mut index = first.power as u8;
    if defense_slider_row(
        view,
        &mut index,
        mixed,
        |view, index| {
            view.add(egui::Slider::new(index, 0..=choices.len() as u8 - 1).show_value(false))
                .labelled_by(title.id)
                .on_hover_cursor(egui::CursorIcon::PointingHand)
        },
        true,
        |index, mixed| {
            let power = choices[usize::from(index)];
            let (summary, detail) = if mixed {
                (
                    "Mixed",
                    "Searchlights are set to different intensities.".to_owned(),
                )
            } else if power == SearchlightPower::Off {
                (power.name(), "Uses no fuel.".to_owned())
            } else {
                let seconds = Searchlight::FUEL_INTERVAL / power.fuel_multiplier();
                (
                    power.name(),
                    format!("Uses 1 fuel every {seconds:.0} seconds."),
                )
            };
            (
                summary.to_owned(),
                format!("{INTENSITY_TITLE}\n{summary}\n{detail}\n{INTENSITY_HINT}"),
            )
        },
    ) {
        battle.issue_fort(FortOrder::Searchlight(tile, choices[usize::from(index)]));
    }
}

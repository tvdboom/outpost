use crate::combat::orders::FortOrder;
use bevy_egui::egui;

use crate::combat::{Battle, Searchlight, WallTile};

pub(super) const DESCRIPTION: &str =
    "Reveals and slows enemies at night. Automatically tracks enemies in range.";
pub(super) const INTENSITY_TITLE: &str = "Searchlight intensity";
pub(super) const INTENSITY_HINT: &str = "Higher intensity extends the beam and uses more fuel. Lower intensity reduces range and saves fuel.";

pub(super) fn power_controls(view: &mut egui::Ui, battle: &mut Battle, tile: Option<WallTile>) {
    let powers = battle
        .searchlights()
        .filter(|light| tile.is_none_or(|tile| light.tile == tile))
        .map(|light| light.power);
    if let Some(power) = super::intensity_controls(
        view,
        powers,
        INTENSITY_TITLE,
        INTENSITY_HINT,
        "Searchlights are set to different intensities.",
        Searchlight::FUEL_INTERVAL,
    ) {
        battle.issue_fort(FortOrder::Searchlight(tile, power));
    }
}

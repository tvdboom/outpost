use bevy_egui::egui;

use crate::combat::{Battle, SonicSpeaker, WallTile, orders::FortOrder};

pub(super) const DESCRIPTION: &str = "Confuses nearby brood, causing them to wander briefly.";
const INTENSITY_TITLE: &str = "Speaker intensity";
const INTENSITY_HINT: &str = "Higher intensity extends the sound cone and uses more fuel. Brood close to the speaker are more likely to become confused.";

pub(super) fn power_controls(view: &mut egui::Ui, battle: &mut Battle, tile: Option<WallTile>) {
    let powers = battle
        .speakers()
        .filter(|speaker| tile.is_none_or(|tile| speaker.tile == tile))
        .map(|speaker| speaker.power);
    if let Some(power) = super::intensity_controls(
        view,
        powers,
        INTENSITY_TITLE,
        INTENSITY_HINT,
        "Sonic speakers are set to different intensities.",
        SonicSpeaker::FUEL_INTERVAL,
    ) {
        battle.issue_fort(FortOrder::Speaker(tile, power));
    }
}

use crate::combat::orders::FortOrder;
use bevy_egui::egui::{self, Align2, Id, Rect, RichText, pos2, vec2};

use super::{Glyph, defense_slider_row, icon_button, within_popover};
use crate::{
    combat::{Battle, Searchlight, SearchlightPower, WallTile},
    outposts::fort::FortTarget,
    ui::{
        interface::{INK, Interface, window_frame},
        mobile,
    },
};

pub(super) fn draw(ctx: &egui::Context, vp: Rect, battle: &mut Battle, ui: &mut Interface) {
    let anchor = |light: Searchlight| {
        let offset = (light.position() - ui.map_center) / ui.map_scale;
        vp.center() + vec2(offset.x, -offset.y)
    };
    let target_tile = |target| match target {
        Some(FortTarget::Searchlight(tile)) => Some(tile),
        _ => None,
    };
    let tile = if ui.touch_input {
        target_tile(ui.selected)
    } else {
        target_tile(ui.hovered).or_else(|| {
            let (tile, panel) = ui.searchlight_popover?;
            let light = battle.searchlight(tile)?;
            let pointer = ctx.pointer_hover_pos()?;
            within_popover(pointer, anchor(light), panel, 17.).then_some(tile)
        })
    };
    ui.searchlight_popover = None;
    let Some(tile) = tile else { return };
    if !FortTarget::Searchlight(tile).accessible(battle) {
        if ui.touch_input {
            ui.selected = None;
        }
        return;
    }
    let light = battle.searchlight(tile).unwrap();
    let anchor = anchor(light);
    if !ui.touch_input && !vp.contains(anchor) {
        return;
    }

    let width = (vp.width() - 2. * mobile::INSET).min(236.);
    let area = egui::Area::new(Id::new(("searchlight-popover", tile)))
        .order(egui::Order::Foreground)
        .constrain_to(vp.shrink(5.))
        .default_size([width, 118.])
        .fade_in(false);
    let area = if ui.touch_input {
        area.anchor(Align2::CENTER_BOTTOM, [0., -60.])
    } else {
        let gap = 23.;
        let x = if anchor.x + gap + width <= vp.right() {
            anchor.x + gap
        } else {
            anchor.x - gap - width
        };
        area.fixed_pos(pos2(x, anchor.y - 30.))
    };
    let response = area.show(ctx, |view| {
        window_frame().inner_margin(9).show(view, |view| {
            view.set_width(width - 20.);
            let label = view
                .horizontal(|view| {
                    let label =
                        view.label(RichText::new("Searchlight").size(17.).strong().color(INK));
                    if ui.touch_input {
                        view.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |view| {
                                if icon_button(view, Glyph::Close, "Close", mobile::TAP_HEIGHT) {
                                    ui.selected = None;
                                }
                            },
                        );
                    }
                    label.id
                })
                .inner;
            view.separator();
            power_controls(view, battle, Some(tile), label);
        });
    });
    if !ui.touch_input || ui.selected.is_some() {
        ui.searchlight_popover = Some((tile, response.response.rect));
    }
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

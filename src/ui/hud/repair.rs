use crate::combat::orders::FortOrder;
use bevy_egui::egui::{self, Align2, FontId, Id, Pos2, Rect, RichText, vec2};

use super::{
    CURRENCY_ICON_WIDTH, Glyph, WALL_DANGER, currency_amount, icon_button, row_surface,
    within_popover,
};
use crate::{
    combat::{Battle, Material},
    outposts::fort::{FortTarget, GATE_POS, RepairTarget},
    ui::{
        assets::EngineeringArt,
        interface::{INK, Interface, MUTED, window_frame},
        mobile,
    },
};

pub(super) fn draw(ctx: &egui::Context, vp: Rect, battle: &mut Battle, ui: &mut Interface) {
    let screen_pos = |target: RepairTarget| {
        let offset = (target.center() - ui.map_center) / ui.map_scale;
        vp.center() + vec2(offset.x, -offset.y)
    };
    let target = match ui.selected {
        Some(FortTarget::Repair(target)) => Some(target),
        None if !ui.touch_input => match ui.hovered {
            Some(FortTarget::Repair(target)) => Some(target),
            None => ui.repair_popover.and_then(|(target, panel)| {
                ctx.pointer_hover_pos()
                    .filter(|&pointer| within_popover(pointer, screen_pos(target), panel, 24.))
                    .map(|_| target)
            }),
            _ => None,
        },
        _ => None,
    };
    let Some(target) = target.filter(|&target| FortTarget::Repair(target).accessible(battle))
    else {
        ui.repair_popover = None;
        return;
    };
    let anchor = screen_pos(target);
    if !ui.touch_input && !vp.contains(anchor) {
        ui.repair_popover = None;
        return;
    }

    let width = (vp.width() - 2. * mobile::INSET).min(260.);
    let area = egui::Area::new(Id::new(("repair-popover", target)))
        .order(egui::Order::Foreground)
        .constrain_to(vp.shrink(5.))
        .default_size([width, 84.])
        .fade_in(false);
    let area = if ui.touch_input {
        area.anchor(Align2::CENTER_BOTTOM, [0., -80.])
    } else {
        let x = if anchor.x + width + 20. <= vp.right() {
            anchor.x + 16.
        } else {
            anchor.x - width - 16.
        };
        area.fixed_pos(Pos2::new(x, anchor.y - 36.))
    };

    let (name, art, cost) = match target {
        RepairTarget::Wall(tile) => {
            let (name, art) = match (tile.center() == GATE_POS, battle.material) {
                (true, Material::Wood) => ("Wooden gate", EngineeringArt::Gate),
                (true, Material::Metal) => ("Metal gate", EngineeringArt::Gate),
                (true, Material::Stone) => ("Stone gate", EngineeringArt::Gate),
                (false, Material::Wood) => ("Wooden wall", EngineeringArt::Wood),
                (false, Material::Metal) => ("Metal wall", EngineeringArt::MetalWall),
                (false, Material::Stone) => ("Stone wall", EngineeringArt::StoneWall),
            };
            (name, art, battle.wall_section_repair_cost(tile))
        }
        RepairTarget::Fence(panel) => (
            battle.fence.tier.name(),
            EngineeringArt::OuterFence,
            battle.fence_panel_repair_cost(panel),
        ),
    };
    let integrity = target.integrity(battle);
    let percent = if integrity == 0. {
        0
    } else {
        (integrity * 100.).round().clamp(1., 99.) as u32
    };
    let selected = ui.selected == Some(FortTarget::Repair(target));
    let affordable = battle.scrap >= cost;
    let button_height = if ui.touch_input {
        mobile::TAP_HEIGHT
    } else {
        29.
    };
    let response = area.show(ctx, |view| {
        window_frame()
            .inner_margin(9)
            .show(view, |view| {
                view.set_width(width - 20.);
                view.horizontal_top(|view| {
                    let (thumbnail, _) =
                        view.allocate_exact_size(vec2(68., 62.), egui::Sense::hover());
                    if let Some(texture) = ui.engineering_textures[art as usize] {
                        let scale = (thumbnail.width() / texture.size.x)
                            .min(thumbnail.height() / texture.size.y);
                        egui::Image::from_texture(texture)
                            .corner_radius(4)
                            .paint_at(
                                view,
                                Rect::from_center_size(thumbnail.center(), texture.size * scale),
                            );
                    }

                    let price_width = view
                        .painter()
                        .layout_no_wrap(cost.to_string(), FontId::monospace(13.), INK)
                        .size()
                        .x;
                    let button_width = (price_width + CURRENCY_ICON_WIDTH + 17.).max(button_height);
                    let label_width =
                        (view.available_width() - button_width - view.spacing().item_spacing.x)
                            .max(1.);
                    view.allocate_ui_with_layout(
                        vec2(label_width, 0.),
                        egui::Layout::top_down(egui::Align::Min),
                        |view| {
                            view.set_width(label_width);
                            view.add_space(4.);
                            view.label(RichText::new(name).size(17.).strong().color(INK));
                            view.label(
                                RichText::new(format!("{percent}% health"))
                                    .size(12.)
                                    .color(MUTED),
                            );
                            if !affordable {
                                view.label(
                                    RichText::new("Not enough scrap")
                                        .size(11.)
                                        .color(WALL_DANGER),
                                );
                            }
                        },
                    );

                    view.vertical(|view| {
                        let (rect, response) = view.allocate_exact_size(
                            vec2(button_width, button_height),
                            if affordable {
                                egui::Sense::click()
                            } else {
                                egui::Sense::hover()
                            },
                        );
                        let label = format!("Repair section for {cost} scrap");
                        response.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::WidgetType::Button, affordable, &label)
                        });
                        row_surface(
                            view.painter(),
                            rect,
                            affordable,
                            response.hovered() || response.has_focus(),
                        );
                        currency_amount(
                            view.painter(),
                            rect.right_center() - vec2(8., 0.),
                            Glyph::Scrap,
                            cost,
                            if affordable { INK } else { WALL_DANGER },
                            13.,
                        );
                        let repair = affordable
                            && response
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .on_hover_text(label)
                                .clicked();
                        let close = selected
                            && icon_button(
                                view,
                                Glyph::Close,
                                "Close",
                                if ui.touch_input {
                                    mobile::TAP_HEIGHT
                                } else {
                                    23.
                                },
                            );
                        (repair, close)
                    })
                    .inner
                })
                .inner
            })
            .inner
    });
    let (repair, close) = response.inner;
    if repair {
        match target {
            RepairTarget::Wall(tile) => battle.issue_fort(FortOrder::RepairWallSection(tile)),
            RepairTarget::Fence(panel) => battle.issue_fort(FortOrder::RepairFencePanel(panel)),
        };
    }
    if repair || close {
        ui.selected = None;
        ui.repair_popover = None;
    } else {
        ui.repair_popover = Some((target, response.response.rect));
    }
}

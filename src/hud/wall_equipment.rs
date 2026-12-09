use crate::battle::orders::FortOrder;
use bevy::prelude::Vec2;
use bevy_egui::egui::{
    self, Align2, Color32, FontId, Id, Pos2, Rect, RichText, Stroke, StrokeKind, vec2,
};

use super::{
    Glyph, PurchaseBlocker, WALL_DANGER, currency_amount, icon_button, row_surface, sell_button,
    within_popover,
};
use crate::{
    assets::EngineeringArt,
    battle::{Battle, EngineeringBlocker, Phase, WallEquipment, WallTile, Watchtower},
    fort::FortTarget,
    interface::{ACCENT, INK, Interface, MUTED, window_frame},
    mobile,
};

const TOWER_DESCRIPTION: &str = "Extends night vision and the range of mounted weapons. Houses soldiers who defend the wall at night.";

pub(super) fn draw_markers(
    painter: &egui::Painter,
    battle: &Battle,
    ui: &Interface,
    map_pos: impl Fn(Vec2) -> Pos2,
) {
    if battle.phase != Phase::Day || ui.placement.is_some() {
        return;
    }
    let radius = (6.8 / ui.map_scale).clamp(4.5, 10.);
    for tile in WallEquipment::tiles() {
        let target = FortTarget::WallBuild(tile);
        if !target.accessible(battle) {
            continue;
        }
        let center = map_pos(battle.wall_build_position(tile));
        let highlighted = ui.hovered == Some(target)
            || ui.selected == Some(target)
            || ui
                .wall_equipment_popover
                .is_some_and(|(open, _)| open == target);
        let (radius, width, tint) = if highlighted {
            (radius + 2., 1.8, Color32::from_rgb(255, 216, 151))
        } else {
            (
                radius,
                1.2,
                Color32::from_rgba_unmultiplied(215, 191, 148, 183),
            )
        };
        let shadow = Color32::from_black_alpha(150);
        painter.circle_stroke(center, radius, Stroke::new(width + 2., shadow));
        painter.circle_stroke(center, radius, Stroke::new(width, tint));
    }
}

pub(super) fn draw(ctx: &egui::Context, vp: Rect, battle: &mut Battle, ui: &mut Interface) {
    let screen_pos = |target| {
        let position = match target {
            FortTarget::WallBuild(tile) => battle.wall_build_position(tile),
            FortTarget::Watchtower(tile) => battle.watchtower_position(tile),
            _ => return None,
        };
        let offset = (position - ui.map_center) / ui.map_scale;
        Some(vp.center() + vec2(offset.x, -offset.y))
    };
    let target = match ui.selected {
        Some(target) if ui.touch_input => Some(target),
        None if !ui.touch_input => ui
            .hovered
            .filter(|&target| screen_pos(target).is_some())
            .or_else(|| {
                let (target, panel) = ui.wall_equipment_popover?;
                let pointer = ctx.pointer_hover_pos()?;
                within_popover(pointer, screen_pos(target)?, panel, 17.).then_some(target)
            }),
        _ => None,
    };
    ui.wall_equipment_popover = None;
    let Some(target) = target.filter(|&target| target.accessible(battle)) else {
        return;
    };
    let Some(anchor) = screen_pos(target) else {
        return;
    };
    if !ui.touch_input && !vp.contains(anchor) {
        return;
    }

    let max_width = if matches!(target, FortTarget::Watchtower(_)) {
        264.
    } else {
        242.
    };
    let width = (vp.width() - 2. * mobile::INSET).min(max_width);
    let area = egui::Area::new(Id::new(("wall-equipment-popover", target)))
        .order(egui::Order::Foreground)
        .constrain_to(vp.shrink(5.))
        .default_size([width, 118.])
        .fade_in(false);
    let area = if ui.touch_input {
        let bottom = if battle.phase == Phase::Night {
            60.
        } else {
            mobile::INSET
        };
        area.anchor(Align2::CENTER_BOTTOM, [0., -bottom])
    } else {
        let x = if anchor.x + width + 28. <= vp.right() {
            anchor.x + 23.
        } else {
            anchor.x - width - 23.
        };
        area.fixed_pos(Pos2::new(x, (anchor.y - 30.).max(vp.top() + 8.)))
    };
    let result = area.show(ctx, |view| {
        window_frame().inner_margin(9).show(view, |view| {
            view.set_width(width - 20.);
            match target {
                FortTarget::Watchtower(tile) => tower_details(view, battle, ui, tile),
                FortTarget::WallBuild(tile) => {
                    if ui.touch_input {
                        view.horizontal(|view| {
                            view.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |view| {
                                    if icon_button(view, Glyph::Close, "Close", mobile::TAP_HEIGHT)
                                    {
                                        ui.selected = None;
                                    }
                                },
                            );
                        });
                    }
                    for equipment in WallEquipment::ALL {
                        if build_row(view, battle, ui, equipment, tile) {
                            ui.selected = None;
                            break;
                        }
                    }
                }
                _ => {}
            }
        });
    });
    if target.accessible(battle) && (!ui.touch_input || ui.selected.is_some()) {
        ui.wall_equipment_popover = Some((target, result.response.rect));
    }
}

fn tower_details(view: &mut egui::Ui, battle: &mut Battle, ui: &mut Interface, tile: WallTile) {
    let tower = WallEquipment::Watchtower;
    view.horizontal(|view| {
        view.label(RichText::new(tower.name()).size(16.).strong());
        view.with_layout(egui::Layout::right_to_left(egui::Align::Center), |view| {
            if battle.phase == Phase::Day
                && sell_button(view, Watchtower::SELL_VALUE, ui.touch_input)
                && battle.issue_fort(FortOrder::SellWatchtower(tile))
            {
                ui.selected = None;
            }
            if ui.touch_input && icon_button(view, Glyph::Close, "Close", mobile::TAP_HEIGHT) {
                ui.selected = None;
            }
        });
    });
    view.horizontal(|view| {
        let (rect, _) = view.allocate_exact_size(vec2(40., 38.), egui::Sense::hover());
        equipment_image(view, ui, EngineeringArt::Tower, rect.center(), 38.);
        view.label(RichText::new(TOWER_DESCRIPTION).size(12.).color(MUTED));
    });
}

fn equipment_image(view: &egui::Ui, ui: &Interface, art: EngineeringArt, center: Pos2, size: f32) {
    if let Some(texture) = ui.engineering_textures[art as usize] {
        let scale = size / texture.size.x.max(texture.size.y);
        egui::Image::from_texture(texture)
            .paint_at(view, Rect::from_center_size(center, texture.size * scale));
    }
}

fn build_row(
    view: &mut egui::Ui,
    battle: &mut Battle,
    ui: &Interface,
    equipment: WallEquipment,
    tile: WallTile,
) -> bool {
    let blocker = match battle.wall_equipment_blocker(equipment, tile) {
        Some(EngineeringBlocker::Research(project)) => Some(PurchaseBlocker::Research(format!(
            "Requires {}",
            project.spec().name
        ))),
        Some(EngineeringBlocker::Resources) => {
            Some(PurchaseBlocker::Resources("Not enough scrap".into()))
        }
        Some(_) => Some(PurchaseBlocker::Unavailable("Slot unavailable")),
        None => None,
    };
    let enabled = blocker.is_none();
    let short_on_scrap = matches!(blocker, Some(PurchaseBlocker::Resources(_)));
    let height = if ui.touch_input {
        mobile::TAP_HEIGHT
    } else {
        42.
    };
    let (rect, response) = view
        .add_enabled_ui(enabled, |view| {
            view.allocate_exact_size(vec2(view.available_width(), height), egui::Sense::click())
        })
        .inner;
    response.widget_info(|| {
        let mut label = format!("{} · {} scrap", equipment.name(), equipment.cost());
        if let Some(blocker) = &blocker {
            label.push_str(" · ");
            label.push_str(blocker.reason());
        }
        egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label)
    });
    let painter = view.painter();
    let label_x = rect.left() + 46.;
    if let Some(blocker) = blocker {
        let style = blocker.style();
        painter.rect(
            rect,
            5,
            style.fill,
            Stroke::new(1., style.border),
            StrokeKind::Inside,
        );
        painter.text(
            Pos2::new(label_x, rect.center().y + 3.),
            Align2::LEFT_TOP,
            blocker.reason(),
            FontId::proportional(11.),
            style.text,
        );
    } else {
        row_surface(
            painter,
            rect,
            true,
            response.hovered() || response.has_focus(),
        );
    }
    let art = match equipment {
        WallEquipment::Watchtower => EngineeringArt::Tower,
        WallEquipment::Searchlight => EngineeringArt::Searchlight,
    };
    equipment_image(
        view,
        ui,
        art,
        Pos2::new(rect.left() + 23., rect.center().y),
        33.,
    );
    let y = if enabled {
        rect.center().y
    } else {
        rect.center().y - 8.
    };
    painter.text(
        Pos2::new(label_x, y),
        Align2::LEFT_CENTER,
        equipment.name(),
        FontId::proportional(14.),
        if enabled || short_on_scrap {
            INK
        } else {
            MUTED
        },
    );
    let price_color = if enabled {
        ACCENT
    } else if short_on_scrap {
        WALL_DANGER
    } else {
        MUTED
    };
    currency_amount(
        painter,
        Pos2::new(rect.right() - 8., y),
        Glyph::Scrap,
        equipment.cost(),
        price_color,
        12.,
    );
    let description = match equipment {
        WallEquipment::Watchtower => TOWER_DESCRIPTION.to_owned(),
        WallEquipment::Searchlight => format!(
            "Reveals and slows enemies. At standard power, uses 1 fuel every {:.0}s.",
            battle.searchlight_fuel_interval(),
        ),
    };
    let response = if enabled {
        response.on_hover_text(description)
    } else {
        response.on_disabled_hover_text(description)
    };
    response.clicked() && battle.issue_fort(FortOrder::WallEquipment(equipment, tile))
}

#[cfg(test)]
#[test]
fn wall_popovers_build_and_sell_at_the_targeted_slot() {
    use crate::battle::Research;

    let viewport = Rect::from_min_size(Pos2::ZERO, vec2(760., 460.));
    let anchor = viewport.center();
    let ctx = egui::Context::default();
    let mut battle = Battle::new(true);
    let mut ui = Interface::default();
    let [tower, light] = WallEquipment::ALL;
    let mut slots = WallEquipment::tiles();
    let tower_tile = slots.next().unwrap();
    let light_tile = slots.next().unwrap();

    let frame = |battle: &mut Battle, ui: &mut Interface, events| {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(viewport),
                events,
                ..Default::default()
            },
            |root| draw(root.ctx(), viewport, battle, ui),
        );
        output.textures_delta.clear();
        output
            .shapes
            .into_iter()
            .filter_map(|shape| match shape.shape {
                egui::Shape::Text(text)
                    if shape.clip_rect.contains_rect(text.visual_bounding_rect()) =>
                {
                    Some((
                        text.galley.text().to_owned(),
                        text.visual_bounding_rect().center(),
                    ))
                }
                _ => None,
            })
            .collect::<std::collections::HashMap<_, _>>()
    };
    let click = |battle: &mut Battle, ui: &mut Interface, pos| {
        ui.hovered = None;
        frame(battle, ui, vec![egui::Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            frame(
                battle,
                ui,
                vec![egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
        }
    };
    let hover = |battle: &mut Battle, ui: &mut Interface, tile: WallTile| {
        ui.map_center = battle.wall_build_position(tile);
        ui.hovered = FortTarget::at(battle, ui.map_center, false);
        assert_eq!(ui.hovered, Some(FortTarget::WallBuild(tile)));
        frame(battle, ui, vec![egui::Event::PointerMoved(anchor)]);
        frame(battle, ui, vec![])
    };

    battle.scrap = 0;
    let labels = hover(&mut battle, &mut ui, tower_tile);
    assert!(labels.contains_key("Not enough scrap"));
    assert!(labels.contains_key("Requires Searchlight design"));
    click(&mut battle, &mut ui, labels[tower.name()]);
    click(&mut battle, &mut ui, labels[light.name()]);
    assert_eq!(battle.watchtowers().count(), 0);
    assert_eq!(battle.searchlights().count(), 0);

    battle.scrap = 200;
    let labels = hover(&mut battle, &mut ui, tower_tile);
    click(&mut battle, &mut ui, labels[tower.name()]);
    assert_eq!(battle.watchtowers().next().unwrap().tile, tower_tile);
    assert_eq!(battle.scrap, 200 - tower.cost());
    assert!(ui.wall_equipment_popover.is_none());

    ui.map_center = battle.watchtower_position(tower_tile);
    ui.hovered = FortTarget::at(&battle, ui.map_center, false);
    assert_eq!(ui.hovered, Some(FortTarget::Watchtower(tower_tile)));
    frame(
        &mut battle,
        &mut ui,
        vec![egui::Event::PointerMoved(anchor)],
    );
    let details = frame(&mut battle, &mut ui, vec![]);
    assert!(details.contains_key(TOWER_DESCRIPTION));
    assert!(details["Sell"].x > details[tower.name()].x);
    click(&mut battle, &mut ui, details["Sell"]);
    assert!(battle.watchtower(tower_tile).is_none());
    assert_eq!(battle.scrap, 200 - tower.cost() + Watchtower::SELL_VALUE);
    assert_eq!(
        FortTarget::at(&battle, tower_tile.center(), false),
        Some(FortTarget::WallBuild(tower_tile))
    );

    battle.research_points = 100;
    battle.complete_research(Research::SearchlightDesign);
    let scrap = battle.scrap;
    ui.touch_input = true;
    ui.selected = Some(FortTarget::WallBuild(light_tile));
    ui.map_center = Vec2::ZERO;
    frame(&mut battle, &mut ui, vec![]);
    let labels = frame(&mut battle, &mut ui, vec![]);
    assert!(
        labels.contains_key(light.name()),
        "{labels:?}, {:?}",
        ui.wall_equipment_popover
    );
    click(&mut battle, &mut ui, labels[light.name()]);
    assert!(battle.searchlight(light_tile).is_some());
    assert_eq!(battle.scrap, scrap - light.cost());
    assert!(ui.selected.is_none());

    assert!(battle.place_wall_equipment(tower, tower_tile));
    battle.start_night();
    assert_eq!(battle.phase, Phase::Night);
    assert!(frame(&mut battle, &mut ui, vec![]).is_empty());

    ui.selected = Some(FortTarget::Watchtower(tower_tile));
    frame(&mut battle, &mut ui, vec![]);
    let details = frame(&mut battle, &mut ui, vec![]);
    assert!(details.contains_key(TOWER_DESCRIPTION));
    assert!(!details.contains_key("Sell"));
}

#[cfg(test)]
#[test]
fn open_slots_draw_hollow_rings_that_brighten_on_hover() {
    let ctx = egui::Context::default();
    let mut battle = Battle::new(true);
    let mut ui = Interface::default();
    let tile = WallEquipment::tiles().next().unwrap();
    let center = Pos2::new(300., 200.);
    let rings = |battle: &Battle, ui: &Interface| {
        let mut output = ctx.run_ui(Default::default(), |root| {
            let map_pos = |point: Vec2| {
                let offset = point - tile.center();
                center + vec2(offset.x, -offset.y)
            };
            draw_markers(root.painter(), battle, ui, map_pos);
        });
        output.textures_delta.clear();
        output
            .shapes
            .into_iter()
            .filter_map(|shape| match shape.shape {
                egui::Shape::Circle(circle) if circle.center == center => Some(circle),
                _ => None,
            })
            .collect::<Vec<_>>()
    };

    let idle = rings(&battle, &ui);
    assert_eq!(idle.len(), 2);
    assert!(idle.iter().all(|ring| ring.fill == Color32::TRANSPARENT));
    ui.hovered = Some(FortTarget::WallBuild(tile));
    let hovered = rings(&battle, &ui);
    assert!(hovered[1].radius > idle[1].radius);
    assert!(hovered[1].stroke.color.a() > idle[1].stroke.color.a());

    assert!(battle.place_wall_equipment(WallEquipment::Watchtower, tile));
    assert!(rings(&battle, &ui).is_empty());
}

use std::borrow::Cow;

use crate::combat::orders::FortOrder;
use bevy::prelude::Vec2;
use bevy_egui::egui::{
    self, Align2, Color32, FontId, Id, Pos2, Rect, RichText, Stroke, StrokeKind, vec2,
};

use super::{
    DETAIL_POPOVER_WIDTH, Glyph, PurchaseBlocker, TOUCH_POPOVER_WIDTH, WALL_DANGER,
    currency_amount, glyph, icon_button, row_surface, searchlight, sell_button, within_popover,
};
use crate::{
    combat::{Battle, EngineeringBlocker, Phase, WallEquipment, WallTile, Watchtower},
    outposts::fort::FortTarget,
    ui::{
        assets::EngineeringArt,
        interface::{ACCENT, INK, Interface, MUTED, window_frame},
        mobile,
    },
};

const TOWER_DESCRIPTION: &str =
    "Extends night vision and mounted weapon range. Two soldiers hold the tower.";

pub(super) fn draw_markers(
    painter: &egui::Painter,
    battle: &Battle,
    ui: &Interface,
    map_pos: impl Fn(Vec2) -> Pos2,
) {
    if battle.phase != Phase::Day || ui.placement.is_some() {
        return;
    }
    let radius = (8.5 / ui.map_scale).clamp(5.5, 11.);
    for tile in WallEquipment::tiles() {
        let target = FortTarget::WallBuild(tile);
        if !target.accessible(battle) {
            continue;
        }
        let center = map_pos(battle.wall_build_position(tile));
        let highlighted = ui.hovered == Some(target)
            || ui.selected == Some(target)
            || ui
                .engineering_popover
                .is_some_and(|(open, _)| open == target);
        let (radius, width, tint) = if highlighted {
            (radius + 1.5, 2., Color32::from_rgb(255, 223, 159))
        } else {
            (radius, 1.6, Color32::from_rgb(231, 188, 119))
        };
        painter.circle(
            center,
            radius,
            Color32::from_rgba_unmultiplied(30, 25, 20, 220),
            Stroke::new(width + 2., Color32::from_black_alpha(200)),
        );
        painter.circle_stroke(center, radius, Stroke::new(width, tint));
        glyph(painter, center, Glyph::Plus, tint, radius / 14.);
    }
}

pub(super) fn draw(ctx: &egui::Context, vp: Rect, battle: &mut Battle, ui: &mut Interface) {
    let screen_pos = |target| {
        let position = match target {
            FortTarget::WallBuild(tile) => battle.wall_build_position(tile),
            FortTarget::Watchtower(tile) => battle.watchtower_position(tile),
            FortTarget::Searchlight(tile) => battle.searchlight(tile)?.position(),
            FortTarget::Trap(id) => battle.trap(id)?.pos,
            _ => return None,
        };
        let offset = (position - ui.map_center) / ui.map_scale;
        Some(vp.center() + vec2(offset.x, -offset.y))
    };
    let target = match ui.selected {
        Some(target @ FortTarget::Searchlight(_)) => Some(target),
        Some(target) if ui.touch_input => Some(target),
        None if !ui.touch_input => ui
            .hovered
            .filter(|&target| screen_pos(target).is_some())
            .or_else(|| {
                let (target, panel) = ui.engineering_popover?;
                let pointer = ctx.pointer_hover_pos()?;
                within_popover(pointer, screen_pos(target)?, panel, 17.).then_some(target)
            }),
        _ => None,
    };
    ui.engineering_popover = None;
    let Some(target) = target.filter(|&target| target.accessible(battle)) else {
        return;
    };
    let Some(anchor) = screen_pos(target) else {
        return;
    };
    if !ui.touch_input && !vp.contains(anchor) {
        return;
    }
    let selected = ui.selected == Some(target);

    let max_width = if matches!(target, FortTarget::WallBuild(_)) {
        242.
    } else if ui.touch_input {
        TOUCH_POPOVER_WIDTH
    } else {
        DETAIL_POPOVER_WIDTH
    };
    let width = (vp.width() - 2. * mobile::INSET).min(max_width);
    let area = egui::Area::new(Id::new(("engineering-popover", target)))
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
                FortTarget::Watchtower(_) | FortTarget::Searchlight(_) | FortTarget::Trap(_) => {
                    equipment_details(view, battle, ui, target);
                }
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
    if target.accessible(battle) && (!selected || ui.selected == Some(target)) {
        ui.engineering_popover = Some((target, result.response.rect));
    }
}

fn equipment_details(
    view: &mut egui::Ui,
    battle: &mut Battle,
    ui: &mut Interface,
    target: FortTarget,
) {
    let (name, art, description, sale) = match target {
        FortTarget::Watchtower(tile) => (
            WallEquipment::Watchtower.name(),
            EngineeringArt::Tower,
            Cow::Borrowed(TOWER_DESCRIPTION),
            Some((Watchtower::SELL_VALUE, FortOrder::SellWatchtower(tile))),
        ),
        FortTarget::Searchlight(_) => (
            WallEquipment::Searchlight.name(),
            EngineeringArt::Searchlight,
            Cow::Owned(searchlight::description(battle)),
            None,
        ),
        FortTarget::Trap(id) => {
            let Some(trap) = battle.trap(id) else { return };
            let kind = trap.kind;
            (
                kind.name(),
                kind.into(),
                Cow::Borrowed(kind.description()),
                Some((kind.sell_value(), FortOrder::SellTrap(id))),
            )
        }
        _ => return,
    };
    let label = view
        .horizontal(|view| {
            let label = view.label(RichText::new(name).size(16.).strong());
            view.with_layout(egui::Layout::right_to_left(egui::Align::Center), |view| {
                if battle.phase == Phase::Day
                    && let Some((refund, order)) = sale
                    && sell_button(view, refund, ui.touch_input)
                    && battle.issue_fort(order)
                {
                    ui.selected = None;
                }
                if ui.selected == Some(target) {
                    let size = if ui.touch_input {
                        mobile::TAP_HEIGHT
                    } else {
                        23.
                    };
                    if icon_button(view, Glyph::Close, "Close", size) {
                        ui.selected = None;
                    }
                }
            });
            label.id
        })
        .inner;
    view.horizontal(|view| {
        let (rect, _) = view.allocate_exact_size(vec2(40., 38.), egui::Sense::hover());
        equipment_image(view, ui, art, rect.center(), 38.);
        view.add(egui::Label::new(RichText::new(description).size(12.).color(MUTED)).wrap());
    });
    if let FortTarget::Searchlight(tile) = target {
        view.separator();
        searchlight::power_controls(view, battle, Some(tile), label);
    }
}

pub(super) fn equipment_image(
    view: &egui::Ui,
    ui: &Interface,
    art: EngineeringArt,
    center: Pos2,
    size: f32,
) {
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
        Some(EngineeringBlocker::TowerCrew(needed)) => Some(PurchaseBlocker::Resources(format!(
            "Need {needed} more {}",
            if needed == 1 { "soldier" } else { "soldiers" }
        ))),
        Some(_) => Some(PurchaseBlocker::Unavailable("Slot unavailable")),
        None => None,
    };
    let enabled = blocker.is_none();
    let short_on_resources = matches!(blocker, Some(PurchaseBlocker::Resources(_)));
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
        if enabled || short_on_resources {
            INK
        } else {
            MUTED
        },
    );
    let price_color = if enabled {
        ACCENT
    } else if short_on_resources {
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
        WallEquipment::Searchlight => searchlight::description(battle),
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
    use crate::outposts::research::Research;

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
    assert!(ui.engineering_popover.is_none());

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
        ui.engineering_popover
    );
    click(&mut battle, &mut ui, labels[light.name()]);
    assert!(battle.searchlight(light_tile).is_some());
    assert_eq!(battle.scrap, scrap - light.cost());
    assert!(ui.selected.is_none());

    let light_pos = battle.searchlight(light_tile).unwrap().position();
    ui.selected = FortTarget::at(&battle, light_pos, false);
    assert_eq!(ui.selected, Some(FortTarget::Searchlight(light_tile)));
    frame(&mut battle, &mut ui, vec![]);
    let details = frame(&mut battle, &mut ui, vec![]);
    assert!(details.contains_key(&searchlight::description(&battle)));
    assert!(details.contains_key("Standard"));
    ui.selected = None;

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
fn placed_trap_popover_shows_its_details_and_sells_only_that_trap() {
    use crate::combat::{FORT, TrapKind};
    use egui::{Event, Modifiers, PointerButton, RawInput, Shape};

    for (touch, size, kind, expected_width) in [
        (false, [760., 460.], TrapKind::Mine, DETAIL_POPOVER_WIDTH),
        (true, [390., 844.], TrapKind::Fire, TOUCH_POPOVER_WIDTH),
    ] {
        let ctx = egui::Context::default();
        let viewport = Rect::from_min_size(Pos2::ZERO, size.into());
        let anchor = viewport.center();
        let mut battle = Battle::new(true);
        let pos = Vec2::new(0., -FORT - 66.);
        let pit = Vec2::new(0., FORT + 66.);
        assert!(battle.place_trap(kind, pos));
        assert!(battle.place_trap(TrapKind::Pit, pit));
        let [id, other] = [battle.traps[0].id, battle.traps[1].id];
        let target = FortTarget::at(&battle, pos, false);
        assert_eq!(target, Some(FortTarget::Trap(id)));
        let (scrap, fuel) = (battle.scrap, battle.fuel);
        let art_id = egui::TextureId::User(1);
        let mut ui = Interface::default();
        ui.touch_input = touch;
        ui.map_center = pos;
        ui.engineering_textures[EngineeringArt::from(kind) as usize] =
            Some(egui::load::SizedTexture::new(art_id, [48., 48.]));
        if touch {
            ui.selected = target;
        } else {
            ui.hovered = target;
        }

        let frame = |battle: &mut Battle, ui: &mut Interface, events| {
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(viewport),
                    events,
                    ..Default::default()
                },
                |root| draw(root.ctx(), viewport, battle, ui),
            );
            output.textures_delta.clear();
            output.shapes
        };
        frame(&mut battle, &mut ui, vec![Event::PointerMoved(anchor)]);
        let shapes = frame(&mut battle, &mut ui, vec![]);
        let text_shape = |label| {
            shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    Shape::Text(text) if text.galley.text() == label => Some(text),
                    _ => None,
                })
                .unwrap()
        };
        let sell = text_shape("Sell").visual_bounding_rect().center();
        let sell_button = shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                Shape::Rect(shape) if shape.rect.width() == 57. && shape.rect.contains(sell) => {
                    Some(shape.rect)
                }
                _ => None,
            })
            .unwrap();
        let description = text_shape(kind.description());
        let panel = ui.engineering_popover.unwrap().1;
        assert!((panel.width() - expected_width).abs() <= 1., "{panel:?}");
        assert!((panel.right() - sell_button.right() - 10.).abs() <= 1.);
        assert!((sell_button.top() - panel.top() - 10.).abs() <= 1.);
        assert!(sell_button.bottom() < description.visual_bounding_rect().top());
        assert!(panel.contains_rect(description.visual_bounding_rect()));
        if kind == TrapKind::Mine {
            assert!(description.galley.rows.len() > 1);
        }
        assert!(shapes.iter().any(|clipped| {
            matches!(&clipped.shape, Shape::Rect(rect) if rect.fill_texture_id() == art_id)
        }));

        ui.hovered = None;
        if !touch {
            let gap = anchor.lerp(panel.clamp(anchor), 0.5);
            frame(&mut battle, &mut ui, vec![Event::PointerMoved(gap)]);
            assert!(ui.engineering_popover.is_some());
        }
        frame(&mut battle, &mut ui, vec![Event::PointerMoved(sell)]);
        for pressed in [true, false] {
            frame(
                &mut battle,
                &mut ui,
                vec![Event::PointerButton {
                    pos: sell,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }],
            );
        }
        assert_eq!(battle.traps.len(), 1);
        assert_eq!(battle.traps[0].id, other);
        assert!(battle.can_place_trap(kind, pos));
        assert!(ui.engineering_popover.is_none() && ui.selected.is_none());
        assert!(!battle.issue_fort(FortOrder::SellTrap(id)));
        assert_eq!(battle.scrap, scrap + kind.cost()[0] / 2);
        assert_eq!(battle.fuel, fuel);

        battle.start_night();
        assert_eq!(FortTarget::at(&battle, pit, false), None);
        assert!(!battle.issue_fort(FortOrder::SellTrap(other)));
        assert_eq!(battle.traps.len(), 1);
    }
}

#[cfg(test)]
#[test]
fn open_slots_draw_add_markers_that_brighten_on_hover() {
    use egui::Shape;

    let ctx = egui::Context::default();
    let mut battle = Battle::new(true);
    let mut ui = Interface::default();
    let tile = WallEquipment::tiles().next().unwrap();
    let center = Pos2::new(300., 200.);
    let marker = |battle: &Battle, ui: &Interface| {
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
            .map(|shape| shape.shape)
            .filter(|shape| shape.visual_bounding_rect().center() == center)
            .collect::<Vec<_>>()
    };

    let idle = marker(&battle, &ui);
    let [
        Shape::Circle(backing),
        Shape::Circle(outline),
        Shape::Path(horizontal),
        Shape::Path(vertical),
    ] = idle.as_slice()
    else {
        panic!("expected a filled ring with a plus sign");
    };
    assert!(backing.fill.a() > 0);
    assert_eq!(horizontal.points[0].y, horizontal.points[1].y);
    assert_eq!(vertical.points[0].x, vertical.points[1].x);

    ui.hovered = Some(FortTarget::WallBuild(tile));
    let hovered = marker(&battle, &ui);
    let Shape::Circle(highlight) = &hovered[1] else {
        panic!("expected a highlighted outline");
    };
    assert!(highlight.radius > outline.radius);
    assert!(highlight.stroke.color.g() > outline.stroke.color.g());

    assert!(battle.place_wall_equipment(WallEquipment::Watchtower, tile));
    assert!(marker(&battle, &ui).is_empty());
}

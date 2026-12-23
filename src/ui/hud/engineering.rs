use crate::combat::orders::FortOrder;
use bevy::prelude::Vec2;
use bevy_egui::egui::{
    self, Align2, Color32, FontId, Id, Pos2, Rect, RichText, Stroke, StrokeKind, vec2,
};

use super::{
    DETAIL_POPOVER_WIDTH, DETAIL_SEPARATOR_SPACING, Glyph, PurchaseBlocker, TOUCH_POPOVER_WIDTH,
    WALL_DANGER, currency_amount, day_panel_transform, detail_stats, glyph, icon_button,
    map_build_popover, row_surface, scaled_panel, searchlight, sell_button, speaker, trap_trigger,
    within_build_popover, within_popover, within_popover_path,
};
use crate::{
    combat::{
        Battle, DamageKind, EngineeringBlocker, FIRE_TRAP_DAMAGE_PER_SECOND, FIRE_TRAP_DURATION,
        FIRE_TRAP_RADIUS, MINE_BLAST_RADIUS, MINE_DAMAGE, PIT_DAMAGE, PIT_SLOW_DURATION, Phase,
        SHOCK_TRAP_DAMAGE, SHOCK_TRAP_RADIUS, SHOCK_TRAP_SLOW_DURATION, Searchlight, SonicSpeaker,
        Trap, TrapKind, WallEquipment, WallTile, Watchtower, world_to_meters,
    },
    outposts::fort::FortTarget,
    ui::{
        assets::EngineeringArt,
        interface::{ACCENT, INK, Interface, MUTED, scrollbar_cursor, window_frame},
        mobile,
    },
};

const TOWER_DESCRIPTION: &str =
    "Extends night vision and mounted weapon range. Two soldiers hold the tower.";
const MARKER_HIGHLIGHT: f32 = 1.5;
const MARKER_HIGHLIGHT_STROKE: f32 = 2.;

fn build_marker_radius(map_scale: f32) -> f32 {
    (8.5 / map_scale).clamp(5.5, 11.)
}

pub(super) fn draw_markers(
    painter: &egui::Painter,
    battle: &Battle,
    ui: &Interface,
    map_pos: impl Fn(Vec2) -> Pos2,
) {
    if battle.phase != Phase::Day || ui.editing_traps() {
        return;
    }
    let radius = build_marker_radius(ui.map_scale);
    for tile in WallEquipment::tiles() {
        let target = FortTarget::WallBuild(tile);
        if !target.accessible(battle) {
            continue;
        }
        let center = map_pos(tile.center());
        let highlighted = ui.hovered == Some(target)
            || ui.selected == Some(target)
            || ui
                .engineering_popover
                .is_some_and(|(open, _)| open == target);
        let (radius, width, tint) = if highlighted {
            (
                radius + MARKER_HIGHLIGHT,
                MARKER_HIGHLIGHT_STROKE,
                Color32::from_rgb(255, 223, 159),
            )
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
    let transform = day_panel_transform(vp, battle.phase, ui.touch_input);
    let screen_pos = |target| {
        let position = match target {
            FortTarget::WallBuild(tile) => tile.center(),
            FortTarget::Watchtower(tile) => WallEquipment::Watchtower.position(tile),
            FortTarget::Searchlight(tile) => battle.searchlight(tile)?.position(),
            FortTarget::Speaker(tile) => battle.speaker(tile)?.position(),
            FortTarget::Trap(id) => battle.trap(id)?.pos,
            _ => return None,
        };
        let offset = (position - ui.map_center) / ui.map_scale;
        Some(vp.center() + vec2(offset.x, -offset.y))
    };
    let map_radius = |target| match target {
        FortTarget::WallBuild(_) => Some(
            build_marker_radius(ui.map_scale)
                + MARKER_HIGHLIGHT
                + (MARKER_HIGHLIGHT_STROKE + 2.) * 0.5,
        ),
        FortTarget::Trap(id) => Some(battle.trap(id)?.kind.footprint() / ui.map_scale),
        _ => None,
    };
    let target = match ui.selected {
        Some(target) if ui.touch_input => Some(target),
        None if !ui.touch_input => {
            let previous = ui.engineering_popover.and_then(|(target, panel)| {
                let anchor = screen_pos(target)?;
                let pointer = ctx.pointer_hover_pos()?;
                let inside = match target {
                    FortTarget::WallBuild(_) => {
                        within_build_popover(pointer, anchor, panel, transform.scaling)
                    }
                    FortTarget::Trap(_) => {
                        let bounds = Rect::from_center_size(
                            anchor,
                            egui::Vec2::splat(2. * map_radius(target)?),
                        );
                        panel.contains(pointer)
                            || (ui.hovered.is_none()
                                && (within_build_popover(
                                    pointer,
                                    anchor,
                                    panel,
                                    transform.scaling,
                                ) || within_popover_path(pointer, bounds, panel)))
                    }
                    _ => within_popover(pointer, anchor, panel, 17. * transform.scaling),
                };
                (inside && target.accessible(battle)).then_some(target)
            });
            previous
                .filter(|target| matches!(target, FortTarget::WallBuild(_) | FortTarget::Trap(_)))
                .or_else(|| ui.hovered.filter(|&target| screen_pos(target).is_some()))
                .or(previous)
        }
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
    let to_local = transform.inverse();
    let local_vp = to_local * vp;
    let anchor = to_local * anchor;

    let max_width = if matches!(target, FortTarget::WallBuild(_)) {
        242.
    } else if ui.touch_input {
        TOUCH_POPOVER_WIDTH
    } else {
        DETAIL_POPOVER_WIDTH
    };
    let width = (local_vp.width() - 2. * mobile::INSET).min(max_width);
    let area = egui::Area::new(Id::new(("engineering-popover", target)))
        .order(egui::Order::Foreground)
        .default_size([width, 118.]);
    let area = scaled_panel(ctx, area, transform, vp.shrink(5. * transform.scaling));
    let (area, stacked_height) = if ui.touch_input {
        let bottom = if battle.phase == Phase::Night {
            60.
        } else {
            mobile::INSET
        };
        (area.anchor(Align2::CENTER_BOTTOM, [0., -bottom]), None)
    } else if let Some(radius) = map_radius(target) {
        map_build_popover(
            area,
            local_vp,
            anchor,
            egui::Vec2::splat(radius / transform.scaling),
            width,
        )
    } else {
        let x = if anchor.x + width + 28. <= local_vp.right() {
            anchor.x + 23.
        } else {
            anchor.x - width - 23.
        };
        (
            area.fixed_pos(Pos2::new(x, (anchor.y - 30.).max(local_vp.top() + 8.))),
            None,
        )
    };
    let result = area.show(ctx, |view| {
        window_frame().inner_margin(9).show(view, |view| {
            view.set_width(width - 20.);
            let mut contents = |view: &mut egui::Ui| match target {
                FortTarget::Watchtower(_)
                | FortTarget::Searchlight(_)
                | FortTarget::Speaker(_)
                | FortTarget::Trap(_) => {
                    equipment_details(view, battle, ui, target);
                }
                FortTarget::WallBuild(tile) => {
                    for equipment in WallEquipment::ALL {
                        if build_row(view, battle, ui, equipment, tile) {
                            ui.selected = None;
                            break;
                        }
                    }
                }
                _ => {}
            };
            if let Some(height) = stacked_height {
                let scroll = egui::ScrollArea::vertical()
                    .max_height(height)
                    .show(view, contents);
                scrollbar_cursor(view, scroll);
            } else {
                contents(view);
            }
        });
    });
    if target.accessible(battle) && (!selected || ui.selected == Some(target)) {
        ui.engineering_popover = Some((target, transform * result.response.rect));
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
            TOWER_DESCRIPTION,
            Some((Watchtower::SELL_VALUE, FortOrder::SellWatchtower(tile))),
        ),
        FortTarget::Searchlight(tile) => (
            WallEquipment::Searchlight.name(),
            EngineeringArt::Searchlight,
            searchlight::DESCRIPTION,
            Some((Searchlight::SELL_VALUE, FortOrder::SellSearchlight(tile))),
        ),
        FortTarget::Speaker(tile) => (
            WallEquipment::SonicSpeaker.name(),
            EngineeringArt::SonicSpeaker,
            speaker::DESCRIPTION,
            Some((SonicSpeaker::SELL_VALUE, FortOrder::SellSpeaker(tile))),
        ),
        FortTarget::Trap(id) => {
            let Some(trap) = battle.trap(id) else { return };
            let kind = trap.kind;
            (
                kind.name(),
                kind.into(),
                kind.description(),
                Some((trap.sell_value(), FortOrder::SellTrap(id))),
            )
        }
        _ => return,
    };
    view.horizontal(|view| {
        view.label(RichText::new(name).size(16.).strong());
        view.with_layout(egui::Layout::right_to_left(egui::Align::Center), |view| {
            if battle.phase == Phase::Day
                && let Some((refund, order)) = sale
                && sell_button(view, refund, ui.touch_input)
                && battle.issue_fort(order)
            {
                ui.selected = None;
            }
            if ui.selected == Some(target)
                && (!ui.touch_input || matches!(target, FortTarget::Trap(_)))
            {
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
    });
    view.horizontal(|view| {
        let (rect, _) = view.allocate_exact_size(vec2(40., 38.), egui::Sense::hover());
        equipment_image(view, ui, art, rect.center(), 38.);
        view.add(egui::Label::new(RichText::new(description).size(12.).color(MUTED)).wrap());
    });
    match target {
        FortTarget::Searchlight(tile) => {
            view.add(egui::Separator::default().spacing(DETAIL_SEPARATOR_SPACING));
            searchlight::power_controls(view, battle, Some(tile));
        }
        FortTarget::Speaker(tile) => {
            view.add(egui::Separator::default().spacing(DETAIL_SEPARATOR_SPACING));
            speaker::power_controls(view, battle, Some(tile));
        }
        FortTarget::Trap(id) => {
            let Some(trap) = battle.trap(id) else { return };
            let kind = trap.kind;
            let setting = battle.trap_trigger(kind).and_then(|current| {
                view.add(egui::Separator::default().spacing(DETAIL_SEPARATOR_SPACING));
                trap_trigger::trigger_controls(view, current, ui.touch_input)
            });
            view.add(egui::Separator::default().spacing(DETAIL_SEPARATOR_SPACING));
            trap_stats(view, battle, trap);
            if let Some(trigger) = setting {
                battle.issue_fort(FortOrder::TrapTrigger(kind, trigger));
            }
        }
        _ => {}
    }
}

fn trap_stats(view: &mut egui::Ui, battle: &Battle, trap: &Trap) {
    let radius = |world_units| format!("{:.1} m radius", world_to_meters(world_units));
    let slow = |duration| format!("{duration}s slow");
    let uses = || {
        let charges = trap.charges;
        let unit = if charges == 1 { "use" } else { "uses" };
        format!("{charges} {unit} left")
    };
    match trap.kind {
        TrapKind::Mine => {
            let damage = MINE_DAMAGE * battle.weapon_damage_bonus(DamageKind::Explosive);
            detail_stats(
                view,
                &[(
                    Glyph::Damage,
                    &format!("{damage:.0} max damage"),
                    "Damage is highest at the center and drops to half at the edge. Armor and shields reduce it further.",
                )],
                &[
                    (Glyph::Group, &radius(MINE_BLAST_RADIUS), "Blast radius"),
                    (Glyph::Trap, &uses(), "Remaining uses"),
                ],
            );
        }
        TrapKind::Fire => detail_stats(
            view,
            &[
                (
                    Glyph::Damage,
                    &format!("{FIRE_TRAP_DAMAGE_PER_SECOND} damage/s"),
                    "Damage per second to burning enemies",
                ),
                (
                    Glyph::Clock,
                    &format!("{FIRE_TRAP_DURATION}s fire"),
                    "How long the fire stays on the ground",
                ),
            ],
            &[
                (Glyph::Group, &radius(FIRE_TRAP_RADIUS), "Burn area radius"),
                (Glyph::Trap, &uses(), "Remaining uses"),
            ],
        ),
        TrapKind::Shock => detail_stats(
            view,
            &[
                (
                    Glyph::Damage,
                    &format!("{SHOCK_TRAP_DAMAGE} damage"),
                    "Damage",
                ),
                (
                    Glyph::Clock,
                    &slow(SHOCK_TRAP_SLOW_DURATION),
                    "Slow duration",
                ),
            ],
            &[
                (Glyph::Group, &radius(SHOCK_TRAP_RADIUS), "Shock radius"),
                (Glyph::Trap, &uses(), "Remaining uses"),
            ],
        ),
        TrapKind::Pit => detail_stats(
            view,
            &[
                (Glyph::Damage, &format!("{PIT_DAMAGE} damage"), "Damage"),
                (Glyph::Clock, &slow(PIT_SLOW_DURATION), "Slow duration"),
            ],
            &[(
                Glyph::Trap,
                &format!("{}/{} points", trap.charges, trap.kind.charges()),
                "Remaining pit capacity",
            )],
        ),
        TrapKind::Stakes | TrapKind::MetalBarrier | TrapKind::StoneBarrier => {
            let health = trap.barrier_health().ceil();
            let max = trap.kind.barrier_max_health().unwrap();
            detail_stats(
                view,
                &[(
                    Glyph::Health,
                    &format!("{health:.0}/{max:.0} health"),
                    "Remaining barrier health",
                )],
                &[],
            );
        }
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
        WallEquipment::SonicSpeaker => EngineeringArt::SonicSpeaker,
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
        WallEquipment::Watchtower => TOWER_DESCRIPTION,
        WallEquipment::Searchlight => searchlight::DESCRIPTION,
        WallEquipment::SonicSpeaker => speaker::DESCRIPTION,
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
fn wall_picker_tracks_the_circle_and_stays_open_to_build_a_searchlight() {
    use crate::outposts::research::Research;
    use egui::{Event, Modifiers, PointerButton, RawInput};

    let viewport = Rect::from_min_size(Pos2::ZERO, vec2(920., 660.));
    let tile = WallEquipment::tiles().next().unwrap();
    let target = FortTarget::WallBuild(tile);
    for (anchor_x, direction) in [(220., 1.), (720., -1.)] {
        let ctx = egui::Context::default();
        let anchor = Pos2::new(anchor_x, 160.);
        let mut battle = Battle::new(true);
        battle.mark_researched(Research::SearchlightDesign);
        battle.scrap = 200;
        let mut ui = Interface::default();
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
            ui.engineering_popover
        };

        for scale in [0.52, 1., 2.45] {
            ui.map_scale = scale;
            ui.map_center = tile.center()
                - Vec2::new(
                    anchor.x - viewport.center().x,
                    viewport.center().y - anchor.y,
                ) * scale;
            ui.hovered = Some(target);
            frame(&mut battle, &mut ui, vec![Event::PointerMoved(anchor)]);
            let (_, panel) = frame(&mut battle, &mut ui, vec![]).unwrap();
            let edge = panel.clamp(anchor);
            assert_eq!((edge.x - anchor.x).signum(), direction);
            let radius = build_marker_radius(scale) + 3.5;
            assert!(((edge.x - anchor.x).abs() - radius - super::MAP_POPOVER_GAP).abs() < 1.);
        }

        let (_, panel) = ui.engineering_popover.unwrap();
        let edge = panel.clamp(anchor);
        let gap = Pos2::new(edge.x - direction * 2., anchor.y + 32.);
        let searchlight_row = Pos2::new(panel.center().x, panel.bottom() - 75.);
        assert!(!panel.contains(gap));
        ui.hovered = None;
        assert!(frame(&mut battle, &mut ui, vec![Event::PointerMoved(Pos2::ZERO)]).is_none());
        ui.hovered = Some(target);
        frame(&mut battle, &mut ui, vec![Event::PointerMoved(anchor)]);
        ui.hovered = None;
        for pointer in [gap, searchlight_row] {
            let (open, _) =
                frame(&mut battle, &mut ui, vec![Event::PointerMoved(pointer)]).unwrap();
            assert_eq!(open, target);
        }
        for pressed in [true, false] {
            frame(
                &mut battle,
                &mut ui,
                vec![Event::PointerButton {
                    pos: searchlight_row,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }],
            );
        }
        assert!(battle.searchlight(tile).is_some());
        assert_eq!(battle.scrap, 200 - WallEquipment::Searchlight.cost());
    }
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
    let [sonic, light, tower] = WallEquipment::ALL;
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
        ui.map_center = tile.center();
        ui.hovered = FortTarget::at(battle, ui.map_center, false);
        assert_eq!(ui.hovered, Some(FortTarget::WallBuild(tile)));
        frame(battle, ui, vec![egui::Event::PointerMoved(anchor)]);
        frame(battle, ui, vec![])
    };

    battle.scrap = 0;
    let labels = hover(&mut battle, &mut ui, tower_tile);
    assert!(labels.contains_key("Requires Guard towers"));
    assert!(labels.contains_key("Requires Searchlight"));
    assert!(labels.contains_key("Requires Sonic speaker"));
    click(&mut battle, &mut ui, labels[tower.name()]);
    click(&mut battle, &mut ui, labels[light.name()]);
    assert_eq!(battle.watchtowers().count(), 0);
    assert_eq!(battle.searchlights().count(), 0);

    battle.mark_researched(Research::GuardTowers);
    let labels = hover(&mut battle, &mut ui, tower_tile);
    assert!(labels.contains_key("Not enough scrap"));

    battle.scrap = 200;
    let labels = hover(&mut battle, &mut ui, tower_tile);
    click(&mut battle, &mut ui, labels[tower.name()]);
    assert_eq!(battle.watchtowers().next().unwrap().tile, tower_tile);
    assert_eq!(battle.scrap, 200 - tower.cost());
    assert!(ui.engineering_popover.is_none());

    ui.map_center = tower.position(tower_tile);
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
    battle.mark_researched(Research::SearchlightDesign);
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
    assert!(details.contains_key(searchlight::DESCRIPTION));
    assert!(details.contains_key("Standard"));
    assert!(details["Sell"].x > details[light.name()].x);

    ui.touch_input = false;
    ui.selected = None;
    ui.map_center = light_pos;
    ui.hovered = Some(FortTarget::Searchlight(light_tile));
    frame(
        &mut battle,
        &mut ui,
        vec![egui::Event::PointerMoved(anchor)],
    );
    let details = frame(&mut battle, &mut ui, vec![]);
    assert!(details["Sell"].x > details[light.name()].x);
    click(&mut battle, &mut ui, details["Sell"]);
    assert!(battle.searchlight(light_tile).is_none());
    assert!(battle.wall_equipment_slot_open(light_tile));
    assert!(ui.engineering_popover.is_none());
    assert!(!battle.issue_fort(FortOrder::SellSearchlight(light_tile)));
    assert_eq!(battle.scrap, scrap - light.cost() + Searchlight::SELL_VALUE);

    battle.mark_researched(Research::SonicSpeakerDesign);
    let speaker_tile = slots.next().unwrap();
    let labels = hover(&mut battle, &mut ui, speaker_tile);
    assert!(labels.contains_key(sonic.name()));
    click(&mut battle, &mut ui, labels[sonic.name()]);
    assert!(battle.speaker(speaker_tile).is_some());
    let pos = sonic.position(speaker_tile);
    assert_eq!(
        FortTarget::at(&battle, pos, false),
        Some(FortTarget::Speaker(speaker_tile))
    );
    ui.map_center = pos;
    ui.hovered = Some(FortTarget::Speaker(speaker_tile));
    frame(
        &mut battle,
        &mut ui,
        vec![egui::Event::PointerMoved(anchor)],
    );
    let details = frame(&mut battle, &mut ui, vec![]);
    assert!(details.contains_key("Speaker intensity"));
    assert!(details.contains_key("Standard"));
    assert!(details.contains_key("Sell"));
    click(&mut battle, &mut ui, details["Sell"]);
    assert!(battle.speaker(speaker_tile).is_none());

    assert!(battle.place_wall_equipment(light, light_tile));
    assert!(battle.place_wall_equipment(tower, tower_tile));
    battle.start_night();
    assert_eq!(battle.phase, Phase::Night);
    ui.touch_input = true;
    assert!(frame(&mut battle, &mut ui, vec![]).is_empty());

    ui.selected = Some(FortTarget::Searchlight(light_tile));
    frame(&mut battle, &mut ui, vec![]);
    let details = frame(&mut battle, &mut ui, vec![]);
    assert!(details.contains_key(searchlight::DESCRIPTION));
    assert!(!details.contains_key("Sell"));
    assert!(!battle.issue_fort(FortOrder::SellSearchlight(light_tile)));

    ui.selected = Some(FortTarget::Watchtower(tower_tile));
    frame(&mut battle, &mut ui, vec![]);
    let details = frame(&mut battle, &mut ui, vec![]);
    assert!(details.contains_key(TOWER_DESCRIPTION));
    assert!(!details.contains_key("Sell"));
}

#[cfg(test)]
#[test]
fn placed_trap_popover_shows_details_and_controls_by_phase() {
    use crate::{
        combat::{EnemySize, FORT, TrapTrigger},
        outposts::research::Research,
    };
    use egui::{Event, Modifiers, PointerButton, RawInput, Shape};

    for (kind, stats) in [
        (
            TrapKind::Mine,
            &["2400 max damage", "10.1 m radius", "1 use left"][..],
        ),
        (
            TrapKind::Fire,
            &["19 damage/s", "6.3 m radius", "6s fire", "12 uses left"],
        ),
        (
            TrapKind::Shock,
            &["36 damage", "6.8 m radius", "2.4s slow", "1 use left"],
        ),
        (TrapKind::Pit, &["28 damage", "4.5s slow", "30/30 points"]),
        (TrapKind::Stakes, &["125/125 health"]),
        (TrapKind::MetalBarrier, &["230/230 health"]),
    ] {
        let touch = kind == TrapKind::Fire;
        let (size, expected_width) = if touch {
            ([390., 844.], TOUCH_POPOVER_WIDTH)
        } else if kind == TrapKind::Pit {
            ([390., 460.], DETAIL_POPOVER_WIDTH)
        } else {
            ([760., 460.], DETAIL_POPOVER_WIDTH)
        };
        let ctx = egui::Context::default();
        let viewport = Rect::from_min_size(Pos2::ZERO, size.into());
        let anchor = viewport.center();
        let mut battle = Battle::new(true);
        if kind == TrapKind::MetalBarrier {
            battle.mark_researched(Research::MetalBarriers);
        }
        let pos = Vec2::new(0., -FORT - 66.);
        let pit = Vec2::new(0., FORT + 66.);
        assert!(battle.place_trap(kind, pos));
        assert!(battle.place_trap(TrapKind::Pit, pit));
        if kind == TrapKind::Shock {
            battle.traps[0].charges = 1;
        }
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
                |root| super::fort_popovers(root.ctx(), viewport, battle, ui),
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
        let stats_top = stats
            .iter()
            .map(|&stat| {
                let text = text_shape(stat);
                let bounds = text.visual_bounding_rect();
                assert!(panel.contains_rect(bounds) && !text.galley.elided, "{stat}");
                bounds.top()
            })
            .reduce(f32::min)
            .unwrap();
        let has_separator = |gap: std::ops::Range<f32>| {
            shapes.iter().any(|clipped| {
                matches!(
                    &clipped.shape,
                    Shape::LineSegment { points: [left, right], .. }
                        if left.y == right.y
                            && gap.contains(&left.y)
                            && panel.contains(*left)
                            && panel.contains(*right)
                            && right.x - left.x > 100.
                )
            })
        };

        let click = |battle: &mut Battle, ui: &mut Interface, pos| {
            frame(battle, ui, vec![Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                frame(
                    battle,
                    ui,
                    vec![Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    }],
                );
            }
        };
        ui.hovered = None;
        let description_bottom = description.visual_bounding_rect().bottom();
        if battle.trap_trigger(kind).is_some() {
            let title = text_shape("Minimum trigger size").visual_bounding_rect();
            assert!(has_separator(description_bottom..title.top()));
            for trigger in TrapTrigger::ALL {
                let button = text_shape(trigger.name()).visual_bounding_rect();
                assert!(title.bottom() < button.top() && panel.contains_rect(button));
                assert!(has_separator(button.bottom()..stats_top));
            }
            let medium = text_shape("Medium").visual_bounding_rect().center();
            if !touch {
                let edge_fraction = (panel.left() - anchor.x) / (medium.x - anchor.x);
                let gap = anchor.lerp(medium, edge_fraction * 0.9);
                assert!(!panel.contains(gap));
                frame(&mut battle, &mut ui, vec![Event::PointerMoved(gap)]);
                assert!(ui.engineering_popover.is_some());
            }
            click(&mut battle, &mut ui, medium);
            assert_eq!(
                battle.trap_trigger(kind),
                Some(TrapTrigger::AtLeast(EnemySize::Medium))
            );
            assert!(ui.engineering_popover.is_some());
        } else {
            assert!(has_separator(description_bottom..stats_top));
            assert!(!shapes.iter().any(|clipped| matches!(
                &clipped.shape,
                Shape::Text(text) if text.galley.text() == "Minimum trigger size"
            )));
        }
        click(&mut battle, &mut ui, sell);
        assert_eq!(battle.traps.len(), 1);
        assert_eq!(battle.traps[0].id, other);
        assert!(battle.can_place_trap(kind, pos));
        assert!(ui.engineering_popover.is_none() && ui.selected.is_none());
        assert!(!battle.issue_fort(FortOrder::SellTrap(id)));
        assert_eq!(battle.scrap, scrap + kind.cost()[0] / 2);
        assert_eq!(battle.fuel, fuel);

        assert!(battle.place_trap(kind, pos));
        let placed = battle.traps.last_mut().unwrap();
        if kind == TrapKind::Shock {
            placed.charges = 1;
        }
        let id = placed.id;
        battle.start_night();
        let target = FortTarget::at(&battle, pos, false);
        assert_eq!(target, Some(FortTarget::Trap(id)));
        if touch {
            ui.selected = target;
        } else {
            ui.hovered = target;
        }
        frame(&mut battle, &mut ui, vec![Event::PointerMoved(anchor)]);
        let night = frame(&mut battle, &mut ui, vec![]);
        let (open, panel) = ui.engineering_popover.unwrap();
        assert_eq!(Some(open), target);
        let labels: std::collections::BTreeMap<_, _> = night
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                Shape::Text(text) if panel.contains_rect(text.visual_bounding_rect()) => {
                    Some((text.galley.text(), text.visual_bounding_rect().center()))
                }
                _ => None,
            })
            .collect();
        for label in stats.iter().copied().chain([kind.name()]) {
            assert!(labels.contains_key(label), "{label}");
        }
        assert!(!labels.contains_key("Sell"));
        if battle.trap_trigger(kind).is_some() {
            assert!(labels.contains_key("Minimum trigger size"));
            for trigger in TrapTrigger::ALL {
                assert!(labels.contains_key(trigger.name()));
            }
            ui.hovered = None;
            click(&mut battle, &mut ui, labels["Large"]);
            assert_eq!(
                battle.trap_trigger(kind),
                Some(TrapTrigger::AtLeast(EnemySize::Large))
            );
        }
        assert!(!battle.issue_fort(FortOrder::SellTrap(other)));
        assert_eq!(battle.traps.len(), 2);

        battle.traps.retain(|trap| trap.id != id);
        frame(&mut battle, &mut ui, vec![]);
        assert!(ui.engineering_popover.is_none());
    }
}

#[cfg(test)]
#[test]
fn open_slots_draw_add_markers_that_brighten_on_hover() {
    use crate::outposts::research::Research;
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

    battle.mark_researched(Research::GuardTowers);
    assert!(battle.place_wall_equipment(WallEquipment::Watchtower, tile));
    assert!(marker(&battle, &ui).is_empty());
}

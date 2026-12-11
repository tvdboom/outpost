use crate::combat::orders::FortOrder;
use bevy::prelude::{Commands, NextState, Vec2};
use bevy_egui::egui::{
    self, Align2, Color32, FontId, Id, Pos2, Rect, RichText, Stroke, StrokeKind, emath::TSTransform,
};

use crate::{
    Screen,
    combat::{
        AntiAirMode, Battle, CAMP_MOUNT_COUNT, CannonRange, EnemySize, FIELD_MOUNTS_PER_SIDE,
        FiringSetting, Gun, GunSpec, MAX_FLAME_POWER, MAX_GUN_LEVEL, Mount, Phase, Rate, Resupply,
        Target, TrapKind, WALL_MOUNT_COUNT, WALL_MOUNTS_PER_SIDE, world_to_meters,
    },
    outposts::{
        expeditions::ExpeditionMovement,
        fort::{FortTarget, Site},
        research::Research,
    },
    ui::{
        audio::set_ui_click,
        controls::{HUD_BOTTOM, HUD_INSET},
        day,
        interface::{
            ACCENT, BORDER, DefeatView, INK, Interface, MUTED, PANEL, action, scrollbar_cursor,
            window_frame,
        },
        mobile,
        scene::visible_to_player,
    },
};

mod antenna;
mod defeat;
mod enemy;
mod engineering;
mod expedition;
mod fence;
pub(crate) mod purchase;
mod repair;
mod report;
pub(crate) mod research;
mod searchlight;
pub(crate) mod status;
pub(crate) mod trap_trigger;

use purchase::PurchaseBlocker;

const PAD: f32 = 18.;
const PANEL_INSET: f32 = HUD_INSET * 0.8;
pub(crate) const RIGHT_HUD_TOP: f32 = HUD_BOTTOM + 38.;
const NIGHT_BUTTON_HEIGHT: f32 = 61.;
const DETAIL_POPOVER_WIDTH: f32 = 264.;
const TOUCH_POPOVER_WIDTH: f32 = 350.;
const NIGHT_EDGE: Color32 = Color32::from_rgb(221, 165, 92);
const PRESS_FILL: Color32 = Color32::from_rgb(115, 77, 36);
const PRESS_EDGE: Color32 = Color32::from_rgb(255, 213, 147);
pub(crate) const WALL_DANGER: Color32 = Color32::from_rgb(226, 116, 87);

fn hud_transform(vp: Rect) -> TSTransform {
    let width = vp.width() / 1360.;
    let height = vp.height() / 850.;
    // Respond to either dimension while keeping the HUD usable on narrow or shallow windows.
    let scale = (width * height)
        .sqrt()
        .min(1.25 * width.min(height))
        .max(0.85);
    TSTransform::from_scaling(scale)
}

fn scaled_panel(
    ctx: &egui::Context,
    area: egui::Area,
    transform: TSTransform,
    bounds: Rect,
) -> egui::Area {
    ctx.set_transform_layer(area.layer(), transform);
    area.constrain_to(transform.inverse() * bounds)
        .fade_in(false)
}

pub fn draw(
    ctx: &egui::Context,
    vp: Rect,
    battle: &mut Battle,
    ui: &mut Interface,
    next: &mut NextState<Screen>,
    commands: &mut Commands,
) {
    if battle.phase == Phase::Lost {
        if ui.spectating() {
            status::draw(ctx, vp, battle, ui);
        }
        let Some(action) = defeat::draw(ctx, battle, ui) else {
            return;
        };
        match action {
            defeat::Action::Spectate => {
                ui.defeat = Some(DefeatView::Spectating);
                set_ui_click(ctx, false);
            }
            defeat::Action::Results => ui.escape(Phase::Lost),
            defeat::Action::Retry => {
                ui.retry_solo(battle, commands, next);
            }
            defeat::Action::MainMenu => {
                ui.leave_match(next);
            }
        }
        return;
    }

    let active = !ui.gameplay_blocked();
    let compact = mobile::compact(vp);
    if battle.phase != Phase::Day {
        ui.night_report_open = false;
    }
    let overview_open = ui.overview_open();
    let site_selected = matches!(ui.selected, Some(FortTarget::Site(_)));
    let inspector_open = compact && (site_selected || overview_open);
    if !inspector_open && (compact || ui.touch_input) && ui.reveal <= 0.18 {
        touch_toolbar(ctx, ui);
    }
    if !active || ui.selected.is_some() || ui.placement.is_some() || overview_open {
        ui.mount_popover = None;
    }
    if !active || site_selected || ui.placement.is_some() || overview_open {
        ui.antenna_popover = None;
        ui.repair_popover = None;
        ui.engineering_popover = None;
    }
    if active {
        let toast_bottom = expedition::return_toasts(ctx, vp, ui);
        if !overview_open {
            map_labels(ctx, vp, battle, ui);
        }
        if ui.enemy_overview_open {
            let solo_night =
                (battle.solo_opponent() == Some(crate::hive::Side::Hive)).then_some(battle.night);
            enemy::overview(ctx, vp, ui, solo_night);
        } else if ui.night_report_open {
            report::draw(ctx, vp, battle, ui);
        } else if let Some(FortTarget::Site(site)) =
            ui.selected.filter(|target| target.accessible(battle))
        {
            inspector(ctx, vp, battle, ui, site);
        } else {
            if ui.placement.is_none() {
                engineering::draw(ctx, vp, battle, ui);
                if ui.engineering_popover.is_some() {
                    ui.repair_popover = None;
                    ui.antenna_popover = None;
                    ui.mount_popover = None;
                } else {
                    repair::draw(ctx, vp, battle, ui);
                    if ui.repair_popover.is_none() {
                        antenna::draw(ctx, vp, battle, ui);
                    } else {
                        ui.antenna_popover = None;
                    }
                    if ui.antenna_popover.is_some() || ui.repair_popover.is_some() {
                        ui.mount_popover = None;
                    } else {
                        mount_popover(ctx, vp, battle, ui);
                    }
                }
            }
            if ui.expedition_toasts.is_empty()
                && let Some(animation) = ui.expedition_animations.front()
                && let ExpeditionMovement::Departure { route, jeep } = animation.movement
                && let Some(departure) = &battle.expeditions.routes[route as usize]
                && (jeep || animation.elapsed < expedition::FOOT_DEPARTURE_CALLOUT_SECS)
            {
                expedition::callout(ctx, route, departure.return_window(route, battle.night));
            }
        }
        if battle.phase == Phase::Day
            && (!compact
                || (!inspector_open
                    && ui.placement.is_none()
                    && ui.tapped_mount.is_none()
                    && !matches!(
                        ui.selected,
                        Some(
                            FortTarget::WallBuild(_)
                                | FortTarget::Watchtower(_)
                                | FortTarget::Searchlight(_)
                                | FortTarget::Trap(_)
                        )
                    )))
            && night_button(ctx, battle)
        {
            ui.begin_night(battle);
        }
        if !overview_open && !inspector_open && (!compact || ui.placement.is_none()) {
            battle_controls(ctx, battle, ui, toast_bottom);
        }
    }
    let action = if !inspector_open {
        status::draw(ctx, vp, battle, ui)
    } else {
        None
    };
    match action {
        Some(status::OverviewAction::Enemies) => {
            ui.toggle_enemy_overview();
            set_ui_click(ctx, ui.enemy_overview_open);
        }
        Some(status::OverviewAction::NightReport) => {
            ui.toggle_night_report();
            set_ui_click(ctx, ui.night_report_open);
        }
        None => (),
    }
    if active
        && !overview_open
        && battle.phase == Phase::Night
        && (!ctx.is_pointer_over_egui() || ui.touch_input)
    {
        draw_enemy_details(ctx, battle, ui);
    }
    ui.faction_game_menu(ctx, vp, battle, next);
}

pub(crate) fn draw_brood_overview(ctx: &egui::Context, vp: Rect, ui: &mut Interface) {
    enemy::overview(ctx, vp, ui, None);
}

pub(crate) fn draw_enemy_details(ctx: &egui::Context, battle: &Battle, ui: &Interface) -> bool {
    let Some(enemy) = ui.hovered_enemy.and_then(|id| {
        battle.enemies.iter().find(|enemy| {
            enemy.id == id && enemy.inspectable() && visible_to_player(battle, enemy.pos)
        })
    }) else {
        return false;
    };
    enemy::draw(ctx, enemy, ui.brood_texture, ui.touch_input);
    true
}

fn touch_details(ctx: &egui::Context, id: &str, width: f32, contents: impl FnOnce(&mut egui::Ui)) {
    let vp = ctx.content_rect();
    egui::Area::new(Id::new(id))
        .anchor(Align2::CENTER_BOTTOM, [0., -88.])
        .order(egui::Order::Foreground)
        .fade_in(false)
        .show(ctx, |view| {
            window_frame()
                .inner_margin(egui::Margin::same(10))
                .show(view, |view| {
                    view.set_width(width.min(vp.width() - 38.));
                    let scroll = egui::ScrollArea::vertical()
                        .max_height((vp.height() - 164.).max(95.))
                        .show(view, contents);
                    scrollbar_cursor(view, scroll);
                });
        });
}

fn touch_toolbar(ctx: &egui::Context, ui: &mut Interface) {
    let inset = mobile::INSET;
    egui::Area::new(Id::new("touch-toolbar"))
        .anchor(Align2::LEFT_TOP, [inset, inset])
        .order(egui::Order::Foreground)
        .fade_in(false)
        .show(ctx, |view| {
            view.spacing_mut().item_spacing.x = 6.;
            view.horizontal(|view| {
                if action(view, "Menu", true, false, 60., mobile::TAP_HEIGHT, 15.) {
                    ui.game_menu_open = !ui.game_menu_open;
                    set_ui_click(ctx, ui.game_menu_open);
                    ui.clear_touch_inspection();
                }
                if action(
                    view,
                    "Recenter",
                    !ui.gameplay_blocked(),
                    false,
                    80.,
                    mobile::TAP_HEIGHT,
                    15.,
                ) {
                    ui.recenter_map = true;
                    ui.clear_touch_inspection();
                }
            });
        });
}

pub(crate) fn night_button(ctx: &egui::Context, battle: &Battle) -> bool {
    let (label, status) = if battle.lan {
        let ready = battle.hive.as_ref().unwrap().ready;
        (
            if ready[battle.local_side.index()] {
                "Ready · Cancel"
            } else {
                "Ready for Night"
            },
            Some(if ready[battle.local_side.other().index()] {
                "Opponent is ready"
            } else {
                "Opponent is preparing"
            }),
        )
    } else {
        ("Begin Night", None)
    };
    let compact = mobile::compact(ctx.content_rect());
    let (inset, width, height) = if compact {
        (mobile::INSET, 180., 50.)
    } else {
        (PAD, 250., NIGHT_BUTTON_HEIGHT)
    };
    egui::Area::new(Id::new("begin-night"))
        .anchor(Align2::RIGHT_BOTTOM, [-inset, -inset])
        .fade_in(false)
        .show(ctx, |view| {
            if let Some(status) = status {
                view.set_width(width);
                view.vertical_centered(|view| {
                    view.label(
                        RichText::new(status)
                            .color(INK)
                            .background_color(crate::ui::interface::PANEL),
                    );
                });
            }
            let (rect, response) =
                view.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
            let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
            response
                .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
            let lit = response.hovered() || response.has_focus();
            let cut = |r: Rect| {
                vec![
                    r.left_top() + egui::vec2(13., 0.),
                    r.right_top(),
                    r.right_bottom() - egui::vec2(13., 0.),
                    r.left_bottom(),
                    r.left_bottom() - egui::vec2(0., r.height() - 13.),
                ]
            };
            let painter = view.painter();
            painter.add(egui::Shape::convex_polygon(
                cut(rect.translate(egui::vec2(0., 4.))),
                Color32::from_black_alpha(140),
                Stroke::NONE,
            ));
            let points = cut(rect);
            let mut mesh = egui::Mesh::default();
            let top = if lit {
                Color32::from_rgb(119, 70, 38)
            } else {
                Color32::from_rgb(79, 49, 34)
            };
            let bottom = if response.is_pointer_button_down_on() {
                top
            } else {
                Color32::from_rgb(38, 29, 24)
            };
            for point in &points {
                let blend = (point.y - rect.top()) / rect.height();
                mesh.colored_vertex(*point, top.lerp_to_gamma(bottom, blend));
            }
            for i in 1..4 {
                mesh.add_triangle(0, i, i + 1);
            }
            painter.add(mesh);
            let edge = if lit {
                Color32::from_rgb(255, 206, 132)
            } else {
                NIGHT_EDGE
            };
            let mut outline = points.clone();
            outline.push(points[0]);
            painter.add(egui::Shape::line(outline, Stroke::new(1.4, edge)));
            painter.text(
                rect.center() - egui::vec2(0., 1.),
                Align2::CENTER_CENTER,
                label,
                FontId::proportional(22.),
                INK,
            );
            response.clicked()
        })
        .inner
}

fn map_labels(ctx: &egui::Context, vp: Rect, battle: &Battle, ui: &Interface) {
    let painter = ctx.layer_painter(egui::LayerId::background());
    let map_pos = |point: Vec2| {
        let offset = (point - ui.map_center) / ui.map_scale;
        vp.center() + egui::vec2(offset.x, -offset.y)
    };
    engineering::draw_markers(&painter, battle, ui, map_pos);
    if ui.touch_input
        && battle.phase == Phase::Day
        && ui.placement.is_none()
        && ui.map_scale <= 2.45
    {
        for site in Site::ALL {
            let (pos, dims) = site.layout();
            map_tag(
                &painter,
                map_pos(pos - Vec2::Y * (dims.y * 0.5 - 8.)),
                site.map_name(),
                site.into(),
                11.,
            );
        }
        return;
    }
    let (center, label, icon, font_size) = match ui.hovered {
        Some(
            FortTarget::Mount(_)
            | FortTarget::WallBuild(_)
            | FortTarget::Watchtower(_)
            | FortTarget::Trap(_)
            | FortTarget::Antenna
            | FortTarget::Repair(_)
            | FortTarget::Searchlight(_),
        ) => return,
        Some(FortTarget::Site(site)) => {
            let (pos, dims) = site.layout();
            (
                map_pos(pos - Vec2::Y * (dims.y * 0.5 - 8.)),
                site.map_name(),
                site.into(),
                11.,
            )
        }
        None => return,
    };
    map_tag(&painter, center, label, icon, font_size);
}

pub(crate) fn map_tag(
    painter: &egui::Painter,
    center: Pos2,
    text: &str,
    icon: Glyph,
    font_size: f32,
) {
    let color = Color32::from_rgb(255, 218, 147);
    let scale = font_size / 13.;
    let label = painter.layout_no_wrap(text.to_owned(), FontId::proportional(font_size), color);
    let rect = Rect::from_center_size(
        center,
        egui::vec2(label.size().x + 35. * scale, 23. * scale),
    );
    painter.rect(rect, 4, PANEL, Stroke::new(1., ACCENT), StrokeKind::Inside);
    glyph(
        painter,
        Pos2::new(rect.left() + 12. * scale, center.y),
        icon,
        color,
        0.67 * scale,
    );
    painter.galley(
        Pos2::new(rect.left() + 23. * scale, center.y - label.size().y / 2.),
        label,
        color,
    );
}

#[cfg(test)]
#[test]
fn building_names_follow_hover_even_when_a_building_is_selected() {
    let ctx = egui::Context::default();
    let battle = Battle::new(true);
    let labels = |ui: &Interface| {
        let mut output = ctx.run_ui(egui::RawInput::default(), |root| {
            map_labels(&ctx, root.max_rect(), &battle, ui);
        });
        output.textures_delta.clear();
        output
            .shapes
            .into_iter()
            .filter_map(|shape| match shape.shape {
                egui::Shape::Text(text) => Some((
                    text.galley.text().to_owned(),
                    text.galley.job.sections[0].format.font_id.size,
                )),
                _ => None,
            })
            .collect::<Vec<_>>()
    };

    let mut ui = Interface::default();
    ui.selected = Some(FortTarget::Site(Site::Armory));
    for zoom in [0.75, 1.6] {
        ui.map_scale = zoom;
        assert!(labels(&ui).is_empty());
        for site in Site::ALL {
            ui.hovered = Some(FortTarget::Site(site));
            assert_eq!(labels(&ui), [(site.map_name().to_owned(), 11.)]);
        }
        ui.hovered = None;
        assert!(labels(&ui).is_empty());
    }
}

#[cfg(test)]
#[test]
fn inspector_panels_stay_centered_after_resizing() {
    let ctx = egui::Context::default();
    let mut battle = Battle::new(true);
    battle.mounts[0].gun = Some(Gun::MachineGun);
    let mut ui = Interface::default();

    for phase in [Phase::Day, Phase::Night] {
        battle.phase = phase;
        for (size, [panel_width, panel_height], enemy_width) in [
            ([1360., 850.], [1080., 600.], 920.),
            ([760., 570.], [700., 402.], 700.),
            ([390., 844.], [366., 812.], 366.),
        ] {
            let viewport = Rect::from_min_size(Pos2::ZERO, size.into());
            let sites = Site::ALL.into_iter().filter(|site| site.accessible(phase));
            for site in sites.map(Some).chain([None]) {
                let width = if site.is_some() {
                    panel_width
                } else {
                    enemy_width
                };
                let expected =
                    Rect::from_center_size(viewport.center(), egui::vec2(width, panel_height));
                let id = site.map_or(Id::new("enemy-overview"), |site| {
                    Id::new(("fort-inspector", site))
                });
                for _ in 0..3 {
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(viewport),
                            ..Default::default()
                        },
                        |root| match site {
                            Some(site) => {
                                inspector(root.ctx(), viewport, &mut battle, &mut ui, site)
                            }
                            None => enemy::overview(root.ctx(), viewport, &mut ui, None),
                        },
                    );
                    output.textures_delta.clear();
                }

                let panel = ctx.memory(|memory| memory.area_rect(id)).unwrap();
                assert!(
                    panel.min.distance(expected.min) <= 0.5
                        && panel.max.distance(expected.max) <= 0.5,
                    "{site:?} {phase:?} at {size:?}: {panel:?}, expected {expected:?}"
                );
            }
        }
    }
}

#[cfg(test)]
#[test]
fn shelter_readouts_and_portraits_fit_on_desktop_and_mobile() {
    use crate::{
        combat::{Job, WallEquipment},
        outposts::research::Research,
    };

    let ctx = egui::Context::default();
    let portraits_texture = ctx.load_texture(
        "shelter roles",
        egui::ColorImage::filled([5, 1], Color32::WHITE),
        egui::TextureOptions::LINEAR,
    );
    let mut battle = Battle::new(true);
    battle.arrivals = 4;
    battle.population = 25;
    battle.scrap = 300;
    battle.research_points = 30;
    for project in [
        Research::CannonBlueprints,
        Research::ExplosiveOrdnance,
        Research::Bazookas,
    ] {
        battle.complete_research(project);
    }
    assert!(battle.researched(Research::Bazookas));
    let tower = WallEquipment::Watchtower;
    let tile = WallEquipment::tiles().next().unwrap();
    assert!(battle.place_wall_equipment(tower, tile));
    let income = battle.production();
    let [ammo, fuel, scrap] = income.supplies;
    let readouts_expected = [
        format!("+{ammo}"),
        format!("+{fuel}"),
        format!("+{scrap}"),
        format!("+{}", income.research),
        battle.day_patrol_size().to_string(),
        battle.watchtower_crew().to_string(),
        battle.bazooka_count().to_string(),
    ];
    let mut ui = Interface::default();
    ui.shelter_role_texture = Some(portraits_texture.id());
    for (size, min_portrait_size) in [
        ([1360., 850.], 84.),
        ([760., 570.], 52.),
        ([390., 844.], 52.),
    ] {
        let viewport = Rect::from_min_size(Pos2::ZERO, size.into());
        let mut draw = || {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(viewport),
                    ..Default::default()
                },
                |root| inspector(root.ctx(), viewport, &mut battle, &mut ui, Site::Shelter),
            );
            output.textures_delta.clear();
            output.shapes
        };

        draw();
        let mut portraits = 0;
        let mut readouts = Vec::new();
        let mut role_labels = Vec::new();
        for clipped in draw() {
            match &clipped.shape {
                egui::Shape::Rect(shape)
                    if shape
                        .brush
                        .as_ref()
                        .is_some_and(|brush| brush.fill_texture_id == portraits_texture.id()) =>
                {
                    assert!(clipped.clip_rect.contains_rect(shape.rect), "{clipped:?}");
                    assert!(shape.rect.width() >= min_portrait_size, "{clipped:?}");
                    portraits += 1;
                }
                egui::Shape::Text(text) => {
                    let label = text.galley.text();
                    if Job::ALL.iter().any(|job| job.name() == label) {
                        role_labels.push(label.to_owned());
                    }
                    assert!(!label.starts_with("Next dawn"));
                    assert!(!label.starts_with("Last dawn"));
                    assert!(!label.contains("available for trips"));
                    assert!(!label.contains("total capacity"));
                    assert!(!label.contains(" at dawn"));
                    assert!(!label.contains(" on patrol"));
                    assert!(!label.contains(" in tower"));
                    assert!(!label.contains(" bazookas"));
                    if text.galley.job.sections[0].format.font_id.size == 15. {
                        assert!(
                            clipped.clip_rect.contains_rect(text.visual_bounding_rect()),
                            "{clipped:?}"
                        );
                        readouts.push(label.to_owned());
                    }
                }
                _ => {}
            }
        }
        assert_eq!(portraits, Job::ALL.len());
        assert_eq!(
            role_labels,
            ["Armorers", "Scouts", "Engineers", "Researchers", "Soldiers"]
        );
        assert_eq!(readouts, readouts_expected);
    }
}

#[cfg(test)]
#[test]
fn research_and_engineering_panels_keep_their_size_when_switching_tabs() {
    use crate::{
        combat::{FORT, TrapKind},
        outposts::research::Research,
    };

    for (site, tabs, contents) in [
        (
            Site::Workshop,
            &["Weapons", "Utility"][..],
            &["Survey optics", "Jeep"][..],
        ),
        (
            Site::Engineers,
            &["Perimeter", "Traps"][..],
            &["Repair wall", "Land mine"][..],
        ),
    ] {
        let sizes: &[_] = if site == Site::Engineers {
            &[[1360., 850.], [760., 570.], [390., 844.]]
        } else {
            &[[1360., 850.], [760., 570.]]
        };
        for &size in sizes {
            let ctx = egui::Context::default();
            ctx.global_style_mut(|style| {
                style.interaction.tooltip_delay = 0.;
                style.interaction.show_tooltips_only_when_still = false;
            });
            let mut battle = Battle::new(true);
            let mut ui = Interface::default();
            let upgraded_capacity = size == [390., 844.];
            let metal_barriers_researched = size == [1360., 850.];
            if site == Site::Workshop {
                battle.research_points = 0;
                battle.scrap = 0;
            }
            if site == Site::Engineers {
                if metal_barriers_researched || upgraded_capacity {
                    battle.scrap = 1_000;
                    battle.research_points = 100;
                    battle.complete_research(Research::WorkshopMethods);
                    battle.complete_research(Research::SalvageSorting);
                    let project = if metal_barriers_researched {
                        Research::MetalBarriers
                    } else {
                        Research::TrapCapacity
                    };
                    battle.complete_research(project);
                    assert!(battle.researched(project));
                }
                battle.ammo = TrapKind::Mine.cost()[1];
                assert!(battle.place_trap(TrapKind::Mine, Vec2::new(0., FORT + 66.)));
                battle.scrap = 22;
                battle.ammo = 0;
            }
            let trap_choices = battle.trap_choices();
            let viewport = Rect::from_min_size(Pos2::ZERO, size.into());
            let mut frame = |events| {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(viewport),
                        events,
                        ..Default::default()
                    },
                    |root| inspector(root.ctx(), viewport, &mut battle, &mut ui, site),
                );
                output.textures_delta.clear();
                output.shapes
            };
            let panel = || {
                ctx.memory(|memory| memory.area_rect(Id::new(("fort-inspector", site))).unwrap())
            };
            let text_rect = |shapes: &[egui::epaint::ClippedShape], label: &str| {
                shapes.iter().find_map(|clipped| match &clipped.shape {
                    egui::Shape::Text(text) if text.galley.text() == label => {
                        Some(text.visual_bounding_rect())
                    }
                    _ => None,
                })
            };
            let visible = |shapes: &[egui::epaint::ClippedShape], label: &str| {
                shapes.iter().any(|clipped| match &clipped.shape {
                    egui::Shape::Text(text) if text.galley.text() == label => {
                        clipped.clip_rect.contains_rect(text.visual_bounding_rect())
                    }
                    _ => false,
                })
            };
            let card_rect = |shapes: &[egui::epaint::ClippedShape], label: &str| {
                let title = text_rect(shapes, label).unwrap();
                shapes
                    .iter()
                    .filter_map(|clipped| match &clipped.shape {
                        egui::Shape::Rect(card) if card.rect.contains_rect(title) => {
                            Some(card.rect)
                        }
                        _ => None,
                    })
                    .min_by(|a, b| a.area().total_cmp(&b.area()))
                    .unwrap()
            };

            frame(vec![]);
            let mut shapes = frame(vec![]);
            let initial = panel();
            assert!(text_rect(&shapes, contents[0]).is_some());
            let perimeter_width =
                (site == Site::Engineers).then(|| card_rect(&shapes, "Repair wall").width());
            if site == Site::Workshop {
                assert!(text_rect(&shapes, "Machine gun").is_none());
                assert!(text_rect(&shapes, "Resources").is_none());
                assert!(visible(&shapes, "Unlocks cannon construction"), "{size:?}");
                let cannon = text_rect(&shapes, "Cannon").unwrap();
                let points = text_rect(&shapes, "3").unwrap();
                let scrap = text_rect(&shapes, "22").unwrap();
                assert!(cannon.right() < points.left() && points.right() < scrap.left());
                assert!(cannon.y_range().intersects(points.y_range()), "{size:?}");
                assert!(cannon.y_range().intersects(scrap.y_range()), "{size:?}");
                let description = text_rect(&shapes, "Unlocks cannon construction").unwrap();
                assert!(description.top() - cannon.bottom() >= 5., "{size:?}");
                assert!(shapes.iter().any(|clipped| {
                    matches!(&clipped.shape, egui::Shape::Text(text)
                        if text.galley.text() == "Cannon"
                            && text.galley.job.sections[0].format.font_id.size >= 16.)
                }));
                if size == [1360., 850.] {
                    let flamethrower = text_rect(&shapes, "Flamethrower").unwrap();
                    assert!(visible(&shapes, "Flamethrower"));
                    assert!(shapes.iter().any(|clipped| {
                        matches!(&clipped.shape, egui::Shape::Rect(card)
                            if card.rect.contains_rect(flamethrower)
                                && card.rect.height() >= 80.
                                && (0. ..=42.).contains(&(initial.bottom() - card.rect.bottom())))
                    }));
                }

                let point = cannon.center();
                frame(vec![egui::Event::PointerMoved(point)]);
                let hovered = frame(vec![]);
                assert!(visible(&hovered, "Not enough scrap · 22 more needed"));
                assert!(visible(
                    &hovered,
                    "Not enough research points · 3 more needed"
                ));
            }
            for index in (1..tabs.len()).chain([0]) {
                let point = text_rect(&shapes, tabs[index])
                    .unwrap_or_else(|| {
                        panic!("Missing {} tab in {site:?} at {size:?}", tabs[index])
                    })
                    .center();
                frame(vec![egui::Event::PointerMoved(point)]);
                for pressed in [true, false] {
                    frame(vec![egui::Event::PointerButton {
                        pos: point,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    }]);
                }
                shapes = frame(vec![]);
                assert!(
                    text_rect(&shapes, contents[index]).is_some(),
                    "{site:?} {size:?} {}",
                    tabs[index]
                );
                assert_eq!(panel(), initial, "{site:?} {size:?} {}", tabs[index]);
                if site == Site::Workshop && index == 1 {
                    assert!(text_rect(&shapes, "Trap capacity").is_some(), "{size:?}");
                    let text_top = |label| {
                        shapes
                            .iter()
                            .find_map(|clipped| match &clipped.shape {
                                egui::Shape::Text(text) if text.galley.text() == label => {
                                    Some(text.pos.y)
                                }
                                _ => None,
                            })
                            .unwrap()
                    };
                    let description_top = text_top("Expeditions take 1 day less (minimum 1 day)");
                    assert!(description_top - text_top("Jeep") >= 25., "{size:?}");
                    assert!(text_rect(&shapes, "Ammunition assembly").is_none());
                    assert!(text_rect(&shapes, "Extra bunks").is_none());
                    let locked = text_rect(&shapes, "Ammunition works").unwrap().center();
                    frame(vec![egui::Event::PointerMoved(locked)]);
                    let hovered = frame(vec![]);
                    assert!(visible(&hovered, "Requires Workshop methods"), "{size:?}");
                    if size == [760., 570.] {
                        frame(
                            [egui::TouchPhase::Start, egui::TouchPhase::Move]
                                .into_iter()
                                .map(|phase| egui::Event::MouseWheel {
                                    unit: egui::MouseWheelUnit::Point,
                                    delta: egui::vec2(0., -700.),
                                    phase,
                                    modifiers: egui::Modifiers::NONE,
                                })
                                .collect(),
                        );
                        shapes = frame(vec![]);
                    }
                    assert!(visible(&shapes, "Adds 2 scrap per Engineer"), "{size:?}");
                }
                if site == Site::Engineers && index == 1 {
                    let (barrier, hidden_barrier) = if metal_barriers_researched {
                        (TrapKind::MetalBarrier, TrapKind::Stakes)
                    } else {
                        (TrapKind::Stakes, TrapKind::MetalBarrier)
                    };
                    assert!(visible(&shapes, barrier.name()), "{size:?}");
                    assert!(text_rect(&shapes, hidden_barrier.name()).is_none());
                    assert!(text_rect(&shapes, "Upgrade wooden stakes").is_none());
                    let trap_cards = trap_choices.map(|kind| card_rect(&shapes, kind.name()));
                    for card in trap_cards {
                        assert_eq!(card.size(), trap_cards[0].size(), "{size:?}");
                        assert!(
                            (card.width() - perimeter_width.unwrap()).abs() <= 1.,
                            "{size:?}"
                        );
                    }
                    if size[0] >= 760. {
                        for row in trap_cards.chunks_exact(2) {
                            assert_eq!(row[0].top(), row[1].top(), "{size:?}");
                            assert!(row[0].right() < row[1].left(), "{size:?}");
                        }
                    } else {
                        for pair in trap_cards.windows(2) {
                            assert_eq!(pair[0].left(), pair[1].left());
                            assert!(pair[0].bottom() < pair[1].top());
                        }
                    }
                    let count = if upgraded_capacity { "1/36" } else { "1/24" };
                    let mut counters = shapes.iter().filter_map(|clipped| match &clipped.shape {
                        egui::Shape::Text(text) if text.galley.text() == count => {
                            Some(text.visual_bounding_rect())
                        }
                        _ => None,
                    });
                    let counter = counters.next().unwrap();
                    assert!(counters.next().is_none(), "{size:?}");
                    let available_scrap = text_rect(&shapes, "22").unwrap();
                    assert!(counter.right() < available_scrap.left(), "{size:?}");
                    assert!(
                        counter.y_range().intersects(available_scrap.y_range()),
                        "{size:?}"
                    );
                    assert!(counter.bottom() < trap_cards[0].top(), "{size:?}");
                    let shock_description = "Damages and slows a group of enemies. Three uses.";
                    assert!(
                        visible(&shapes, shock_description),
                        "{size:?} {:?}",
                        shapes
                            .iter()
                            .filter_map(|clipped| match &clipped.shape {
                                egui::Shape::Text(text)
                                    if text.galley.text() == shock_description =>
                                {
                                    Some((clipped.clip_rect, text.visual_bounding_rect()))
                                }
                                _ => None,
                            })
                            .collect::<Vec<_>>(),
                    );
                    let barrier_price = barrier.cost()[0].to_string();
                    let shock_price = TrapKind::Shock.cost()[0].to_string();
                    let (mine_scrap, mine_ammo) = ("18", "4");
                    for price in [
                        mine_scrap,
                        mine_ammo,
                        &barrier_price,
                        "26",
                        "29",
                        "9",
                        &shock_price,
                        "6",
                    ] {
                        assert!(visible(&shapes, price), "{size:?} {price}");
                    }
                    let name = text_rect(&shapes, "Land mine").unwrap();
                    let scrap = text_rect(&shapes, mine_scrap).unwrap();
                    let ammo = text_rect(&shapes, mine_ammo).unwrap();
                    let description =
                        text_rect(&shapes, "Detonates once and damages nearby enemies.").unwrap();
                    assert!(name.right() < scrap.left() && scrap.right() < ammo.left());
                    assert!(name.y_range().intersects(scrap.y_range()));
                    assert!(name.y_range().intersects(ammo.y_range()));
                    assert!(description.top() - name.bottom() >= 5.);
                    assert!(visible(&shapes, "Not enough ammo"), "{size:?}");
                    if size == [760., 570.] {
                        frame(vec![egui::Event::PointerMoved(
                            text_rect(&shapes, shock_description).unwrap().center(),
                        )]);
                        frame(
                            [egui::TouchPhase::Start, egui::TouchPhase::Move]
                                .into_iter()
                                .map(|phase| egui::Event::MouseWheel {
                                    unit: egui::MouseWheelUnit::Point,
                                    delta: egui::vec2(0., -100.),
                                    phase,
                                    modifiers: egui::Modifiers::NONE,
                                })
                                .collect(),
                        );
                        assert!(visible(&frame(vec![]), "Not enough scrap"), "{size:?}");
                    } else {
                        assert!(visible(&shapes, "Not enough scrap"), "{size:?}");
                    }
                    for (amount, color) in [
                        (mine_scrap, day::ENGINEERING_ACCENT),
                        (mine_ammo, WALL_DANGER),
                    ] {
                        assert!(
                            shapes.iter().any(|clipped| {
                                matches!(&clipped.shape, egui::Shape::Text(text)
                                if text.galley.text() == amount && text.fallback_color == color)
                            }),
                            "{size:?} {amount}"
                        );
                    }
                }
            }
        }
    }
}

#[cfg(test)]
#[test]
fn engineering_perimeter_cards_show_layout_and_purchase_states() {
    use crate::ui::assets::EngineeringArt;

    for width in [1360., 760., 390.] {
        let ctx = egui::Context::default();
        let viewport = Rect::from_min_size(Pos2::ZERO, egui::vec2(width, 850.));
        let mut battle = Battle::new(true);
        battle.scrap = 0;
        let mut ui = Interface::default();
        ui.engineering_textures = std::array::from_fn(|index| {
            Some(egui::load::SizedTexture::new(
                egui::TextureId::User(index as u64 + 1),
                [256., 256.],
            ))
        });
        let mut frame = || {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(viewport),
                    ..Default::default()
                },
                |root| inspector(root.ctx(), viewport, &mut battle, &mut ui, Site::Engineers),
            );
            output.textures_delta.clear();
            output.shapes
        };
        let _ = frame();
        let shapes = frame();
        let text_shapes = |label: &'static str| {
            shapes
                .iter()
                .filter_map(move |clipped| match &clipped.shape {
                    egui::Shape::Text(text)
                        if text.galley.text() == label
                            && clipped.clip_rect.contains_rect(text.visual_bounding_rect()) =>
                    {
                        Some(text)
                    }
                    _ => None,
                })
        };
        let bounds = |label| text_shapes(label).next().unwrap().visual_bounding_rect();
        let colors = |label| {
            text_shapes(label)
                .map(|text| text.fallback_color)
                .collect::<Vec<_>>()
        };
        let repair = bounds("Repair wall");
        let reinforce = bounds("Reinforce wall");
        let metal = bounds("Metal wall");
        let fence = bounds("Build fence");
        let moat = bounds("Dig moat");
        let price = bounds("32");
        let description = bounds("Restores every damaged wall section to full health.");
        let metal_description =
            bounds("Adds 400 max wall health. Takes 15% less damage than wood.");
        assert!(bounds("Wall").bottom() < repair.top());
        assert!(bounds("Outer defenses").bottom() < fence.top());
        assert!(repair.bottom() < reinforce.top());
        assert!(reinforce.bottom() < metal.top());
        assert!(fence.bottom() < moat.top());
        if width < 540. {
            assert!(metal.bottom() < fence.top());
        } else {
            assert!(repair.right() < fence.left());
            assert!(repair.y_range().intersects(fence.y_range()));
        }
        assert!(reinforce.right() < price.left());
        assert!(reinforce.y_range().intersects(price.y_range()));
        assert!(repair.bottom() < description.top());
        let reinforce_description = bounds("Wall health 640 / 640\nAdds 165 max wall health.");
        assert!(reinforce.bottom() < reinforce_description.top());
        assert!(reinforce_description.bottom() < metal.top());
        assert!(metal.bottom() < metal_description.top());
        assert_eq!(colors("Wall at full health"), [MUTED]);
        assert_eq!(colors("Not enough scrap"), [WALL_DANGER; 4]);
        assert_eq!(colors("32"), [WALL_DANGER]);
        for (art, title) in [
            (EngineeringArt::RepairWall, repair),
            (EngineeringArt::ReinforceWall, reinforce),
            (EngineeringArt::MetalWall, metal),
            (EngineeringArt::OuterFence, fence),
            (EngineeringArt::WaterMoat, moat),
        ] {
            let id = egui::TextureId::User(art as u64 + 1);
            assert!(
                shapes.iter().any(|clipped| {
                    let thumbnail = clipped.shape.visual_bounding_rect();
                    matches!(&clipped.shape, egui::Shape::Mesh(mesh) if mesh.texture_id == id)
                        && thumbnail.width() >= 68.
                        && thumbnail.right() < title.left()
                        && thumbnail.y_range().intersects(title.y_range())
                }),
                "{id:?} at {width}"
            );
        }
    }
}

pub(crate) const BUILDING_PANEL_WIDTH: f32 = 1080.;

pub(crate) fn inspector_panel(
    ctx: &egui::Context,
    vp: Rect,
    id: Id,
    max_width: f32,
    desktop_margin: i8,
    contents: impl FnOnce(&mut egui::Ui),
) -> egui::Response {
    let compact = mobile::compact(vp);
    let base_inset = if compact {
        egui::Vec2::splat(mobile::INSET)
    } else {
        egui::vec2(PAD, PAD + NIGHT_BUTTON_HEIGHT)
    };
    let (inset, max_size) = if compact {
        (egui::vec2(4., 8.), egui::vec2(max_width, f32::INFINITY))
    } else {
        (egui::vec2(12., 5.), egui::vec2(max_width, 600.))
    };
    let bounds = vp.shrink2(base_inset + inset);
    let size = bounds.size().min(max_size);
    let margin = if compact {
        egui::Margin::same(9)
    } else {
        // Reclaim the extra inset as content space when the viewport limits the height.
        let tighter_padding = (max_size.y - size.y).clamp(0., inset.y) as i8;
        egui::Margin::symmetric(desktop_margin, desktop_margin - tighter_padding)
    };
    egui::Area::new(id)
        .anchor(Align2::CENTER_CENTER, [0., 0.])
        .default_size(size)
        .constrain_to(bounds)
        .fade_in(false)
        .show(ctx, |view| {
            window_frame().inner_margin(margin).show(view, |view| {
                let frame_padding = margin.sum() + egui::Vec2::splat(2.);
                let content_size = (size - frame_padding).max(egui::Vec2::ZERO);
                view.set_min_size(content_size);
                view.set_max_size(content_size);
                contents(view);
            });
        })
        .response
}

pub(crate) fn inspector_heading(
    view: &mut egui::Ui,
    title: &str,
    icon: Glyph,
    tint: Color32,
    compact: bool,
    prominent: bool,
) -> bool {
    let close = view.horizontal(|view| {
        glyph_widget(view, icon, tint, if prominent { 28. } else { 25. });
        view.label(
            RichText::new(title)
                .size(if prominent { 25. } else { 22. })
                .strong(),
        );
        view.with_layout(egui::Layout::right_to_left(egui::Align::Center), |view| {
            let size = if compact {
                mobile::TAP_HEIGHT
            } else if prominent {
                34.
            } else {
                30.
            };
            icon_button(
                view,
                Glyph::Close,
                if compact { "Close" } else { "Close  [Esc]" },
                size,
            )
        })
        .inner
    });
    view.add_space(3.);
    view.separator();
    close.inner
}

fn inspector(ctx: &egui::Context, vp: Rect, battle: &mut Battle, ui: &mut Interface, site: Site) {
    let compact = mobile::compact(vp);
    let icon = Glyph::from(site);
    let shelter = site == Site::Shelter;
    inspector_panel(
        ctx,
        vp,
        Id::new(("fort-inspector", site)),
        BUILDING_PANEL_WIDTH,
        if shelter { 15 } else { 13 },
        |view| {
            if inspector_heading(
                view,
                if compact {
                    site.map_name()
                } else {
                    site.site_name()
                },
                icon,
                if site == Site::Engineers {
                    day::ENGINEERING_ACCENT
                } else {
                    ACCENT
                },
                compact,
                shelter,
            ) {
                ui.selected = None;
            }
            let body_height = view.available_height().max(0.);
            let scroll = egui::ScrollArea::vertical()
                .id_salt(site)
                .max_height(body_height)
                .auto_shrink([false, false]);
            view.spacing_mut().item_spacing = egui::vec2(14., 7.);
            match site {
                Site::Workshop => research::draw(view, battle, &ui.research_textures),
                Site::Engineers => {
                    let tab = inspector_tabs(
                        view,
                        "engineering-tab",
                        &["Perimeter", "Traps"],
                        day::ENGINEERING_ACCENT,
                        &[
                            (
                                Glyph::Trap,
                                format!("{}/{}", battle.traps.len(), battle.trap_limit()),
                                "Traps placed",
                            ),
                            (Glyph::Scrap, battle.scrap.to_string(), "Available scrap"),
                        ],
                    );
                    inspector_tab_body(view, "engineering-body", tab, |view| {
                        day::engineering(view, battle, ui, tab);
                    });
                }
                Site::Armory => {
                    let output = scroll.show(view, |view| armory(view, battle, ui));
                    scrollbar_cursor(view, output);
                }
                Site::Garage => {
                    let output =
                        scroll.show(view, |view| expedition::draw(view, battle, ui, body_height));
                    scrollbar_cursor(view, output);
                }
                Site::Shelter => {
                    let output = scroll.show(view, |view| {
                        day::shelter(
                            view,
                            battle,
                            ui.shelter_role_texture,
                            ui.research_textures[Research::Marines as usize]
                                .map(|texture| texture.id),
                            body_height,
                        );
                    });
                    scrollbar_cursor(view, output);
                }
            }
        },
    );
}

const TAB_WIDTH: f32 = 128.;
const TAB_GAP: f32 = 6.;
const TAB_SCROLL_GUTTER: i8 = 12;
const BALANCE_GAP: f32 = 24.;
const BALANCE_SIZE: f32 = 14.;
pub(crate) const CURRENCY_ICON_WIDTH: f32 = 17.;

fn inspector_header_row(view: &mut egui::Ui) -> Rect {
    let height = if mobile::compact(view.ctx().content_rect()) {
        mobile::TAP_HEIGHT + 3.
    } else {
        37.
    };
    view.allocate_exact_size(
        egui::vec2(view.available_width(), height),
        egui::Sense::hover(),
    )
    .0
}

pub(crate) fn inspector_tabs(
    view: &mut egui::Ui,
    key: &str,
    tabs: &[&str],
    tint: Color32,
    balances: &[(Glyph, String, &str)],
) -> usize {
    let id = view.make_persistent_id(key);
    let previous = view
        .data(|data| data.get_temp::<usize>(id))
        .unwrap_or(0)
        .min(tabs.len() - 1);
    let balance_width = balances
        .iter()
        .map(|(_, value, _)| {
            view.painter()
                .layout_no_wrap(value.clone(), FontId::monospace(BALANCE_SIZE), tint)
                .size()
                .x
                + CURRENCY_ICON_WIDTH
        })
        .sum::<f32>();
    let tab_count = tabs.len() as f32;
    let tab_gaps = (tab_count - 1.) * TAB_GAP;
    let tabs_and_balances_width = tab_count * TAB_WIDTH
        + tab_gaps
        + balance_width
        + BALANCE_GAP * balances.len() as f32
        + f32::from(TAB_SCROLL_GUTTER);
    let narrow = view.available_width() < 540_f32.max(tabs_and_balances_width);
    let tab_width = if narrow {
        (view.available_width() - tab_gaps) / tab_count
    } else {
        TAB_WIDTH
    };
    let row = inspector_header_row(view);
    let tab = inspector_tab_strip(view, id, row, tabs, tab_width, tint, previous);

    let balance_row = if narrow {
        view.allocate_exact_size(egui::vec2(row.width(), 20.), egui::Sense::hover())
            .0
    } else {
        row
    };
    inspector_balances(view, id, balance_row, tint, BALANCE_SIZE, balances);
    view.data_mut(|data| data.insert_temp(id, tab));
    tab
}

fn inspector_tab_strip(
    view: &egui::Ui,
    id: Id,
    row: Rect,
    tabs: &[impl AsRef<str>],
    tab_width: f32,
    tint: Color32,
    previous: usize,
) -> usize {
    let painter = view.painter();
    painter.line_segment(
        [row.left_bottom(), row.right_bottom()],
        Stroke::new(1., BORDER),
    );
    let responses: Vec<_> = (0..tabs.len())
        .map(|index| {
            let rect = Rect::from_min_size(
                row.min + egui::vec2(index as f32 * (tab_width + TAB_GAP), 0.),
                egui::vec2(tab_width, row.height() - 3.),
            );
            view.interact(rect, id.with(index), egui::Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand)
        })
        .collect();
    let tab = responses
        .iter()
        .position(|response| response.clicked())
        .unwrap_or(previous);
    for (index, (label, response)) in tabs.iter().zip(responses).enumerate() {
        let label = label.as_ref();
        let rect = response.rect;
        let selected = index == tab;
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, selected, label)
        });
        let fill = if selected {
            Color32::from_rgb(55, 59, 49)
        } else if response.hovered() {
            Color32::from_rgb(44, 52, 48)
        } else {
            Color32::from_rgb(30, 37, 34)
        };
        let edge = if selected || response.has_focus() {
            tint
        } else {
            BORDER
        };
        painter.rect(rect, 5, fill, Stroke::new(1., edge), StrokeKind::Inside);
        if selected {
            let underline = Rect::from_min_size(
                rect.left_bottom() + egui::vec2(8., 1.),
                egui::vec2(rect.width() - 16., 3.),
            );
            painter.rect_filled(underline, 1, tint);
        }
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(14.),
            if selected { tint } else { INK },
        );
    }

    tab
}

fn inspector_balances(
    view: &egui::Ui,
    id: Id,
    row: Rect,
    tint: Color32,
    size: f32,
    balances: &[(Glyph, String, &str)],
) {
    let painter = view.painter();
    let mut right = row.right_center() - egui::vec2(f32::from(TAB_SCROLL_GUTTER), 1.);
    for (index, (icon, value, label)) in balances.iter().enumerate().rev() {
        let left = currency_amount(painter, right, *icon, value, tint, size);
        let bounds = Rect::from_min_max(
            egui::pos2(left, row.top()),
            egui::pos2(right.x, row.bottom()),
        );
        let response = view.interact(bounds, id.with(("balance", index)), egui::Sense::hover());
        response.widget_info(|| {
            let description = match label.split_once('\n') {
                Some((title, detail)) => format!("{title} {value}. {detail}"),
                None => format!("{label} {value}"),
            };
            egui::WidgetInfo::labeled(egui::WidgetType::Label, true, description)
        });
        response.on_hover_text(*label);
        right.x = left - BALANCE_GAP;
    }
}

fn inspector_tab_body(
    view: &mut egui::Ui,
    key: &str,
    tab: usize,
    draw: impl FnOnce(&mut egui::Ui),
) {
    let output = egui::ScrollArea::vertical()
        .id_salt((key, tab))
        .max_height(view.available_height())
        .auto_shrink([false, false])
        .show(view, |view| {
            egui::Frame::new()
                .inner_margin(egui::Margin {
                    right: TAB_SCROLL_GUTTER,
                    ..egui::Margin::ZERO
                })
                .show(view, draw);
        });
    scrollbar_cursor(view, output);
}

pub(crate) fn currency_amount(
    painter: &egui::Painter,
    right: Pos2,
    icon: Glyph,
    quantity: impl ToString,
    color: Color32,
    size: f32,
) -> f32 {
    let number = painter.text(
        right,
        Align2::RIGHT_CENTER,
        quantity,
        FontId::monospace(size),
        color,
    );
    let center = egui::pos2(number.left() - 10., right.y);
    glyph(painter, center, icon, color, size / 16.);
    number.left() - CURRENCY_ICON_WIDTH
}

fn battle_controls(
    ctx: &egui::Context,
    battle: &mut Battle,
    ui: &mut Interface,
    toast_bottom: Option<f32>,
) {
    if battle.phase != Phase::Night {
        return;
    }

    let show_fence = battle.fence.built
        && battle.fence.electric
        && ui.selected.is_none()
        && ui.placement.is_none();
    let show_traps = battle
        .traps
        .iter()
        .any(|trap| battle.trap_trigger(trap.kind).is_some());

    if mobile::compact(ctx.content_rect()) || ui.touch_input {
        compact_battle_controls(ctx, battle, ui, show_fence, show_traps);
        return;
    }

    let show_defenses = show_fence
        || show_traps
        || battle.mounts.iter().any(|mount| mount.gun.is_some())
        || battle.searchlights().next().is_some();
    let vp = ctx.content_rect();
    let transform = hud_transform(vp);
    let clearance = (HUD_BOTTOM + 8.).max(status::desktop_bottom(vp) + 6.);
    let mut bounds = vp.shrink2(egui::vec2(PANEL_INSET, clearance));
    // Keep room for the resupply buttons and at least one row of defenses below a toast.
    let fixed_height = 110.;
    let min_scroll_height = 56.;
    if let Some(bottom) = toast_bottom {
        bounds.min.y = bounds.top().max(
            (bottom + 8.)
                .min(bounds.bottom() - (fixed_height + min_scroll_height) * transform.scaling),
        );
    }
    let panel_height = bounds.height() / transform.scaling;
    let anchor = egui::pos2(bounds.right(), vp.center().y);
    let area = egui::Area::new(Id::new("battle-controls"))
        .pivot(Align2::RIGHT_CENTER)
        .fixed_pos(transform.inverse() * anchor)
        .order(egui::Order::Foreground);
    scaled_panel(ctx, area, transform, bounds).show(ctx, |view| {
        window_frame().inner_margin(9).show(view, |view| {
            view.set_width(if show_defenses { 184. } else { 126. });
            if show_defenses {
                // Use the current viewport budget instead of the area's previous height.
                view.set_max_height(panel_height);
                let scroll = egui::ScrollArea::vertical()
                    .max_height(panel_height - fixed_height)
                    .show(view, |view| {
                        defense_controls(view, battle, show_fence, show_traps, false)
                    });
                scrollbar_cursor(view, scroll);
                view.separator();
                view.add_space(4.);
            }
            resupply(view, battle, ui);
        });
    });
}

fn compact_battle_controls(
    ctx: &egui::Context,
    battle: &mut Battle,
    ui: &mut Interface,
    show_fence: bool,
    show_traps: bool,
) {
    let inset = mobile::INSET;
    let width = (ctx.content_rect().width() - 230.).clamp(64., 88.);
    egui::Area::new(Id::new("battle-toggle"))
        .anchor(Align2::LEFT_BOTTOM, [inset, -inset])
        .fade_in(false)
        .show(ctx, |view| {
            if action(
                view,
                if ui.battle_controls_open {
                    "Close"
                } else {
                    "Battle"
                },
                true,
                false,
                width,
                mobile::TAP_HEIGHT,
                15.,
            ) {
                ui.battle_controls_open = !ui.battle_controls_open;
                set_ui_click(ctx, ui.battle_controls_open);
                ui.clear_touch_inspection();
            }
        });
    if !ui.battle_controls_open {
        return;
    }
    let panel_height = (ctx.content_rect().height() - 128.).max(60.);
    egui::Area::new(Id::new("compact-battle-controls"))
        .anchor(
            Align2::LEFT_BOTTOM,
            [inset, -mobile::TOOLBAR_BOTTOM - inset],
        )
        .default_height(panel_height + 18.)
        .order(egui::Order::Foreground)
        .fade_in(false)
        .show(ctx, |view| {
            window_frame().inner_margin(9).show(view, |view| {
                view.set_width(220.);
                egui::ScrollArea::vertical()
                    .max_height(panel_height)
                    .show(view, |view| {
                        if !battle.lan {
                            view.horizontal(|view| {
                                if action(view, "−", true, false, 44., mobile::TAP_HEIGHT, 16.) {
                                    ui.change_speed(-1);
                                }
                                if action(
                                    view,
                                    if ui.paused { "Resume" } else { "Pause" },
                                    true,
                                    false,
                                    104.,
                                    mobile::TAP_HEIGHT,
                                    15.,
                                ) {
                                    ui.paused = !ui.paused;
                                }
                                if action(view, "+", true, false, 44., mobile::TAP_HEIGHT, 16.) {
                                    ui.change_speed(1);
                                }
                            });
                            view.label(
                                RichText::new(format!("Combat speed  {}×", ui.speed_multiplier()))
                                    .color(MUTED),
                            );
                        }
                        if show_fence
                            || show_traps
                            || battle.mounts.iter().any(|mount| mount.gun.is_some())
                            || battle.searchlights().next().is_some()
                        {
                            defense_controls(view, battle, show_fence, show_traps, ui.touch_input);
                            view.separator();
                        }
                        resupply(view, battle, ui);
                    });
            });
        });
}

fn defense_controls(
    view: &mut egui::Ui,
    battle: &mut Battle,
    show_fence: bool,
    show_traps: bool,
    touch_input: bool,
) {
    view.spacing_mut().item_spacing.y = 4.;
    let mut first_group = true;
    for gun in Gun::ALL {
        let mut mounts = battle
            .mounts
            .iter()
            .copied()
            .filter(|mount| mount.gun == Some(gun));
        let Some(first) = mounts.next() else { continue };
        if !first_group {
            view.separator();
        }
        first_group = false;
        let spec = battle.gun_spec(gun);
        let current = FiringSetting::get(first, gun, &spec);
        let mixed = mounts.any(|mount| FiringSetting::get(mount, gun, &spec) != current);
        let setting = view
            .push_id(gun as usize, |view| {
                let label = view.add(
                    egui::Label::new(RichText::new(spec.name).size(14.).strong().color(INK))
                        .selectable(false),
                );
                if touch_input {
                    view.spacing_mut().interact_size.y = mobile::TAP_HEIGHT;
                }
                firing_controls(view, first, gun, &spec, mixed, label.id)
            })
            .inner;
        if let Some(setting) = setting {
            battle.issue_fort(FortOrder::Firing(None, gun, setting));
        }
    }
    let show_searchlights = battle.searchlights().next().is_some();
    if !first_group && (show_traps || show_fence || show_searchlights) {
        view.separator();
    }
    for kind in TrapKind::WITH_TRIGGER_OPTIONS {
        if battle.traps.iter().any(|trap| trap.kind == kind) {
            trap_trigger::draw(view, battle, kind, touch_input);
        }
    }
    if show_fence {
        fence::draw(view, battle);
    }
    if show_searchlights {
        view.push_id("searchlights", |view| {
            let label = view
                .label(RichText::new("Searchlights").size(14.).strong().color(INK))
                .on_hover_text("Applies to every installed searchlight.");
            if touch_input {
                view.spacing_mut().interact_size.y = mobile::TAP_HEIGHT;
            }
            searchlight::power_controls(view, battle, None, label.id);
        });
    }
}

#[cfg(test)]
#[test]
fn desktop_hud_stays_centered_and_scales_when_the_viewport_changes() {
    let ctx = egui::Context::default();
    let mut battle = Battle::new(false);
    let mut ui = Interface::default();
    battle.start_night();

    let mut baseline = None;
    for (size, scale) in [
        ([1360., 850.], 1.),
        ([1700., 850.], 1.25_f32.sqrt()),
        ([2040., 1275.], 1.5),
        ([760., 550.], 0.85),
    ] {
        let vp = Rect::from_min_size(Pos2::ZERO, size.into());
        for _ in 0..3 {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(vp),
                    ..Default::default()
                },
                |_| {
                    status::draw(&ctx, vp, &battle, &ui);
                    battle_controls(&ctx, &mut battle, &mut ui, None);
                },
            );
            output.textures_delta.clear();
        }

        let rect = |name, order| {
            let id = Id::new(name);
            let transform = ctx
                .layer_transform_to_global(egui::LayerId::new(order, id))
                .unwrap_or(TSTransform::IDENTITY);
            transform * ctx.memory(|memory| memory.area_rect(id).unwrap())
        };
        let status = rect("outpost-status", egui::Order::Middle);
        let weapons = rect("battle-controls", egui::Order::Foreground);
        assert!(vp.contains_rect(status) && vp.contains_rect(weapons));
        assert!((status.center().x - vp.center().x).abs() <= 1.);
        assert!((status.top() - PANEL_INSET).abs() <= 1.);
        assert!((weapons.center().y - vp.center().y).abs() <= 1.);
        assert!((vp.right() - weapons.right() - PANEL_INSET).abs() <= 1.);

        let dimensions = egui::vec2(status.height(), weapons.width());
        let base = *baseline.get_or_insert(dimensions);
        assert!((dimensions - base * scale).abs().max_elem() <= 1.);
    }
}

#[cfg(test)]
#[test]
fn battle_controls_apply_to_each_installed_type_and_searchlights_remain_individually_adjustable() {
    use crate::{
        combat::{FORT, SearchlightPower, TrapTrigger, WallEquipment},
        outposts::research::Research,
    };
    use egui::{Event, Modifiers, PointerButton, RawInput, epaint::ClippedShape};

    let viewport = Rect::from_min_size(Pos2::ZERO, egui::vec2(1360., 850.));
    let ctx = egui::Context::default();
    ctx.all_styles_mut(|style| {
        style.interaction.tooltip_delay = 0.;
        style.interaction.show_tooltips_only_when_still = false;
    });
    let mut battle = Battle::new(true);
    let mut ui = Interface::default();
    let mut next = NextState::default();
    let mut world = bevy::prelude::World::new();
    let mut commands = world.commands();

    battle.scrap = 2_000;
    assert!(battle.place_trap(TrapKind::Mine, Vec2::Y * (FORT + 66.)));
    assert!(battle.place_trap(TrapKind::Fire, -Vec2::Y * (FORT + 66.)));
    assert!(battle.place_trap(TrapKind::Shock, Vec2::X * (FORT + 66.)));
    battle.build_fence();
    battle.electrify();
    battle.research_points = 100;
    battle.complete_research(Research::SearchlightDesign);
    let mut tiles = WallEquipment::tiles();
    let light = tiles.next().unwrap();
    let other_light = tiles.next().unwrap();
    for tile in [light, other_light] {
        assert!(battle.place_wall_equipment(WallEquipment::Searchlight, tile));
    }
    let turrets = [WALL_MOUNT_COUNT, WALL_MOUNT_COUNT + 1];
    battle.grant_blueprint_for_test(Gun::Cannon);
    assert!(battle.install(0, Gun::Cannon));
    let heavy_machine_guns = [1, 2];
    battle.grant_blueprint_for_test(Gun::HeavyMachineGun);
    for slot in heavy_machine_guns {
        assert!(battle.install(slot, Gun::HeavyMachineGun));
    }
    for _ in 1..MAX_GUN_LEVEL {
        battle.issue_fort(FortOrder::UpgradeGun(Gun::HeavyMachineGun));
    }
    assert_eq!(battle.gun_level(Gun::HeavyMachineGun), MAX_GUN_LEVEL);
    battle.grant_blueprint_for_test(Gun::Turret);
    for slot in turrets {
        assert!(battle.install(slot, Gun::Turret));
    }
    battle.mounts[turrets[1]].target = Target::Closest;

    let mut time = 0.;
    let mut frame = |battle: &mut Battle, ui: &mut Interface, events| {
        time += 0.15;
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(viewport),
                time: Some(time),
                events,
                ..Default::default()
            },
            |root| {
                draw(root.ctx(), viewport, battle, ui, &mut next, &mut commands);
            },
        );
        output.textures_delta.clear();
        output
    };
    let label_at = |shapes: &[ClippedShape], label: &str| {
        shapes.iter().find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text)
                if text.galley.text() == label
                    && clipped.clip_rect.contains_rect(text.visual_bounding_rect()) =>
            {
                Some(text.visual_bounding_rect().center())
            }
            _ => None,
        })
    };
    let events_for = |pos, pressed| {
        vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }]
    };
    let track_near = |shapes: &[ClippedShape], label: Pos2| {
        shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(rect)
                    if rect.rect.width() > 80.
                        && rect.rect.height() < 22.
                        && rect.rect.left() > label.x
                        && (rect.rect.center().y - label.y).abs() <= 2.
                        && clipped.clip_rect.contains_rect(rect.rect) =>
                {
                    Some(rect.rect)
                }
                _ => None,
            })
            .unwrap()
    };

    let day = frame(&mut battle, &mut ui, vec![]).shapes;
    assert!(label_at(&day, "Machine gun").is_none());
    assert!(label_at(&day, "Mines").is_none());
    assert!(label_at(&day, "Searchlights").is_none());

    battle.start_night();
    frame(&mut battle, &mut ui, vec![]);
    let night = frame(&mut battle, &mut ui, vec![]).shapes;
    for name in [
        Gun::MachineGun.spec().name,
        Gun::Cannon.spec().name,
        Gun::HeavyMachineGun.spec().name,
        Gun::Turret.spec().name,
    ] {
        let label = label_at(&night, name).unwrap_or_else(|| panic!("Missing {name}"));
        assert!(label.x > viewport.center().x, "{name} at {label:?}");
    }
    assert!(label_at(&night, Gun::Artillery.spec().name).is_none());
    let assert_defense_order = |shapes: &[ClippedShape]| {
        let mines = label_at(shapes, "Mines").unwrap();
        let fire = label_at(shapes, "Fire traps").unwrap();
        let shock = label_at(shapes, "Shock traps").unwrap();
        let fence = label_at(shapes, "Electricity fence").unwrap();
        let searchlights = label_at(shapes, "Searchlights").unwrap();
        for gun in [
            Gun::MachineGun,
            Gun::Cannon,
            Gun::HeavyMachineGun,
            Gun::Turret,
        ] {
            assert!(label_at(shapes, gun.spec().name).unwrap().y < mines.y);
        }
        assert!(
            mines.y < fire.y && fire.y < shock.y && shock.y < fence.y && fence.y < searchlights.y
        );
        assert!(!shapes.iter().any(|clipped| matches!(
            &clipped.shape,
            egui::Shape::LineSegment { points: [left, right], .. }
                if left.y == right.y
                    && (mines.y..searchlights.y).contains(&left.y)
                    && right.x - left.x > 100.
        )));
    };
    assert_defense_order(&night);
    for redundant_label in [
        "Firing speed",
        "Range and accuracy",
        "Target",
        "Density",
        "Beam power",
        "Minimum size",
        "Never",
        "Small",
        "Medium",
        "Large",
    ] {
        assert!(label_at(&night, redundant_label).is_none());
    }
    assert!(!night.iter().any(|clipped| {
        matches!(&clipped.shape, egui::Shape::Text(text) if text.galley.text().contains("fuel /"))
    }));
    let machine_gun = label_at(&night, "Machine gun").unwrap();
    let rate = label_at(&night, "2 shots/sec").unwrap();
    assert!((0. ..=26.).contains(&(rate.y - machine_gun.y)));
    for (pos, tooltip) in [
        (
            machine_gun,
            "Applies to every installed weapon of this type.",
        ),
        (
            label_at(&night, Gun::Turret.spec().name).unwrap(),
            "Current settings vary. Changes apply to every installed weapon of this type.",
        ),
        (
            rate,
            "Firing speed\n2 shots/sec · 2 ammo/shot\nHigher fire rates cost more ammo per shot. Set to 0 to hold fire.",
        ),
    ] {
        frame(&mut battle, &mut ui, vec![Event::PointerMoved(pos)]);
        let hovered = frame(&mut battle, &mut ui, vec![]);
        assert_eq!(
            hovered.platform_output.cursor_icon,
            egui::CursorIcon::Default,
            "hovering the label at {pos:?} for {tooltip:?}"
        );
        assert!(label_at(&hovered.shapes, tooltip).is_none());
    }
    let machine_track = track_near(&night, rate);
    let one_shot = machine_track
        .left_center()
        .lerp(machine_track.right_center(), 0.2);
    let hovered_slider = frame(&mut battle, &mut ui, vec![Event::PointerMoved(one_shot)]);
    assert_eq!(
        hovered_slider.platform_output.cursor_icon,
        egui::CursorIcon::PointingHand
    );
    let one_shot_frame = frame(&mut battle, &mut ui, events_for(one_shot, true)).shapes;
    assert!(label_at(&one_shot_frame, "1 shot/sec").is_some());
    frame(&mut battle, &mut ui, events_for(one_shot, false));
    let spec = battle.gun_spec(Gun::MachineGun);
    assert!(
        battle
            .mounts
            .iter()
            .filter(|mount| mount.gun == Some(Gun::MachineGun))
            .all(|mount| {
                mount.firing_speed(&spec, Gun::MachineGun.max_firing_speed().unwrap()) == 1.
            })
    );

    let option_row = |name| {
        let title = label_at(&night, name).unwrap();
        let mut buttons: Vec<_> = night
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(rect)
                    if rect.rect.height() == 25.
                        && title.y < rect.rect.top()
                        && rect.rect.top() - title.y <= 18.
                        && rect.rect.width() < 50. =>
                {
                    Some(rect.rect.center())
                }
                _ => None,
            })
            .collect();
        buttons.sort_by(|a, b| a.x.total_cmp(&b.x));
        assert_eq!(buttons.len(), 4, "{name}");
        assert!(buttons.iter().all(|button| button.y == buttons[0].y));
        buttons
    };
    let cannon = option_row("Cannon");
    let mut click = |battle: &mut Battle, ui: &mut Interface, pos| {
        frame(battle, ui, vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            frame(battle, ui, events_for(pos, pressed));
        }
    };
    for (kind, name) in [
        (TrapKind::Mine, "Mines"),
        (TrapKind::Fire, "Fire traps"),
        (TrapKind::Shock, "Shock traps"),
    ] {
        let other_settings =
            TrapKind::WITH_TRIGGER_OPTIONS.map(|other| (other, battle.trap_trigger(other)));
        for (trigger, pos) in TrapTrigger::ALL.into_iter().zip(option_row(name)) {
            click(&mut battle, &mut ui, pos);
            assert_eq!(battle.trap_trigger(kind), Some(trigger));
        }
        for (other, setting) in other_settings {
            if other != kind {
                assert_eq!(battle.trap_trigger(other), setting);
            }
        }
    }
    click(&mut battle, &mut ui, cannon[0]);
    assert!(battle.mounts[0].rate == Rate::Hold);
    for (range, &pos) in CannonRange::ALL.iter().zip(&cannon[1..]) {
        click(&mut battle, &mut ui, pos);
        assert!(battle.mounts[0].rate == Rate::Normal);
        assert!(battle.mounts[0].cannon_range == *range);
    }
    let heavy_machine_gun = option_row(Gun::HeavyMachineGun.spec().name);
    assert!(
        heavy_machine_guns
            .iter()
            .all(|&slot| battle.mounts[slot].anti_air_mode == AntiAirMode::Airborne)
    );
    for (mode, &pos) in AntiAirMode::ALL.into_iter().zip(&heavy_machine_gun[1..]) {
        click(&mut battle, &mut ui, pos);
        assert!(
            heavy_machine_guns
                .iter()
                .all(|&slot| battle.mounts[slot].anti_air_mode == mode)
        );
    }
    let turret = option_row(Gun::Turret.spec().name);
    click(&mut battle, &mut ui, turret[0]);
    assert!(
        turrets
            .iter()
            .all(|&slot| battle.mounts[slot].rate == Rate::Hold)
    );
    let density = turret[3];
    click(&mut battle, &mut ui, density);
    assert!(
        turrets
            .into_iter()
            .all(|slot| battle.mounts[slot].target == Target::Density)
    );
    assert!(
        battle
            .mounts
            .iter()
            .filter(|mount| mount.gun == Some(Gun::MachineGun))
            .all(|mount| mount.target != Target::Density)
    );

    for (pos, tooltip) in [
        (
            cannon[3],
            "Extended · 45% miss\nLonger range and lower accuracy.",
        ),
        (
            heavy_machine_gun[1],
            "Airborne\nEngage flying enemies only.\n7 shots/sec · 16 ammo/shot",
        ),
        (
            heavy_machine_gun[2],
            "Ground\nEngage ground enemies only, at reduced damage and range.\n5 shots/sec · 16 ammo/shot",
        ),
        (
            heavy_machine_gun[3],
            "All\nEngage both flying and ground enemies at the lowest fire rate.\n4 shots/sec · 16 ammo/shot",
        ),
        (
            density,
            "Density\nPrioritize the largest groups of enemies.",
        ),
        (
            option_row("Mines")[3],
            "Large\nLarge and huge ground enemies can trigger these traps.",
        ),
    ] {
        frame(&mut battle, &mut ui, vec![Event::PointerMoved(pos)]);
        frame(&mut battle, &mut ui, vec![]);
        let hovered = frame(&mut battle, &mut ui, vec![]);
        assert_eq!(
            hovered.platform_output.cursor_icon,
            egui::CursorIcon::PointingHand
        );
        assert!(label_at(&hovered.shapes, tooltip).is_some(), "{tooltip}");
    }

    let light_pos = WallEquipment::Searchlight.position(light);
    ui.map_center = light_pos + Vec2::X * 180.;
    let anchor = viewport.center() - egui::vec2(180., 0.);
    ui.hovered = FortTarget::at(&battle, light_pos, false);
    assert_eq!(ui.hovered, Some(FortTarget::Searchlight(light)));
    frame(&mut battle, &mut ui, vec![Event::PointerMoved(anchor)]);
    let hover = frame(&mut battle, &mut ui, vec![]).shapes;
    let (target, panel) = ui.engineering_popover.unwrap();
    assert_eq!(target, FortTarget::Searchlight(light));
    assert!((panel.width() - DETAIL_POPOVER_WIDTH).abs() <= 1.);
    assert!(label_at(&hover, &searchlight::description(&battle)).is_some());
    let power = hover
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text)
                if text.galley.text() == "Standard"
                    && panel.contains_rect(text.visual_bounding_rect()) =>
            {
                Some(text.visual_bounding_rect().center())
            }
            _ => None,
        })
        .unwrap();
    let track = track_near(&hover, power);
    let low = track.left_center().lerp(track.right_center(), 1. / 3.);
    ui.hovered = None;
    frame(&mut battle, &mut ui, vec![Event::PointerMoved(low)]);
    for pressed in [true, false] {
        frame(&mut battle, &mut ui, events_for(low, pressed));
    }
    assert_eq!(
        battle.searchlight(light).unwrap().power,
        SearchlightPower::Low
    );
    assert_eq!(
        battle.searchlight(other_light).unwrap().power,
        SearchlightPower::Standard
    );

    let group = frame(&mut battle, &mut ui, vec![Event::PointerMoved(density)]).shapes;
    let track = track_near(&group, label_at(&group, "Mixed").unwrap());
    assert_eq!(track.x_range(), machine_track.x_range());
    let high = track.right_center() - egui::vec2(2., 0.);
    frame(&mut battle, &mut ui, vec![Event::PointerMoved(high)]);
    for pressed in [true, false] {
        frame(&mut battle, &mut ui, events_for(high, pressed));
    }
    assert!(
        battle
            .searchlights()
            .all(|light| light.power == SearchlightPower::High)
    );
    let off = track.left_center() + egui::vec2(2., 0.);
    frame(&mut battle, &mut ui, vec![Event::PointerMoved(off)]);
    for pressed in [true, false] {
        frame(&mut battle, &mut ui, events_for(off, pressed));
    }
    assert!(
        battle
            .searchlights()
            .all(|light| light.power == SearchlightPower::Off)
    );

    ui.touch_input = true;
    ui.battle_controls_open = true;
    frame(&mut battle, &mut ui, vec![]);
    let compact = frame(&mut battle, &mut ui, vec![]).shapes;
    assert_defense_order(&compact);
    track_near(&compact, label_at(&compact, "Off").unwrap());
}

fn resupply(view: &mut egui::Ui, battle: &mut Battle, ui: &mut Interface) {
    const FLASH_SECONDS: f64 = 0.24;

    view.spacing_mut().item_spacing.y = 8.;
    let time = view.input(|input| input.time);
    let amount = Resupply::AMOUNT;
    for (supply, icon, resource) in [
        (Resupply::Ammo, Glyph::Ammo, "ammo"),
        (Resupply::Fuel, Glyph::Fuel, "fuel"),
    ] {
        let cost = supply.cost();
        let enabled = battle.can_resupply(supply);
        let sense = if enabled {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        };
        let (rect, response) =
            view.allocate_exact_size(egui::vec2(view.available_width(), 34.), sense);
        let label = format!("Buy {amount} {resource} for {cost} scrap");
        response
            .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, &label));
        let response = response.on_hover_text(label);
        let response = if enabled {
            response.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            response
        };
        let purchased_at = &mut ui.resupply_times[supply as usize];
        if response.clicked() && battle.issue_fort(FortOrder::Resupply(supply)) {
            *purchased_at = Some(time);
        }
        let flash = purchased_at
            .map(|start| (1. - (time - start) / FLASH_SECONDS).clamp(0., 1.) as f32)
            .unwrap_or(0.);
        let press = if response.is_pointer_button_down_on() {
            1.
        } else {
            flash
        };
        let painter = view.painter();
        let highlighted = response.hovered() || response.has_focus();
        row_surface(painter, rect, enabled, highlighted);
        if press > 0. {
            painter.rect(
                rect,
                5,
                PRESS_FILL.gamma_multiply(press),
                Stroke::new(1., PRESS_EDGE.gamma_multiply(press)),
                StrokeKind::Inside,
            );
        }
        if flash > 0. {
            view.ctx().request_repaint();
        }

        let left = rect.left_center();
        let icon_tint = if enabled { ACCENT } else { MUTED }.lerp_to_gamma(PRESS_EDGE, press);
        let amount_tint = if enabled { INK } else { MUTED }.lerp_to_gamma(INK, press);
        glyph(painter, left + egui::vec2(16., 0.), icon, icon_tint, 0.95);
        painter.text(
            left + egui::vec2(30., 0.),
            Align2::LEFT_CENTER,
            format!("+{amount}"),
            FontId::monospace(15.),
            amount_tint,
        );
        currency_amount(
            painter,
            rect.right_center() - egui::vec2(9., 0.),
            Glyph::Scrap,
            cost,
            icon_tint,
            13.,
        );
    }
}

#[cfg(test)]
#[test]
fn emergency_resupply_buttons_work_while_combat_is_paused() {
    use bevy::prelude::World;

    use crate::combat::Sound;

    let label = format!("+{}", Resupply::AMOUNT);
    let positions = |output: &egui::FullOutput| {
        output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) if text.galley.text() == label => {
                    Some(text.visual_bounding_rect().center())
                }
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let row_fill = |output: &egui::FullOutput, pos: Pos2, scale: f32| {
        output
            .shapes
            .iter()
            .rev()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(row)
                    if (row.rect.height() - 34. * scale).abs() <= 0.5 && row.rect.contains(pos) =>
                {
                    Some(row.fill)
                }
                _ => None,
            })
    };
    let click = |pos, pressed| {
        vec![egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }]
    };
    for (size, compact) in [
        ([1360., 850.], false),
        ([2040., 1275.], false),
        ([540., 850.], true),
    ] {
        let ctx = egui::Context::default();
        let viewport = Rect::from_min_size(Pos2::ZERO, size.into());
        let scale = if compact {
            1.
        } else {
            hud_transform(viewport).scaling
        };
        let mut battle = Battle::new(false);
        battle.start_night();
        battle.scrap = Resupply::Ammo.cost() + Resupply::Fuel.cost();
        let (initial_ammo, initial_fuel) = (battle.ammo, battle.fuel);
        let mut ui = Interface::default();
        ui.paused = true;
        ui.touch_input = compact;
        ui.battle_controls_open = compact;
        let mut next = NextState::default();
        let mut world = World::new();
        let mut commands = world.commands();
        let mut frame = |time, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(viewport),
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |root| {
                    draw(
                        root.ctx(),
                        viewport,
                        &mut battle,
                        &mut ui,
                        &mut next,
                        &mut commands,
                    );
                },
            );
            output.textures_delta.clear();
            output
        };
        frame(0., vec![]);
        let mut buttons = positions(&frame(0.1, vec![]));
        buttons.sort_by(|a, b| a.y.total_cmp(&b.y));
        assert_eq!(buttons.len(), 2);
        let gain_position = |output: &egui::FullOutput| {
            positions(output)
                .into_iter()
                .find(|pos| buttons.iter().all(|button| button.distance(*pos) > 8.))
        };
        let mut gain_positions = Vec::new();
        for (index, &pos) in buttons.iter().enumerate() {
            let time = 1. + index as f64 * 2.;
            let hover = frame(time, vec![egui::Event::PointerMoved(pos)]);
            assert_eq!(
                hover.platform_output.cursor_icon,
                egui::CursorIcon::PointingHand
            );
            let press = frame(time + 0.02, click(pos, true));
            let pressed_fill = row_fill(&press, pos, scale);
            assert!(pressed_fill.is_some());
            assert_ne!(pressed_fill, row_fill(&hover, pos, scale));
            assert!(gain_position(&press).is_none());
            let release = frame(time + 0.04, click(pos, false));
            assert_eq!(row_fill(&release, pos, scale), pressed_fill);
            let gain_start = gain_position(&release).unwrap();
            let gain_later = gain_position(&frame(time + 0.5, vec![])).unwrap();
            assert!(gain_later.y < gain_start.y);
            assert!(gain_position(&frame(time + 1., vec![])).is_none());
            gain_positions.push(gain_start);
        }
        assert!(gain_positions[0].x < gain_positions[1].x);
        let pos = buttons[0];
        frame(5., vec![egui::Event::PointerMoved(pos)]);
        frame(5.02, click(pos, true));
        assert!(gain_position(&frame(5.04, click(pos, false))).is_none());
        assert_eq!(battle.ammo, initial_ammo + Resupply::AMOUNT);
        assert_eq!(battle.fuel, initial_fuel + Resupply::AMOUNT);
        assert_eq!(battle.scrap, 0);
        assert!(matches!(
            battle.sounds.as_slice(),
            [
                Sound::Resupply(Resupply::Ammo),
                Sound::Resupply(Resupply::Fuel)
            ]
        ));
        assert!(ui.paused);
    }
}

fn slot_location(slot: usize, mount: Mount) -> String {
    if mount.in_camp() {
        format!("CAMP · EMPLACEMENT {}", slot - WALL_MOUNT_COUNT + 1)
    } else if mount.in_field() {
        let field_slot = slot - CAMP_MOUNT_COUNT;
        format!(
            "{} FIELD · EMPLACEMENT {}",
            side_name(field_slot / FIELD_MOUNTS_PER_SIDE),
            field_slot % FIELD_MOUNTS_PER_SIDE + 1
        )
    } else {
        format!(
            "{} WALL · MOUNT {}",
            side_name(slot / WALL_MOUNTS_PER_SIDE),
            slot % WALL_MOUNTS_PER_SIDE + 1
        )
    }
}

fn armory(view: &mut egui::Ui, battle: &mut Battle, ui: &Interface) {
    if view.available_width() >= 680. {
        for guns in Gun::ALL.chunks(2) {
            view.columns_const(|[left, right]| {
                armory_weapon(left, battle, ui, guns[0]);
                if let Some(&gun) = guns.get(1) {
                    armory_weapon(right, battle, ui, gun);
                }
            });
        }
    } else {
        for gun in Gun::ALL {
            armory_weapon(view, battle, ui, gun);
        }
    }
}

fn armory_weapon(view: &mut egui::Ui, battle: &mut Battle, ui: &Interface, gun: Gun) {
    let level = battle.gun_level(gun);
    let spec = battle.gun_spec(gun);
    let width = view.available_width();
    let clicked = window_frame()
        .inner_margin(egui::Margin::same(10))
        .show(view, |view| {
            view.set_width(width - 22.);
            view.spacing_mut().item_spacing.x = 8.;
            let portrait_size = if view.available_width() < 285. {
                78.
            } else {
                96.
            };
            let touch = ui.touch_input || mobile::compact(view.ctx().content_rect());
            let clicked = view
                .horizontal_top(|view| {
                    let (rect, _) = view.allocate_exact_size(
                        egui::Vec2::splat(portrait_size),
                        egui::Sense::hover(),
                    );
                    view.painter().rect(
                        rect,
                        6,
                        view.visuals().extreme_bg_color,
                        Stroke::new(1., BORDER),
                        StrokeKind::Inside,
                    );
                    gun_icon(
                        view.painter(),
                        rect.center(),
                        Some(gun),
                        &ui.gun_textures,
                        portrait_size - 10.,
                    );
                    view.vertical(|view| {
                        view.spacing_mut().item_spacing.y = 4.;
                        let title_beside_upgrade = view.available_width() >= 270.;
                        let title = |view: &mut egui::Ui| {
                            view.label(RichText::new(spec.name).size(18.).strong());
                            view.horizontal(|view| {
                                glyph_widget(view, Glyph::Level, ACCENT, 16.);
                                view.label(
                                    RichText::new(format!("Level {level}"))
                                        .size(13.)
                                        .color(ACCENT),
                                );
                            });
                        };
                        let clicked = view
                            .with_layout(egui::Layout::right_to_left(egui::Align::Min), |view| {
                                let clicked = armory_upgrade(view, battle, gun, level, touch);
                                if title_beside_upgrade {
                                    view.vertical(|view| {
                                        view.set_width(view.available_width());
                                        title(view);
                                    });
                                }
                                clicked
                            })
                            .inner;
                        if !title_beside_upgrade {
                            title(view);
                        }
                        view.add(
                            egui::Label::new(
                                RichText::new(armory_weapon_description(gun))
                                    .size(13.)
                                    .color(MUTED),
                            )
                            .wrap(),
                        );
                        clicked
                    })
                    .inner
                })
                .inner;
            view.separator();
            weapon_stats(view, battle, gun, &spec, None);
            view.separator();

            view.label(RichText::new("Base stats per level").size(13.).strong());
            armory_levels(view, gun, level);
            clicked
        })
        .inner;
    if clicked {
        battle.issue_fort(FortOrder::UpgradeGun(gun));
    }
}

fn armory_weapon_description(gun: Gun) -> &'static str {
    match gun {
        Gun::MachineGun => {
            "Picks off light ground enemies near the wall. Higher fire rates use more ammo per shot."
        }
        Gun::Cannon => {
            "Fires shells that damage enemies close to the impact. Use it when small groups bunch up near the wall."
        }
        Gun::HeavyMachineGun => {
            "Deals extra damage to flyers. Airborne fires fastest, followed by Ground. All engages both at the lowest fire rate."
        }
        Gun::Flamethrower => {
            "Spreads fire over a small area at close range. It works best against tightly packed, unarmored enemies."
        }
        Gun::Artillery => {
            "Fires armor-piercing rounds at a single target from long range. Use it to weaken armored enemies before they reach the wall."
        }
        Gun::Mortar => {
            "Lobs shells at targets in the same direction. One shell can hit a tight group, and several can focus on a large enemy."
        }
        Gun::Turret => {
            "Rounds keep their full damage as they pass through enemies they kill. A surviving enemy stops the round."
        }
        Gun::Missile => {
            "Launches rockets together. One rocket can hit a tight group, and several can focus on a large enemy."
        }
    }
}

fn armory_upgrade(view: &mut egui::Ui, battle: &Battle, gun: Gun, level: u8, touch: bool) -> bool {
    let cost = battle.gun_upgrade_cost(gun);
    let blocker = match cost {
        None => Some(PurchaseBlocker::Limit("Max level")),
        Some(_) if !battle.gun_upgrade_unlocked(gun) => {
            Some(PurchaseBlocker::Research("Not researched".into()))
        }
        Some(_) if battle.phase != Phase::Day => Some(PurchaseBlocker::Unavailable("Daytime only")),
        Some(cost) if battle.scrap < cost => {
            Some(PurchaseBlocker::Resources("Not enough scrap".into()))
        }
        Some(_) => None,
    };
    let enabled = blocker.is_none();
    let height = if touch { mobile::TAP_HEIGHT } else { 38. };
    let (rect, response) = view
        .add_enabled_ui(enabled, |view| {
            view.allocate_exact_size(egui::vec2(101., height), egui::Sense::click())
        })
        .inner;
    let next = level + 1;
    let mut label = if let Some(cost) = cost {
        format!(
            "Upgrade {} to level {next} for {cost} scrap",
            gun.spec().name
        )
    } else {
        gun.spec().name.to_owned()
    };
    if let Some(blocker) = &blocker {
        label.push('\n');
        label.push_str(blocker.reason());
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, &label));
    let painter = view.painter();
    let mut center = rect.center();
    if let Some(blocker) = &blocker {
        let style = blocker.style();
        painter.rect(
            rect,
            5,
            style.fill,
            Stroke::new(1., style.border),
            StrokeKind::Inside,
        );
        painter.text(
            center + egui::vec2(0., if cost.is_some() { 8. } else { 0. }),
            Align2::CENTER_CENTER,
            blocker.reason(),
            FontId::proportional(11.),
            style.text,
        );
        center.y -= 8.;
    } else {
        row_surface(
            painter,
            rect,
            true,
            response.hovered() || response.has_focus(),
        );
    }

    if let Some(cost) = cost {
        let color = match &blocker {
            None => ACCENT,
            Some(PurchaseBlocker::Resources(_)) => WALL_DANGER,
            _ => MUTED,
        };
        glyph(
            painter,
            Pos2::new(rect.left() + 14., center.y),
            if matches!(blocker, Some(PurchaseBlocker::Research(_))) {
                Glyph::Lock
            } else {
                Glyph::ArrowUp
            },
            color,
            0.85,
        );
        painter.text(
            Pos2::new(rect.left() + 25., center.y),
            Align2::LEFT_CENTER,
            next,
            FontId::monospace(14.),
            if enabled { INK } else { MUTED },
        );
        currency_amount(
            painter,
            Pos2::new(rect.right() - 9., center.y),
            Glyph::Scrap,
            cost,
            color,
            14.,
        );
    }
    enabled
        && response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
}

#[cfg(test)]
#[test]
fn armory_shows_all_weapons_and_upgrades_through_level_five() {
    fn click(mut frame: impl FnMut(Vec<egui::Event>), pos: Pos2) {
        frame(vec![egui::Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            frame(vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            }]);
        }
    }

    let ctx = egui::Context::default();
    ctx.all_styles_mut(|style| {
        style.interaction.tooltip_delay = 0.;
        style.interaction.show_tooltips_only_when_still = false;
    });
    let viewport = Rect::from_min_size(Pos2::ZERO, egui::vec2(1160., 1600.));
    let mut battle = Battle::new(false);
    battle.scrap = 300;
    let mut ui = Interface::default();
    ui.gun_textures = Gun::ALL.map(|gun| {
        Some(ctx.load_texture(
            gun.spec().image,
            egui::ColorImage::filled([8, 12], Color32::WHITE),
            egui::TextureOptions::LINEAR,
        ))
    });
    let mut frame = |events| {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(viewport),
                events,
                ..Default::default()
            },
            |root| {
                egui::CentralPanel::default().show(root, |view| armory(view, &mut battle, &ui));
            },
        );
        output.textures_delta.clear();
        output.shapes
    };
    let text_rects = |shapes: &[egui::epaint::ClippedShape], label: &str| {
        shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) if text.galley.text() == label => {
                    let rect = text.visual_bounding_rect();
                    clipped.clip_rect.contains_rect(rect).then_some(rect)
                }
                _ => None,
            })
            .collect::<Vec<_>>()
    };

    frame(vec![]);
    let mut shapes = frame(vec![]);
    let levels = text_rects(&shapes, "Level 1");
    for gun in Gun::ALL {
        let title = text_rects(&shapes, gun.spec().name)[0];
        let description = text_rects(&shapes, armory_weapon_description(gun))[0];
        assert!(
            levels.iter().any(|level| {
                (level.left() - title.left() - 24.).abs() < 2.
                    && level.top() > title.bottom()
                    && level.bottom() < description.top()
            }),
            "{gun:?}"
        );
        let texture = ui.gun_textures[gun as usize].as_ref().unwrap().id();
        assert!(
            shapes.iter().any(|clipped| {
                let rect = clipped.shape.visual_bounding_rect();
                matches!(&clipped.shape, egui::Shape::Mesh(mesh) if mesh.texture_id == texture)
                    && rect.height() >= 80.
                    && rect.right() < title.left()
                    && rect.y_range().intersects(title.y_range())
            }),
            "{gun:?}"
        );
    }
    for label in [
        "1–5 ammo/shot",
        "8 damage",
        "10% armor pen.",
        "No AoE",
        "17 m range",
        "4.1 m radius",
        "3–24 fuel/shot",
        "6.2 m radius",
        "200 damage",
        "110",
    ] {
        assert!(!text_rects(&shapes, label).is_empty(), "{label}");
    }
    for (label, count) in [
        ("Level 1", 8),
        ("Base stats per level", 8),
        ("Ammo/shot", 7),
        ("Fuel/shot", 1),
        ("Damage", 7),
        ("Armor pen.", 1),
        ("Shots/sec", 2),
        ("Salvos/sec", 1),
        ("Range", 8),
        ("Radius (m)", 1),
        ("Max salvo", 2),
    ] {
        assert_eq!(text_rects(&shapes, label).len(), count, "{label}");
    }
    let missile_title = text_rects(&shapes, "Missile launcher")[0];
    let missile_ammo_row = text_rects(&shapes, "Ammo/shot")
        .into_iter()
        .find(|rect| rect.top() > missile_title.bottom() && rect.left() > viewport.center().x)
        .unwrap();
    for value in ["4–6", "6–9", "8–13", "11–18", "15–24"] {
        assert!(
            text_rects(&shapes, value).into_iter().any(|rect| {
                rect.left() > missile_ammo_row.right()
                    && missile_ammo_row.y_range().contains(rect.center().y)
            }),
            "{value}"
        );
    }
    assert!(
        text_rects(&shapes, "Damage").into_iter().all(|rect| {
            rect.bottom() < missile_title.top() || rect.right() < viewport.center().x
        })
    );
    let turret_title = text_rects(&shapes, "Turret")[0];
    let turret_rate_row = text_rects(&shapes, "Shots/sec")
        .into_iter()
        .find(|rect| rect.top() > turret_title.bottom() && rect.right() < viewport.center().x)
        .unwrap();
    for value in ["0.71", "0.75", "0.79", "0.82", "0.86"] {
        assert!(text_rects(&shapes, value).into_iter().any(|rect| {
            rect.right() < viewport.center().x
                && turret_rate_row.y_range().contains(rect.center().y)
        }));
    }
    let second_row = text_rects(&shapes, "Anti-air")[0].top();
    let first_card = |rect: &Rect| rect.top() < second_row && rect.right() < viewport.center().x;
    let range_row = text_rects(&shapes, "Range")
        .into_iter()
        .find(first_card)
        .unwrap();
    for label in ["Level", "Damage"] {
        let row_label = text_rects(&shapes, label)
            .into_iter()
            .find(first_card)
            .unwrap();
        assert!((row_label.left() - range_row.left()).abs() < 2., "{label}");
    }
    for value in ["17", "22", "26", "30", "35"] {
        assert!(
            text_rects(&shapes, value)
                .into_iter()
                .filter(first_card)
                .any(|rect| range_row.y_range().contains(rect.center().y)),
            "{value}"
        );
    }
    for value in ["8", "12", "16", "20", "24"] {
        assert_eq!(
            text_rects(&shapes, value)
                .into_iter()
                .filter(first_card)
                .filter(|rect| rect.bottom() < range_row.top())
                .count(),
            1,
            "{value}"
        );
    }

    let cannon_upgrade = text_rects(&shapes, "42")
        .into_iter()
        .find(|rect| rect.top() < second_row && rect.left() > viewport.center().x)
        .unwrap()
        .center();
    let machine_gun_upgrade = text_rects(&shapes, "30")
        .into_iter()
        .find(first_card)
        .unwrap()
        .center();
    for (name, pos) in [
        ("Machine gun", machine_gun_upgrade),
        ("Cannon", cannon_upgrade),
    ] {
        let title = text_rects(&shapes, name)[0];
        let button = shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(button)
                    if button.rect.width() == 101. && button.rect.contains(pos) =>
                {
                    Some(button.rect)
                }
                _ => None,
            })
            .unwrap();
        let card = shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(card)
                    if card.fill == PANEL
                        && card.rect.contains_rect(button)
                        && card.rect.contains_rect(title) =>
                {
                    Some(card.rect)
                }
                _ => None,
            })
            .unwrap();
        assert!(
            (button.top() - card.top() - 11.).abs() < 1.
                && (card.right() - button.right() - 11.).abs() < 1.,
            "{name}: card {card:?}, upgrade button {button:?}"
        );
    }
    for pos in [machine_gun_upgrade, cannon_upgrade] {
        frame(vec![egui::Event::PointerMoved(pos)]);
        let hovered = frame(vec![]);
        assert!(!hovered.iter().any(|clipped| {
            matches!(&clipped.shape, egui::Shape::Text(text)
                if text.galley.text().starts_with("Upgrade "))
        }));
    }
    click(
        |events| {
            frame(events);
        },
        cannon_upgrade,
    );
    shapes = frame(vec![]);
    for (level, cost, supply) in [
        (2, "30", "3–7 ammo/shot"),
        (3, "60", "5–9 ammo/shot"),
        (4, "90", "8–12 ammo/shot"),
        (5, "120", "12–16 ammo/shot"),
    ] {
        let pos = text_rects(&shapes, cost)
            .into_iter()
            .find(first_card)
            .unwrap()
            .center();
        click(
            |events| {
                frame(events);
            },
            pos,
        );
        shapes = frame(vec![]);
        assert_eq!(text_rects(&shapes, &format!("Level {level}")).len(), 1);
        let spec = Gun::MachineGun.spec_at_level(level);
        for label in [
            format!("{:.0} damage", spec.damage),
            format!("{:.0} m range", world_to_meters(spec.range)),
            supply.to_owned(),
        ] {
            assert!(
                text_rects(&shapes, &label).iter().any(first_card),
                "{label}"
            );
        }
    }
    assert!(
        text_rects(&shapes, "120")
            .into_iter()
            .all(|rect| !first_card(&rect))
    );
    assert_eq!(battle.gun_level(Gun::MachineGun), 5);
    assert_eq!(battle.gun_level(Gun::Cannon), 1);
    assert_eq!(battle.scrap, 0);
}

#[cfg(test)]
#[test]
fn armory_scrolls_to_the_last_weapon_on_a_phone() {
    let ctx = egui::Context::default();
    let viewport = Rect::from_min_size(Pos2::ZERO, egui::vec2(300., 560.));
    let mut battle = Battle::new(false);
    let mut ui = Interface::default();
    let mut frame = |events| {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(viewport),
                events,
                ..Default::default()
            },
            |root| inspector(root.ctx(), viewport, &mut battle, &mut ui, Site::Armory),
        );
        output.textures_delta.clear();
        output.shapes
    };
    let visible = |shapes: &[egui::epaint::ClippedShape], label: &str| {
        shapes.iter().any(|clipped| {
            matches!(&clipped.shape, egui::Shape::Text(text)
                if text.galley.text() == label
                    && clipped.clip_rect.contains_rect(text.visual_bounding_rect()))
        })
    };

    frame(vec![]);
    let shapes = frame(vec![egui::Event::PointerMoved(viewport.center())]);
    assert!(visible(&shapes, "Machine gun"));
    assert!(visible(&shapes, armory_weapon_description(Gun::MachineGun)));
    assert!(visible(&shapes, "No AoE"));
    assert!(visible(&shapes, "Base stats per level"));
    assert!(!visible(&shapes, "Turret"));

    for phase in [
        egui::TouchPhase::Start,
        egui::TouchPhase::Move,
        egui::TouchPhase::End,
    ] {
        frame(vec![egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0., -4800.),
            phase,
            modifiers: egui::Modifiers::NONE,
        }]);
    }
    let shapes = frame(vec![]);
    assert!(visible(&shapes, "Missile launcher"));
    assert!(visible(&shapes, "11.0 m radius"));
    assert!(visible(&shapes, "Salvos/sec"));
    assert!(visible(&shapes, "0.80"));
    assert!(visible(&shapes, "Max salvo"));
    assert!(visible(&shapes, "Ammo/shot"));
    assert!(visible(&shapes, "15–24"));
    assert!(visible(&shapes, "112"));
    assert!(!visible(&shapes, "Machine gun"));
}

fn armory_levels(view: &mut egui::Ui, gun: Gun, current_level: u8) {
    let narrow = view.available_width() < 320.;
    let label_width = if narrow { 82. } else { 91. };
    let gap = 5.;
    let value_width = ((view.available_width() - label_width) / f32::from(MAX_GUN_LEVEL) - gap)
        .floor()
        .max(24.);
    let heading = |view: &mut egui::Ui, icon, label| {
        let size = egui::vec2(label_width, 16.);
        view.allocate_ui_with_layout(
            size,
            egui::Layout::left_to_right(egui::Align::Center),
            |view| {
                view.set_min_size(size);
                glyph_widget(view, icon, ACCENT, 16.);
                view.add(egui::Label::new(RichText::new(label).size(12.).color(MUTED)).extend());
            },
        );
    };
    let cell = |view: &mut egui::Ui, text: String, level, bold: bool| {
        let color = if level == current_level { ACCENT } else { INK };
        let text = RichText::new(text)
            .size(if narrow { 11. } else { 12. })
            .monospace()
            .color(color);
        view.add_sized(
            [value_width, 16.],
            egui::Label::new(if bold { text.strong() } else { text }).halign(egui::Align::Center),
        );
    };
    let specs = (1..=MAX_GUN_LEVEL).map(|level| (level, gun.spec_at_level(level)));
    let row = |view: &mut egui::Ui, icon, label, value: fn(GunSpec) -> String| {
        view.horizontal(|view| {
            heading(view, icon, label);
            for (level, spec) in specs.clone() {
                cell(view, value(spec), level, false);
            }
        });
    };

    view.scope(|view| {
        view.spacing_mut().item_spacing = egui::vec2(gap, 3.);
        view.horizontal(|view| {
            heading(view, Glyph::Level, "Level");
            for level in 1..=MAX_GUN_LEVEL {
                cell(view, level.to_string(), level, true);
            }
        });
        let (supply_icon, supply_label) = if gun == Gun::Flamethrower {
            (Glyph::Fuel, "Fuel/shot")
        } else {
            (Glyph::Ammo, "Ammo/shot")
        };
        view.horizontal(|view| {
            heading(view, supply_icon, supply_label);
            for (level, spec) in specs.clone() {
                cell(view, shot_supply_range(gun, &spec), level, false);
            }
        });
        if gun != Gun::Missile {
            row(view, Glyph::Damage, "Damage", |spec| {
                format!("{:.0}", spec.damage)
            });
        }
        row(view, Glyph::Crosshair, "Range", |spec| {
            format!("{:.0}", world_to_meters(spec.range))
        });
        match gun {
            Gun::Artillery => row(view, Glyph::ArmorPenetration, "Armor pen.", |spec| {
                format!("{:.0}%", spec.penetration * 100.)
            }),
            Gun::HeavyMachineGun => row(view, Glyph::Clock, "Shots/sec", |spec| {
                format!("{:.0}", AntiAirMode::Airborne.shot_interval(&spec).recip())
            }),
            Gun::Turret => row(view, Glyph::Clock, "Shots/sec", |spec| {
                format!("{:.2}", spec.interval.recip())
            }),
            Gun::Missile => row(view, Glyph::Clock, "Salvos/sec", |spec| {
                format!("{:.2}", spec.interval.recip())
            }),
            Gun::Flamethrower => row(view, Glyph::Group, "Radius (m)", |spec| {
                format!("{:.1}", world_to_meters(spec.splash))
            }),
            _ => {}
        }
        if gun.fires_salvos() {
            row(view, Glyph::Ammo, "Max salvo", |spec| {
                spec.max_salvo_size.to_string()
            });
        }
    });
}

fn within_popover(pointer: Pos2, anchor: Pos2, panel: Rect, bridge_height: f32) -> bool {
    // Bridge the gap so the panel stays open while the pointer moves onto it.
    let bridge =
        Rect::from_two_pos(anchor, panel.clamp(anchor)).expand2(egui::vec2(1., bridge_height));
    panel.contains(pointer) || bridge.contains(pointer)
}

fn mount_popover(ctx: &egui::Context, vp: Rect, battle: &mut Battle, ui: &mut Interface) {
    if ui.touch_input {
        touch_mount_panel(ctx, vp, battle, ui);
        return;
    }
    let Some(pointer) = ctx.input(|input| input.pointer.hover_pos()) else {
        ui.mount_popover = None;
        return;
    };
    let screen_pos = |mount: Mount| {
        let offset = (mount.pos - ui.map_center) / ui.map_scale;
        vp.center() + egui::vec2(offset.x, -offset.y)
    };
    let slot = ui
        .mount_popover
        .filter(|&(slot, panel)| {
            let anchor = screen_pos(battle.mounts[slot]);
            let mut bridge = Rect::from_two_pos(anchor, panel.clamp(anchor));
            // Leave room to angle down to the lower rows before entering the panel.
            bridge.max.y = bridge.bottom().max((anchor.y + 64.).min(panel.bottom()));
            panel.contains(pointer) || bridge.contains(pointer)
        })
        .map(|(slot, _)| slot)
        .or(match ui.hovered {
            Some(FortTarget::Mount(slot)) => Some(slot),
            _ => None,
        });
    let Some(slot) = slot else {
        ui.mount_popover = None;
        return;
    };
    let mount = battle.mounts[slot];
    if !FortTarget::Mount(slot).accessible(battle) || !battle.mount_supported(&mount) {
        ui.mount_popover = None;
        return;
    }
    let anchor = screen_pos(mount);
    if !vp.contains(anchor) {
        ui.mount_popover = None;
        return;
    }
    let width = match (battle.phase, mount.gun) {
        (Phase::Night, Some(_)) => 224.,
        (_, Some(_)) => DETAIL_POPOVER_WIDTH.min(vp.width() - 2. * mobile::INSET),
        (_, None) => 242.,
    };
    let x = if anchor.x + width + 28. <= vp.right() {
        anchor.x + 23.
    } else {
        anchor.x - width - 23.
    };
    let y = (anchor.y - 30.).max(vp.top() + 8.);
    let result = egui::Area::new(Id::new(("mount-popover", slot)))
        .order(egui::Order::Foreground)
        .constrain_to(vp.shrink(5.))
        .fixed_pos(Pos2::new(x, y))
        .default_size([width, 210.])
        .fade_in(false)
        .show(ctx, |view| {
            window_frame()
                .inner_margin(egui::Margin::same(9))
                .show(view, |view| {
                    view.set_width(width - 20.);
                    view.set_max_width(width - 20.);
                    if battle.phase == Phase::Day && mount.gun.is_none() {
                        // The reused popover can be shorter than the weapon list.
                        let height = (vp.height() - 28.).max(95.);
                        view.set_max_height(height);
                        let scroll = egui::ScrollArea::vertical()
                            .show(view, |view| weapon_picker(view, battle, ui, slot, mount));
                        scrollbar_cursor(view, scroll);
                    } else {
                        mount_contents(view, battle, ui, slot, mount);
                    }
                });
        });
    ui.mount_popover = Some((slot, result.response.rect));
}

fn touch_mount_panel(ctx: &egui::Context, vp: Rect, battle: &mut Battle, ui: &mut Interface) {
    let Some(slot) = ui.tapped_mount else { return };
    let mount = battle.mounts[slot];
    if !FortTarget::Mount(slot).accessible(battle) || !battle.mount_supported(&mount) {
        ui.tapped_mount = None;
        return;
    }
    let bottom = if battle.phase == Phase::Night {
        60.
    } else {
        mobile::INSET
    };
    egui::Area::new(Id::new(("touch-mount", slot)))
        .anchor(Align2::CENTER_BOTTOM, [0., -bottom])
        .constrain_to(vp.shrink(mobile::INSET))
        .order(egui::Order::Foreground)
        .fade_in(false)
        .show(ctx, |view| {
            window_frame().inner_margin(9).show(view, |view| {
                view.set_width((vp.width() - 2. * mobile::INSET).min(TOUCH_POPOVER_WIDTH) - 20.);
                if battle.phase == Phase::Day {
                    view.horizontal(|view| {
                        view.label(
                            RichText::new(slot_location(slot, mount))
                                .size(11.)
                                .color(ACCENT),
                        );
                        touch_mount_close(view, ui);
                    });
                }
                let scroll = egui::ScrollArea::vertical()
                    .max_height((vp.height() - bottom - 144.).max(95.))
                    .show(view, |view| mount_contents(view, battle, ui, slot, mount));
                scrollbar_cursor(view, scroll);
            });
        });
}

fn touch_mount_close(view: &mut egui::Ui, ui: &mut Interface) {
    view.with_layout(egui::Layout::right_to_left(egui::Align::Center), |view| {
        if icon_button(view, Glyph::Close, "Close", mobile::TAP_HEIGHT) {
            ui.tapped_mount = None;
        }
    });
}

fn mount_contents(
    view: &mut egui::Ui,
    battle: &mut Battle,
    ui: &mut Interface,
    slot: usize,
    mount: Mount,
) {
    match (battle.phase, mount.gun) {
        (Phase::Day, None) => weapon_picker(view, battle, ui, slot, mount),
        (Phase::Day, Some(gun)) => weapon_details(view, battle, ui, slot, gun),
        (Phase::Night, Some(gun)) => firing_panel(view, battle, ui, slot, gun),
        _ => {}
    }
}

fn weapon_details(view: &mut egui::Ui, battle: &mut Battle, ui: &Interface, slot: usize, gun: Gun) {
    let mount = battle.mounts[slot];
    let spec = battle.gun_spec(gun);
    view.horizontal(|view| {
        view.label(RichText::new(spec.name).size(16.).strong());
        view.with_layout(egui::Layout::right_to_left(egui::Align::Center), |view| {
            if sell_button(view, gun.sell_value(), ui.touch_input) {
                battle.issue_fort(FortOrder::SellGun(slot));
            }
        });
    });

    view.horizontal(|view| {
        let (rect, _) = view.allocate_exact_size(egui::vec2(40., 38.), egui::Sense::hover());
        gun_icon(
            view.painter(),
            rect.center(),
            Some(gun),
            &ui.gun_textures,
            38.,
        );
        view.vertical(|view| {
            view.label(RichText::new(format!("Level {}", battle.gun_level(gun))).color(ACCENT));
            view.label(RichText::new(spec.role).size(12.).color(MUTED));
        });
    });
    view.separator();

    weapon_stats(view, battle, gun, &spec, Some(mount));
}

fn sell_button(view: &mut egui::Ui, refund: u32, touch: bool) -> bool {
    let height = if touch { mobile::TAP_HEIGHT } else { 24. };
    let (rect, response) = view.allocate_exact_size(egui::vec2(57., height), egui::Sense::click());
    let response = response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_ui(|view| {
            view.horizontal(|view| {
                view.spacing_mut().item_spacing.x = 3.;
                view.label("Refunds");
                glyph_widget(view, Glyph::Scrap, ACCENT, 16.);
                view.label(refund.to_string());
            });
        });
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Sell"));
    let painter = view.painter();
    row_surface(
        painter,
        rect,
        true,
        response.hovered() || response.has_focus(),
    );
    glyph(
        painter,
        Pos2::new(rect.left() + 13., rect.center().y),
        Glyph::Sell,
        ACCENT,
        0.75,
    );
    painter.text(
        Pos2::new(rect.left() + 25., rect.center().y),
        Align2::LEFT_CENTER,
        "Sell",
        FontId::proportional(13.),
        INK,
    );
    response.clicked()
}

fn shot_supply_range(gun: Gun, spec: &GunSpec) -> String {
    let max = gun.max_shot_supply(spec);
    if max > spec.supply {
        format!("{}–{max}", spec.supply)
    } else {
        max.to_string()
    }
}

fn weapon_stats(
    view: &mut egui::Ui,
    battle: &Battle,
    gun: Gun,
    spec: &GunSpec,
    mount: Option<Mount>,
) {
    let kind = gun.damage_kind();
    let damage = spec.damage * battle.weapon_damage_bonus(kind);
    let splash = world_to_meters(spec.splash * battle.weapon_splash_bonus(kind));
    let range_bonus = battle.weapon_range_bonus();
    let range = mount.map_or(spec.range + range_bonus, |mount| {
        mount.weapon_range(spec, range_bonus)
    });
    let (supply_icon, supply_label, supply_tooltip) = if gun == Gun::Flamethrower {
        (Glyph::Fuel, "fuel/shot", "Fuel per shot")
    } else {
        (Glyph::Ammo, "ammo/shot", "Ammo per shot")
    };
    let radius_tooltip = if gun == Gun::Flamethrower {
        "Flame radius"
    } else {
        "Blast radius"
    };
    let cost = mount.map_or_else(
        || shot_supply_range(gun, spec),
        |mount| mount.shot_supply(spec).to_string(),
    );
    let supply = format!("{cost} {supply_label}");
    let damage = format!("{damage:.0} damage");
    let penetration = format!("{:.0}% armor pen.", spec.penetration * 100.);
    let area = if splash > 0. {
        format!("{splash:.1} m radius")
    } else {
        "No AoE".to_owned()
    };
    let range = format!("{:.0} m range", world_to_meters(range));
    let stat = |view: &mut egui::Ui, icon, label: &str, tooltip: &str| {
        view.scope(|view| {
            view.spacing_mut().item_spacing.x = 2.;
            view.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
            let response = stat_with_icon(view, icon, label);
            if mount.is_some() {
                response.on_hover_text(tooltip);
            }
        });
    };
    let gap = 4.;
    let column_width = (view.available_width() - gap) / 2.;
    view.horizontal_top(|view| {
        view.spacing_mut().item_spacing.x = gap;
        view.vertical(|left| {
            left.set_min_width(column_width);
            stat(left, supply_icon, &supply, supply_tooltip);
            stat(left, Glyph::Damage, &damage, "Damage");
            stat(
                left,
                Glyph::ArmorPenetration,
                &penetration,
                "Armor penetration",
            );
        });
        view.vertical(|right| {
            stat(right, Glyph::Group, &area, radius_tooltip);
            stat(right, Glyph::Crosshair, &range, "Range");
        });
    });
}

fn stat_with_icon(view: &mut egui::Ui, icon: Glyph, label: &str) -> egui::Response {
    view.horizontal(|view| {
        glyph_widget(view, icon, ACCENT, 16.);
        view.label(RichText::new(label).size(12.).color(INK));
    })
    .response
}

fn firing_panel(
    view: &mut egui::Ui,
    battle: &mut Battle,
    ui: &mut Interface,
    slot: usize,
    gun: Gun,
) {
    view.style_mut().interaction.selectable_labels = false;
    let level = battle.gun_level(gun);
    let spec = battle.gun_spec(gun);
    let label = view
        .horizontal(|view| {
            let label = view
                .vertical(|view| {
                    let label = view.label(RichText::new(spec.name).size(19.).strong());
                    view.label(RichText::new(format!("Level {level}")).color(ACCENT));
                    label.id
                })
                .inner;
            if ui.touch_input {
                touch_mount_close(view, ui);
            }
            label
        })
        .inner;
    view.separator();
    if ui.touch_input {
        view.spacing_mut().interact_size.y = mobile::TAP_HEIGHT;
    }
    let mount = battle.mounts[slot];
    if let Some(setting) = firing_controls(view, mount, gun, &spec, false, label) {
        battle.issue_fort(FortOrder::Firing(Some(slot), gun, setting));
    }
    view.separator();
    weapon_stats(view, battle, gun, &spec, Some(battle.mounts[slot]));
}

fn slider_changed(slider: &egui::Response, mixed: bool) -> bool {
    slider.changed() || (mixed && (slider.clicked() || slider.drag_started()))
}

fn defense_option_row<R>(view: &mut egui::Ui, draw: impl FnOnce(&mut egui::Ui) -> R) -> R {
    view.horizontal(|view| {
        view.spacing_mut().interact_size.x =
            (view.available_width() - 3. * view.spacing().item_spacing.x) / 4.;
        draw(view)
    })
    .inner
}

fn defense_slider_row<T: Copy>(
    view: &mut egui::Ui,
    value: &mut T,
    mixed: bool,
    add_slider: impl FnOnce(&mut egui::Ui, &mut T) -> egui::Response,
    readout_tooltip: bool,
    readout: impl FnOnce(T, bool) -> (String, String),
) -> bool {
    let row_size = egui::vec2(view.available_width(), view.spacing().interact_size.y);
    view.allocate_ui_with_layout(
        row_size,
        egui::Layout::right_to_left(egui::Align::Center),
        |view| {
            view.spacing_mut().slider_width = view.available_width() - 80.;
            let slider = add_slider(view, value);
            let changed = slider_changed(&slider, mixed);
            let (summary, tooltip) = readout(*value, mixed && !changed);
            slider.on_hover_text(&tooltip);
            view.with_layout(egui::Layout::left_to_right(egui::Align::Center), |view| {
                let label = view.add(
                    egui::Label::new(RichText::new(summary).size(12.).color(INK)).selectable(false),
                );
                if readout_tooltip {
                    label.on_hover_text(tooltip);
                }
            });
            changed
        },
    )
    .inner
}

fn firing_controls(
    view: &mut egui::Ui,
    mount: Mount,
    gun: Gun,
    spec: &GunSpec,
    mixed: bool,
    weapon_label: Id,
) -> Option<FiringSetting> {
    let title = match gun {
        Gun::MachineGun => "Firing speed",
        Gun::HeavyMachineGun | Gun::Turret => "Target",
        Gun::Cannon => "Range and accuracy",
        Gun::Flamethrower => "Flame power",
        Gun::Artillery => "Fire rate",
        Gun::Mortar => "Shells per salvo",
        Gun::Missile => "Missiles per salvo",
    };
    let current = FiringSetting::get(mount, gun, spec);
    let (mut value, limit, to_setting): (_, _, fn(f32) -> FiringSetting) = match current {
        FiringSetting::Speed(speed) => {
            (speed, gun.max_firing_speed().unwrap(), FiringSetting::Speed)
        }
        FiringSetting::FlamePower(power) => (f32::from(power), f32::from(MAX_FLAME_POWER), |v| {
            FiringSetting::FlamePower(v as u8)
        }),
        FiringSetting::SalvoSize(count) => {
            (f32::from(count), f32::from(spec.max_salvo_size), |v| {
                FiringSetting::SalvoSize(v as u8)
            })
        }
        _ => {
            return defense_option_row(view, |view| {
                firing_options(view, gun, spec, current, mixed)
            });
        }
    };

    let hint = match gun {
        Gun::MachineGun | Gun::Artillery => {
            "Higher fire rates cost more ammo per shot. Set to 0 to hold fire."
        }
        Gun::Flamethrower => "Double range costs 4× the fuel per shot. Triple range costs 8×.",
        Gun::Mortar => {
            "Sets the maximum shells per salvo. Higher settings cost more ammo per shell."
        }
        Gun::Missile => {
            "Sets the maximum missiles per salvo. Higher settings cost more ammo per missile."
        }
        _ => "Set to 0 to hold fire.",
    };
    let changed = defense_slider_row(
        view,
        &mut value,
        mixed,
        |view, value| {
            view.add(
                egui::Slider::new(value, 0.0..=limit)
                    .step_by(1.)
                    .clamping(egui::SliderClamping::Edits)
                    .show_value(false),
            )
            .labelled_by(weapon_label)
            .on_hover_cursor(egui::CursorIcon::PointingHand)
        },
        false,
        |value, mixed| {
            let (summary, detail) = firing_readout(mount, gun, spec, to_setting(value), mixed);
            (summary, format!("{title}\n{detail}\n{hint}"))
        },
    );
    changed.then_some(to_setting(value))
}

fn firing_readout(
    mut mount: Mount,
    gun: Gun,
    spec: &GunSpec,
    setting: FiringSetting,
    mixed: bool,
) -> (String, String) {
    if mixed {
        return ("Mixed".to_owned(), "Mixed".to_owned());
    }
    setting.apply(&mut mount, gun, spec);
    let cost = mount.shot_supply(spec);
    match setting {
        FiringSetting::Speed(speed) if speed > 0. || gun == Gun::MachineGun => {
            let unit = if speed == 1. { "shot/sec" } else { "shots/sec" };
            let text = format!("{speed:.0} {unit}");
            let detail = format!("{text} · {cost} ammo/shot");
            (text, detail)
        }
        FiringSetting::FlamePower(power) if power > 0 => {
            let range = format!("{:.1}× range", mount.flame_range_multiplier());
            let detail = format!("{range} · {cost} fuel/shot");
            (range, detail)
        }
        FiringSetting::SalvoSize(count) if count > 0 => {
            let unit = match (gun, count) {
                (Gun::Mortar, 1) => "shell",
                (Gun::Mortar, _) => "shells",
                (_, 1) => "missile",
                (_, _) => "missiles",
            };
            let limit = spec.max_salvo_size;
            (
                format!("{count} {unit}"),
                format!("{count} of {limit} · {cost} ammo/shot"),
            )
        }
        _ => (Rate::Hold.name().to_owned(), Rate::Hold.name().to_owned()),
    }
}

fn firing_options(
    view: &mut egui::Ui,
    gun: Gun,
    spec: &GunSpec,
    current: FiringSetting,
    mixed: bool,
) -> Option<FiringSetting> {
    let mut setting = mount_option(
        view,
        Rate::Hold.name(),
        "Stop firing until another option is selected.",
        Glyph::Pause,
        !mixed && current == FiringSetting::Hold,
    )
    .clicked()
    .then_some(FiringSetting::Hold);
    match gun {
        Gun::HeavyMachineGun => {
            for mode in AntiAirMode::ALL {
                let description = match mode {
                    AntiAirMode::Airborne => "Engage flying enemies only.",
                    AntiAirMode::Ground => {
                        "Engage ground enemies only, at reduced damage and range."
                    }
                    AntiAirMode::All => {
                        "Engage both flying and ground enemies at the lowest fire rate."
                    }
                };
                let speed = mode.shot_interval(spec).recip();
                let cost = spec.supply;
                let option = FiringSetting::AntiAir(mode);
                if mount_option(
                    view,
                    mode.name(),
                    &format!("{description}\n{speed:.0} shots/sec · {cost} ammo/shot"),
                    Glyph::AntiAir(mode),
                    !mixed && current == option,
                )
                .clicked()
                {
                    setting = Some(option);
                }
            }
        }
        Gun::Turret => {
            for &target in gun.target_options() {
                let (icon, description) = match target {
                    Target::Closest => (Glyph::Crosshair, "Prioritize the nearest enemy."),
                    Target::Strongest => (
                        Glyph::ArrowUp,
                        "Prioritize enemies with the highest maximum health.",
                    ),
                    Target::Density => (Glyph::Group, "Prioritize the largest groups of enemies."),
                    Target::HeaviestArmor => {
                        (Glyph::Shield, "Prioritize enemies with the most armor.")
                    }
                };
                let option = FiringSetting::Target(target);
                if mount_option(
                    view,
                    target.name(),
                    description,
                    icon,
                    !mixed && current == option,
                )
                .clicked()
                {
                    setting = Some(option);
                }
            }
        }
        Gun::Cannon => {
            for range in CannonRange::ALL {
                let label = format!("{} · {:.0}% miss", range.name(), range.miss_chance() * 100.);
                let description = match range {
                    CannonRange::Close => "Shorter range and higher accuracy.",
                    CannonRange::Standard => "Standard range and accuracy.",
                    CannonRange::Extended => "Longer range and lower accuracy.",
                };
                let option = FiringSetting::CannonRange(range);
                if mount_option(
                    view,
                    &label,
                    description,
                    Glyph::CannonRange(range),
                    !mixed && current == option,
                )
                .clicked()
                {
                    setting = Some(option);
                }
            }
        }
        _ => return None,
    }
    setting
}

fn mount_option(
    view: &mut egui::Ui,
    label: &str,
    description: &str,
    icon: Glyph,
    selected: bool,
) -> egui::Response {
    let size = egui::vec2(
        view.spacing().interact_size.x,
        view.spacing().interact_size.y.max(25.),
    );
    let (rect, response) = view.allocate_exact_size(size, egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, selected, label)
    });
    let painter = view.painter();
    let lit = response.hovered() || response.has_focus();
    if selected {
        let fill = if lit {
            Color32::from_rgb(99, 81, 52)
        } else {
            Color32::from_rgb(75, 62, 42)
        };
        painter.rect(rect, 5, fill, Stroke::new(1., ACCENT), StrokeKind::Inside);
    } else {
        row_surface(painter, rect, true, lit);
    }
    let tint = if selected || lit { ACCENT } else { MUTED };
    glyph(painter, rect.center(), icon, tint, 0.9);
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(format!("{label}\n{description}"))
}

#[cfg(test)]
#[test]
fn weapon_picker_stays_open_across_the_gap_to_lower_rows() {
    let viewport = Rect::from_min_size(Pos2::ZERO, egui::vec2(920., 660.));
    let slot = 0;
    for (anchor_x, toward_panel) in [(220., 1.), (720., -1.)] {
        let ctx = egui::Context::default();
        let anchor = Pos2::new(anchor_x, 160.);
        let mut battle = Battle::new(false);
        battle.mounts[slot].gun = None;
        let mut ui = Interface::default();
        ui.map_center = battle.mounts[slot].pos
            - Vec2::new(
                anchor.x - viewport.center().x,
                viewport.center().y - anchor.y,
            );
        let mut frame = |pointer, on_mount: bool| {
            ui.hovered = on_mount.then_some(FortTarget::Mount(slot));
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(viewport),
                    events: vec![egui::Event::PointerMoved(pointer)],
                    ..Default::default()
                },
                |root| mount_popover(root.ctx(), viewport, &mut battle, &mut ui),
            );
            output.textures_delta.clear();
            ui.mount_popover.map(|(_, panel)| panel)
        };

        frame(anchor, true);
        let panel = frame(anchor, true).unwrap();
        let edge = panel.clamp(anchor);
        assert_eq!((edge.x - anchor.x).signum(), toward_panel);
        let gap = anchor.lerp(edge, 0.5);
        let below_mount = gap + egui::vec2(0., 40.);
        let lower_row = Pos2::new(panel.center().x, anchor.y + 130.);
        assert!(!panel.contains(below_mount));
        assert!(panel.contains(lower_row));
        assert!(frame(below_mount, false).is_some());
        assert!(frame(lower_row, false).is_some());

        for away in [
            gap - egui::vec2(0., 8.),
            anchor + egui::vec2(-toward_panel * 40., 40.),
            gap + egui::vec2(0., 90.),
        ] {
            frame(anchor, true);
            assert!(frame(away, false).is_none());
        }
    }
}

#[cfg(test)]
#[test]
fn day_mount_popovers_show_all_options_and_allow_installing_and_selling_a_weapon() {
    let viewport = Rect::from_min_size(Pos2::ZERO, egui::vec2(760., 310.));
    let anchor = Pos2::new(700., 280.);
    for (slot, gun, stats) in [
        (
            0,
            Gun::Cannon,
            [
                "2 ammo/shot",
                "53 damage",
                "55% armor pen.",
                "4.1 m radius",
                "31 m range",
            ],
        ),
        (
            WALL_MOUNT_COUNT,
            Gun::Missile,
            [
                "6 ammo/shot",
                "200 damage",
                "70% armor pen.",
                "11.0 m radius",
                "102 m range",
            ],
        ),
        (
            CAMP_MOUNT_COUNT,
            Gun::MachineGun,
            [
                "2 ammo/shot",
                "8 damage",
                "10% armor pen.",
                "No AoE",
                "17 m range",
            ],
        ),
    ] {
        let ctx = egui::Context::default();
        ctx.global_style_mut(|style| {
            style.interaction.tooltip_delay = 0.;
            style.interaction.show_tooltips_only_when_still = false;
        });
        let mut battle = Battle::new(true);
        battle.scrap = 0;
        battle.mounts[slot].gun = None;
        let mut ui = Interface::default();
        ui.hovered = Some(FortTarget::Mount(slot));
        ui.map_center = battle.mounts[slot].pos
            - Vec2::new(
                anchor.x - viewport.center().x,
                viewport.center().y - anchor.y,
            );

        let frame = |battle: &mut Battle, ui: &mut Interface, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(viewport),
                    // Give egui time to register a fresh hover after a click.
                    predicted_dt: 0.125,
                    events,
                    ..Default::default()
                },
                |root| mount_popover(root.ctx(), viewport, battle, ui),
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

        frame(
            &mut battle,
            &mut ui,
            vec![egui::Event::PointerMoved(anchor)],
        );
        if battle.mounts[slot].in_field() {
            assert!(frame(&mut battle, &mut ui, vec![]).is_empty());
            assert!(ui.mount_popover.is_none());

            let project = crate::outposts::research::Research::FieldEmplacements;
            battle.grant_blueprint_for_test(Gun::Flamethrower);
            battle.scrap = project.spec().scrap;
            battle.research_points = project.spec().points;
            battle.complete_research(project);
            frame(&mut battle, &mut ui, vec![]);
        }
        let choices = frame(&mut battle, &mut ui, vec![]);
        let panel = ui.mount_popover.unwrap().1;
        assert!(viewport.contains_rect(panel));
        assert!(
            panel.width() <= 242.,
            "Weapon picker is too wide: {panel:?}"
        );
        let mut previous_y = panel.top();
        for option in Gun::ALL {
            let spec = option.spec();
            assert!(spec.role.ends_with('.'), "{}", spec.name);
            if battle.mounts[slot].accepts(option) {
                let name = *choices.get(spec.name).unwrap_or_else(|| {
                    panic!(
                        "{} is clipped at slot {slot} in {panel:?}. Visible labels: {choices:?}",
                        spec.name
                    )
                });
                assert!(panel.contains(name));
                assert!(name.y > previous_y, "{} is out of tier order", spec.name);
                previous_y = name.y;
                let price = choices[&spec.build.to_string()];
                assert!(panel.contains(price));
                assert!((name.y - price.y).abs() < 3. && name.x < price.x);
                assert!(!choices.contains_key(spec.role));
            } else {
                assert!(!choices.contains_key(spec.name));
            }
        }
        assert!(choices.keys().all(|text| !text.contains("Empty")));
        assert!(choices.contains_key("Not researched"));
        assert_eq!(
            choices.contains_key("Not enough scrap"),
            slot != WALL_MOUNT_COUNT
        );

        ui.hovered = None;
        let choice = choices[gun.spec().name];
        click(&mut battle, &mut ui, choice);
        assert_eq!(battle.mounts[slot].gun, None);

        let price = gun.spec().build;
        battle.scrap = price;
        if !battle.gun_unlocked(gun) {
            click(&mut battle, &mut ui, choice);
            assert_eq!(battle.mounts[slot].gun, None);
            battle.grant_blueprint_for_test(gun);
        }
        battle.scrap = price - 1;
        frame(&mut battle, &mut ui, vec![]);
        let unaffordable = frame(&mut battle, &mut ui, vec![]);
        let name = unaffordable[gun.spec().name];
        let shortage = unaffordable["Not enough scrap"];
        assert!(name.y < shortage.y);
        assert!(!unaffordable.contains_key(gun.spec().role));
        click(&mut battle, &mut ui, name);
        assert_eq!(battle.mounts[slot].gun, None);

        battle.scrap = price;
        frame(&mut battle, &mut ui, vec![]);
        let hovered = frame(&mut battle, &mut ui, vec![]);
        let name = hovered[gun.spec().name];
        assert!(!hovered.contains_key(gun.spec().role));
        let next_name = Gun::ALL
            .into_iter()
            .filter_map(|option| hovered.get(option.spec().name))
            .map(|position| position.y)
            .filter(|&y| y > name.y)
            .min_by(f32::total_cmp)
            .unwrap_or(panel.bottom());
        if let Some(shortage) = hovered.get("Not enough scrap") {
            assert!(
                !(name.y..next_name).contains(&shortage.y),
                "{} still shows a shortage with {price} scrap at slot {slot}",
                gun.spec().name
            );
        }
        click(&mut battle, &mut ui, name);
        assert_eq!(battle.mounts[slot].gun, Some(gun));
        assert_eq!(battle.scrap, 0);

        ui.hovered = Some(FortTarget::Mount(slot));
        frame(
            &mut battle,
            &mut ui,
            vec![egui::Event::PointerMoved(anchor)],
        );
        let details = frame(&mut battle, &mut ui, vec![]);
        let panel = ui.mount_popover.unwrap().1;
        assert!(viewport.contains_rect(panel));
        assert!(
            (panel.width() - DETAIL_POPOVER_WIDTH).abs() <= 1.,
            "{panel:?}"
        );
        for label in stats
            .into_iter()
            .chain([gun.spec().name, gun.spec().role, "Level 1"])
        {
            assert!(panel.contains(details[label]), "{gun:?}: {label}");
        }
        let [supply, damage, penetration, area, range] = stats.map(|label| details[label]);
        assert!(supply.y < damage.y && damage.y < penetration.y);
        assert!(supply.x < area.x && penetration.x < area.x);
        assert!((supply.y - area.y).abs() <= 2. && (damage.y - range.y).abs() <= 2.);
        assert!(!details.contains_key("Change weapon"));

        ui.hovered = None;
        let sell = details["Sell"];
        assert!(panel.contains(sell));
        frame(&mut battle, &mut ui, vec![egui::Event::PointerMoved(sell)]);
        let tooltip = frame(&mut battle, &mut ui, vec![]);
        assert!(tooltip["Refunds"].x < tooltip[&gun.sell_value().to_string()].x);
        assert!(tooltip.keys().all(|text| !text.contains("scrap")));

        click(&mut battle, &mut ui, sell);
        assert_eq!(battle.mounts[slot].gun, None);
        assert_eq!(battle.scrap, price / 2);
        frame(&mut battle, &mut ui, vec![]);
        assert!(frame(&mut battle, &mut ui, vec![]).contains_key(&price.to_string()));
    }
}

#[cfg(test)]
#[test]
fn weapon_picker_keeps_rows_equal_at_different_viewport_sizes() {
    let slot = 0;
    for (size, touch_input) in [
        ([760., 620.], false),
        ([480., 310.], false),
        ([280., 640.], true),
    ] {
        let ctx = egui::Context::default();
        let viewport = Rect::from_min_size(Pos2::ZERO, size.into());
        let mut battle = Battle::new(false);
        battle.mounts[slot].gun = None;
        battle.scrap = Gun::MachineGun.spec().build;
        let mount = battle.mounts[slot];
        let mut ui = Interface::default();
        ui.hovered = Some(FortTarget::Mount(slot));
        ui.map_center = mount.pos;
        ui.touch_input = touch_input;
        ui.tapped_mount = touch_input.then_some(slot);
        let mut frame = |pointer| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(viewport),
                    events: vec![egui::Event::PointerMoved(pointer)],
                    ..Default::default()
                },
                |root| mount_popover(root.ctx(), viewport, &mut battle, &mut ui),
            );
            output.textures_delta.clear();
            output
        };
        frame(viewport.center());
        let output = frame(viewport.center());
        let title_center = |gun: Gun| {
            output
                .shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::Shape::Text(text) if text.galley.text() == gun.spec().name => {
                        Some(text.pos + text.galley.size() * 0.5)
                    }
                    _ => None,
                })
                .unwrap()
        };
        let row_at = |title| {
            output
                .shapes
                .iter()
                .rev()
                .find_map(|clipped| match &clipped.shape {
                    egui::Shape::Rect(row) if row.rect.contains(title) => Some(row.rect),
                    _ => None,
                })
                .unwrap()
        };
        let machine_gun = title_center(Gun::MachineGun);
        let first = row_at(machine_gun);
        for gun in Gun::ALL.into_iter().filter(|&gun| mount.accepts(gun)) {
            let row = row_at(title_center(gun));
            assert_eq!(row.size(), first.size(), "{gun:?} at {size:?}");
        }
        if !touch_input {
            assert!((machine_gun.y - first.center().y).abs() < 1.);
            assert_eq!(
                frame(machine_gun).platform_output.cursor_icon,
                egui::CursorIcon::PointingHand
            );
            assert_eq!(
                frame(title_center(Gun::Cannon)).platform_output.cursor_icon,
                egui::CursorIcon::Default
            );
        }
    }
}

#[cfg(test)]
#[test]
fn night_weapon_popover_shows_stats_below_its_control_and_stays_open_during_use() {
    let viewport = Rect::from_min_size(Pos2::ZERO, egui::vec2(760., 570.));
    for (gun, level) in Gun::ALL.into_iter().map(|gun| (gun, 1)).chain([
        (Gun::Artillery, MAX_GUN_LEVEL),
        (Gun::Flamethrower, MAX_GUN_LEVEL),
        (Gun::Missile, MAX_GUN_LEVEL),
    ]) {
        let (slot, anchor) = if gun.fires_salvos() {
            (WALL_MOUNT_COUNT, Pos2::new(710., 550.))
        } else {
            (0, Pos2::new(220., 180.))
        };
        let ctx = egui::Context::default();
        ctx.all_styles_mut(|style| {
            style.interaction.tooltip_delay = 0.;
            style.interaction.show_tooltips_only_when_still = false;
        });
        let mut battle = Battle::new(true);
        battle.mounts[slot].gun = None;
        battle.grant_blueprint_for_test(gun);
        assert!(battle.install(slot, gun));
        battle.scrap = 1_100;
        for _ in 1..level {
            battle.issue_fort(FortOrder::UpgradeGun(gun));
        }
        assert_eq!(battle.gun_level(gun), level);
        battle.start_night();
        let mut ui = Interface::default();
        ui.map_center = battle.mounts[slot].pos
            - Vec2::new(
                anchor.x - viewport.center().x,
                viewport.center().y - anchor.y,
            );

        let frame = |battle: &mut Battle, ui: &mut Interface, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(viewport),
                    events,
                    ..Default::default()
                },
                |root| mount_popover(root.ctx(), viewport, battle, ui),
            );
            output.textures_delta.clear();
            output
        };
        let move_to = |point| vec![egui::Event::PointerMoved(point)];
        frame(&mut battle, &mut ui, move_to(anchor));
        assert!(ui.mount_popover.is_none());

        ui.hovered = Some(FortTarget::Mount(slot));
        frame(&mut battle, &mut ui, move_to(anchor));
        // The area measures its contents before it can settle against the viewport edge.
        frame(&mut battle, &mut ui, vec![]);
        frame(&mut battle, &mut ui, vec![]);
        let (open_slot, panel) = ui.mount_popover.unwrap();
        assert_eq!(open_slot, slot);
        assert!(
            viewport.contains_rect(panel),
            "{gun:?} at level {level}: {panel:?}"
        );
        if slot == WALL_MOUNT_COUNT {
            assert!(panel.right() < anchor.x);
        } else {
            assert!(panel.left() > anchor.x);
        }

        ui.hovered = None;
        let bridge = anchor.lerp(panel.clamp(anchor), 0.5);
        let shapes = frame(&mut battle, &mut ui, move_to(bridge)).shapes;
        assert!(ui.mount_popover.is_some());
        let labels = shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Text(text)
                    if !text.galley.elided
                        && text.galley.rows.len() == 1
                        && shape.clip_rect.contains_rect(text.visual_bounding_rect()) =>
                {
                    Some((
                        text.galley.text().to_owned(),
                        text.visual_bounding_rect().center(),
                    ))
                }
                _ => None,
            })
            .collect::<std::collections::HashMap<_, _>>();
        let click = |battle: &mut Battle, ui: &mut Interface, pos| {
            frame(battle, ui, move_to(pos));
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
        let spec = battle.gun_spec(gun);
        let level_label = format!("Level {level}");
        let level_y = labels[&level_label].y;
        assert!(labels[spec.name].y < level_y);
        assert!(panel.width() <= 225.);

        let mount = battle.mounts[slot];
        let cost = match gun {
            Gun::MachineGun | Gun::Cannon => "2",
            Gun::HeavyMachineGun => "5",
            Gun::Mortar => "4",
            Gun::Flamethrower if level == 1 => "3",
            Gun::Flamethrower => "14",
            Gun::Artillery if level == 1 => "3",
            Gun::Artillery => "14",
            Gun::Missile if level == 1 => "6",
            Gun::Missile => "17",
            Gun::Turret => "7",
        };
        let unit = if gun == Gun::Flamethrower {
            "fuel/shot"
        } else {
            "ammo/shot"
        };
        let supply = format!("{cost} {unit}");
        let damage = spec.damage * battle.weapon_damage_bonus(gun.damage_kind());
        let splash = world_to_meters(spec.splash * battle.weapon_splash_bonus(gun.damage_kind()));
        let range = world_to_meters(mount.weapon_range(&spec, battle.weapon_range_bonus()));
        let stats_top = labels[&supply].y;
        let damage_value = format!("{damage:.0} damage");
        let penetration = format!("{:.0}% armor pen.", spec.penetration * 100.);
        let area = if splash > 0. {
            format!("{splash:.1} m radius")
        } else {
            "No AoE".to_owned()
        };
        let range_position = labels[&format!("{range:.0} m range")];
        let damage_y = labels[&damage_value].y;
        assert!(stats_top < damage_y && damage_y < labels[&penetration].y);
        assert!(labels[&penetration].x < labels[&area].x);
        assert!((labels[&area].y - stats_top).abs() <= 2.);
        assert!((range_position.y - damage_y).abs() <= 2.);

        let stat_tooltips = match gun {
            Gun::Cannon => &[
                (labels[&supply], "Ammo per shot"),
                (Pos2::new(panel.left() + 18., stats_top), "Ammo per shot"),
                (labels[&damage_value], "Damage"),
                (labels[&penetration], "Armor penetration"),
                (labels[&area], "Blast radius"),
                (range_position, "Range"),
            ][..],
            Gun::MachineGun => &[(labels["No AoE"], "Blast radius")],
            Gun::Flamethrower => &[(labels[&supply], "Fuel per shot")],
            _ => &[],
        };
        for &(position, tooltip) in stat_tooltips {
            assert!(!labels.contains_key(tooltip));
            frame(&mut battle, &mut ui, move_to(position));
            frame(&mut battle, &mut ui, vec![]);
            let hovered = frame(&mut battle, &mut ui, vec![]);
            assert!(
                hovered.shapes.iter().any(|clipped| matches!(
                    &clipped.shape,
                    egui::Shape::Text(text) if text.galley.text() == tooltip
                )),
                "{gun:?}: {tooltip} at {position:?}"
            );
            assert!(ui.mount_popover.is_some());
        }

        let speed_limit = gun.max_firing_speed();
        let control_y = if gun.fires_salvos() || speed_limit.is_some() || gun == Gun::Flamethrower {
            let summary = match gun {
                Gun::MachineGun => "2 shots/sec",
                Gun::Artillery => "1 shot/sec",
                Gun::Flamethrower => "1.0× range",
                Gun::Missile => "3 missiles",
                _ => "2 shells",
            };
            let readout = labels[summary];
            assert!(readout.y > level_y);
            let track = shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Rect(rect)
                        if rect.rect.width() > 80.
                            && rect.rect.height() < 22.
                            && panel.contains_rect(rect.rect)
                            && rect.rect.left() > readout.x
                            && (rect.rect.center().y - readout.y).abs() <= 2. =>
                    {
                        Some(rect.rect)
                    }
                    _ => None,
                })
                .expect("slider should fit inside the popover");
            if let Some(limit) = speed_limit {
                for index in 1..limit as u8 {
                    let speed = f32::from(index);
                    let fraction = (speed + 0.2) / limit;
                    let position = track.left_center().lerp(track.right_center(), fraction);
                    click(&mut battle, &mut ui, position);
                    assert_eq!(battle.mounts[slot].firing_speed(&spec, limit), speed);
                }
            } else if gun == Gun::Flamethrower {
                for (index, range) in [1., 1.5, 2., 2.5].into_iter().enumerate() {
                    let fraction = (index as f32 + 1.) / f32::from(MAX_FLAME_POWER);
                    let position = track.left_center().lerp(track.right_center(), fraction);
                    click(&mut battle, &mut ui, position);
                    assert_eq!(battle.mounts[slot].flame_range_multiplier(), range);
                }
            }
            click(
                &mut battle,
                &mut ui,
                track.right_center() - egui::vec2(2., 0.),
            );
            if let Some(limit) = speed_limit {
                assert_eq!(battle.mounts[slot].firing_speed(&spec, limit), limit);
            } else if gun == Gun::Flamethrower {
                assert_eq!(battle.mounts[slot].flame_power(), MAX_FLAME_POWER);
            } else {
                assert_eq!(
                    battle.mounts[slot].shots_per_salvo(&spec),
                    spec.max_salvo_size
                );
            }
            let (supply, detail) = match gun {
                Gun::MachineGun => ("5", "5 shots/sec · 5 ammo/shot"),
                Gun::Artillery if level == 1 => ("5", "3 shots/sec · 5 ammo/shot"),
                Gun::Artillery => ("16", "3 shots/sec · 16 ammo/shot"),
                Gun::Flamethrower if level == 1 => ("24", "3.0× range · 24 fuel/shot"),
                Gun::Flamethrower => ("112", "3.0× range · 112 fuel/shot"),
                Gun::Mortar => ("5", "3 of 3 · 5 ammo/shot"),
                Gun::Missile if level == 1 => ("6", "3 of 3 · 6 ammo/shot"),
                Gun::Missile => ("24", "10 of 10 · 24 ammo/shot"),
                _ => unreachable!(),
            };
            let supply = format!("{supply} {unit}");
            let output = frame(&mut battle, &mut ui, vec![]);
            assert!(output.shapes.iter().any(|clipped| matches!(
                &clipped.shape,
                egui::Shape::Text(text) if text.galley.text() == supply && !text.galley.elided
            )));
            let setting = FiringSetting::get(battle.mounts[slot], gun, &spec);
            assert_eq!(firing_readout(mount, gun, &spec, setting, false).1, detail);
            click(
                &mut battle,
                &mut ui,
                track.left_center() + egui::vec2(2., 0.),
            );
            if let Some(limit) = speed_limit {
                assert_eq!(battle.mounts[slot].firing_speed(&spec, limit), 0.);
            } else if gun == Gun::Flamethrower {
                assert_eq!(battle.mounts[slot].flame_power(), 0);
            } else {
                assert_eq!(battle.mounts[slot].shots_per_salvo(&spec), 0);
            }
            if gun == Gun::MachineGun {
                let other = battle.mounts[1];
                assert_eq!(other.gun, Some(gun));
                assert_eq!(other.firing_speed(&spec, speed_limit.unwrap()), 2.);
            }
            readout.y
        } else {
            let mut buttons: Vec<_> = shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    egui::Shape::Rect(rect)
                        if rect.rect.height() == 25.
                            && rect.rect.top() > level_y
                            && panel.contains_rect(rect.rect) =>
                    {
                        Some(rect.rect.center())
                    }
                    _ => None,
                })
                .collect();
            buttons.sort_by(|a, b| a.x.total_cmp(&b.x));
            assert_eq!(buttons.len(), 4, "{gun:?}");
            assert!(buttons.iter().all(|button| button.y == buttons[0].y));
            if gun == Gun::Turret {
                let tooltips = [
                    "Hold fire\nStop firing until another option is selected.",
                    "Closest\nPrioritize the nearest enemy.",
                    "Strongest\nPrioritize enemies with the highest maximum health.",
                    "Density\nPrioritize the largest groups of enemies.",
                ];
                for (&button, tooltip) in buttons.iter().zip(tooltips) {
                    frame(&mut battle, &mut ui, move_to(button));
                    frame(&mut battle, &mut ui, vec![]);
                    let hovered = frame(&mut battle, &mut ui, vec![]);
                    assert_eq!(
                        hovered.platform_output.cursor_icon,
                        egui::CursorIcon::PointingHand
                    );
                    assert!(
                        hovered.shapes.iter().any(|clipped| matches!(
                            &clipped.shape,
                            egui::Shape::Text(text) if text.galley.text() == tooltip
                        )),
                        "{tooltip}"
                    );
                    assert!(ui.mount_popover.is_some());
                }
            }
            match gun {
                Gun::Cannon => {
                    for (range, &option) in CannonRange::ALL.iter().zip(&buttons[1..]) {
                        click(&mut battle, &mut ui, option);
                        assert!(battle.mounts[slot].cannon_range == *range);
                    }
                }
                Gun::HeavyMachineGun => {
                    for (mode, &option) in AntiAirMode::ALL.into_iter().zip(&buttons[1..]) {
                        click(&mut battle, &mut ui, option);
                        assert_eq!(battle.mounts[slot].anti_air_mode, mode);
                    }
                }
                Gun::Turret => {
                    for (target, &option) in [Target::Closest, Target::Strongest, Target::Density]
                        .into_iter()
                        .zip(&buttons[1..])
                    {
                        click(&mut battle, &mut ui, option);
                        assert!(battle.mounts[slot].target == target);
                    }
                }
                _ => unreachable!(),
            }
            click(&mut battle, &mut ui, buttons[0]);
            assert!(battle.mounts[slot].rate == Rate::Hold);
            buttons[0].y
        };
        assert!(shapes.iter().any(|clipped| matches!(
            &clipped.shape,
            egui::Shape::LineSegment { points: [left, right], .. }
                if left.y == right.y
                    && (control_y..stats_top).contains(&left.y)
                    && panel.contains(*left)
                    && panel.contains(*right)
                    && right.x - left.x > 100.
        )));

        frame(&mut battle, &mut ui, move_to(Pos2::new(12., 12.)));
        assert!(ui.mount_popover.is_none());
    }
}

fn weapon_picker(
    view: &mut egui::Ui,
    battle: &mut Battle,
    ui: &Interface,
    slot: usize,
    mount: Mount,
) {
    let short_window = view.ctx().content_rect().height() < 430. && !ui.touch_input;
    if short_window {
        view.spacing_mut().item_spacing.y = 2.;
    }
    let width = view.available_width();
    let art_width = 46.;
    let padding = 8.;
    let title_height = if short_window { 20. } else { 25. };
    let status_height = if short_window { 11. } else { 13. };
    let bottom_pad = if short_window { 1. } else { padding };
    let min_height = if ui.touch_input { 54. } else { 36. };
    let choices: Vec<_> = Gun::ALL
        .into_iter()
        .filter(|&gun| mount.accepts(gun))
        .map(|gun| {
            let description = ui.touch_input.then(|| {
                view.painter().layout(
                    gun.spec().role.to_owned(),
                    FontId::proportional(12.),
                    MUTED,
                    (width - art_width - padding).max(1.),
                )
            });
            (gun, description)
        })
        .collect();
    let description_height = choices
        .iter()
        .filter_map(|(_, text)| text.as_ref())
        .map(|text| text.size().y + 3.)
        .fold(0., f32::max);
    let height = (title_height + description_height + status_height + bottom_pad).max(min_height);

    for (gun, description) in choices {
        let spec = gun.spec();
        let can_build = battle.can_install(slot, gun);
        let blocker = if !battle.gun_unlocked(gun) {
            Some(PurchaseBlocker::Research("Not researched".into()))
        } else if battle.scrap < spec.build {
            Some(PurchaseBlocker::Resources("Not enough scrap".into()))
        } else if !can_build {
            Some(PurchaseBlocker::Unavailable("Mount unavailable"))
        } else {
            None
        };
        let short_on_scrap = matches!(blocker, Some(PurchaseBlocker::Resources(_)));
        let name_color = if can_build || short_on_scrap {
            INK
        } else {
            MUTED
        };
        let price_color = if can_build {
            ACCENT
        } else if short_on_scrap {
            WALL_DANGER
        } else {
            MUTED
        };
        let (rect, response) = view
            .add_enabled_ui(can_build, |view| {
                view.allocate_exact_size(egui::vec2(width, height), egui::Sense::click())
            })
            .inner;
        response.widget_info(|| {
            let mut label = format!("{} · {} scrap", spec.name, spec.build);
            if ui.touch_input {
                label.push_str(" · ");
                label.push_str(spec.role);
            }
            if let Some(blocker) = &blocker {
                label.push_str(" · ");
                label.push_str(blocker.reason());
            }
            egui::WidgetInfo::labeled(egui::WidgetType::Button, can_build, label)
        });
        let painter = view.painter();
        if let Some(blocker) = &blocker {
            let status_top =
                title_height + description.as_ref().map_or(0., |text| text.size().y + 3.);
            let style = blocker.style();
            painter.rect(
                rect,
                5,
                style.fill,
                Stroke::new(1., style.border),
                StrokeKind::Inside,
            );
            painter.text(
                Pos2::new(rect.left() + art_width, rect.top() + status_top),
                Align2::LEFT_TOP,
                blocker.reason(),
                FontId::proportional(if short_window { 10. } else { 11. }),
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
        gun_icon(
            painter,
            Pos2::new(rect.left() + art_width / 2., rect.center().y),
            Some(gun),
            &ui.gun_textures,
            33.,
        );
        let y = if can_build && !ui.touch_input {
            rect.center().y
        } else {
            rect.top() + title_height / 2.
        };
        painter.text(
            Pos2::new(rect.left() + art_width, y),
            Align2::LEFT_CENTER,
            spec.name,
            FontId::proportional(14.),
            name_color,
        );
        currency_amount(
            painter,
            Pos2::new(rect.right() - padding, y),
            Glyph::Scrap,
            spec.build,
            price_color,
            12.,
        );
        if let Some(description) = description {
            painter.galley(
                Pos2::new(rect.left() + art_width, rect.top() + title_height),
                description,
                MUTED,
            );
        }
        if can_build
            && response
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            && battle.issue_fort(FortOrder::Install(slot, gun))
        {
            break;
        }
    }
}

fn side_name(side: usize) -> &'static str {
    ["NORTH", "EAST", "SOUTH", "WEST"][side]
}

fn row_surface(painter: &egui::Painter, rect: Rect, enabled: bool, hover: bool) {
    let (fill, edge) = if enabled && hover {
        (Color32::from_rgb(62, 54, 38), ACCENT)
    } else if enabled {
        (Color32::from_rgb(29, 37, 32), BORDER)
    } else {
        (Color32::from_rgb(26, 30, 27), BORDER.gamma_multiply(0.6))
    };
    painter.rect(rect, 5, fill, Stroke::new(1., edge), StrokeKind::Inside);
}

fn gun_icon(
    painter: &egui::Painter,
    center: Pos2,
    gun: Option<Gun>,
    textures: &[Option<egui::TextureHandle>; Gun::ALL.len()],
    size: f32,
) {
    if let Some(texture) = gun.and_then(|gun| textures[gun as usize].as_ref()) {
        let dimensions = texture.size_vec2();
        painter.image(
            texture.id(),
            Rect::from_center_size(center, dimensions * (size / dimensions.max_elem())),
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
            Color32::WHITE,
        );
    } else {
        glyph(
            painter,
            center,
            if gun.is_some() {
                Glyph::Crosshair
            } else {
                Glyph::Plus
            },
            ACCENT,
            0.8,
        );
    }
}

fn icon_button(view: &mut egui::Ui, icon: Glyph, tooltip: &str, size: f32) -> bool {
    let (rect, response) = view.allocate_exact_size(egui::Vec2::splat(size), egui::Sense::click());
    let response = response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tooltip);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tooltip));
    let clicked = response.clicked();
    if clicked && matches!(icon, Glyph::Close) {
        set_ui_click(view.ctx(), false);
    }
    let painter = view.painter();
    let tint = if response.is_pointer_button_down_on() || clicked {
        painter.rect(
            rect,
            5,
            PRESS_FILL,
            Stroke::new(1., PRESS_EDGE),
            StrokeKind::Inside,
        );
        PRESS_EDGE
    } else {
        row_surface(painter, rect, true, response.hovered());
        ACCENT
    };
    glyph(painter, rect.center(), icon, tint, 0.85 * (size / 30.));
    clicked
}

#[cfg(test)]
#[test]
fn close_button_highlights_on_press_and_activates_on_release() {
    let ctx = egui::Context::default();
    let frame = |events| {
        let mut clicked = false;
        let mut output = ctx.run_ui(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |root| {
                egui::CentralPanel::default().show(root, |view| {
                    clicked = icon_button(view, Glyph::Close, "Close", 30.);
                });
            },
        );
        output.textures_delta.clear();
        let button = output
            .shapes
            .into_iter()
            .find_map(|clipped| match clipped.shape {
                egui::Shape::Rect(rect) if rect.rect.size() == egui::Vec2::splat(30.) => Some(rect),
                _ => None,
            })
            .unwrap();
        (button, clicked)
    };
    let (button, _) = frame(vec![]);
    let pos = button.rect.center();
    let (hovered, _) = frame(vec![egui::Event::PointerMoved(pos)]);
    let pointer = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    let (pressed, clicked) = frame(vec![pointer(true)]);
    assert!(!clicked);
    assert_ne!(pressed.fill, hovered.fill);
    assert_eq!(pressed.fill, PRESS_FILL);
    let (released, clicked) = frame(vec![pointer(false)]);
    assert!(clicked);
    assert_eq!(released.fill, PRESS_FILL);
}

#[derive(Clone, Copy)]
pub(crate) enum Glyph {
    Sun,
    Moon,
    Clock,
    Skull,
    NightReport,
    Average,
    Ant,
    Ammo,
    Fuel,
    Scrap,
    Biomass,
    Resin,
    Essence,
    Nest,
    Sell,
    Crosshair,
    AntiAir(AntiAirMode),
    CannonRange(CannonRange),
    EnemySize(EnemySize),
    Damage,
    Health,
    Speed,
    Level,
    ArrowUp,
    Lock,
    Group,
    Survivors,
    Shield,
    ArmorPenetration,
    Pause,
    Close,
    Plus,
    Research,
    Vehicle,
    Armory,
    Shelter,
    Engineering,
    Trap,
    Soldier,
    Patrol,
    Watchtower,
    Bazooka,
    Send,
}

impl From<Site> for Glyph {
    fn from(site: Site) -> Self {
        match site {
            Site::Workshop => Self::Research,
            Site::Garage => Self::Vehicle,
            Site::Armory => Self::Armory,
            Site::Shelter => Self::Shelter,
            Site::Engineers => Self::Engineering,
        }
    }
}

fn glyph_widget(view: &mut egui::Ui, icon: Glyph, color: Color32, size: f32) -> egui::Response {
    let (rect, response) = view.allocate_exact_size(egui::Vec2::splat(size), egui::Sense::hover());
    glyph(view.painter(), rect.center(), icon, color, size / 21.);
    response
}

pub(crate) fn glyph(
    painter: &egui::Painter,
    center: Pos2,
    icon: Glyph,
    color: Color32,
    scale: f32,
) {
    let scale = scale
        * match icon {
            Glyph::EnemySize(EnemySize::Small) => 0.6,
            Glyph::EnemySize(EnemySize::Medium) => 0.8,
            _ => 1.,
        };
    let stroke = Stroke::new(1.45 * scale.max(0.75), color);
    let at = |x, y| center + egui::vec2(x, y) * scale;
    let line = |points: &[(f32, f32)]| {
        painter.add(egui::Shape::line(
            points.iter().map(|&(x, y)| at(x, y)).collect(),
            stroke,
        ));
    };
    let circle = |x, y, radius| painter.circle_stroke(at(x, y), radius * scale, stroke);
    match icon {
        Glyph::Sun => {
            circle(0., 0., 4.);
            for i in 0..8 {
                let direction = egui::Vec2::angled(i as f32 * std::f32::consts::FRAC_PI_4);
                painter.line_segment(
                    [
                        center + direction * 6. * scale,
                        center + direction * 9. * scale,
                    ],
                    stroke,
                );
            }
        }
        Glyph::Moon => line(&[
            (-1., -8.),
            (-6., -6.),
            (-8., -2.),
            (-8., 2.),
            (-5., 6.),
            (0., 8.),
            (5., 6.),
            (8., 2.),
            (3., 3.),
            (-1., 1.),
            (-3., -3.),
            (-1., -8.),
        ]),
        Glyph::Clock => {
            circle(0., 0., 8.);
            line(&[(0., -5.), (0., 0.), (3.5, 2.)]);
        }
        Glyph::Skull => {
            line(&[
                (-8., -1.),
                (-8., -3.5),
                (-6., -6.5),
                (-3., -8.),
                (0., -8.5),
                (3., -8.),
                (6., -6.5),
                (8., -3.5),
                (8., -1.),
                (7., 1.),
                (4.5, 2.5),
                (4.5, 6.5),
                (3.5, 7.5),
                (-3.5, 7.5),
                (-4.5, 6.5),
                (-4.5, 2.5),
                (-7., 1.),
                (-8., -1.),
            ]);
            for x in [-3.25, 3.25] {
                painter.circle_filled(at(x, -1.75), 1.65 * scale, color);
            }
            for x in [-1.5, 1.5] {
                line(&[(x, 5.), (x, 7.5)]);
            }
        }
        Glyph::NightReport => {
            line(&[(-8., -8.), (-8., 7.), (8., 7.)]);
            for (x, height) in [(-4., 5.), (1., 9.), (6., 13.)] {
                line(&[(x, 3.5), (x, 3.5 - height)]);
            }
        }
        Glyph::Average => {
            for (x, height) in [(-6., 6.), (0., 11.), (6., 16.)] {
                line(&[(x, 7.), (x, 7. - height)]);
            }
            line(&[(-9., -2.), (9., -2.)]);
        }
        Glyph::Ant => {
            for side in [-1., 1.] {
                line(&[(side * 1.4, -6.9), (side * 2.8, -9.), (side * 5., -9.)]);
                line(&[(side * 1.5, -2.), (side * 4.8, -3.2), (side * 7.5, -5.8)]);
                line(&[(side * 1.7, -1.), (side * 5.5, -0.5), (side * 8.5, 1.)]);
                line(&[(side * 1.3, 0.), (side * 4.8, 2.6), (side * 6.7, 6.4)]);
            }
            circle(0., -5., 2.4);
            painter.circle_filled(at(0., -1.2), 1.9 * scale, color);
            line(&[(0., 0.), (0., 1.8)]);
            painter.add(egui::Shape::ellipse_stroke(
                at(0., 5.),
                egui::vec2(3.15, 3.4) * scale,
                stroke,
            ));
        }
        Glyph::Ammo => {
            for x in [-5., 2.] {
                line(&[
                    (x, 7.),
                    (x, -3.),
                    (x + 2., -8.),
                    (x + 4., -3.),
                    (x + 4., 7.),
                    (x, 7.),
                ]);
                line(&[(x, 4.), (x + 4., 4.)]);
            }
        }
        Glyph::Fuel => {
            line(&[
                (-6., 7.),
                (-6., -4.),
                (-2., -8.),
                (5., -8.),
                (7., -4.),
                (7., 7.),
                (-6., 7.),
            ]);
            line(&[(-1., -8.), (-1., -4.), (4., -4.), (4., -8.)]);
            line(&[(-2., -1.), (4., 4.)]);
            line(&[(4., -1.), (-2., 4.)]);
        }
        Glyph::Biomass => {
            line(&[
                (-6., 6.),
                (-7., 0.),
                (-3., -5.),
                (8., -8.),
                (5., 3.),
                (0., 7.),
                (-6., 6.),
            ]);
            line(&[(-8., 9.), (4., -4.)]);
            line(&[(-1., 1.), (-3., -3.)]);
        }
        Glyph::Resin => {
            line(&[
                (0., -9.),
                (6., -1.),
                (7., 3.),
                (5., 7.),
                (0., 9.),
                (-5., 7.),
                (-7., 3.),
                (-6., -1.),
                (0., -9.),
            ]);
            line(&[(-3., 3.), (-2., 5.), (0., 6.)]);
        }
        Glyph::Essence => {
            line(&[(-5., -8.), (-4., -4.), (0., 0.), (4., 4.), (5., 8.)]);
            line(&[(5., -8.), (4., -4.), (0., 0.), (-4., 4.), (-5., 8.)]);
            line(&[(-4., -5.), (4., -5.)]);
            line(&[(-4., 5.), (4., 5.)]);
        }
        Glyph::Nest => {
            line(&[
                (0., -9.),
                (8., -4.5),
                (8., 4.5),
                (0., 9.),
                (-8., 4.5),
                (-8., -4.5),
                (0., -9.),
            ]);
            for (x, y) in [(-3., 1.5), (3., 1.5), (0., -3.)] {
                circle(x, y, 1.7);
            }
        }
        Glyph::Scrap => {
            line(&[
                (-8., 2.),
                (-3., -3.),
                (7., -3.),
                (2., 2.),
                (-8., 2.),
                (-8., 6.),
                (2., 6.),
                (7., 1.),
                (7., -3.),
            ]);
            line(&[(-4., -5.), (-1., -8.), (8., -8.), (5., -5.)]);
        }
        Glyph::Sell => {
            line(&[
                (-8., 0.),
                (0., -8.),
                (8., -8.),
                (8., 0.),
                (0., 8.),
                (-8., 0.),
            ]);
            circle(4., -4., 1.4);
        }
        Glyph::Crosshair => {
            circle(0., 0., 6.);
            line(&[(-9., 0.), (-3., 0.)]);
            line(&[(3., 0.), (9., 0.)]);
            line(&[(0., -9.), (0., -3.)]);
            line(&[(0., 3.), (0., 9.)]);
        }
        Glyph::AntiAir(mode) => {
            if mode != AntiAirMode::Ground {
                let y = if mode == AntiAirMode::All { -4. } else { 0. };
                line(&[
                    (-9., y - 3.),
                    (-5., y + 3.),
                    (-2., y + 2.),
                    (0., y + 5.),
                    (2., y + 2.),
                    (5., y + 3.),
                    (9., y - 3.),
                    (4., y - 1.),
                    (0., y - 3.),
                    (-4., y - 1.),
                    (-9., y - 3.),
                ]);
            }
            if mode != AntiAirMode::Airborne {
                let y = if mode == AntiAirMode::All { 5. } else { 0. };
                line(&[
                    (-9., y + 1.),
                    (-4., y - 3.),
                    (-1., y),
                    (3., y - 3.),
                    (9., y + 1.),
                ]);
                line(&[(-9., y + 4.), (9., y + 4.)]);
            }
        }
        Glyph::CannonRange(range) => {
            let end = match range {
                CannonRange::Close => -1.,
                CannonRange::Standard => 4.,
                CannonRange::Extended => 9.,
            };
            line(&[(-8., -5.), (-8., 5.)]);
            line(&[(-8., 0.), (end, 0.)]);
            line(&[(end - 4., -4.), (end, 0.), (end - 4., 4.)]);
        }
        Glyph::EnemySize(_) => {
            circle(0., -5.5, 2.5);
            line(&[(-6., 0.5), (0., -1.), (6., 0.5)]);
            line(&[(0., -1.), (0., 2.5)]);
            line(&[(-4., 8.), (0., 2.5), (4., 8.)]);
        }
        Glyph::Damage => line(&[
            (0., -9.),
            (2.5, -3.5),
            (8., -5.),
            (5., 0.),
            (9., 3.),
            (3., 3.),
            (1., 9.),
            (-2., 4.),
            (-8., 6.),
            (-5., 0.),
            (-8., -4.),
            (-2.5, -3.5),
            (0., -9.),
        ]),
        Glyph::Health => line(&[
            (0., 8.),
            (-7., 1.),
            (-8., -3.),
            (-6., -6.),
            (-3., -7.),
            (0., -4.),
            (3., -7.),
            (6., -6.),
            (8., -3.),
            (7., 1.),
            (0., 8.),
        ]),
        Glyph::Speed => {
            for x in [-8., 1.] {
                line(&[(x, -6.), (x + 6., 0.), (x, 6.)]);
            }
        }
        Glyph::Level => {
            for y in [2., 8.] {
                line(&[(-7., y), (0., y - 6.), (7., y)]);
            }
        }
        Glyph::ArrowUp => {
            line(&[(-5., 0.), (0., -7.), (5., 0.)]);
            line(&[(0., -7.), (0., 7.)]);
        }
        Glyph::Lock => {
            line(&[
                (-3., -2.),
                (-3., -5.),
                (-1., -7.),
                (1., -7.),
                (3., -5.),
                (3., -2.),
            ]);
            line(&[(-6., -2.), (6., -2.), (6., 7.), (-6., 7.), (-6., -2.)]);
        }
        Glyph::Group => {
            for (x, y) in [(0., -4.), (-5., 4.), (5., 4.)] {
                painter.circle_filled(at(x, y), 2.8 * scale, color);
            }
        }
        Glyph::Survivors => {
            painter.circle_stroke(at(0., -5.), 2.8 * scale, stroke);
            painter.circle_filled(at(-6., -1.), 1.6 * scale, color);
            painter.circle_filled(at(6., -1.), 1.6 * scale, color);
            line(&[
                (-4.5, 7.),
                (-4.5, 4.),
                (-2., 1.),
                (2., 1.),
                (4.5, 4.),
                (4.5, 7.),
            ]);
            line(&[(-9., 7.), (-9., 4.), (-6., 2.)]);
            line(&[(9., 7.), (9., 4.), (6., 2.)]);
        }
        Glyph::Shield => line(&[
            (0., 8.),
            (-6., 3.),
            (-7., -5.),
            (0., -8.),
            (7., -5.),
            (6., 3.),
            (0., 8.),
        ]),
        Glyph::ArmorPenetration => {
            line(&[
                (1., -7.),
                (-2., -8.),
                (-8., -5.),
                (-7., 3.),
                (-2., 8.),
                (4., 3.),
                (5., -1.),
            ]);
            line(&[(9., -8.), (-4., 3.)]);
            line(&[(-3., -2.), (-4., 3.), (1., 3.)]);
        }
        Glyph::Pause => {
            line(&[(-3., -7.), (-3., 7.)]);
            line(&[(3., -7.), (3., 7.)]);
        }
        Glyph::Close | Glyph::Plus => {
            let (x, y) = if matches!(icon, Glyph::Close) {
                (5., 5.)
            } else {
                (7., 0.)
            };
            line(&[(-x, -y), (x, y)]);
            line(&[(y, -x), (-y, x)]);
        }
        Glyph::Research => {
            line(&[(-4., -8.), (4., -8.)]);
            line(&[
                (-2.5, -8.),
                (-2.5, -2.),
                (-7., 5.),
                (-6., 8.),
                (6., 8.),
                (7., 5.),
                (2.5, -2.),
                (2.5, -8.),
            ]);
            line(&[(-5., 3.), (5., 3.)]);
        }
        Glyph::Vehicle => {
            line(&[
                (-9., 5.),
                (-9., 0.),
                (-5., -2.),
                (-3., -7.),
                (4., -7.),
                (7., -2.),
                (9., 0.),
                (9., 5.),
                (-9., 5.),
            ]);
            line(&[(-5., -2.), (7., -2.)]);
            circle(-5., 5., 2.5);
            circle(5., 5., 2.5);
        }
        Glyph::Armory => {
            line(&[
                (-8., -2.),
                (8., -2.),
                (8., 7.),
                (-8., 7.),
                (-8., -2.),
                (-4., -7.),
                (4., -7.),
                (8., -2.),
            ]);
            line(&[(-8., 2.), (8., 2.)]);
            line(&[(-2., 2.), (-2., -2.), (2., -2.), (2., 2.)]);
        }
        Glyph::Shelter => {
            line(&[(-9., 0.), (0., -8.), (9., 0.)]);
            line(&[(-6., -1.), (-6., 7.), (6., 7.), (6., -1.)]);
            line(&[(-2., 7.), (-2., 2.), (2., 2.), (2., 7.)]);
        }
        Glyph::Soldier => {
            line(&[
                (-6., -1.),
                (-6., -4.),
                (-4., -7.),
                (0., -8.),
                (4., -7.),
                (6., -4.),
                (6., -1.),
                (-6., -1.),
            ]);
            line(&[
                (-4., -1.),
                (-4., 1.),
                (-2., 4.),
                (2., 4.),
                (4., 1.),
                (4., -1.),
            ]);
            line(&[(-3., 4.), (-7., 6.), (-8., 8.)]);
            line(&[(3., 4.), (7., 6.), (8., 8.)]);
        }
        Glyph::Patrol => {
            circle(1., -6.5, 2.);
            line(&[(-6., 0.), (-3., -3.), (0., -3.), (3., 0.), (6., 0.)]);
            line(&[(0., -3.), (-1., 2.), (-5., 8.)]);
            line(&[(-1., 2.), (3., 4.), (5., 8.)]);
        }
        Glyph::Watchtower => {
            line(&[(-8., -3.), (0., -8.), (8., -3.), (-8., -3.)]);
            line(&[(-5., -3.), (-5., 1.), (5., 1.), (5., -3.)]);
            line(&[(-4., 1.), (-6., 8.)]);
            line(&[(4., 1.), (6., 8.)]);
            line(&[(-5., 6.), (4., 2.)]);
        }
        Glyph::Bazooka => {
            line(&[
                (-8., 4.),
                (-8., -2.),
                (5., -2.),
                (5., -4.),
                (8., -4.),
                (8., 4.),
                (-8., 4.),
            ]);
            line(&[(-5., -2.), (-5., 4.)]);
            line(&[(0., 4.), (-1., 8.), (2., 8.), (3., 4.)]);
        }
        Glyph::Send => {
            line(&[(-8., -2.), (8., -7.), (4., 8.), (0., 2.), (-8., -2.)]);
            line(&[(0., 2.), (8., -7.)]);
        }
        Glyph::Trap => {
            line(&[
                (-8., 5.),
                (-8., 1.),
                (-5., -3.),
                (5., -3.),
                (8., 1.),
                (8., 5.),
                (-8., 5.),
            ]);
            line(&[(-3., -3.), (-3., -6.), (3., -6.), (3., -3.)]);
        }
        Glyph::Engineering => {
            line(&[
                (-7., 7.),
                (-8., 4.),
                (-1., -2.),
                (-1., -6.),
                (3., -8.),
                (6., -8.),
                (2., -4.),
                (5., -1.),
                (9., -5.),
                (8., 0.),
                (5., 3.),
                (2., 3.),
                (-4., 8.),
                (-7., 7.),
            ]);
        }
    }
}

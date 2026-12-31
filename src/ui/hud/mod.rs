use crate::combat::orders::FortOrder;
#[cfg(test)]
use crate::combat::{CAMP_MOUNT_COUNT, WALL_MOUNT_COUNT, WALL_MOUNTS_PER_SIDE};
#[cfg(test)]
use crate::outposts::research::Research;
use bevy::prelude::{Commands, NextState, Vec2};
use bevy_egui::egui::{
    self, Align2, Color32, FontId, Id, Pos2, Rect, RichText, Stroke, StrokeKind, emath::TSTransform,
};

use crate::{
    Screen,
    combat::{
        AntiAirMode, Battle, Cadence, CannonRange, EnemySize, FiringSetting, Gun, GunSpec,
        MAX_FLAME_POWER, MAX_GUN_LEVEL, Mount, Phase, Rate, Resupply, Target, world_to_meters,
    },
    hive::{Approach, AssaultPhase, BarrierTactic, Formation, Side, Tactic},
    outposts::{
        expeditions::ExpeditionMovement,
        fort::{FortTarget, Site},
    },
    ui::{
        audio::set_ui_click,
        controls::{HUD_BOTTOM, HUD_INSET, round_button},
        day,
        interface::{
            ACCENT, BORDER, INK, Interface, MUTED, MatchEnd, PANEL, action, scrollbar_cursor,
            window_frame,
        },
        mobile,
        scene::{mount_platform, sprite_bounds, visible_to_player},
    },
};

mod antenna;
mod battle_panel;
mod defenses;
mod enemy;
mod engineering;
pub(super) mod expedition;
mod fence;
pub(crate) mod purchase;
mod repair;
pub(crate) mod report;
pub(crate) mod research;
mod results;
mod searchlight;
mod speaker;
pub(crate) mod status;
pub(crate) mod trap_trigger;
pub(crate) mod weapons;

pub(crate) use enemy::{
    combat_stats as brood_combat_stats, stat as brood_stat, tactical_notes as brood_tactical_notes,
};

use purchase::PurchaseBlocker;

const PAD: f32 = 18.;
const PANEL_INSET: f32 = HUD_INSET * 0.8;
pub(crate) const RIGHT_HUD_TOP: f32 = HUD_BOTTOM + 38.;
const NIGHT_BUTTON_HEIGHT: f32 = 61.;
pub(super) const COMPACT_NIGHT_BUTTON_HEIGHT: f32 = mobile::TAP_HEIGHT;
const INSPECTOR_DESKTOP_INSET_Y: f32 = 5.;
const DETAIL_POPOVER_WIDTH: f32 = 264.;
const TOUCH_POPOVER_WIDTH: f32 = 350.;
const BATTLE_CONTROLS_KEY: egui::Key = egui::Key::B;
const HIVE_WAVES_HEADING: &str = "Assault waves";
pub(super) const BATTLE_BUTTON_SPACING: f32 = 8.;
const BATTLE_BUTTON_HEIGHT: f32 = 34.;
const BATTLE_BUTTON_TEXT_SIZE: f32 = 15.;
const DETAIL_SEPARATOR_SPACING: f32 = 12.;
const DETAIL_OPTION_HEIGHT: f32 = 36.;
const FIRING_CONTROL_GAP: f32 = 6.;
const MAP_POPOVER_GAP: f32 = 8.;
const WEAPON_POPOVER_GRACE_SECS: f64 = 1.;
const SELL_BUTTON_HEIGHT: f32 = 24.;
const NIGHT_EDGE: Color32 = Color32::from_rgb(221, 165, 92);
const PRESS_FILL: Color32 = Color32::from_rgb(115, 77, 36);
const PRESS_EDGE: Color32 = Color32::from_rgb(255, 213, 147);
pub(crate) const WALL_DANGER: Color32 = Color32::from_rgb(226, 116, 87);

fn hud_transform(vp: Rect) -> TSTransform {
    let width = vp.width() / 1360.;
    let height = vp.height() / 850.;
    // Scale with the viewport while limiting the HUD size on very large displays.
    let scale = (width * height)
        .sqrt()
        .min(1.25 * width.min(height))
        .clamp(0.85, 1.7);
    TSTransform::from_scaling(scale)
}

pub(crate) fn day_panel_transform(vp: Rect, phase: Phase, touch: bool) -> TSTransform {
    if phase == Phase::Day && !mobile::compact(vp) && !touch {
        TSTransform::from_scaling(hud_transform(vp).scaling.max(1.))
    } else {
        TSTransform::IDENTITY
    }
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
        let Some(action) = results::draw(ctx, battle, ui) else {
            return;
        };
        match action {
            results::Action::Spectate => {
                ui.match_end = Some(MatchEnd::Spectating);
                set_ui_click(ctx, false);
            }
            results::Action::Results => ui.escape(Phase::Lost),
            results::Action::Retry => {
                ui.retry_night(battle, commands, next);
            }
            results::Action::Replay => {
                ui.replay_solo(battle, commands, next);
            }
            results::Action::MainMenu => {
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
    if !inspector_open && (compact || ui.touch_input) {
        touch_toolbar(ctx, ui);
    }
    if !active || ui.selected.is_some() || ui.editing_traps() || overview_open {
        ui.mount_popover = None;
    }
    if !active || site_selected || ui.editing_traps() || overview_open {
        ui.antenna_popover = None;
        ui.repair_popover = None;
        ui.engineering_popover = None;
    }
    let mut overview = None;
    if active {
        let mut toast_bottom = None;
        if !overview_open {
            map_labels(ctx, vp, battle, ui);
        }
        if ui.enemy_overview_open {
            overview = Some(enemy::overview(ctx, vp, ui, battle));
        } else if ui.night_report_open {
            overview = Some(report::draw(ctx, vp, battle, ui));
        } else if let Some(FortTarget::Site(site)) =
            ui.selected.filter(|target| target.accessible(battle))
        {
            inspector(ctx, vp, battle, ui, site);
        } else {
            if !ui.editing_traps() {
                fort_popovers(ctx, vp, battle, ui);
            }
            if let Some(animation) = ui.expedition_animations.front()
                && let ExpeditionMovement::Departure { route, jeep } = animation.movement
                && let Some(departure) = &battle.expeditions.routes[route as usize]
                && (jeep || animation.elapsed < expedition::FOOT_DEPARTURE_CALLOUT_SECS)
            {
                toast_bottom = Some(expedition::callout(
                    ctx,
                    route.spec().name,
                    departure.return_window(route, battle.night),
                ));
            }
        }
        let toast_bottom = toast_bottom.or_else(|| expedition::return_toasts(ctx, vp, ui));
        if battle.phase == Phase::Day && night_button(ctx, battle) {
            ui.begin_night(battle);
        }
        if !overview_open && !inspector_open && (!compact || !ui.editing_traps()) {
            battle_controls(ctx, battle, ui, toast_bottom);
        }
    }
    if !inspector_open && let Some(action) = status::draw(ctx, vp, battle, ui) {
        action.apply(ctx, ui);
    } else if let Some(panel) = overview {
        dismiss_overview_on_outside_click(&panel, ui);
    }
    if active
        && !overview_open
        && battle.phase == Phase::Night
        && !ui
            .engineering_popover
            .is_some_and(|(target, _)| matches!(target, FortTarget::Trap(_)))
    {
        draw_enemy_details(ctx, battle, ui);
    }
    ui.commit_closed_shelter(battle);
    ui.faction_game_menu(ctx, vp, battle, next);
}

pub(crate) fn draw_enemy_details(ctx: &egui::Context, battle: &Battle, ui: &Interface) -> bool {
    let inspect = |id| {
        battle.enemies.iter().find(|enemy| {
            enemy.id == id && enemy.inspectable() && visible_to_player(battle, enemy.pos)
        })
    };
    if let Some(enemy) = ui.selected_enemy.and_then(inspect) {
        enemy::draw_selected(ctx, enemy, ui.brood_texture, battle.local_side);
        return true;
    }
    if !ui.touch_input
        && !ctx.is_pointer_over_egui()
        && let Some(enemy) = ui.hovered_enemy.and_then(inspect)
    {
        enemy::draw(ctx, enemy, ui.brood_texture, battle.local_side);
        return true;
    }
    false
}

fn bottom_details(ctx: &egui::Context, id: &str, width: f32, contents: impl FnOnce(&mut egui::Ui)) {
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
            view.spacing_mut().item_spacing.x = mobile::TOOLBAR_GAP;
            view.horizontal(|view| {
                let menu = round_button(view, "Menu", ui.game_menu_open, mobile::TAP_HEIGHT);
                glyph(view.painter(), menu.rect.center(), Glyph::Menu, ACCENT, 1.);
                if menu.clicked() {
                    ui.game_menu_open = !ui.game_menu_open;
                    set_ui_click(ctx, ui.game_menu_open);
                    ui.clear_map_inspection();
                }
                let recenter = view.add_enabled_ui(!ui.gameplay_blocked(), |view| {
                    let button = round_button(view, "Recenter", false, mobile::TAP_HEIGHT);
                    glyph(
                        view.painter(),
                        button.rect.center(),
                        Glyph::Crosshair,
                        ACCENT,
                        1.,
                    );
                    button.clicked()
                });
                if recenter.inner {
                    ui.recenter_map = true;
                    ui.clear_map_inspection();
                }
            });
        });
}

pub(crate) fn night_button(ctx: &egui::Context, battle: &Battle) -> bool {
    let local_ready = battle.lan && battle.hive.as_ref().unwrap().ready[battle.local_side.index()];
    let blocked = battle.local_side == Side::Hive && battle.hive_needs_brood() && !local_ready;
    let label = if local_ready {
        "Cancel"
    } else if battle.lan {
        "Ready for Night"
    } else {
        "Begin Night"
    };
    let viewport = ctx.content_rect();
    let compact = mobile::compact(viewport);
    let (inset, width, height) = if compact {
        (mobile::INSET, 180., COMPACT_NIGHT_BUTTON_HEIGHT)
    } else {
        (PAD, 250., NIGHT_BUTTON_HEIGHT)
    };
    let status = if local_ready {
        Some("Waiting for opponent")
    } else if compact && blocked {
        Some("Recruit at least one brood")
    } else {
        None
    };
    if let Some(status) = status {
        let gap = 12.;
        let status_width = (viewport.width() - 2. * inset - width - gap).min(200.);
        egui::Area::new(Id::new("night-waiting-status"))
            .anchor(Align2::RIGHT_BOTTOM, [-inset - width - gap, -inset])
            .interactable(false)
            .fade_in(false)
            .show(ctx, |view| {
                view.set_width(status_width);
                view.set_height(height);
                view.with_layout(egui::Layout::right_to_left(egui::Align::Center), |view| {
                    view.add(
                        egui::Label::new(
                            RichText::new(status)
                                .size(if compact { 15. } else { 18. })
                                .color(INK)
                                .background_color(crate::ui::interface::PANEL),
                        )
                        .wrap(),
                    );
                });
            });
    }
    let area = egui::Area::new(Id::new("begin-night"))
        .anchor(Align2::RIGHT_BOTTOM, [-inset, -inset])
        .order(egui::Order::Foreground)
        .fade_in(false);
    ctx.move_to_top(area.layer());
    area.show(ctx, |view| {
        if blocked && !compact {
            view.set_width(width);
            view.vertical_centered(|view| {
                view.label(
                    RichText::new("Recruit at least one brood")
                        .color(INK)
                        .background_color(crate::ui::interface::PANEL),
                );
            });
        }
        let (rect, response) = view
            .add_enabled_ui(!blocked, |view| {
                view.allocate_exact_size(egui::vec2(width, height), egui::Sense::click())
            })
            .inner;
        let response = response.on_hover_cursor(if blocked {
            egui::CursorIcon::Default
        } else {
            egui::CursorIcon::PointingHand
        });
        response
            .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, !blocked, label));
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
        let top = if blocked {
            Color32::from_rgb(50, 45, 40)
        } else if lit {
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
        let edge = if blocked {
            BORDER
        } else if lit {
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
            if blocked { MUTED } else { INK },
        );
        !blocked && response.clicked_by(egui::PointerButton::Primary)
    })
    .inner
}

#[test]
fn lan_readiness_uses_a_cancel_button_and_waiting_text_beside_it() {
    for (width, height) in [(1360., 850.), (390., 740.), (300., 280.)] {
        let ctx = egui::Context::default();
        let vp = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height));
        let mut battle = Battle::siege(Side::Outpost);
        battle.lan = true;
        let frame = |battle: &Battle| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(vp),
                    ..Default::default()
                },
                |view| {
                    night_button(view.ctx(), battle);
                },
            );
            output.textures_delta.clear();
            output
        };
        let bounds = |output: &egui::FullOutput, label: &str| {
            output.shapes.iter().find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.text() == label => {
                    Some(text.visual_bounding_rect())
                }
                _ => None,
            })
        };
        frame(&battle);
        let output = frame(&battle);
        assert!(bounds(&output, "Ready for Night").is_some());
        assert!(bounds(&output, "Opponent is preparing").is_none());
        assert!(bounds(&output, "Waiting for opponent").is_none());
        battle.hive.as_mut().unwrap().ready[Side::Outpost.index()] = true;
        frame(&battle);
        let output = frame(&battle);
        let cancel = bounds(&output, "Cancel").unwrap();
        let waiting = bounds(&output, "Waiting for opponent").unwrap();
        assert!(vp.contains_rect(waiting) && vp.contains_rect(cancel));
        assert!(waiting.right() < cancel.left());
        assert!((waiting.center().y - cancel.center().y).abs() < 12.);
    }
}

fn map_labels(ctx: &egui::Context, vp: Rect, battle: &Battle, ui: &Interface) {
    let painter = ctx.layer_painter(egui::LayerId::background());
    let scale = day_panel_transform(vp, battle.phase, ui.touch_input).scaling;
    let map_pos = |point: Vec2| {
        let offset = (point - ui.map_center) / ui.map_scale;
        vp.center() + egui::vec2(offset.x, -offset.y)
    };
    let draw_site_tag = |site: Site| {
        let (pos, dims) = site.layout();
        map_tag(
            &painter,
            map_pos(pos - Vec2::Y * (dims.y * 0.5 - 8.)),
            site.map_name(),
            site.into(),
            11.,
            scale,
        );
    };
    engineering::draw_markers(&painter, battle, ui, map_pos);
    if ui.touch_input
        && ui.barrier_preview.is_none()
        && let Some(start) = ui.barrier_start
    {
        painter.circle(map_pos(start), 5., PANEL, Stroke::new(1.7, ACCENT));
    }
    if ui.touch_input && battle.phase == Phase::Day && !ui.editing_traps() && ui.map_scale <= 2.45 {
        for site in Site::ALL {
            draw_site_tag(site);
        }
    } else if let Some(FortTarget::Site(site)) = ui.hovered {
        draw_site_tag(site);
    }
}

pub(crate) fn map_tag(
    painter: &egui::Painter,
    center: Pos2,
    text: &str,
    icon: Glyph,
    font_size: f32,
    hud_scale: f32,
) {
    let color = Color32::from_rgb(255, 218, 147);
    let scale = font_size / 13. * hud_scale;
    let label = painter.layout_no_wrap(
        text.to_owned(),
        FontId::proportional(font_size * hud_scale),
        color,
    );
    let rect = Rect::from_center_size(
        center,
        egui::vec2(label.size().x + 35. * scale, 23. * scale),
    );
    painter.rect(
        rect,
        (4. * hud_scale).round() as u8,
        PANEL,
        Stroke::new(hud_scale, ACCENT),
        StrokeKind::Inside,
    );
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
    let labels = |ui: &Interface, size| {
        let vp = Rect::from_min_size(Pos2::ZERO, size);
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(vp),
                ..Default::default()
            },
            |_| map_labels(&ctx, vp, &battle, ui),
        );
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
    for (size, font) in [
        (egui::vec2(1360., 850.), 11.),
        (egui::vec2(2040., 1275.), 16.5),
    ] {
        for zoom in [0.75, 1.6] {
            ui.map_scale = zoom;
            assert!(labels(&ui, size).is_empty());
            for site in Site::ALL {
                ui.hovered = Some(FortTarget::Site(site));
                assert_eq!(labels(&ui, size), [(site.map_name().to_owned(), font)]);
            }
            ui.hovered = None;
            assert!(labels(&ui, size).is_empty());
        }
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
        for (size, [panel_width, panel_height], enemy_width, [day_scale, night_scale]) in [
            ([1360., 850.], [1080., 600.], 920., [1., 1.]),
            ([2040., 1275.], [1620., 900.], 1380., [1.5, 1.5]),
            ([760., 570.], [700., 402.], 700., [1., 0.85]),
            ([390., 844.], [366., 812.], 366., [1., 1.]),
        ] {
            let viewport = Rect::from_min_size(Pos2::ZERO, size.into());
            let scale = if phase == Phase::Day {
                day_scale
            } else {
                night_scale
            };
            let sites = Site::ALL.into_iter().filter(|site| site.accessible(phase));
            for site in sites.map(Some).chain([None]) {
                let width = if site.is_some() {
                    panel_width
                } else {
                    enemy_width
                };
                let expected = if phase == Phase::Day && mobile::compact(viewport) {
                    Rect::from_min_max(
                        egui::pos2(12., 8.),
                        egui::pos2(size[0] - 12., size[1] - 56.),
                    )
                } else {
                    Rect::from_center_size(viewport.center(), egui::vec2(width, panel_height))
                };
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
                            None => {
                                enemy::overview(root.ctx(), viewport, &mut ui, &battle);
                            }
                        },
                    );
                    output.textures_delta.clear();
                }

                let transform = ctx
                    .layer_transform_to_global(egui::LayerId::new(egui::Order::Middle, id))
                    .unwrap_or_default();
                assert_eq!(transform.scaling, scale);
                let panel = transform * ctx.memory(|memory| memory.area_rect(id)).unwrap();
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
    ctx.all_styles_mut(|style| {
        style.interaction.tooltip_delay = 0.;
        style.interaction.show_tooltips_only_when_still = false;
    });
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
    battle.mark_researched(Research::GuardTowers);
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
        battle
            .bazooka_count(battle.assigned(Job::Soldiers))
            .to_string(),
    ];
    let mut ui = Interface::default();
    ui.shelter_role_texture = Some(portraits_texture.id());
    for (size, min_portrait_size) in [
        ([1360., 850.], 84.),
        ([760., 570.], 52.),
        ([390., 844.], 52.),
    ] {
        let viewport = Rect::from_min_size(Pos2::ZERO, size.into());
        let mut draw = |events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(viewport),
                    events,
                    ..Default::default()
                },
                |root| inspector(root.ctx(), viewport, &mut battle, &mut ui, Site::Shelter),
            );
            output.textures_delta.clear();
            output.shapes
        };

        draw(vec![egui::Event::PointerGone]);
        let mut portraits = 0;
        let mut readouts = Vec::new();
        let mut role_labels = Vec::new();
        let mut ammo_readout = None;
        for clipped in draw(vec![]) {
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
                        if label == readouts_expected[0] && ammo_readout.is_none() {
                            ammo_readout = Some(text.visual_bounding_rect().center());
                        }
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
        draw(vec![egui::Event::PointerMoved(ammo_readout.unwrap())]);
        let tooltip = format!("+{ammo} ammo next day");
        assert!(
            draw(vec![]).iter().any(|clipped| {
                matches!(&clipped.shape, egui::Shape::Text(text) if text.galley.text() == tooltip)
            }),
            "Missing {tooltip:?} at {size:?}"
        );
    }
}

#[cfg(test)]
#[test]
fn shelter_buttons_preview_steps_of_one_or_five_and_deploy_only_on_close() {
    use crate::combat::{Job, Sound};
    use egui::{Event, Modifiers, PointerButton, RawInput};

    for size in [[1360., 850.], [390., 844.]] {
        let ctx = egui::Context::default();
        let viewport = Rect::from_min_size(Pos2::ZERO, size.into());
        let mut battle = Battle::new(true);
        battle.population = 20;
        for _ in 0..220 {
            battle.tick(0.05);
        }
        battle.sounds.clear();
        let patrol = battle.guards.len();
        let armorers = battle.assigned(Job::Armory);
        let limit = battle.workforce().job_limit(&battle, Job::Armory);
        let mut ui = Interface::default();
        ui.selected = Some(FortTarget::Site(Site::Shelter));
        let mut next = NextState::default();
        let mut world = bevy::prelude::World::new();
        let mut commands = world.commands();
        let mut frame = |battle: &mut Battle, ui: &mut Interface, events| {
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(viewport),
                    events,
                    ..Default::default()
                },
                |root| draw(root.ctx(), viewport, battle, ui, &mut next, &mut commands),
            );
            output.textures_delta.clear();
            output.shapes
        };

        frame(&mut battle, &mut ui, vec![]);
        let shapes = frame(&mut battle, &mut ui, vec![]);
        let button = |label| {
            shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::Shape::Text(text) if text.galley.text() == label => {
                        Some(text.visual_bounding_rect().center())
                    }
                    _ => None,
                })
                .unwrap()
        };
        let (plus, minus) = (button("+"), button("−"));
        let mut click = |battle: &mut Battle, ui: &mut Interface, pos, modifiers| {
            let button = |pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers,
            };
            frame(
                battle,
                ui,
                vec![
                    Event::ModifiersChanged(modifiers),
                    Event::PointerMoved(pos),
                    button(true),
                ],
            );
            frame(battle, ui, vec![button(false)]);
        };
        for (pos, modifiers, expected) in [
            (plus, Modifiers::NONE, armorers + 1),
            (minus, Modifiers::NONE, armorers),
            (plus, Modifiers::SHIFT, armorers + 5),
            (plus, Modifiers::SHIFT, limit),
            (minus, Modifiers::SHIFT, limit - 5),
            (minus, Modifiers::SHIFT, limit - 10),
            (minus, Modifiers::SHIFT, 0),
        ] {
            click(&mut battle, &mut ui, pos, modifiers);
            let draft = ui.shelter_workforce(&battle);
            assert_eq!(draft.assigned(&battle, Job::Armory), expected, "{size:?}");
            assert_eq!(battle.assigned(Job::Armory), armorers);
            for _ in 0..120 {
                battle.tick(0.05);
                assert_eq!(battle.guards.len(), patrol);
                assert_eq!(battle.armory_door_opening(), 0.);
            }
        }
        assert!(
            !battle
                .sounds
                .iter()
                .any(|sound| matches!(sound, Sound::Door { .. }))
        );
        let panel = ctx.memory(|memory| {
            memory
                .area_rect(Id::new(("fort-inspector", Site::Shelter)))
                .unwrap()
        });
        let close = panel.right_top() + egui::vec2(-32., 32.);
        click(&mut battle, &mut ui, close, Modifiers::NONE);
        assert_eq!(ui.selected, None);
        assert_eq!(battle.assigned(Job::Armory), 0);
        for _ in 0..220 {
            battle.tick(0.05);
        }
        assert_eq!(battle.guards.len(), patrol + armorers as usize);
        assert_eq!(battle.armory_door_opening(), 0.);
        assert!(matches!(
            battle.sounds.as_slice(),
            [
                Sound::Door { opening: true },
                Sound::Door { opening: false }
            ]
        ));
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
            &["Wall & Defenses", "Traps & Barriers"][..],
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
                    if upgraded_capacity {
                        battle.complete_research(Research::ExpandedTrapCapacity);
                    }
                }
                battle.ammo = TrapKind::Mine.cost()[1];
                assert!(battle.place_trap(TrapKind::Mine, Vec2::new(0., FORT + 66.)));
                battle.scrap = 48;
                battle.ammo = 0;
            }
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
            let text_top = |shapes: &[egui::epaint::ClippedShape], label: &str| {
                shapes
                    .iter()
                    .find_map(|clipped| match &clipped.shape {
                        egui::Shape::Text(text) if text.galley.text() == label => Some(text.pos.y),
                        _ => None,
                    })
                    .unwrap()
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
            let check_warning = |shapes: &[egui::epaint::ClippedShape],
                                 title: &str,
                                 label: &str| {
                let card = card_rect(shapes, title);
                let warning = shapes
                    .iter()
                    .find_map(|clipped| match &clipped.shape {
                        egui::Shape::Text(text)
                            if text.galley.text() == label && card.contains(text.pos) =>
                        {
                            Some(text)
                        }
                        _ => None,
                    })
                    .unwrap_or_else(|| panic!("Missing {label} on {title} at {size:?}"));
                let art = shapes
                    .iter()
                    .find_map(|clipped| match &clipped.shape {
                        egui::Shape::Rect(art)
                            if card.contains_rect(art.rect) && art.rect.right() < warning.pos.x =>
                        {
                            Some(art.rect)
                        }
                        _ => None,
                    })
                    .unwrap();
                let bottom = warning.pos.y + warning.galley.size().y;
                assert!((bottom - art.bottom()).abs() < 1., "{title} at {size:?}");
                if label.starts_with("Not enough") {
                    assert_eq!(warning.fallback_color, WALL_DANGER);
                }
            };

            frame(vec![]);
            let mut shapes = frame(vec![]);
            let initial = panel();
            assert!(text_rect(&shapes, contents[0]).is_some());
            let perimeter_width =
                (site == Site::Engineers).then(|| card_rect(&shapes, "Repair wall").width());
            let perimeter_headings = (site == Site::Engineers)
                .then(|| ["Wall", "Outer defenses"].map(|label| text_top(&shapes, label)));
            let weapons_layout = (site == Site::Workshop).then(|| {
                (
                    card_rect(&shapes, "Cannon").size(),
                    text_top(&shapes, "Unlocks cannon construction.") - text_top(&shapes, "Cannon"),
                )
            });
            if site == Site::Workshop {
                assert!(text_rect(&shapes, "Machine gun").is_none());
                assert!(text_rect(&shapes, "Resources").is_none());
                assert!(visible(&shapes, "Unlocks cannon construction."), "{size:?}");
                let cannon = text_rect(&shapes, "Cannon").unwrap();
                let points = text_rect(&shapes, "3").unwrap();
                let scrap = text_rect(&shapes, "22").unwrap();
                assert!(cannon.right() < points.left() && points.right() < scrap.left());
                assert!(cannon.y_range().intersects(points.y_range()), "{size:?}");
                assert!(cannon.y_range().intersects(scrap.y_range()), "{size:?}");
                let description = text_rect(&shapes, "Unlocks cannon construction.").unwrap();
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

                let warning = "Not enough resources";
                assert!(visible(&shapes, warning), "{size:?}");
                check_warning(&shapes, "Cannon", warning);
                let point = cannon.center();
                frame(vec![egui::Event::PointerMoved(point)]);
                let hovered = frame(vec![]);
                assert_eq!(text_rect(&hovered, warning), text_rect(&shapes, warning));
                assert!(!hovered.iter().any(|clipped| {
                    matches!(&clipped.shape, egui::Shape::Text(text)
                        if text.galley.text().contains("more needed"))
                }));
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
                    let (weapons_size, weapons_effect_offset) = weapons_layout.unwrap();
                    let jeep = card_rect(&shapes, "Jeep");
                    let description_top =
                        text_top(&shapes, "Expeditions take 1 day less (minimum 1 day).");
                    let jeep_effect_offset = description_top - text_top(&shapes, "Jeep");
                    assert!(
                        (jeep.size() - weapons_size).abs().max_elem() < 0.01,
                        "{size:?}"
                    );
                    assert!(
                        (jeep_effect_offset - weapons_effect_offset).abs() < 0.01,
                        "{size:?}"
                    );
                    let defenses = ["Sonic speaker", "Trap capacity", "Metal barriers"]
                        .map(|name| card_rect(&shapes, name));
                    assert!(
                        defenses
                            .iter()
                            .all(|card| card.left() == defenses[0].left())
                    );
                    assert!(text_rect(&shapes, "Efficient ballasts").is_none());
                    assert!(text_rect(&shapes, "Ammunition assembly").is_none());
                    assert!(text_rect(&shapes, "Extra bunks").is_none());
                    assert!(visible(&shapes, "Requires Lab methods"), "{size:?}");
                    check_warning(&shapes, "Ammo works", "Requires Lab methods");
                    let locked = text_rect(&shapes, "Ammo works").unwrap().center();
                    frame(vec![egui::Event::PointerMoved(locked)]);
                    let hovered = frame(vec![]);
                    assert!(visible(&hovered, "Requires Lab methods"), "{size:?}");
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
                    assert!(visible(&shapes, "+2 scrap per engineer."), "{size:?}");
                    frame(vec![egui::Event::PointerMoved(
                        text_rect(&shapes, "+2 scrap per engineer.")
                            .unwrap()
                            .center(),
                    )]);
                    frame(
                        [egui::TouchPhase::Start, egui::TouchPhase::Move]
                            .into_iter()
                            .map(|phase| egui::Event::MouseWheel {
                                unit: egui::MouseWheelUnit::Point,
                                delta: egui::vec2(-800., 0.),
                                phase,
                                modifiers: egui::Modifiers::NONE,
                            })
                            .collect(),
                    );
                    shapes = frame(vec![]);
                    for (project, previous) in [
                        ("Guard towers", "Sonic speaker"),
                        ("Extra traps", "Trap capacity"),
                        ("Stone barriers", "Metal barriers"),
                    ] {
                        assert!(visible(&shapes, project), "{size:?} {project}");
                        let card = card_rect(&shapes, project);
                        let parent = card_rect(&shapes, previous);
                        assert!(card.left() > parent.right(), "{size:?} {project}");
                        assert_eq!(card.top(), parent.top(), "{size:?} {project}");
                    }
                }
                if site == Site::Engineers && index == 1 {
                    let [wall_top, outer_defenses_top] = perimeter_headings.unwrap();
                    assert_eq!(text_top(&shapes, "Traps"), wall_top, "{size:?}");
                    let trap_cards =
                        Battle::FIELD_TRAPS.map(|kind| card_rect(&shapes, kind.name()));
                    for card in trap_cards {
                        assert!(
                            (card.width() - perimeter_width.unwrap()).abs() <= 1.,
                            "{size:?}"
                        );
                    }
                    for pair in trap_cards.windows(2) {
                        assert_eq!(pair[0].left(), pair[1].left());
                        assert!(pair[0].bottom() < pair[1].top());
                    }
                    if size[0] >= 760. {
                        assert_eq!(
                            text_top(&shapes, "Barriers"),
                            outer_defenses_top,
                            "{size:?}"
                        );
                        let barrier_cards =
                            TrapKind::BARRIERS.map(|kind| card_rect(&shapes, kind.name()));
                        assert_eq!(barrier_cards[0].top(), trap_cards[0].top(), "{size:?}");
                        assert!(trap_cards[0].right() < barrier_cards[0].left(), "{size:?}");
                        for pair in barrier_cards.windows(2) {
                            assert_eq!(pair[0].left(), pair[1].left());
                            assert!(pair[0].bottom() < pair[1].top());
                        }
                        assert_eq!(
                            visible(&shapes, "Requires Metal barriers"),
                            !metal_barriers_researched
                        );
                        if size == [1360., 850.] {
                            assert!(visible(&shapes, "Requires Stone barriers"), "{size:?}");
                            check_warning(&shapes, "Stone barrier", "Requires Stone barriers");
                        }
                    }
                    let count = if upgraded_capacity { "1/70" } else { "1/20" };
                    let mut counters = shapes.iter().filter_map(|clipped| match &clipped.shape {
                        egui::Shape::Text(text) if text.galley.text() == count => {
                            Some(text.visual_bounding_rect())
                        }
                        _ => None,
                    });
                    let counter = counters.next().unwrap();
                    assert!(counters.next().is_none(), "{size:?}");
                    let available_scrap = text_rect(&shapes, "48").unwrap();
                    assert!(counter.right() < available_scrap.left(), "{size:?}");
                    assert!(
                        counter.y_range().intersects(available_scrap.y_range()),
                        "{size:?}"
                    );
                    assert!(counter.bottom() < trap_cards[0].top(), "{size:?}");
                    let shock_description = "Releases a burst of electricity that damages and slows nearby ground enemies. 20 uses.";
                    let shock_price = TrapKind::Shock.cost()[0].to_string();
                    let (mine_scrap, mine_ammo) = ("46", "8");
                    for price in [mine_scrap, mine_ammo, "38", "52", "24"] {
                        assert!(visible(&shapes, price), "{size:?} {price}");
                    }
                    if size[0] >= 760. {
                        for barrier in TrapKind::BARRIERS {
                            assert!(visible(
                                &shapes,
                                &barrier.barrier_segment_cost().to_string()
                            ));
                        }
                    }
                    let name = text_rect(&shapes, "Land mine").unwrap();
                    let scrap = text_rect(&shapes, mine_scrap).unwrap();
                    let ammo = text_rect(&shapes, mine_ammo).unwrap();
                    let description = text_rect(
                        &shapes,
                        "A passing ground enemy sets off a blast that deals heavy damage nearby. 1 use.",
                    )
                    .unwrap();
                    assert!(name.right() < scrap.left() && scrap.right() < ammo.left());
                    assert!(name.y_range().intersects(scrap.y_range()));
                    assert!(name.y_range().intersects(ammo.y_range()));
                    assert!(description.top() - name.bottom() >= 5.);
                    assert!(visible(&shapes, "Not enough ammo"), "{size:?}");
                    check_warning(&shapes, "Land mine", "Not enough ammo");
                    if size == [760., 570.] {
                        frame(vec![egui::Event::PointerMoved(
                            text_rect(&shapes, "Pit").unwrap().center(),
                        )]);
                        frame(
                            [egui::TouchPhase::Start, egui::TouchPhase::Move]
                                .into_iter()
                                .map(|phase| egui::Event::MouseWheel {
                                    unit: egui::MouseWheelUnit::Point,
                                    delta: egui::vec2(0., -300.),
                                    phase,
                                    modifiers: egui::Modifiers::NONE,
                                })
                                .collect(),
                        );
                        let scrolled = frame(vec![]);
                        for label in [
                            shock_description,
                            &shock_price,
                            "20",
                            "Not enough scrap",
                            "Requires Stone barriers",
                        ] {
                            assert!(visible(&scrolled, label), "{size:?} {label}");
                        }
                    } else {
                        for label in [shock_description, &shock_price, "20", "Not enough scrap"] {
                            assert!(visible(&shapes, label), "{size:?} {label}");
                        }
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
        let repair_description = "Restores every damaged wall section to full health.";
        let reinforce_description = "Adds 165 max wall health.";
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
        assert!(repair.bottom() < bounds(repair_description).top());
        let repair_status = "Wall at full health.";
        let reinforce_status = "Current max wall health: 640";
        assert!(reinforce.bottom() < bounds(reinforce_description).top());
        for (description, status) in [
            (repair_description, repair_status),
            (reinforce_description, reinforce_status),
        ] {
            let description = text_shapes(description).next().unwrap();
            let status = text_shapes(status).next().unwrap();
            assert!(status.pos.y - (description.pos.y + description.galley.size().y) >= 11.);
            assert_eq!(
                status.galley.job.sections[0].format.font_id,
                description.galley.job.sections[0].format.font_id
            );
        }
        assert!(bounds(reinforce_status).bottom() < metal.top());
        assert!(metal.bottom() < metal_description.top());
        assert_eq!(colors(repair_status), [day::ENGINEERING_ACCENT]);
        assert_eq!(colors(reinforce_status), [day::ENGINEERING_ACCENT]);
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

pub(crate) fn inspector_bounds(vp: Rect, phase: Phase) -> Rect {
    if !mobile::compact(vp) {
        return vp.shrink2(egui::vec2(
            PAD + 12.,
            PAD + NIGHT_BUTTON_HEIGHT + INSPECTOR_DESKTOP_INSET_Y,
        ));
    }
    let mut bounds = vp.shrink2(egui::vec2(mobile::INSET + 4., mobile::INSET + 8.));
    if phase == Phase::Day {
        // Use the top gutter to leave more room for content above Begin Night.
        bounds.min.y = vp.top() + mobile::INSET;
        bounds.max.y = vp.bottom() - mobile::INSET - COMPACT_NIGHT_BUTTON_HEIGHT - 4.;
    }
    bounds
}

pub(crate) fn inspector_panel(
    ctx: &egui::Context,
    bounds: Rect,
    transform: TSTransform,
    id: Id,
    max_width: f32,
    desktop_margin: i8,
    contents: impl FnOnce(&mut egui::Ui),
) -> egui::Response {
    let compact = mobile::compact(ctx.content_rect());
    let max_size = egui::vec2(max_width, if compact { f32::INFINITY } else { 600. });
    let size = (bounds.size() / transform.scaling).min(max_size);
    let margin = if compact {
        egui::Margin::same(9)
    } else {
        // Reclaim the extra inset as content space when the viewport limits the height.
        let tighter_padding = (max_size.y - size.y).clamp(0., INSPECTOR_DESKTOP_INSET_Y) as i8;
        egui::Margin::symmetric(desktop_margin, desktop_margin - tighter_padding)
    };
    let area = egui::Area::new(id)
        .anchor(Align2::CENTER_CENTER, [0., 0.])
        .default_size(size);
    scaled_panel(ctx, area, transform, bounds)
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

pub(crate) fn dismiss_overview_on_outside_click(panel: &egui::Response, ui: &mut Interface) {
    let ctx = &panel.ctx;
    let click_pos = ctx.input(|input| {
        input
            .pointer
            .interact_pos()
            .filter(|_| input.pointer.any_click())
    });
    let transform = ctx
        .layer_transform_to_global(panel.layer_id)
        .unwrap_or_default();
    if click_pos.is_some_and(|pos| !(transform * panel.interact_rect).contains(pos)) {
        ui.enemy_overview_open = false;
        ui.night_report_open = false;
        ctx.request_repaint();
    }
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
        inspector_bounds(vp, battle.phase),
        day_panel_transform(vp, battle.phase, ui.touch_input),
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
                        &["Wall & Defenses", "Traps & Barriers"],
                        day::ENGINEERING_ACCENT,
                        &[
                            (
                                Glyph::Trap,
                                format!("{}/{}", battle.trap_capacity_used(), battle.trap_limit()),
                                "Trap slots used",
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
                        day::shelter(view, battle, ui, body_height);
                    });
                    scrollbar_cursor(view, output);
                }
            }
        },
    );
}

const TAB_WIDTH: f32 = 128.;
pub(crate) const TAB_GAP: f32 = 6.;
const TAB_SCROLL_GUTTER: i8 = 12;
const BALANCE_GAP: f32 = 24.;
const BALANCE_SIZE: f32 = 14.;
pub(crate) const CURRENCY_ICON_WIDTH: f32 = 17.;

pub(super) fn inspector_header_row(view: &mut egui::Ui) -> Rect {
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

pub(crate) fn inspector_tab_strip(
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

pub(crate) fn inspector_balances(
    view: &egui::Ui,
    id: Id,
    row: Rect,
    tint: Color32,
    size: f32,
    balances: &[(Glyph, String, &str)],
) {
    let painter = view.painter();
    let gap = if row.width() < 150. { 6. } else { BALANCE_GAP };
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
        right.x = left - gap;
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

pub(super) fn battle_tooltip(response: egui::Response, text: impl Into<String>) -> egui::Response {
    let text = RichText::new(text).size(15.);
    if response.enabled() {
        response.on_hover_text(text)
    } else {
        response.on_disabled_hover_text(text)
    }
}

pub(super) fn battle_controls(
    ctx: &egui::Context,
    battle: &mut Battle,
    ui: &mut Interface,
    toast_bottom: Option<f32>,
) {
    if battle.phase != Phase::Night {
        return;
    }

    let show_fence =
        battle.fence.built && battle.fence.electric && ui.selected.is_none() && !ui.editing_traps();
    let defenses = (battle.local_side == crate::hive::Side::Outpost)
        .then(|| defenses::Installed::new(battle, show_fence));
    let toggle_pressed = ctx.input(|input| {
        input.events.iter().any(|event| {
            matches!(
                event,
                egui::Event::Key {
                    key: BATTLE_CONTROLS_KEY,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                    ..
                }
            )
        })
    });

    if mobile::compact(ctx.content_rect()) || ui.touch_input {
        compact_battle_controls(ctx, battle, ui, defenses.as_ref(), toggle_pressed);
    } else {
        battle_panel::draw(
            ctx,
            battle,
            ui,
            defenses.as_ref(),
            toast_bottom,
            toggle_pressed,
        );
    }
}

fn compact_battle_controls(
    ctx: &egui::Context,
    battle: &mut Battle,
    ui: &mut Interface,
    defenses: Option<&defenses::Installed>,
    toggle_pressed: bool,
) {
    let inset = mobile::INSET;
    egui::Area::new(Id::new("battle-toggle"))
        .anchor(Align2::LEFT_BOTTOM, [inset, -inset])
        .fade_in(false)
        .show(ctx, |view| {
            let button = round_button(
                view,
                "Battle controls",
                ui.battle_controls_open,
                mobile::TAP_HEIGHT,
            );
            let button = battle_tooltip(
                button,
                format!("Battle controls ({})", BATTLE_CONTROLS_KEY.name()),
            );
            glyph(
                view.painter(),
                button.rect.center(),
                if defenses.is_some() {
                    Glyph::FiringRate
                } else {
                    Glyph::Ant
                },
                ACCENT,
                1.,
            );
            if button.clicked() || toggle_pressed {
                ui.battle_controls_open = !ui.battle_controls_open;
                set_ui_click(ctx, ui.battle_controls_open);
                ui.clear_map_inspection();
            }
        });
    if !ui.battle_controls_open {
        return;
    }
    let vp = ctx.content_rect();
    // Keep the orders within the space between the resource bar and bottom controls.
    let clearance = if defenses.is_none() {
        status::compact_top(vp) + mobile::TAP_HEIGHT + mobile::TOOLBAR_BOTTOM + inset + 26.
    } else {
        128.
    };
    let panel_height = (vp.height() - clearance).max(60.);
    let fixed_height = if battle.lan { 110. } else { 186. };
    let expanded =
        defenses.is_some_and(|d| d.expanded_height(ui.touch_input) <= panel_height - fixed_height);
    let area = egui::Area::new(Id::new("compact-battle-controls"));
    let area = if expanded || defenses.is_none_or(defenses::Installed::is_empty) {
        area.anchor(
            Align2::LEFT_BOTTOM,
            [inset, -mobile::TOOLBAR_BOTTOM - inset],
        )
    } else {
        area.fixed_pos(egui::pos2(
            vp.left() + inset,
            vp.bottom() - mobile::TOOLBAR_BOTTOM - inset - panel_height - 20.,
        ))
    };
    area.default_height(panel_height + 20.)
        .order(egui::Order::Foreground)
        .fade_in(false)
        .show(ctx, |view| {
            window_frame().inner_margin(9).show(view, |view| {
                view.set_width(220.);
                view.set_max_height(panel_height);
                egui::ScrollArea::vertical()
                    .max_height(panel_height)
                    .show(view, |view| {
                        if defenses.is_none() {
                            defenses::section_heading(view, HIVE_WAVES_HEADING);
                            crate::ui::hive::night_commands(view, battle);
                        }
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
                        if let Some(defenses) = defenses {
                            if !defenses.is_empty() {
                                defenses.draw(view, battle, expanded, ui.touch_input, None);
                                view.separator();
                            }
                            resupply(view, battle, ui);
                        }
                    });
            });
        });
}

#[cfg(test)]
#[test]
fn desktop_hud_keeps_its_anchors_and_scales_when_the_viewport_changes() {
    let ctx = egui::Context::default();
    let mut battle = Battle::new(false);
    let mut ui = Interface::default();
    battle.start_night();

    let mut baseline = None;
    for (size, scale) in [
        ([1360., 850.], 1.),
        ([1700., 850.], 1.25_f32.sqrt()),
        ([2040., 1275.], 1.5),
        ([3440., 1370.], 1.7),
        ([3840., 2160.], 1.7),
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
        assert!((weapons.top() - vp.top() - vp.height() * 0.2).abs() <= 1.);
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
        combat::{FORT, SearchlightPower, TrapKind, TrapTrigger, WallEquipment},
        outposts::research::Research,
    };
    use egui::{Event, Modifiers, PointerButton, RawInput, epaint::ClippedShape};

    // Leave enough height below the top anchor for every control to be expanded.
    let viewport = Rect::from_min_size(Pos2::ZERO, egui::vec2(1360., 2100.));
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
    battle.mark_researched(Research::SearchlightDesign);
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
        let label = |name| label_at(shapes, name).unwrap_or_else(|| panic!("Missing {name}"));
        let mines = label("Mines");
        let fire = label("Fire traps");
        let shock = label("Shock traps");
        let fence = label("Electric fence");
        let searchlights = label("Searchlights");
        let weapons_heading = label("Weapons");
        let traps_heading = label("Traps");
        let utility_heading = label("Utility");
        for gun in [
            Gun::MachineGun,
            Gun::Cannon,
            Gun::HeavyMachineGun,
            Gun::Turret,
        ] {
            let gun = label_at(shapes, gun.spec().name).unwrap();
            assert!(weapons_heading.y < gun.y && gun.y < traps_heading.y);
        }
        assert!(
            traps_heading.y < mines.y
                && mines.y < fire.y
                && fire.y < shock.y
                && shock.y < utility_heading.y
                && utility_heading.y < fence.y
                && fence.y < searchlights.y
        );
    };
    assert_defense_order(&night);
    for control_label in [
        "Firing speed",
        "Range and accuracy",
        "Target priority",
        "Density",
        "Searchlight intensity",
        "Minimum trigger size",
        "Never",
        "Small",
        "Medium",
        "Large",
    ] {
        assert!(label_at(&night, control_label).is_some(), "{control_label}");
    }
    assert!(!night.iter().any(|clipped| {
        matches!(&clipped.shape, egui::Shape::Text(text) if text.galley.text().contains("fuel /"))
    }));
    let machine_gun = label_at(&night, "Machine gun").unwrap();
    let tuning = label_at(&night, "Firing speed").unwrap();
    let rate = label_at(&night, "2 shots/sec").unwrap();
    let priority = label_at(&night, "Target priority").unwrap();
    assert!(machine_gun.y < tuning.y && tuning.y < rate.y && rate.y < priority.y);
    let machine_track = track_near(&night, rate);
    let one_shot = machine_track.left_center() + egui::vec2(2., 0.);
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
        let scale = hud_transform(viewport).scaling;
        let is_weapon = Gun::ALL.into_iter().any(|gun| gun.spec().name == name);
        let offset = if is_weapon { 85. } else { 45. } * scale;
        let mut buttons: Vec<_> = night
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(rect)
                    if (rect.rect.height() / scale - DETAIL_OPTION_HEIGHT).abs() <= 1.
                        && title.y < rect.rect.top()
                        && rect.rect.top() - title.y <= offset
                        && rect.rect.width() < 55. * scale
                        && rect.rect.left() > viewport.center().x =>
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
    let cannon_spec = battle.gun_spec(Gun::Cannon);
    assert_eq!(
        battle.mounts[0].shot_interval(Gun::Cannon, &cannon_spec),
        None
    );
    for (&target, &pos) in Gun::Cannon.target_options().iter().zip(&cannon[1..]) {
        click(&mut battle, &mut ui, pos);
        assert_eq!(battle.mounts[0].target, target);
        assert_eq!(battle.mounts[0].cannon_range, CannonRange::Standard);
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
    let turret_spec = battle.gun_spec(Gun::Turret);
    assert!(turrets.iter().all(|&slot| {
        battle.mounts[slot]
            .shot_interval(Gun::Turret, &turret_spec)
            .is_none()
    }));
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
            "Density\nPrioritize the largest groups of enemies.",
        ),
        (
            heavy_machine_gun[1],
            "Airborne\nEngage flying enemies only.\n7 shots/sec · 5 ammo/shot",
        ),
        (
            heavy_machine_gun[2],
            "Ground\nEngage ground enemies only, at reduced damage and range.\n5 shots/sec · 4 ammo/shot",
        ),
        (
            heavy_machine_gun[3],
            "All\nEngage both flying and ground enemies at the lowest fire rate.\n4 shots/sec · 3 ammo/shot",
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
        assert!(
            hovered.shapes.iter().any(|clipped| matches!(
                &clipped.shape,
                egui::Shape::Text(text) if text.galley.text() == tooltip
                    && text.galley.job.sections[0].format.font_id.size == 15.
                    && clipped.clip_rect.contains_rect(text.visual_bounding_rect())
            )),
            "{tooltip}"
        );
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
    assert!(!hover.iter().any(|clipped| matches!(
        &clipped.shape,
        egui::Shape::Text(text) if text.galley.text().contains("1 fuel every")
    )));
    let popover_label = |label| {
        hover
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text)
                    if text.galley.text() == label
                        && panel.contains_rect(text.visual_bounding_rect()) =>
                {
                    Some(text.visual_bounding_rect().center())
                }
                _ => None,
            })
            .unwrap()
    };
    let description = popover_label(searchlight::DESCRIPTION);
    let title = popover_label(searchlight::INTENSITY_TITLE);
    let power = popover_label("Standard");
    assert!(
        description.y < title.y && title.y < power.y,
        "searchlight popover layout: {description:?}, {title:?}, {power:?} in {panel:?}"
    );
    let track = track_near(&hover, power);
    ui.hovered = None;
    let standard_tooltip = format!(
        "Searchlight intensity\nStandard\nUses 1.25 fuel per second.\n{}",
        searchlight::INTENSITY_HINT,
    );
    for (pos, tooltip) in [
        (title, searchlight::INTENSITY_HINT),
        (power, standard_tooltip.as_str()),
        (track.center(), standard_tooltip.as_str()),
    ] {
        frame(&mut battle, &mut ui, vec![Event::PointerMoved(pos)]);
        frame(&mut battle, &mut ui, vec![]);
        let hovered = frame(&mut battle, &mut ui, vec![]);
        assert!(
            label_at(&hovered.shapes, tooltip).is_some(),
            "{pos:?}: {tooltip}"
        );
    }

    let low = track.left_center().lerp(track.right_center(), 1. / 3.);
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
    assert!((track.left() - machine_track.left()).abs() <= 1.);
    assert!((track.right() - machine_track.right()).abs() <= 1.);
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
}

pub(super) fn battle_button(
    view: &mut egui::Ui,
    width: f32,
    enabled: bool,
    selected: Option<bool>,
    label: &str,
) -> egui::Response {
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let response = view.allocate_response(egui::vec2(width, BATTLE_BUTTON_HEIGHT), sense);
    response.widget_info(|| {
        let mut info = egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label);
        info.selected = selected;
        info
    });
    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

fn paint_battle_button_surface(
    view: &egui::Ui,
    response: &egui::Response,
    enabled: bool,
    selected: bool,
    flash: f32,
) -> f32 {
    let press = if response.is_pointer_button_down_on() {
        1.
    } else {
        flash
    };
    let rect = response.rect;
    let painter = view.painter();
    if selected {
        painter.rect(
            rect,
            5,
            Color32::from_rgb(74, 59, 35),
            Stroke::new(1.5, ACCENT),
            StrokeKind::Inside,
        );
    } else {
        row_surface(
            painter,
            rect,
            enabled,
            response.hovered() || response.has_focus(),
        );
    }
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
    press
}

pub(super) fn battle_command_button(
    view: &mut egui::Ui,
    width: f32,
    label: &str,
    icon: Option<Glyph>,
    enabled: bool,
    selected: Option<bool>,
) -> egui::Response {
    let response = battle_button(view, width, enabled, selected, label);
    let selected = selected.unwrap_or(false);
    let press = paint_battle_button_surface(view, &response, enabled, selected, 0.);
    let painter = view.painter();
    let (position, alignment) = if let Some(icon) = icon {
        let left = response.rect.left_center();
        let tint = if enabled || selected { ACCENT } else { MUTED };
        glyph(painter, left + egui::vec2(16., 0.), icon, tint, 0.95);
        (left + egui::vec2(30., 0.), Align2::LEFT_CENTER)
    } else {
        (response.rect.center(), Align2::CENTER_CENTER)
    };
    let color = if selected {
        ACCENT
    } else if enabled {
        INK
    } else {
        MUTED
    };
    painter.text(
        position,
        alignment,
        label,
        FontId::proportional(BATTLE_BUTTON_TEXT_SIZE),
        color.lerp_to_gamma(INK, press),
    );
    response
}

pub(super) enum BattlePurchaseLabel<'a> {
    Amount(Glyph, u32),
    Name(&'a str),
}

pub(super) fn paint_battle_purchase(
    view: &egui::Ui,
    response: &egui::Response,
    enabled: bool,
    flash: f32,
    label: BattlePurchaseLabel<'_>,
    costs: &[(Glyph, u32)],
) {
    let press = paint_battle_button_surface(view, response, enabled, false, flash);
    let painter = view.painter();
    let left = response.rect.left_center();
    let icon_tint = if enabled { ACCENT } else { MUTED }.lerp_to_gamma(PRESS_EDGE, press);
    let text_tint = if enabled { INK } else { MUTED }.lerp_to_gamma(INK, press);
    let (offset, text, font) = match label {
        BattlePurchaseLabel::Amount(icon, amount) => {
            glyph(painter, left + egui::vec2(16., 0.), icon, icon_tint, 0.95);
            (
                30.,
                format!("+{amount}"),
                FontId::monospace(BATTLE_BUTTON_TEXT_SIZE),
            )
        }
        BattlePurchaseLabel::Name(name) => (
            9.,
            name.to_owned(),
            FontId::proportional(BATTLE_BUTTON_TEXT_SIZE),
        ),
    };
    painter.text(
        left + egui::vec2(offset, 0.),
        Align2::LEFT_CENTER,
        text,
        font,
        text_tint,
    );
    let mut right = response.rect.right_center() - egui::vec2(9., 0.);
    for &(icon, cost) in costs.iter().rev() {
        currency_amount(painter, right, icon, cost, icon_tint, 13.);
        right.x -= 40.;
    }
}

fn resupply(view: &mut egui::Ui, battle: &mut Battle, ui: &mut Interface) {
    const FLASH_SECONDS: f64 = 0.24;

    view.spacing_mut().item_spacing.y = BATTLE_BUTTON_SPACING;
    let time = view.input(|input| input.time);
    let amount = Resupply::AMOUNT;
    for (supply, icon, resource) in [
        (Resupply::Ammo, Glyph::Ammo, "ammo"),
        (Resupply::Fuel, Glyph::Fuel, "fuel"),
    ] {
        let cost = supply.cost();
        let enabled = battle.can_resupply(supply);
        let label = format!("Buy {amount} {resource} for {cost} scrap");
        let response = battle_button(view, view.available_width(), enabled, None, &label);
        let response = battle_tooltip(response, label);
        let purchased_at = &mut ui.resupply_times[supply as usize];
        if response.clicked() && battle.issue_fort(FortOrder::Resupply(supply)) {
            *purchased_at = Some(time);
        }
        let flash = purchased_at
            .map(|start| (1. - (time - start) / FLASH_SECONDS).clamp(0., 1.) as f32)
            .unwrap_or(0.);
        paint_battle_purchase(
            view,
            &response,
            enabled,
            flash,
            BattlePurchaseLabel::Amount(icon, amount),
            &[(Glyph::Scrap, cost)],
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
            "Best against tightly packed, unarmored enemies. Higher power increases range and damage. Radius measures how far damage spreads around the impact point."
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
        "2–6 ammo/shot",
        "2–5 ammo/shot",
        "4–8 ammo/shot",
        "5–14 ammo/shot",
        "24 damage",
        "10% armor pen.",
        "No AoE",
        "17 m range",
        "33 m range",
        "4.1 m radius",
        "2–8 fuel/burst",
        "60–120 damage",
        "9–26 m range",
        "6.2 m radius",
        "200 damage",
        "110",
    ] {
        assert!(!text_rects(&shapes, label).is_empty(), "{label}");
    }
    for (label, count) in [
        ("Level 1", 8),
        ("Base stats per level", 8),
        ("Ammo/shot", 0),
        ("Damage", 7),
        ("Armor pen.", 1),
        ("Shots/sec", 1),
        ("Shots/min", 1),
        ("Salvos/sec", 1),
        ("Range", 6),
        ("Radius (m)", 1),
        ("Max salvo", 2),
    ] {
        assert_eq!(text_rects(&shapes, label).len(), count, "{label}");
    }
    let missile_title = text_rects(&shapes, "Missile launcher")[0];
    let missile_salvo_row = text_rects(&shapes, "Max salvo")
        .into_iter()
        .find(|rect| rect.top() > missile_title.bottom() && rect.left() > viewport.center().x)
        .unwrap();
    for value in ["3", "4", "6", "8", "10"] {
        assert!(
            text_rects(&shapes, value).into_iter().any(|rect| {
                rect.left() > missile_salvo_row.right()
                    && missile_salvo_row.y_range().contains(rect.center().y)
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
    let turret_rate_row = text_rects(&shapes, "Shots/min")
        .into_iter()
        .find(|rect| rect.top() > turret_title.bottom() && rect.right() < viewport.center().x)
        .unwrap();
    for value in ["43", "45", "47", "49", "51"] {
        assert!(text_rects(&shapes, value).into_iter().any(|rect| {
            rect.right() < viewport.center().x
                && turret_rate_row.y_range().contains(rect.center().y)
        }));
    }
    let second_row = text_rects(&shapes, "Anti-air gun")[0].top();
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
    for value in ["24", "28", "32", "36", "40"] {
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
    for (level, cost) in [(2, "30"), (3, "60"), (4, "90"), (5, "120")] {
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
            "2–6 ammo/shot".to_owned(),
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
    assert!(!visible(&shapes, "Ammo/shot"));
    assert!(visible(&shapes, "5–14 ammo/shot"));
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
    let specs: [_; MAX_GUN_LEVEL as usize] =
        std::array::from_fn(|index| gun.spec_at_level(index as u8 + 1));
    let row = |view: &mut egui::Ui, icon, label, value: &dyn Fn(&GunSpec) -> String| {
        let values = specs.each_ref().map(value);
        if values.iter().all(|value| *value == values[0]) {
            return;
        }
        view.horizontal(|view| {
            heading(view, icon, label);
            for (level, value) in (1..=MAX_GUN_LEVEL).zip(values) {
                cell(view, value, level, false);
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
        row(view, Glyph::Damage, "Damage", &|spec| {
            format!("{:.0}", spec.damage)
        });
        row(view, Glyph::Crosshair, "Range", &|spec| {
            format!("{:.0}", world_to_meters(spec.range))
        });
        match gun {
            Gun::Artillery => row(view, Glyph::ArmorPenetration, "Armor pen.", &|spec| {
                format!("{:.0}%", spec.penetration * 100.)
            }),
            Gun::HeavyMachineGun => row(view, Glyph::Clock, "Shots/sec", &|spec| {
                AntiAirMode::Airborne.speed_range(spec).1.to_string()
            }),
            Gun::Turret => row(view, Glyph::Clock, "Shots/min", &|spec| {
                format!("{:.0}", 60. / spec.interval)
            }),
            Gun::Missile => row(view, Glyph::Clock, "Salvos/sec", &|spec| {
                format!("{:.2}", spec.interval.recip())
            }),
            Gun::Flamethrower => row(view, Glyph::Group, "Radius (m)", &|spec| {
                format!("{:.1}", world_to_meters(spec.splash))
            }),
            _ => {}
        }
        if gun.fires_salvos() {
            row(view, Glyph::Ammo, "Max salvo", &|spec| {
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

fn within_build_popover(pointer: Pos2, anchor: Pos2, panel: Rect, scale: f32) -> bool {
    let edge = panel.clamp(anchor);
    let mut bridge = Rect::from_two_pos(anchor, edge);
    if edge.x != anchor.x {
        // Leave room to angle down to the lower rows before entering a side panel.
        bridge.max.y = bridge
            .bottom()
            .max((anchor.y + 64. * scale).min(panel.bottom()));
    } else {
        bridge.min.x = (anchor.x - 17. * scale).max(panel.left());
        bridge.max.x = (anchor.x + 17. * scale).min(panel.right());
    }
    panel.contains(pointer) || bridge.contains(pointer)
}

fn within_popover_path(pointer: Pos2, anchor: Rect, panel: Rect) -> bool {
    if panel.contains(pointer) {
        return true;
    }
    let center = anchor.center();
    let edge = panel.clamp(center);
    let (progress, cross, from, to) = if edge.x != center.x {
        let start = if edge.x > center.x {
            anchor.left()
        } else {
            anchor.right()
        };
        (
            (pointer.x - start) / (edge.x - start),
            pointer.y,
            anchor.y_range(),
            panel.y_range(),
        )
    } else {
        let start = if edge.y > center.y {
            anchor.top()
        } else {
            anchor.bottom()
        };
        (
            (pointer.y - start) / (edge.y - start),
            pointer.x,
            anchor.x_range(),
            panel.x_range(),
        )
    };
    if !(0. ..=1.).contains(&progress) {
        return false;
    }
    // Widen the path toward the panel so each row is reachable from the map object.
    let min = egui::lerp(from.min..=from.min.min(to.min), progress);
    let max = egui::lerp(from.max..=from.max.max(to.max), progress);
    (min..=max).contains(&cross)
}

fn map_build_popover(
    area: egui::Area,
    vp: Rect,
    anchor: Pos2,
    half_size: egui::Vec2,
    width: f32,
) -> (egui::Area, Option<f32>) {
    let bounds = vp.shrink(5.);
    let left = anchor.x - half_size.x - MAP_POPOVER_GAP;
    let right = anchor.x + half_size.x + MAP_POPOVER_GAP;
    let y = (anchor.y - 30.).max(vp.top() + 8.);
    if right + width <= bounds.right() {
        return (area.fixed_pos(Pos2::new(right, y)), None);
    }
    if left - width >= bounds.left() {
        return (
            area.pivot(Align2::RIGHT_TOP).fixed_pos(Pos2::new(left, y)),
            None,
        );
    }

    let top = anchor.y - half_size.y - MAP_POPOVER_GAP;
    let bottom = anchor.y + half_size.y + MAP_POPOVER_GAP;
    let above = top - bounds.top();
    let below = bounds.bottom() - bottom;
    let x = anchor
        .x
        .clamp(bounds.left() + width * 0.5, bounds.right() - width * 0.5);
    let (pivot, y, stacked_bounds) = if below >= above {
        (
            Align2::CENTER_TOP,
            bottom,
            Rect::from_min_max(Pos2::new(bounds.left(), bottom), bounds.max),
        )
    } else {
        (
            Align2::CENTER_BOTTOM,
            top,
            Rect::from_min_max(bounds.min, Pos2::new(bounds.right(), top)),
        )
    };
    (
        area.default_size([width, stacked_bounds.height()])
            // Clip to the chosen side while egui measures the panel at its new height.
            .constrain_to(stacked_bounds)
            .constrain(false)
            .pivot(pivot)
            .fixed_pos(Pos2::new(x, y)),
        Some((stacked_bounds.height() - 20.).max(1.)),
    )
}

fn mount_screen_bounds(mount: Mount, vp: Rect, ui: &Interface) -> Rect {
    let offset = (mount.pos - ui.map_center) / ui.map_scale;
    let center = vp.center() + egui::vec2(offset.x, -offset.y);
    let (size, angle) = mount_platform(mount);
    let size = sprite_bounds(Vec2::ZERO, size, angle).size() / ui.map_scale;
    Rect::from_center_size(center, egui::vec2(size.x, size.y))
}

#[derive(Clone, Copy)]
pub(crate) struct MountPopover {
    slot: usize,
    panel: Rect,
    grace_until: Option<f64>,
}

fn retained_mount_popover(
    ctx: &egui::Context,
    vp: Rect,
    battle: &Battle,
    ui: &Interface,
) -> Option<MountPopover> {
    let mut popover = ui.mount_popover?;
    let MountPopover { slot, panel, .. } = popover;
    let mount = *battle.mounts.get(slot)?;
    let pointer = ctx.pointer_hover_pos()?;
    let anchor = mount_screen_bounds(mount, vp, ui);
    if !vp.contains(anchor.center()) || !mount.visible_in(battle) || !battle.mount_supported(&mount)
    {
        return None;
    }
    let scale = day_panel_transform(vp, battle.phase, ui.touch_input).scaling;
    let picking_weapon = mount.gun.is_none();
    let within_build_bridge = within_build_popover(pointer, anchor.center(), panel, scale);
    if ui.hovered == Some(FortTarget::Mount(slot)) || (picking_weapon && within_build_bridge) {
        popover.grace_until = None;
        return Some(popover);
    }
    if ui.hovered.is_some() || ui.hovered_enemy.is_some() {
        return None;
    }

    let time = ctx.input(|input| input.time);
    let deadline = *popover
        .grace_until
        .get_or_insert(time + WEAPON_POPOVER_GRACE_SECS);
    if panel.contains(pointer) {
        return Some(popover);
    }
    // The picker can extend above its platform when it is pushed up from the viewport edge.
    let allow_diagonal_path = !picking_weapon || pointer.y < anchor.center().y;
    if time < deadline
        && !ctx.is_pointer_over_egui()
        && (within_build_bridge
            || (allow_diagonal_path && within_popover_path(pointer, anchor, panel)))
    {
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(deadline - time));
        return Some(popover);
    }
    None
}

fn fort_popovers(ctx: &egui::Context, vp: Rect, battle: &mut Battle, ui: &mut Interface) {
    let retained = if ui.touch_input {
        None
    } else {
        retained_mount_popover(ctx, vp, battle, ui)
    };
    let keep_weapon_open =
        retained.is_some_and(|popover| battle.mounts[popover.slot].gun.is_some());
    if keep_weapon_open {
        ui.engineering_popover = None;
        ui.repair_popover = None;
        ui.antenna_popover = None;
    } else {
        engineering::draw(ctx, vp, battle, ui);
        if ui.engineering_popover.is_some() {
            ui.repair_popover = None;
            ui.antenna_popover = None;
        } else {
            repair::draw(ctx, vp, battle, ui);
            if ui.repair_popover.is_none() {
                antenna::draw(ctx, vp, battle, ui);
            } else {
                ui.antenna_popover = None;
            }
        }
        if ui.engineering_popover.is_some()
            || ui.repair_popover.is_some()
            || ui.antenna_popover.is_some()
        {
            ui.mount_popover = None;
            return;
        }
    }
    mount_popover(ctx, vp, battle, ui, retained);
}

pub(super) fn inspect_weapons(
    ctx: &egui::Context,
    vp: Rect,
    battle: &mut Battle,
    ui: &mut Interface,
) {
    let retained = (!ui.touch_input)
        .then(|| retained_mount_popover(ctx, vp, battle, ui))
        .flatten();
    mount_popover(ctx, vp, battle, ui, retained);
}

fn mount_popover(
    ctx: &egui::Context,
    vp: Rect,
    battle: &mut Battle,
    ui: &mut Interface,
    retained: Option<MountPopover>,
) {
    if ui.touch_input {
        touch_mount_panel(ctx, vp, battle, ui);
        return;
    }
    if ctx.pointer_hover_pos().is_none() {
        ui.mount_popover = None;
        return;
    }
    let slot = retained.map(|popover| popover.slot).or(match ui.hovered {
        Some(FortTarget::Mount(slot)) => Some(slot),
        _ => None,
    });
    let Some(slot) = slot else {
        ui.mount_popover = None;
        return;
    };
    let mount = battle.mounts[slot];
    if !mount.visible_in(battle) || !battle.mount_supported(&mount) {
        ui.mount_popover = None;
        return;
    }
    let anchor = mount_screen_bounds(mount, vp, ui);
    if !vp.contains(anchor.center()) {
        ui.mount_popover = None;
        return;
    }
    let transform = day_panel_transform(vp, battle.phase, ui.touch_input);
    let to_local = transform.inverse();
    let local_vp = to_local * vp;
    let anchor = to_local * anchor;
    let width = match mount.gun {
        Some(_) => DETAIL_POPOVER_WIDTH,
        None => 242.,
    }
    .min(local_vp.width() - 2. * mobile::INSET);
    let area = egui::Area::new(Id::new(("mount-popover", slot)))
        .order(egui::Order::Foreground)
        .default_size([width, 210.]);
    let area = scaled_panel(ctx, area, transform, vp.shrink(5. * transform.scaling));
    let (area, stacked_height) =
        map_build_popover(area, local_vp, anchor.center(), anchor.size() * 0.5, width);
    let result = area.show(ctx, |view| {
        window_frame()
            .inner_margin(egui::Margin::same(9))
            .show(view, |view| {
                view.set_width(width - 20.);
                view.set_max_width(width - 20.);
                let picker = battle.phase == Phase::Day && mount.gun.is_none();
                if let Some(height) =
                    stacked_height.or_else(|| picker.then(|| (local_vp.height() - 28.).max(95.)))
                {
                    view.set_max_height(height);
                    let scroll = egui::ScrollArea::vertical()
                        .show(view, |view| mount_contents(view, battle, ui, slot, mount));
                    scrollbar_cursor(view, scroll);
                } else {
                    mount_contents(view, battle, ui, slot, mount);
                }
            });
    });
    ui.mount_popover = Some(MountPopover {
        slot,
        panel: transform * result.response.rect,
        grace_until: retained.and_then(|popover| popover.grace_until),
    });
}

fn touch_mount_panel(ctx: &egui::Context, vp: Rect, battle: &mut Battle, ui: &mut Interface) {
    let Some(slot) = ui.tapped_mount else { return };
    let mount = battle.mounts[slot];
    if !mount.visible_in(battle) || !battle.mount_supported(&mount) {
        ui.tapped_mount = None;
        return;
    }
    let bottom = match battle.phase {
        Phase::Night => mobile::TOOLBAR_BOTTOM + mobile::INSET,
        Phase::Lost => 88.,
        Phase::Day if mobile::compact(vp) => COMPACT_NIGHT_BUTTON_HEIGHT + 2. * mobile::INSET,
        Phase::Day => PAD + NIGHT_BUTTON_HEIGHT + mobile::INSET,
    };
    egui::Area::new(Id::new(("touch-mount", slot)))
        .anchor(Align2::CENTER_BOTTOM, [0., -bottom])
        .constrain_to(vp.shrink(mobile::INSET))
        .order(egui::Order::Foreground)
        .fade_in(false)
        .show(ctx, |view| {
            window_frame().inner_margin(9).show(view, |view| {
                view.set_width((vp.width() - 2. * mobile::INSET).min(TOUCH_POPOVER_WIDTH) - 20.);
                let max_height = (vp.height() - bottom - 98.).max(95.);
                view.set_max_height(max_height);
                let scroll = egui::ScrollArea::vertical()
                    .max_height(max_height)
                    .show(view, |view| mount_contents(view, battle, ui, slot, mount));
                scrollbar_cursor(view, scroll);
            });
        });
}

fn mount_contents(
    view: &mut egui::Ui,
    battle: &mut Battle,
    ui: &Interface,
    slot: usize,
    mount: Mount,
) {
    match (battle.phase, mount.gun) {
        (Phase::Day, None) => weapon_picker(view, battle, ui, slot, mount),
        (_, Some(gun)) => weapon_details(view, battle, ui, slot, gun),
        _ => {}
    }
}

fn weapon_details(view: &mut egui::Ui, battle: &mut Battle, ui: &Interface, slot: usize, gun: Gun) {
    view.style_mut().interaction.selectable_labels = false;
    let spec = battle.gun_spec(gun);
    let editable = battle.local_side == Side::Outpost && battle.phase != Phase::Lost;
    let header_height = if ui.touch_input && battle.phase == Phase::Day {
        mobile::TAP_HEIGHT
    } else {
        SELL_BUTTON_HEIGHT
    };
    view.allocate_ui_with_layout(
        egui::vec2(view.available_width(), header_height),
        egui::Layout::left_to_right(egui::Align::Center),
        |view| {
            view.set_min_height(header_height);
            view.label(RichText::new(spec.name).size(16.).strong());
            if editable && battle.phase == Phase::Day {
                view.with_layout(egui::Layout::right_to_left(egui::Align::Center), |view| {
                    if sell_button(view, gun.sell_value(), ui.touch_input) {
                        battle.issue_fort(FortOrder::SellGun(slot));
                    }
                });
            }
        },
    );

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
    view.add(egui::Separator::default().spacing(DETAIL_SEPARATOR_SPACING));

    if ui.touch_input {
        view.spacing_mut().interact_size.y = mobile::TAP_HEIGHT;
    }
    let mount = battle.mounts[slot];
    let settings = firing_controls(view, mount, gun, &spec, editable);
    if editable {
        for setting in settings.into_iter().flatten() {
            battle.issue_fort(FortOrder::Firing(gun, setting));
        }
    }
    view.add(egui::Separator::default().spacing(DETAIL_SEPARATOR_SPACING));
    weapon_stats(view, battle, gun, &spec, Some(battle.mounts[slot]));
}

fn sell_button(view: &mut egui::Ui, refund: u32, touch: bool) -> bool {
    let height = if touch {
        mobile::TAP_HEIGHT
    } else {
        SELL_BUTTON_HEIGHT
    };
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
    let clicked = response.clicked();
    if clicked {
        set_ui_click(view.ctx(), false);
    }
    clicked
}

fn shot_supply_label(gun: Gun) -> String {
    let (min, max) = gun.shot_supply_range();
    if max > min {
        format!("{min}–{max}")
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
    let flame = gun == Gun::Flamethrower;
    let kind = gun.damage_kind();
    let damage_bonus = battle.weapon_damage_bonus(kind);
    let damage = mount.map_or(spec.damage, |mount| mount.weapon_damage(spec)) * damage_bonus;
    let splash = world_to_meters(spec.splash * battle.weapon_splash_bonus(kind));
    let watchtower_bonus = battle.weapon_range_bonus();
    let range_bonus = gun.watchtower_range_bonus(watchtower_bonus);
    let range = mount.map_or(spec.range + range_bonus, |mount| {
        mount.weapon_range(spec, watchtower_bonus)
    });
    let range = world_to_meters(range);
    let (damage, range) = if mount.is_none() && flame {
        let mut preview = Mount::new(Vec2::ZERO, Vec2::Y, Some(gun));
        preview.set_flame_power(MAX_FLAME_POWER);
        let max_damage = preview.weapon_damage(spec) * damage_bonus;
        let max_range = world_to_meters(preview.weapon_range(spec, watchtower_bonus));
        (
            format!("{damage:.0}–{max_damage:.0} damage"),
            format!("{range:.0}–{max_range:.0} m range"),
        )
    } else {
        (format!("{damage:.0} damage"), format!("{range:.0} m range"))
    };
    let (supply_icon, supply_label, supply_tooltip) = if flame {
        (Glyph::Fuel, "fuel/burst", "Fuel per flame burst")
    } else if mount.is_none() && gun.fires_salvos() {
        (
            Glyph::Ammo,
            "ammo/shot",
            "Ammo per shot across all salvo sizes. Upgrades unlock larger salvos.",
        )
    } else {
        (Glyph::Ammo, "ammo/shot", "Ammo per shot")
    };
    let radius_tooltip = if flame {
        "How far damage spreads around the flame’s impact point"
    } else {
        "Blast radius"
    };
    let mut range_tooltip = if flame {
        "How far the flamethrower can target. Higher power increases this distance.".to_owned()
    } else {
        "Range".to_owned()
    };
    if range_bonus > 0. {
        range_tooltip.push_str(&format!(
            "\n{:.1} m base range\n+{:.1} m from a watchtower",
            world_to_meters(spec.range),
            world_to_meters(range_bonus)
        ));
    }
    let cost = mount.map_or_else(
        || shot_supply_label(gun),
        |mount| mount.shot_supply(spec).to_string(),
    );
    let supply = format!("{cost} {supply_label}");
    let penetration = format!("{:.0}% armor pen.", spec.penetration * 100.);
    let area = if splash > 0. {
        format!("{splash:.1} m radius")
    } else {
        "No AoE".to_owned()
    };
    detail_stats(
        view,
        &[
            (supply_icon, &supply, supply_tooltip),
            (Glyph::Damage, &damage, "Damage"),
            (Glyph::ArmorPenetration, &penetration, "Armor penetration"),
        ],
        &[
            (Glyph::Group, &area, radius_tooltip),
            (Glyph::Crosshair, &range, &range_tooltip),
        ],
    );
}

fn detail_stats(view: &mut egui::Ui, left: &[(Glyph, &str, &str)], right: &[(Glyph, &str, &str)]) {
    let stat = |view: &mut egui::Ui, icon, label: &str, tooltip: &str| {
        view.scope(|view| {
            view.spacing_mut().item_spacing.x = 2.;
            view.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
            stat_with_icon(view, icon, label).on_hover_text(tooltip);
        });
    };
    let gap = 4.;
    let column_width = (view.available_width() - gap) / 2.;
    view.horizontal_top(|view| {
        view.spacing_mut().item_spacing.x = gap;
        view.vertical(|view| {
            view.set_min_width(column_width);
            for &(icon, label, tooltip) in left {
                stat(view, icon, label, tooltip);
            }
        });
        view.vertical(|view| {
            for &(icon, label, tooltip) in right {
                stat(view, icon, label, tooltip);
            }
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

fn slider_changed(slider: &egui::Response, mixed: bool) -> bool {
    slider.changed() || (mixed && (slider.clicked() || slider.drag_started()))
}

fn control_title(view: &mut egui::Ui, title: &str, hint: &str) -> egui::Response {
    let label = view.label(RichText::new(title).size(12.).strong().color(ACCENT));
    battle_tooltip(label, hint)
}

fn intensity_controls(
    view: &mut egui::Ui,
    mut powers: impl Iterator<Item = crate::combat::DefensePower>,
    title: &str,
    hint: &str,
    mixed_detail: &str,
    fuel_interval: f32,
) -> Option<crate::combat::DefensePower> {
    use crate::combat::DefensePower;

    let first = powers.next()?;
    let mixed = powers.any(|power| power != first);
    let title_id = control_title(view, title, hint).id;
    let choices = DefensePower::ALL;
    let mut index = first as u8;
    let changed = defense_slider_row(
        view,
        &mut index,
        mixed,
        |view, index| {
            view.add(egui::Slider::new(index, 0..=choices.len() as u8 - 1).show_value(false))
                .labelled_by(title_id)
                .on_hover_cursor(egui::CursorIcon::PointingHand)
        },
        true,
        |index, mixed| {
            let power = choices[usize::from(index)];
            let (summary, detail) = if mixed {
                ("Mixed", mixed_detail.to_owned())
            } else if power == DefensePower::Off {
                (power.name(), "Uses no fuel.".to_owned())
            } else {
                let seconds = fuel_interval / power.fuel_multiplier();
                let detail = if seconds <= 1. {
                    let fuel_per_second = power.fuel_multiplier() / fuel_interval;
                    format!("Uses {fuel_per_second} fuel per second.")
                } else {
                    format!("Uses 1 fuel every {seconds} seconds.")
                };
                (power.name(), detail)
            };
            (
                summary.to_owned(),
                format!("{title}\n{summary}\n{detail}\n{hint}"),
            )
        },
    );
    changed.then_some(choices[usize::from(index)])
}

fn firing_controls(
    view: &mut egui::Ui,
    mount: Mount,
    gun: Gun,
    spec: &GunSpec,
    editable: bool,
) -> [Option<FiringSetting>; 2] {
    let title = control_title(view, firing_slider_title(gun), firing_slider_hint(gun));
    let tuning = firing_slider(view, mount, gun, spec, title.id, editable);
    view.add_space(FIRING_CONTROL_GAP);
    let hint = if gun == Gun::HeavyMachineGun {
        "Choose whether to fire at flying enemies, ground enemies, or both."
    } else {
        "Choose which enemies to aim at first, or hold fire."
    };
    control_title(view, "Target priority", hint);
    let focus = view
        .add_enabled_ui(editable, |view| {
            defense_option_row(view, |view| firing_options(view, mount, gun, spec))
        })
        .inner;
    [tuning, focus]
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
            battle_tooltip(slider, &tooltip);
            view.with_layout(egui::Layout::left_to_right(egui::Align::Center), |view| {
                let label = view.add(
                    egui::Label::new(RichText::new(summary).size(12.).color(INK)).selectable(false),
                );
                if readout_tooltip {
                    battle_tooltip(label, tooltip);
                }
            });
            changed
        },
    )
    .inner
}

fn firing_slider_title(gun: Gun) -> &'static str {
    match gun {
        Gun::MachineGun | Gun::HeavyMachineGun | Gun::Turret => "Firing speed",
        Gun::Cannon => "Range and accuracy",
        Gun::Flamethrower => "Flame power",
        Gun::Artillery => "Fire rate",
        Gun::Mortar => "Shells per salvo",
        Gun::Missile => "Missiles per salvo",
    }
}

fn firing_slider_hint(gun: Gun) -> &'static str {
    match gun {
        Gun::HeavyMachineGun => {
            "Mode and slider position set ammo per shot. Upgrades keep that cost as firing speed rises."
        }
        Gun::MachineGun | Gun::Artillery | Gun::Turret => {
            "Higher fire rates cost more ammo per shot."
        }
        Gun::Cannon => "Longer range costs more ammo per shot and reduces accuracy.",
        Gun::Flamethrower => "Higher power increases range, damage, and fuel per burst.",
        Gun::Mortar => {
            "Sets the maximum shells per salvo. Higher settings cost more ammo per shell."
        }
        Gun::Missile => {
            "Sets the maximum missiles per salvo. Higher settings cost more ammo per missile."
        }
    }
}

fn firing_slider(
    view: &mut egui::Ui,
    mount: Mount,
    gun: Gun,
    spec: &GunSpec,
    label: Id,
    editable: bool,
) -> Option<FiringSetting> {
    let title = firing_slider_title(gun);
    let (mut value, range, to_setting): (_, _, fn(f32) -> FiringSetting) =
        match FiringSetting::tuning(mount, gun, spec) {
            FiringSetting::Speed(speed) => {
                let (min, max) = if gun == Gun::HeavyMachineGun {
                    mount.anti_air_mode.speed_range(spec)
                } else {
                    (1., gun.max_firing_speed().unwrap())
                };
                (speed, min..=max, FiringSetting::Speed)
            }
            FiringSetting::FlamePower(power) => {
                (f32::from(power), 1. ..=f32::from(MAX_FLAME_POWER), |v| {
                    FiringSetting::FlamePower(v as u8)
                })
            }
            FiringSetting::SalvoSize(count) => (
                f32::from(count),
                1. ..=f32::from(spec.max_salvo_size),
                |v| FiringSetting::SalvoSize(v as u8),
            ),
            FiringSetting::CannonRange(range) => {
                let index = CannonRange::ALL
                    .iter()
                    .position(|&option| option == range)
                    .unwrap();
                (
                    index as f32 + 1.,
                    1. ..=CannonRange::ALL.len() as f32,
                    |v| FiringSetting::CannonRange(CannonRange::ALL[v as usize - 1]),
                )
            }
            FiringSetting::Cadence(cadence) => {
                let index = Cadence::ALL
                    .iter()
                    .position(|&option| option == cadence)
                    .unwrap();
                (index as f32 + 1., 1. ..=Cadence::ALL.len() as f32, |v| {
                    FiringSetting::Cadence(Cadence::ALL[v as usize - 1])
                })
            }
            _ => unreachable!("Weapon tuning always has a slider setting"),
        };

    let hint = firing_slider_hint(gun);
    let step = if gun == Gun::HeavyMachineGun { 0.5 } else { 1. };
    let changed = defense_slider_row(
        view,
        &mut value,
        false,
        |view, value| {
            view.add_enabled(
                editable,
                egui::Slider::new(value, range)
                    .step_by(step)
                    .clamping(egui::SliderClamping::Edits)
                    .show_value(false),
            )
            .labelled_by(label)
            .on_hover_cursor(egui::CursorIcon::PointingHand)
        },
        false,
        |value, _| {
            let (summary, detail) = firing_readout(mount, gun, spec, to_setting(value));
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
) -> (String, String) {
    // Reapplying a rounded anti-air speed can shift the saved slider position.
    if gun != Gun::HeavyMachineGun || setting != FiringSetting::tuning(mount, gun, spec) {
        setting.apply_tuning(&mut mount, gun, spec);
    }
    let cost = mount.shot_supply(spec);
    let speed_readout = |text, speed: f32| {
        let total = speed * cost as f32;
        let detail = format!("{text} · {cost} ammo/shot · {total:.1} ammo/s while firing");
        (text, detail)
    };
    match setting {
        FiringSetting::Speed(speed) => speed_readout(shots_per_second_label(speed), speed),
        FiringSetting::Cadence(_) => {
            let speed = mount.turret_interval(spec).recip();
            speed_readout(format!("{:.0} shots/min", 60. * speed), speed)
        }
        FiringSetting::FlamePower(_) => {
            let range = format!("{}× range", mount.flame_range_multiplier());
            let total = cost as f32 / spec.interval;
            let detail = format!("{range} · {cost} fuel/burst · up to {total:.1} fuel/s");
            (range, detail)
        }
        FiringSetting::SalvoSize(count) => {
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
        FiringSetting::CannonRange(range) => (
            range.name().to_owned(),
            format!(
                "{} · {:.0}% miss · {cost} ammo/shot",
                range.name(),
                range.miss_chance() * 100.
            ),
        ),
        _ => unreachable!("Only weapon tuning settings have slider readouts"),
    }
}

fn shots_per_second_label(speed: f32) -> String {
    let unit = if speed == 1. { "shot/sec" } else { "shots/sec" };
    format!("{speed} {unit}")
}

#[cfg(test)]
#[test]
fn anti_air_readout_keeps_the_saved_cost_when_a_mode_switch_rounds_the_speed() {
    let gun = Gun::HeavyMachineGun;
    let spec = gun.spec_at_level(MAX_GUN_LEVEL);
    let mut mount = Mount::new(Vec2::ZERO, Vec2::Y, Some(gun));
    FiringSetting::Speed(4.).apply(&mut mount, gun, &spec);
    FiringSetting::AntiAir(AntiAirMode::Ground).apply(&mut mount, gun, &spec);
    let tuning = FiringSetting::tuning(mount, gun, &spec);
    assert_eq!(mount.shot_supply(&spec), 2);
    assert_eq!(
        firing_readout(mount, gun, &spec, tuning).1,
        "3 shots/sec · 2 ammo/shot · 6.0 ammo/s while firing"
    );
}

fn firing_options(
    view: &mut egui::Ui,
    mount: Mount,
    gun: Gun,
    spec: &GunSpec,
) -> Option<FiringSetting> {
    let current = FiringSetting::focus(mount, gun, spec);
    let mut setting = mount_option(
        view,
        Rate::Hold.name(),
        "Stop firing until another option is selected.",
        Glyph::Pause,
        current == FiringSetting::Hold,
        true,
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
                let speed = shots_per_second_label(mount.anti_air_speed(mode, spec));
                let option = FiringSetting::AntiAir(mode);
                let mut preview = mount;
                option.apply(&mut preview, gun, spec);
                let cost = preview.shot_supply(spec);
                if mount_option(
                    view,
                    mode.name(),
                    &format!("{description}\n{speed} · {cost} ammo/shot"),
                    Glyph::AntiAir(mode),
                    current == option,
                    true,
                )
                .clicked()
                {
                    setting = Some(option);
                }
            }
        }
        _ => {
            for &target in gun.target_options() {
                let (icon, description) = match target {
                    Target::Weakest => (
                        Glyph::Health,
                        "Prioritize enemies with the lowest remaining health.",
                    ),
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
                    current == option,
                    true,
                )
                .clicked()
                {
                    setting = Some(option);
                }
            }
        }
    }
    setting
}

fn mount_option(
    view: &mut egui::Ui,
    label: &str,
    description: &str,
    icon: Glyph,
    selected: bool,
    show_label: bool,
) -> egui::Response {
    let min_height = if show_label {
        DETAIL_OPTION_HEIGHT
    } else {
        25.
    };
    let size = egui::vec2(
        view.spacing().interact_size.x,
        view.spacing().interact_size.y.max(min_height),
    );
    let (rect, response) = view.allocate_exact_size(size, egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::SelectableLabel,
            response.enabled(),
            selected,
            label,
        )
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
    if show_label {
        glyph(painter, rect.center() - egui::vec2(0., 6.), icon, tint, 0.8);
        painter.text(
            rect.center() + egui::vec2(0., 9.),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(10.),
            if selected || lit { INK } else { MUTED },
        );
    } else {
        glyph(painter, rect.center(), icon, tint, 0.9);
    }
    let response = if response.enabled() {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    };
    battle_tooltip(response, format!("{label}\n{description}"))
}

#[cfg(test)]
#[test]
fn weapon_picker_stays_open_across_the_gap_to_upper_and_lower_rows() {
    let viewport = Rect::from_min_size(Pos2::ZERO, egui::vec2(920., 660.));
    let slot = 0;
    for (((anchor_x, toward_panel), scale), (anchor_y, toward_rows)) in [(220., 1.), (720., -1.)]
        .into_iter()
        .flat_map(|side| [0.52, 1., 2.45].map(|scale| (side, scale)))
        .flat_map(|layout| [(600., -1.), (160., 1.)].map(|rows| (layout, rows)))
    {
        let ctx = egui::Context::default();
        let anchor = Pos2::new(anchor_x, anchor_y);
        let mut battle = Battle::new(false);
        battle.mounts[slot].gun = None;
        let mut ui = Interface::default();
        ui.map_scale = scale;
        ui.map_center = battle.mounts[slot].pos
            - Vec2::new(
                anchor.x - viewport.center().x,
                viewport.center().y - anchor.y,
            ) * scale;
        let mut frame = |time, pointer, on_mount: bool| {
            ui.hovered = on_mount.then_some(FortTarget::Mount(slot));
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(viewport),
                    time: Some(time),
                    events: vec![egui::Event::PointerMoved(pointer)],
                    ..Default::default()
                },
                |root| fort_popovers(root.ctx(), viewport, &mut battle, &mut ui),
            );
            output.textures_delta.clear();
            ui.mount_popover.map(|popover| popover.panel)
        };

        frame(0., anchor, true);
        let panel = frame(0.1, anchor, true).unwrap();
        let edge = panel.clamp(anchor);
        assert_eq!((edge.x - anchor.x).signum(), toward_panel);
        assert!(((edge.x - anchor.x).abs() - 21. / scale - MAP_POPOVER_GAP).abs() < 1.);
        let gap = anchor.lerp(edge, 0.5);
        let diagonal = gap + egui::vec2(0., toward_rows * 40.);
        let row = Pos2::new(panel.center().x, anchor.y + toward_rows * 130.);
        assert!(!panel.contains(diagonal));
        assert!(panel.contains(row));
        assert!(frame(0.2, diagonal, false).is_some());
        assert!(frame(0.9, row, false).is_some());
        assert!(frame(1.3, row, false).is_some());

        frame(2., anchor, true);
        assert!(frame(2.1, diagonal, false).is_some());
        if toward_rows < 0. {
            assert!(frame(3.2, diagonal, false).is_none());
        } else {
            let below_bridge = gap + egui::vec2(0., 90.);
            assert!(frame(3.2, below_bridge, false).is_none());
        }

        frame(4., anchor, true);
        let away = anchor + egui::vec2(-toward_panel * 60., toward_rows * 40.);
        assert!(frame(4.1, away, false).is_none());
    }
}

#[cfg(test)]
#[test]
fn turret_popover_stays_open_across_the_gap_to_target_priority() {
    use egui::{Event, Modifiers, PointerButton, RawInput, Shape};

    let viewport = Rect::from_min_size(Pos2::ZERO, egui::vec2(920., 660.));
    let slot = 0;
    for (anchor_x, toward_panel) in [(220., 1.), (720., -1.)] {
        let ctx = egui::Context::default();
        let anchor = Pos2::new(anchor_x, 160.);
        let mut battle = Battle::new(true);
        battle.mounts[slot].gun = None;
        battle.grant_blueprint_for_test(Gun::Turret);
        assert!(battle.install(slot, Gun::Turret));
        let spec = battle.gun_spec(Gun::Turret);
        let focus = |battle: &Battle| FiringSetting::focus(battle.mounts[slot], Gun::Turret, &spec);
        assert_eq!(focus(&battle), FiringSetting::Target(Target::Strongest));
        let mut ui = Interface::default();
        ui.map_center = battle.mounts[slot].pos
            - Vec2::new(
                anchor.x - viewport.center().x,
                viewport.center().y - anchor.y,
            );
        let frame = |battle: &mut Battle, ui: &mut Interface, time, events| {
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(viewport),
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |root| fort_popovers(root.ctx(), viewport, battle, ui),
            );
            output.textures_delta.clear();
            output.shapes
        };

        ui.hovered = Some(FortTarget::Mount(slot));
        frame(&mut battle, &mut ui, 0., vec![Event::PointerMoved(anchor)]);
        let shapes = frame(&mut battle, &mut ui, 0.1, vec![]);
        let panel = ui.mount_popover.unwrap().panel;
        let closest = shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                Shape::Text(text) if text.galley.text() == "Closest" => {
                    Some(text.visual_bounding_rect().center())
                }
                _ => None,
            })
            .unwrap();
        let gap = Pos2::new(panel.clamp(anchor).x - toward_panel * 2., closest.y - 16.);
        assert!(!panel.contains(gap) && gap.y > anchor.y + 64.);

        ui.hovered = None;
        frame(
            &mut battle,
            &mut ui,
            0.2,
            vec![Event::PointerMoved(anchor.lerp(gap, 0.5))],
        );
        assert!(ui.mount_popover.is_some());
        frame(&mut battle, &mut ui, 0.9, vec![Event::PointerMoved(gap)]);
        assert!(ui.mount_popover.is_some());

        frame(&mut battle, &mut ui, 1., vec![Event::PointerMoved(closest)]);
        for (time, pressed) in [(1.3, true), (1.4, false)] {
            frame(
                &mut battle,
                &mut ui,
                time,
                vec![Event::PointerButton {
                    pos: closest,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }],
            );
        }
        assert_eq!(focus(&battle), FiringSetting::Target(Target::Closest));

        frame(&mut battle, &mut ui, 1.5, vec![Event::PointerMoved(gap)]);
        assert!(ui.mount_popover.is_none());

        ui.hovered = Some(FortTarget::Mount(slot));
        frame(&mut battle, &mut ui, 2., vec![Event::PointerMoved(anchor)]);
        ui.hovered = None;
        frame(&mut battle, &mut ui, 2.1, vec![Event::PointerMoved(gap)]);
        assert!(ui.mount_popover.is_some());
        frame(&mut battle, &mut ui, 3.2, vec![]);
        assert!(ui.mount_popover.is_none());
    }
}

#[cfg(test)]
#[test]
fn searchlight_hover_takes_over_inside_the_weapon_popover_gap() {
    use crate::combat::WallEquipment;

    let ctx = egui::Context::default();
    let viewport = Rect::from_min_size(Pos2::ZERO, egui::vec2(920., 660.));
    let mut battle = Battle::new(true);
    let slot = WALL_MOUNTS_PER_SIDE + 1;
    let mount = battle.mounts[slot];
    assert!(mount.gun.is_some());
    let tile = WallEquipment::tiles()
        .find(|tile| tile.outward() == mount.outward && tile.center().y < mount.pos.y)
        .unwrap();
    battle.mark_researched(Research::SearchlightDesign);
    battle.scrap = WallEquipment::Searchlight.cost();
    assert!(battle.place_wall_equipment(WallEquipment::Searchlight, tile));
    let light = battle.searchlight(tile).unwrap();
    let mut ui = Interface::default();
    ui.map_center = mount.pos;

    let frame = |battle: &mut Battle, ui: &mut Interface, time, pos: Pos2| {
        let offset = pos - viewport.center();
        let offset = Vec2::new(offset.x, -offset.y) * ui.map_scale;
        ui.hovered = FortTarget::at(battle, ui.map_center + offset, false);
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(viewport),
                time: Some(time),
                events: vec![egui::Event::PointerMoved(pos)],
                ..Default::default()
            },
            |root| fort_popovers(root.ctx(), viewport, battle, ui),
        );
        output.textures_delta.clear();
        output
    };

    let anchor = mount_screen_bounds(mount, viewport, &ui);
    frame(&mut battle, &mut ui, 0., anchor.center());
    frame(&mut battle, &mut ui, 0.1, anchor.center());
    let panel = ui.mount_popover.unwrap().panel;
    let offset = light.position() + Vec2::X * 16. - ui.map_center;
    let pointer = viewport.center() + egui::vec2(offset.x, -offset.y) / ui.map_scale;
    assert!(!panel.contains(pointer) && within_popover_path(pointer, anchor, panel));

    frame(&mut battle, &mut ui, 0.2, pointer - egui::vec2(0., 24.));
    assert!(ui.hovered.is_none() && ui.mount_popover.is_some());

    frame(&mut battle, &mut ui, 0.3, pointer);
    assert_eq!(ui.hovered, Some(FortTarget::Searchlight(tile)));
    assert!(ui.mount_popover.is_none());
    assert_eq!(
        ui.engineering_popover.unwrap().0,
        FortTarget::Searchlight(tile)
    );
    let output = frame(&mut battle, &mut ui, 0.4, pointer);
    assert!(output.shapes.iter().any(|shape| matches!(
        &shape.shape,
        egui::Shape::Text(text) if text.galley.text() == searchlight::DESCRIPTION
    )));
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
                "3 ammo/shot",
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
                "7 ammo/shot",
                "200 damage",
                "12% armor pen.",
                "11.0 m radius",
                "102 m range",
            ],
        ),
        (
            CAMP_MOUNT_COUNT,
            Gun::MachineGun,
            [
                "3 ammo/shot",
                "24 damage",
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
                |root| fort_popovers(root.ctx(), viewport, battle, ui),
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

            let project = Research::FieldEmplacements;
            battle.mark_researched(Research::SurveyOptics);
            battle.scrap = project.spec().scrap;
            battle.research_points = project.spec().points;
            battle.complete_research(project);
            frame(&mut battle, &mut ui, vec![]);
        }
        let choices = frame(&mut battle, &mut ui, vec![]);
        let panel = ui.mount_popover.unwrap().panel;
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
        let panel = ui.mount_popover.unwrap().panel;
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
        ([2040., 1275.], false),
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
                |root| fort_popovers(root.ctx(), viewport, &mut battle, &mut ui),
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
            assert!(
                (row.size() - first.size()).abs().max_elem() < 0.1,
                "{gun:?} at {size:?}"
            );
        }
        if touch_input {
            let panel = ctx
                .memory(|memory| memory.area_rect(Id::new(("touch-mount", slot))))
                .unwrap();
            assert!(
                panel.bottom() <= viewport.bottom() - mobile::INSET - COMPACT_NIGHT_BUTTON_HEIGHT
            );
        } else {
            assert!((machine_gun.y - first.center().y).abs() < 1.);
            assert_eq!(
                frame(machine_gun).platform_output.cursor_icon,
                egui::CursorIcon::PointingHand
            );
            assert_eq!(
                frame(title_center(Gun::Cannon)).platform_output.cursor_icon,
                egui::CursorIcon::Default
            );
            if size[0] == 480. {
                let panel = ui.mount_popover.unwrap().panel;
                assert!(viewport.contains_rect(panel));
                assert!((panel.top() - viewport.center().y - 21. - MAP_POPOVER_GAP).abs() < 1.);
            }
            if size[0] == 2040. {
                let panel = ui.mount_popover.unwrap().panel;
                let anchor = mount_screen_bounds(mount, viewport, &ui);
                assert!(viewport.contains_rect(panel));
                assert!((panel.width() - 242. * 1.5).abs() < 1.);
                assert!((panel.left() - anchor.right() - MAP_POPOVER_GAP * 1.5).abs() < 1.);
            }
        }
    }
}

#[cfg(test)]
#[test]
fn hive_and_spectators_inspect_current_weapon_settings_without_editing_them() {
    use egui::{Event, Modifiers, PointerButton, RawInput, Shape};

    for (side, phase) in [
        (Side::Hive, Phase::Night),
        (Side::Outpost, Phase::Lost),
        (Side::Hive, Phase::Lost),
    ] {
        for touch in [false, true] {
            let ctx = egui::Context::default();
            let viewport = Rect::from_min_size(
                Pos2::ZERO,
                if touch {
                    egui::vec2(390., 740.)
                } else {
                    egui::vec2(920., 660.)
                },
            );
            let mut battle = Battle::siege(side);
            battle.start_night();
            battle.phase = phase;
            let gun = Gun::MachineGun;
            let slot = 0;
            let spec = battle.gun_spec(gun);
            let level = format!("Level {}", battle.gun_level(gun));
            let mount = &mut battle.mounts[slot];
            mount.gun = Some(gun);
            FiringSetting::Speed(3.).apply(mount, gun, &spec);
            FiringSetting::Target(Target::Strongest).apply(mount, gun, &spec);
            let mut ui = Interface::default();
            ui.map_center = mount.pos;
            ui.hovered = if phase == Phase::Lost {
                FortTarget::weapon_at(&battle, ui.map_center)
            } else {
                FortTarget::at(&battle, ui.map_center, false)
            };
            assert_eq!(ui.hovered, Some(FortTarget::Mount(slot)));
            ui.touch_input = touch;
            if touch {
                ui.tapped_mount = Some(slot);
            }
            if phase == Phase::Lost {
                ui.match_end = Some(MatchEnd::Spectating);
            }
            let snapshot = ron::to_string(&battle).unwrap();
            let mut time = 0.;
            let mut frame = |battle: &mut Battle, ui: &mut Interface, events| {
                time += 0.1;
                let mut output = ctx.run_ui(
                    RawInput {
                        screen_rect: Some(viewport),
                        time: Some(time),
                        events,
                        ..Default::default()
                    },
                    |root| {
                        if phase == Phase::Lost {
                            results::draw(root.ctx(), battle, ui);
                        } else {
                            crate::ui::hive::play(root.ctx(), viewport, battle, ui);
                        }
                    },
                );
                output.textures_delta.clear();
                output
            };
            frame(
                &mut battle,
                &mut ui,
                vec![Event::PointerMoved(viewport.center())],
            );
            for _ in 0..4 {
                frame(&mut battle, &mut ui, vec![]);
            }
            let output = frame(&mut battle, &mut ui, vec![]);
            let panel = if touch {
                ctx.memory(|memory| memory.area_rect(Id::new(("touch-mount", slot))))
                    .unwrap()
            } else {
                ui.mount_popover.unwrap().panel
            };
            assert!(viewport.contains_rect(panel));
            let label = |output: &egui::FullOutput, name: &str| {
                output
                    .shapes
                    .iter()
                    .find_map(|clipped| match &clipped.shape {
                        Shape::Text(text)
                            if text.galley.text() == name
                                && panel.contains_rect(text.visual_bounding_rect()) =>
                        {
                            Some(text.visual_bounding_rect().center())
                        }
                        _ => None,
                    })
            };
            let current = "3 shots/sec";
            for name in [
                spec.name,
                &level,
                spec.role,
                "Firing speed",
                current,
                "Target priority",
                "Hold fire",
                "Weakest",
                "Closest",
                "Strongest",
                "No AoE",
                "10% armor pen.",
            ] {
                assert!(
                    label(&output, name).is_some(),
                    "{side:?} {phase:?} touch={touch}: {name}, panel {panel:?}, text {:?}",
                    output
                        .shapes
                        .iter()
                        .filter_map(|clipped| match &clipped.shape {
                            Shape::Text(text) =>
                                Some((text.galley.text(), text.visual_bounding_rect())),
                            _ => None,
                        })
                        .collect::<Vec<_>>()
                );
            }
            let selected = label(&output, "Strongest").unwrap();
            let hold = label(&output, "Hold fire").unwrap();
            let accent = ctx.global_style().visuals.disable(ACCENT);
            let highlighted = |output: &egui::FullOutput, point| {
                output.shapes.iter().any(|clipped| {
                    matches!(&clipped.shape,
                    Shape::Rect(rect) if rect.rect.contains(point) && rect.stroke.color == accent)
                })
            };
            assert!(highlighted(&output, selected));
            assert!(!highlighted(&output, hold));
            let readout = label(&output, current).unwrap();
            let track = output
                .shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    Shape::Rect(rect)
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
                .unwrap();
            if !touch {
                ui.hovered = None;
                frame(
                    &mut battle,
                    &mut ui,
                    vec![Event::PointerMoved(panel.center())],
                );
            }
            for pos in [track.right_center() - egui::vec2(2., 0.), hold] {
                frame(&mut battle, &mut ui, vec![Event::PointerMoved(pos)]);
                for pressed in [true, false] {
                    let output = frame(
                        &mut battle,
                        &mut ui,
                        vec![Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        }],
                    );
                    assert!(label(&output, current).is_some());
                    assert!(highlighted(&output, selected));
                    assert!(!highlighted(&output, hold));
                }
            }
            assert_eq!(ron::to_string(&battle).unwrap(), snapshot);
            if phase == Phase::Night {
                // A change by the defender should be reflected while the Hive panel is open.
                let mount = &mut battle.mounts[slot];
                FiringSetting::Speed(4.).apply(mount, gun, &spec);
                FiringSetting::Hold.apply(mount, gun, &spec);
                let output = frame(&mut battle, &mut ui, vec![]);
                assert!(label(&output, "4 shots/sec").is_some());
                assert!(highlighted(&output, hold));
                assert!(!highlighted(&output, selected));
            }
        }
    }
}

#[cfg(test)]
#[test]
fn weapon_popover_shows_details_and_adjustable_controls_in_both_phases() {
    let viewport = Rect::from_min_size(Pos2::ZERO, egui::vec2(760., 570.));
    let weapons = Gun::ALL.into_iter().map(|gun| (gun, 1)).chain([
        (Gun::Artillery, MAX_GUN_LEVEL),
        (Gun::Flamethrower, MAX_GUN_LEVEL),
        (Gun::HeavyMachineGun, MAX_GUN_LEVEL),
        (Gun::Missile, MAX_GUN_LEVEL),
    ]);
    for ((gun, level), phase) in
        weapons.flat_map(|weapon| [Phase::Day, Phase::Night].map(|phase| (weapon, phase)))
    {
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
        if gun == Gun::HeavyMachineGun {
            battle.mark_researched(Research::SurveyOptics);
        }
        battle.scrap = 1_100;
        for _ in 1..level {
            battle.issue_fort(FortOrder::UpgradeGun(gun));
        }
        assert_eq!(battle.gun_level(gun), level);
        if phase == Phase::Night {
            battle.start_night();
        }
        let mut ui = Interface::default();
        let weapon_texture = ctx.load_texture(
            gun.spec().image,
            egui::ColorImage::filled([8, 12], Color32::WHITE),
            egui::TextureOptions::LINEAR,
        );
        ui.gun_textures[gun as usize] = Some(weapon_texture.clone());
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
                |root| {
                    fort_popovers(root.ctx(), viewport, battle, ui);
                    if gun == Gun::MachineGun && phase == Phase::Night {
                        battle_controls(root.ctx(), battle, ui, None);
                    }
                },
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
        let MountPopover {
            slot: open_slot,
            panel,
            ..
        } = ui.mount_popover.unwrap();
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
                        && panel.contains_rect(text.visual_bounding_rect())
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
        assert!((panel.width() - DETAIL_POPOVER_WIDTH).abs() <= 1.);
        assert_eq!(labels.contains_key("Sell"), phase == Phase::Day);
        let role = shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) if text.galley.text() == spec.role => {
                    Some(text.visual_bounding_rect())
                }
                _ => None,
            })
            .unwrap();
        assert!(role.top() > level_y && panel.contains_rect(role));
        assert!(shapes.iter().any(|clipped| matches!(
            &clipped.shape,
            egui::Shape::Mesh(mesh) if mesh.texture_id == weapon_texture.id()
                && panel.contains_rect(mesh.calc_bounds())
        )));

        let mount = battle.mounts[slot];
        let cost = match gun {
            Gun::MachineGun | Gun::Cannon => "3",
            Gun::Artillery => "4",
            Gun::HeavyMachineGun | Gun::Mortar => "5",
            Gun::Flamethrower => "2",
            Gun::Missile => "7",
            Gun::Turret => "10",
        };
        let unit = if gun == Gun::Flamethrower {
            "fuel/burst"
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

        let tooltips = match gun {
            Gun::Cannon => &[
                (labels[&supply], "Ammo per shot"),
                (Pos2::new(panel.left() + 18., stats_top), "Ammo per shot"),
                (labels[&damage_value], "Damage"),
                (labels[&penetration], "Armor penetration"),
                (labels[&area], "Blast radius"),
                (range_position, "Range"),
            ][..],
            Gun::MachineGun => &[(labels["No AoE"], "Blast radius")],
            Gun::HeavyMachineGun if level == 1 => &[(labels["33 m range"], "Range")],
            Gun::Flamethrower => &[(labels[&supply], "Fuel per flame burst")],
            Gun::Turret => &[
                (
                    labels["Firing speed"],
                    "Higher fire rates cost more ammo per shot.",
                ),
                (
                    labels["Target priority"],
                    "Choose which enemies to aim at first, or hold fire.",
                ),
            ],
            _ => &[],
        };
        for &(position, tooltip) in tooltips {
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

        let initial_tuning = FiringSetting::tuning(mount, gun, &spec);
        let summary = firing_readout(mount, gun, &spec, initial_tuning).0;
        let readout = labels[&summary];
        let tuning_title = labels[firing_slider_title(gun)];
        let priority = labels["Target priority"];
        assert!(role.bottom() < tuning_title.y && tuning_title.y < readout.y);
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
        let min = track.left_center() + egui::vec2(2., 0.);
        let max = track.right_center() - egui::vec2(2., 0.);
        let highest = match gun {
            Gun::MachineGun => FiringSetting::Speed(5.),
            Gun::Artillery => FiringSetting::Speed(3.),
            Gun::Flamethrower => FiringSetting::FlamePower(MAX_FLAME_POWER),
            Gun::Mortar | Gun::Missile => FiringSetting::SalvoSize(spec.max_salvo_size),
            Gun::Cannon => FiringSetting::CannonRange(CannonRange::Maximum),
            Gun::HeavyMachineGun if level == 1 => FiringSetting::Speed(4.5),
            Gun::HeavyMachineGun => FiringSetting::Speed(7.),
            Gun::Turret => FiringSetting::Cadence(Cadence::Full),
        };
        let lowest = match gun {
            Gun::MachineGun | Gun::Artillery => FiringSetting::Speed(1.),
            Gun::Flamethrower => FiringSetting::FlamePower(1),
            Gun::Mortar | Gun::Missile => FiringSetting::SalvoSize(1),
            Gun::Cannon => FiringSetting::CannonRange(CannonRange::Close),
            Gun::HeavyMachineGun if level == 1 => FiringSetting::Speed(2.),
            Gun::HeavyMachineGun => FiringSetting::Speed(3.5),
            Gun::Turret => FiringSetting::Cadence(Cadence::Half),
        };
        let hold = labels["Hold fire"];
        assert!(track.bottom() + 6. < priority.y && priority.y < hold.y && hold.y < stats_top);
        for gap in [role.bottom()..tuning_title.y, hold.y..stats_top] {
            assert!(shapes.iter().any(|clipped| matches!(
                &clipped.shape,
                egui::Shape::LineSegment { points: [left, right], .. }
                    if left.y == right.y
                        && gap.contains(&left.y)
                        && panel.contains(*left)
                        && panel.contains(*right)
                        && right.x - left.x > 100.
            )));
        }

        let intermediate: &[(FiringSetting, &str)] = match gun {
            Gun::Cannon => &[
                (
                    FiringSetting::CannonRange(CannonRange::Standard),
                    "Standard",
                ),
                (FiringSetting::CannonRange(CannonRange::Long), "Long"),
                (
                    FiringSetting::CannonRange(CannonRange::Extended),
                    "Extended",
                ),
            ],
            Gun::HeavyMachineGun if level == 1 => &[
                (FiringSetting::Speed(2.5), "2.5 shots/sec"),
                (FiringSetting::Speed(3.), "3 shots/sec"),
                (FiringSetting::Speed(3.5), "3.5 shots/sec"),
                (FiringSetting::Speed(4.), "4 shots/sec"),
            ],
            Gun::HeavyMachineGun => &[
                (FiringSetting::Speed(4.), "4 shots/sec"),
                (FiringSetting::Speed(4.5), "4.5 shots/sec"),
                (FiringSetting::Speed(5.), "5 shots/sec"),
                (FiringSetting::Speed(5.5), "5.5 shots/sec"),
                (FiringSetting::Speed(6.), "6 shots/sec"),
                (FiringSetting::Speed(6.5), "6.5 shots/sec"),
            ],
            Gun::Turret => &[
                (FiringSetting::Cadence(Cadence::FiveEighths), "27 shots/min"),
                (
                    FiringSetting::Cadence(Cadence::ThreeQuarters),
                    "32 shots/min",
                ),
                (
                    FiringSetting::Cadence(Cadence::SevenEighths),
                    "38 shots/min",
                ),
            ],
            _ => &[],
        };
        for (index, &(setting, label)) in intermediate.iter().enumerate() {
            let position = (index + 1) as f32 / (intermediate.len() + 1) as f32;
            click(&mut battle, &mut ui, min.lerp(max, position));
            assert_eq!(
                FiringSetting::tuning(battle.mounts[slot], gun, &spec),
                setting
            );
            let output = frame(&mut battle, &mut ui, vec![]);
            assert!(
                output.shapes.iter().any(|clipped| matches!(
                    &clipped.shape,
                    egui::Shape::Text(text) if text.galley.text() == label && !text.galley.elided
                )),
                "{gun:?}: {label}"
            );
        }

        click(&mut battle, &mut ui, max);
        assert_eq!(
            FiringSetting::tuning(battle.mounts[slot], gun, &spec),
            highest
        );
        let max_cost = match (gun, level) {
            (Gun::Mortar, 1) => 6,
            (Gun::Missile, 1) => 7,
            _ => gun.shot_supply_range().1,
        };
        let mut max_stats = vec![format!("{max_cost} {unit}")];
        if gun == Gun::Flamethrower {
            max_stats.extend([
                format!("{:.0} damage", damage * 2.),
                format!("{:.0} m range", range * 3.),
                area,
            ]);
        }
        let output = frame(&mut battle, &mut ui, vec![]);
        if gun == Gun::MachineGun && phase == Phase::Night {
            assert!(output.shapes.iter().any(|clipped| matches!(
                &clipped.shape,
                egui::Shape::Text(text) if text.galley.text() == "5 shots/sec"
                    && text.visual_bounding_rect().left() > panel.right()
            )));
        }
        for stat in max_stats {
            assert!(
                output.shapes.iter().any(|clipped| matches!(
                    &clipped.shape,
                    egui::Shape::Text(text) if text.galley.text() == stat && !text.galley.elided
                )),
                "{gun:?}: {stat}"
            );
        }

        click(&mut battle, &mut ui, hold);
        assert_eq!(
            FiringSetting::focus(battle.mounts[slot], gun, &spec),
            FiringSetting::Hold
        );
        assert_eq!(
            FiringSetting::tuning(battle.mounts[slot], gun, &spec),
            highest
        );
        click(&mut battle, &mut ui, min);
        assert_eq!(
            FiringSetting::tuning(battle.mounts[slot], gun, &spec),
            lowest
        );
        assert_eq!(battle.mounts[slot].shot_interval(gun, &spec), None);
        if gun == Gun::MachineGun && phase == Phase::Day {
            assert!(battle.install(2, gun));
            assert_eq!(FiringSetting::tuning(battle.mounts[2], gun, &spec), lowest);
            assert_eq!(
                FiringSetting::focus(battle.mounts[2], gun, &spec),
                FiringSetting::Hold
            );
        }

        let choices: Vec<_> = if gun == Gun::HeavyMachineGun {
            AntiAirMode::ALL
                .map(|mode| (mode.name(), FiringSetting::AntiAir(mode)))
                .into()
        } else {
            gun.target_options()
                .iter()
                .map(|&target| (target.name(), FiringSetting::Target(target)))
                .collect()
        };
        for (name, focus) in choices {
            let option = labels[name];
            assert!((option.y - hold.y).abs() <= 2.);
            click(&mut battle, &mut ui, option);
            assert_eq!(FiringSetting::focus(battle.mounts[slot], gun, &spec), focus);
            assert!(battle.mounts[slot].shot_interval(gun, &spec).is_some());
            let lowest = match focus {
                FiringSetting::AntiAir(mode) => FiringSetting::Speed(mode.speed_range(&spec).0),
                _ => lowest,
            };
            for mount in battle
                .mounts
                .iter()
                .copied()
                .filter(|mount| mount.gun == Some(gun))
            {
                assert_eq!(FiringSetting::tuning(mount, gun, &spec), lowest);
                assert_eq!(FiringSetting::focus(mount, gun, &spec), focus);
            }
        }

        frame(&mut battle, &mut ui, move_to(Pos2::new(12., 12.)));
        assert!(ui.mount_popover.is_none());

        if phase == Phase::Day {
            let focus = FiringSetting::focus(battle.mounts[slot], gun, &spec);
            let setting = FiringSetting::tuning(battle.mounts[slot], gun, &spec);
            battle.start_night();
            assert_eq!(
                FiringSetting::tuning(battle.mounts[slot], gun, &spec),
                setting
            );
            assert_eq!(FiringSetting::focus(battle.mounts[slot], gun, &spec), focus);
        }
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
    Menu,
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
    BreedingCapacity,
    Nest,
    CultureChamber,
    Sell,
    Crosshair,
    AssaultPhase(AssaultPhase),
    BarrierTactic(BarrierTactic),
    Compass(Option<Approach>),
    FormationLayout,
    Formation(Formation),
    WavePower,
    Tactic(Tactic),
    AntiAir(AntiAirMode),
    EnemySize(EnemySize),
    Damage,
    Health,
    Speed,
    FiringRate,
    Level,
    ArrowUp,
    Lock,
    Group,
    Reset,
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

pub(super) fn glyph_widget(
    view: &mut egui::Ui,
    icon: Glyph,
    color: Color32,
    size: f32,
) -> egui::Response {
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
        Glyph::Menu => {
            for y in [-5.5, 0., 5.5] {
                line(&[(-8., y), (8., y)]);
            }
        }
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
        Glyph::BarrierTactic(BarrierTactic::Detour) => {
            line(&[(0., 0.), (0., 7.)]);
            line(&[(-8., 4.), (-5., -3.), (0., -6.), (5., -3.), (8., 4.)]);
            line(&[(3., 2.), (8., 4.), (9., -1.)]);
        }
        Glyph::BarrierTactic(BarrierTactic::Break) => {
            line(&[(-8., -4.), (0., -4.), (-3., 0.), (-8., 0.), (-8., -4.)]);
            line(&[(8., 0.), (3., 0.), (0., 4.), (8., 4.), (8., 0.)]);
            line(&[(4., -8.), (2., -5.)]);
            line(&[(-4., 8.), (-2., 5.)]);
        }
        Glyph::Compass(highlighted) => {
            let dim = color.gamma_multiply(0.35);
            painter.circle_stroke(
                center,
                7. * scale,
                Stroke::new(stroke.width, color.gamma_multiply(0.72)),
            );
            for approach in Approach::ALL {
                let bearing = approach.bearing();
                let direction = egui::vec2(bearing.x, -bearing.y) * scale;
                let focus = highlighted == Some(approach);
                let wing = direction.rot90() * if focus { 3.4 } else { 2.2 };
                let base = center + direction * if focus { 0.75 } else { 2.8 };
                let tint = if highlighted.is_none_or(|selected| selected == approach) {
                    color
                } else {
                    dim
                };
                painter.add(egui::Shape::convex_polygon(
                    vec![center + direction * 9.5, base + wing, base - wing],
                    tint,
                    Stroke::NONE,
                ));
            }
        }
        Glyph::AssaultPhase(AssaultPhase::Opening) => {
            line(&[
                (-8., 7.),
                (-8., -3.),
                (-3., -8.),
                (3., -8.),
                (8., -3.),
                (8., 7.),
            ]);
            line(&[(0., 5.), (0., -3.)]);
            line(&[(-3., 0.), (0., -3.), (3., 0.)]);
        }
        Glyph::AssaultPhase(AssaultPhase::Main) => {
            for x in [-5., 5.] {
                line(&[(x, 7.), (x, -7.)]);
                line(&[(x - 3., -3.), (x, -7.), (x + 3., -3.)]);
            }
        }
        Glyph::AssaultPhase(AssaultPhase::Reserve) => {
            line(&[
                (-7., -7.),
                (7., -7.),
                (9., -2.),
                (6., 6.),
                (0., 9.),
                (-6., 6.),
                (-9., -2.),
                (-7., -7.),
            ]);
            line(&[(-4., 1.), (0., 4.), (4., 1.)]);
            line(&[(-4., -3.), (0., 0.), (4., -3.)]);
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
        Glyph::BreedingCapacity => {
            for (x, y) in [(-5., 1.), (0., -3.5), (5., 1.)] {
                painter.add(egui::Shape::ellipse_stroke(
                    at(x, y),
                    egui::vec2(2.4, 3.5) * scale,
                    stroke,
                ));
            }
            line(&[(-8., 5.5), (-5., 7.), (0., 8.), (5., 7.), (8., 5.5)]);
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
        Glyph::CultureChamber => {
            // A culture pool with bubbles rising above the surface.
            painter.add(egui::Shape::ellipse_stroke(
                at(0., 0.),
                egui::vec2(8., 2.8) * scale,
                stroke,
            ));
            line(&[
                (-8., 0.),
                (-6., 5.),
                (-3., 8.),
                (3., 8.),
                (6., 5.),
                (8., 0.),
            ]);
            circle(-4., -5.3, 1.4);
            circle(2.5, -7., 1.8);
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
        Glyph::FiringRate => {
            line(&[
                (-2., -3.),
                (4., -3.),
                (9., 0.),
                (4., 3.),
                (-2., 3.),
                (-2., -3.),
            ]);
            line(&[(-9., 0.), (-5., 0.)]);
            for y in [-6., 6.] {
                line(&[(-7., y), (2., y)]);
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
        Glyph::FormationLayout => {
            for (x, y) in [
                (0., -6.),
                (-4., -1.),
                (4., -1.),
                (-8., 4.),
                (0., 4.),
                (8., 4.),
            ] {
                painter.circle_filled(at(x, y), 1.65 * scale, color);
            }
        }
        Glyph::WavePower => {
            line(&[
                (1., -8.),
                (-6., 1.),
                (-1., 1.),
                (-2., 8.),
                (6., -1.),
                (1., -1.),
                (1., -8.),
            ]);
        }
        Glyph::Formation(formation) => {
            let points: &[(f32, f32)] = match formation {
                Formation::Skirmish => &[(-7., 2.), (-3.5, 0.), (0., 2.), (3.5, 0.), (7., 2.)],
                Formation::Concentrated => &[
                    (-3., -2.),
                    (1., -4.),
                    (4., -1.),
                    (0., 0.),
                    (-3., 3.),
                    (2., 4.),
                ],
                Formation::Encirclement => {
                    line(&[(-8., 2.), (-8., -3.), (-5., -6.), (-2., -6.)]);
                    line(&[(-4., -8.), (-2., -6.), (-4., -4.)]);
                    line(&[(8., 2.), (8., -3.), (5., -6.), (2., -6.)]);
                    line(&[(4., -8.), (2., -6.), (4., -4.)]);
                    &[(-5., 3.), (-2.5, 5.), (0., 6.), (2.5, 5.), (5., 3.)]
                }
                Formation::Pincer => {
                    line(&[(-8., 4.), (-5., -1.), (-2., -4.)]);
                    line(&[(-5., -4.), (-2., -4.), (-2., -1.)]);
                    line(&[(8., 4.), (5., -1.), (2., -4.)]);
                    line(&[(5., -4.), (2., -4.), (2., -1.)]);
                    &[(-5., 5.), (-3., 2.), (5., 5.), (3., 2.)]
                }
                Formation::Diversion => {
                    for x in [-5., 0., 5.] {
                        circle(x, -6., 1.);
                    }
                    &[(-3., 2.), (0., 2.), (3., 2.), (-3., 6.), (0., 6.), (3., 6.)]
                }
                Formation::Phalanx => &[
                    (-5., -4.),
                    (0., -4.),
                    (5., -4.),
                    (-5., 0.),
                    (0., 0.),
                    (5., 0.),
                    (-5., 4.),
                    (0., 4.),
                    (5., 4.),
                ],
                Formation::Vanguard => {
                    line(&[
                        (-3., -6.),
                        (0., -7.),
                        (3., -6.),
                        (3., -3.),
                        (0., -1.),
                        (-3., -3.),
                        (-3., -6.),
                    ]);
                    &[(-5., 2.), (0., 3.), (5., 2.), (-3., 6.), (3., 6.)]
                }
                Formation::Spearhead => &[
                    (0., -6.),
                    (-2.5, -2.),
                    (2.5, -2.),
                    (-5., 2.),
                    (5., 2.),
                    (-7., 6.),
                    (7., 6.),
                ],
            };
            for &(x, y) in points {
                painter.circle_filled(at(x, y), 1.4 * scale, color);
            }
        }
        Glyph::Tactic(tactic) => match tactic {
            Tactic::Rush => {
                for x in [-7., 0.] {
                    line(&[(x, -6.), (x + 6., 0.), (x, 6.)]);
                }
            }
            Tactic::Frenzy => {
                for x in [-5., 0., 5.] {
                    line(&[(x - 3., 6.), (x + 3., -6.)]);
                }
            }
            Tactic::Stampede => {
                for y in [-5., 0., 5.] {
                    line(&[(-6., y + 2.), (0., y - 2.), (6., y + 2.)]);
                }
            }
            Tactic::Harden => {
                line(&[
                    (0., -8.),
                    (-7., -5.),
                    (-6., 2.),
                    (-3., 6.),
                    (0., 8.),
                    (3., 6.),
                    (6., 2.),
                    (7., -5.),
                    (0., -8.),
                ]);
                line(&[(-4., -2.), (0., 0.), (4., -2.)]);
                line(&[(-3., 1.), (0., 3.), (3., 1.)]);
            }
            Tactic::Slipstream => {
                line(&[(-8., -6.), (8., -6.), (3., -1.), (-3., -1.), (-8., -6.)]);
                line(&[(-5., 2.), (5., 2.), (0., 7.), (-5., 2.)]);
            }
            Tactic::Veil => {
                line(&[(-8., -1.), (-4., -5.), (0., -6.), (4., -5.), (8., -1.)]);
                line(&[(-7., 2.), (-3., 5.), (0., 6.), (3., 5.), (7., 2.)]);
                circle(0., 0., 2.5);
                line(&[(-7., 7.), (7., -7.)]);
            }
            Tactic::Ambush => {
                line(&[
                    (-8., 4.),
                    (-5., 4.),
                    (-3., 7.),
                    (3., 7.),
                    (5., 4.),
                    (8., 4.),
                ]);
                line(&[(0., 3.), (0., -8.)]);
                line(&[(-5., -3.), (0., -8.), (5., -3.)]);
            }
            Tactic::Camouflage => {
                line(&[
                    (-6., 6.),
                    (-6., 0.),
                    (-3., -5.),
                    (7., -8.),
                    (6., 1.),
                    (2., 5.),
                    (-6., 6.),
                ]);
                line(&[(-8., 8.), (3., -3.)]);
                line(&[(-2., 2.), (3., 2.)]);
                line(&[(-2., 2.), (-2., -2.)]);
            }
        },
        Glyph::Reset => {
            let points = (0..=20)
                .map(|step| {
                    let angle = std::f32::consts::PI * (1.13 + 1.65 * step as f32 / 20.);
                    (7. * angle.cos(), 7. * angle.sin())
                })
                .collect::<Vec<_>>();
            line(&points);
            line(&[(-6.4, -7.), (-6.4, -2.8), (-2.2, -2.8)]);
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

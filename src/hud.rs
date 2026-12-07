use std::ops::Range;

use bevy::prelude::{Commands, NextState, Vec2};
use bevy_egui::egui::{
    self, Align2, Color32, FontId, Id, Pos2, Rect, RichText, Stroke, StrokeKind,
};

use crate::{
    Screen,
    battle::{
        Battle, Gun, MOUNT_COUNT, Mount, Phase, Rate, Target, WALL_MOUNT_COUNT,
        WALL_MOUNTS_PER_SIDE,
    },
    day_ui,
    fort::{FortTarget, Site},
    interface::{ACCENT, BORDER, DefeatView, INK, Interface, MUTED, PANEL, small, window_frame},
    menu::{self, GameMenuAction},
    save_ui::{Outcome, SaveBrowser},
};

mod defeat;
mod enemy;
mod expedition;
mod research;
mod status;

const PAD: f32 = 18.;
const NIGHT_EDGE: Color32 = Color32::from_rgb(221, 165, 92);
const WALL_DANGER: Color32 = Color32::from_rgb(226, 116, 87);
const MAP_LABEL_ZOOM: f32 = 1.40;

pub fn draw(
    ctx: &egui::Context,
    vp: Rect,
    battle: &mut Battle,
    ui: &mut Interface,
    next: &mut NextState<Screen>,
    commands: &mut Commands,
) -> bool {
    if battle.phase == Phase::Lost {
        status::draw(ctx, vp, battle, ui);
        let Some(action) = defeat::draw(ctx, battle, ui) else {
            return false;
        };
        match action {
            defeat::Action::Spectate => ui.defeat = Some(DefeatView::Spectating),
            defeat::Action::Results => ui.escape(Phase::Lost),
            defeat::Action::Retry => {
                commands.insert_resource(Battle::new(battle.name.clone(), battle.practice));
                next.set(Screen::Loading);
            }
            defeat::Action::MainMenu => {
                ui.menu.go_home();
                next.set(Screen::Menu);
            }
        }
        return true;
    }

    let active = !ui.gameplay_blocked();
    if active {
        map_labels(ctx, vp, battle, ui);
        if let Some(selected) = ui.selected.filter(|target| target.accessible(battle.phase)) {
            inspector(ctx, vp, battle, ui, selected);
        } else if let Some(departure) = ui.departures.front() {
            expedition::callout(ctx, departure);
        }
        match battle.phase {
            Phase::Day if night_button(ctx) => ui.begin_night(battle),
            Phase::Night => {
                boss_alert(ctx, vp, battle);
                if !battle.guards.is_empty() {
                    guard_controls(ctx, ui);
                }
            }
            _ => {}
        }
    }
    status::draw(ctx, vp, battle, ui);
    if active && battle.phase == Phase::Night && !ctx.is_pointer_over_egui() {
        draw_enemy_details(ctx, battle, ui);
    }

    if ui.menu.settings_open {
        return false;
    }
    if let Some(browser) = &mut ui.save_browser {
        ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            Id::new("battle-menu-dim"),
        ))
        .rect_filled(vp, 0, Color32::from_black_alpha(155));
        return match browser.show(ctx, vp, Some(battle)) {
            Outcome::Stay => false,
            Outcome::Back => {
                ui.save_browser = None;
                true
            }
            Outcome::Load(battle) => {
                commands.insert_resource(*battle);
                next.set(Screen::Loading);
                true
            }
        };
    }
    if ui.game_menu_open
        && let Some(action) = menu::draw_game_menu(ctx, vp)
    {
        match action {
            GameMenuAction::Save => ui.save_browser = Some(SaveBrowser::open(Some(battle))),
            GameMenuAction::Settings => ui.menu.settings_open = true,
            GameMenuAction::MainMenu => {
                ui.game_menu_open = false;
                ui.menu.go_home();
                next.set(Screen::Menu);
            }
        }
        return true;
    }
    false
}

fn draw_enemy_details(ctx: &egui::Context, battle: &Battle, ui: &Interface) -> bool {
    let Some(enemy) = ui.hovered_enemy.and_then(|id| {
        battle
            .enemies
            .iter()
            .find(|enemy| enemy.id == id && enemy.inspectable() && battle.can_see(enemy.pos))
    }) else {
        return false;
    };
    enemy::draw(
        ctx,
        enemy,
        battle.enemy_attack_power(),
        battle.searchlight_clarity(enemy.pos),
        ui.enemy_portrait_texture,
    );
    true
}

fn guard_controls(ctx: &egui::Context, ui: &Interface) {
    egui::Area::new(Id::new("guard-controls"))
        .anchor(Align2::LEFT_BOTTOM, [PAD, -PAD])
        .fade_in(false)
        .show(ctx, |view| {
            window_frame()
                .inner_margin(egui::Margin::symmetric(10, 7))
                .show(view, |view| {
                    let text = if ui.guard_control {
                        "WASD move  ·  Left click fire  ·  F return to command"
                    } else {
                        "F take control of a soldier"
                    };
                    view.label(RichText::new(text).size(13.).color(ACCENT));
                });
        });
    if ui.guard_control && !ui.paused && !ctx.is_pointer_over_egui() {
        ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
    }
}

fn boss_alert(ctx: &egui::Context, vp: Rect, battle: &Battle) {
    if battle.boss_warning > 0. {
        let mut bosses = battle
            .enemies
            .iter()
            .filter(|enemy| enemy.boss && enemy.available());
        let Some(first) = bosses.next() else {
            return;
        };
        let others = bosses.count();
        let alert = if others == 0 {
            format!("{} APPROACHING", first.kind.spec().name.to_uppercase())
        } else {
            format!("{} BOSSES APPROACHING", others + 1)
        };
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            Id::new("boss alert"),
        ));
        let rect = Rect::from_center_size(
            Pos2::new(vp.center().x, vp.top() + 107.),
            egui::vec2(324., 36.),
        );
        painter.rect(
            rect,
            5,
            Color32::from_rgb(54, 35, 29),
            Stroke::new(1., Color32::from_rgb(163, 91, 61)),
            StrokeKind::Inside,
        );
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            alert,
            FontId::monospace(14.),
            ACCENT,
        );
    }
}

fn night_button(ctx: &egui::Context) -> bool {
    egui::Area::new(Id::new("begin-night"))
        .anchor(Align2::RIGHT_BOTTOM, [-PAD, -PAD])
        .fade_in(false)
        .show(ctx, |view| {
            let (rect, response) =
                view.allocate_exact_size(egui::vec2(250., 61.), egui::Sense::click());
            let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
            response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Begin Night")
            });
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
            painter.line_segment(
                [
                    rect.left_bottom() + egui::vec2(13., -1.),
                    rect.left_bottom() + egui::vec2(61., -1.),
                ],
                Stroke::new(2., edge),
            );
            painter.text(
                rect.center() - egui::vec2(0., 1.),
                Align2::CENTER_CENTER,
                "Begin Night",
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
    if ui.map_scale <= MAP_LABEL_ZOOM && ui.placement.is_none() && battle.phase == Phase::Day {
        for mount in battle
            .mounts
            .iter()
            .filter(|mount| mount.gun.is_none() && battle.mount_supported(mount))
        {
            let point = map_pos(mount.pos);
            let rect = Rect::from_center_size(point, egui::vec2(17., 17.));
            let edge = ACCENT.gamma_multiply(0.83);
            painter.rect(
                rect,
                3,
                Color32::from_rgba_unmultiplied(25, 30, 25, 218),
                Stroke::new(1., edge),
                StrokeKind::Inside,
            );
            glyph(&painter, point, Glyph::Plus, edge, 0.65);
        }
    }
    let (center, label, icon, font_size) = match ui.hovered {
        Some(FortTarget::Mount(slot)) => {
            let mount = battle.mounts[slot];
            (
                map_pos(mount.pos) + egui::vec2(0., 33.),
                mount_name(mount),
                Glyph::Crosshair,
                13.,
            )
        }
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

fn map_tag(painter: &egui::Painter, center: Pos2, text: &str, icon: Glyph, font_size: f32) {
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
    let battle = Battle::new("Test".into(), true);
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

fn inspector(
    ctx: &egui::Context,
    vp: Rect,
    battle: &mut Battle,
    ui: &mut Interface,
    selected: FortTarget,
) {
    let width = match selected {
        FortTarget::Site(Site::Garage) => 1128.,
        FortTarget::Site(Site::Workshop) => 960.,
        FortTarget::Site(Site::Engineers) => (vp.width() * 0.65).clamp(700., 840.),
        _ if battle.phase == Phase::Day => (vp.width() * 0.56).clamp(515., 730.),
        _ => (vp.width() * 0.34).clamp(400., 535.),
    }
    .min(vp.width() - 2. * PAD);
    let left = if battle.phase == Phase::Day {
        vp.center().x - width / 2.
    } else {
        vp.right() - PAD - width
    };
    let top = vp.top() + 78.;
    let bottom_gap = if selected == FortTarget::Site(Site::Garage) {
        4.
    } else {
        10.
    };
    let bottom = vp.bottom() - PAD - 61. - bottom_gap;
    let height = (bottom - top).max(0.);
    let (title, subtitle, icon) = match selected {
        FortTarget::Site(site) => (site.site_name(), None, Glyph::from(site)),
        FortTarget::Mount(slot) => {
            let mount = battle.mounts[slot];
            let location = if mount.in_camp() {
                format!("CAMP · EMPLACEMENT {}", slot - WALL_MOUNT_COUNT + 1)
            } else {
                format!(
                    "{} WALL · MOUNT {}",
                    side_name(slot),
                    slot % WALL_MOUNTS_PER_SIDE + 1
                )
            };
            (mount_name(mount), Some(location), Glyph::Crosshair)
        }
    };
    egui::Area::new(Id::new(("fort-inspector", selected)))
        .fixed_pos(Pos2::new(left, top))
        .default_size([width, height])
        .fade_in(false)
        .show(ctx, |view| {
            view.set_max_height(height);
            window_frame()
                .inner_margin(egui::Margin::same(13))
                .show(view, |view| {
                    view.set_width(width - 28.);
                    view.horizontal(|view| {
                        glyph_widget(view, icon, ACCENT, 25.);
                        view.label(RichText::new(title).size(22.).strong());
                        view.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |view| {
                                if icon_button(view, Glyph::Close, "Close  [Esc]") {
                                    ui.selected = None;
                                }
                            },
                        );
                    });
                    if let Some(subtitle) = subtitle {
                        view.label(RichText::new(subtitle).monospace().size(11.).color(MUTED));
                    }
                    view.add_space(3.);
                    view.separator();
                    let body_height = (bottom - view.cursor().top() - 14.).max(0.);
                    egui::ScrollArea::vertical()
                        .id_salt(selected)
                        .max_height(body_height)
                        .auto_shrink([false, true])
                        .show(view, |view| {
                            view.spacing_mut().item_spacing.y = 7.;
                            view.spacing_mut().item_spacing.x = 14.;
                            match selected {
                                FortTarget::Mount(slot) => mount_controls(view, battle, ui, slot),
                                FortTarget::Site(Site::Armory) => armory(view, battle, ui),
                                FortTarget::Site(Site::Workshop) => {
                                    research::draw(
                                        view,
                                        battle,
                                        &ui.research_textures,
                                        body_height,
                                    );
                                }
                                FortTarget::Site(Site::Garage) => {
                                    expedition::draw(view, battle, ui, body_height)
                                }
                                FortTarget::Site(Site::Shelter) => day_ui::shelter(view, battle),
                                FortTarget::Site(Site::Engineers) => {
                                    day_ui::engineering(view, battle, ui);
                                }
                            }
                        });
                });
        });
}

fn armory(view: &mut egui::Ui, battle: &mut Battle, ui: &mut Interface) {
    view.label(RichText::new("Wall mounts").size(17.).strong());
    for first in (0..WALL_MOUNT_COUNT).step_by(WALL_MOUNTS_PER_SIDE) {
        mount_row(
            view,
            battle,
            ui,
            first..first + WALL_MOUNTS_PER_SIDE,
            Some(side_name(first)),
        );
    }
    view.separator();
    view.label(RichText::new("Camp emplacements").size(17.).strong());
    mount_row(view, battle, ui, WALL_MOUNT_COUNT..MOUNT_COUNT, None);
    view.separator();
    view.label(RichText::new("Resupply").size(17.).strong());
    view.columns(2, |columns| {
        if small(
            &mut columns[0],
            "+110 ammo   ·   18 scrap",
            battle.scrap >= 18,
            false,
        ) {
            battle.resupply(false);
        }
        if small(
            &mut columns[1],
            "+40 fuel   ·   12 scrap",
            battle.scrap >= 12,
            false,
        ) {
            battle.resupply(true);
        }
    });
}

fn mount_row(
    view: &mut egui::Ui,
    battle: &Battle,
    ui: &mut Interface,
    slots: Range<usize>,
    side: Option<&str>,
) {
    view.horizontal(|view| {
        if let Some(side) = side {
            view.add_sized(
                [41., 34.],
                egui::Label::new(RichText::new(side).monospace().size(10.).color(MUTED)),
            );
        }
        let columns = slots.len() as f32;
        let width =
            (view.available_width() - (columns - 1.) * view.spacing().item_spacing.x) / columns;
        for slot in slots {
            let mount = battle.mounts[slot];
            let supported = battle.mount_supported(&mount);
            let sense = if supported {
                egui::Sense::click()
            } else {
                egui::Sense::hover()
            };
            let (rect, response) = view.allocate_exact_size(egui::vec2(width, 34.), sense);
            row_surface(view.painter(), rect, supported, response.hovered());
            let response = if supported {
                gun_icon(
                    view.painter(),
                    rect.center(),
                    mount.gun,
                    &ui.gun_textures,
                    27.,
                );
                response
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(mount_name(mount))
            } else {
                view.painter().text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    "—",
                    FontId::proportional(17.),
                    WALL_DANGER,
                );
                response.on_hover_text("Wall section collapsed")
            };
            if response.clicked() {
                ui.selected = Some(FortTarget::Mount(slot));
            }
        }
    });
}

fn mount_controls(view: &mut egui::Ui, battle: &mut Battle, ui: &mut Interface, slot: usize) {
    let mount = battle.mounts[slot];
    if !battle.mount_supported(&mount) {
        view.label(
            RichText::new("Wall section collapsed. Repair it at dawn to restore this mount.")
                .color(WALL_DANGER),
        );
        return;
    }
    if let Some(gun) = mount.gun {
        let spec = gun.spec();
        view.horizontal(|view| {
            let (rect, _) = view.allocate_exact_size(egui::vec2(62., 62.), egui::Sense::hover());
            row_surface(view.painter(), rect, true, false);
            gun_icon(
                view.painter(),
                rect.center(),
                Some(gun),
                &ui.gun_textures,
                53.,
            );
            view.vertical(|view| {
                view.label(
                    RichText::new(format!("LEVEL {} / 4", mount.level))
                        .monospace()
                        .size(13.)
                        .color(ACCENT),
                );
                view.label(RichText::new(spec.role).size(13.).color(MUTED));
                let supply = if gun == Gun::Flamethrower {
                    "fuel"
                } else {
                    "ammo"
                };
                view.label(
                    RichText::new(format!("{} {supply} / shot", mount.shot_supply(&spec)))
                        .size(13.),
                );
            });
        });
        if battle.phase == Phase::Day && mount.level < 4 {
            let cost = mount.upgrade_cost();
            if small(
                view,
                &format!("Upgrade to level {}   ·   {cost} scrap", mount.level + 1),
                battle.scrap >= cost,
                true,
            ) {
                battle.upgrade_gun(slot);
            }
        }
        view.add_space(3.);
        egui::ComboBox::from_id_salt("target")
            .selected_text(format!("Target · {}", mount.target.name()))
            .width(view.available_width() - 10.)
            .show_ui(view, |view| {
                for option in Target::ALL {
                    view.selectable_value(&mut battle.mounts[slot].target, option, option.name());
                }
            });
        egui::ComboBox::from_id_salt("rate")
            .selected_text(format!("Fire rate · {}", mount.rate.name()))
            .width(view.available_width() - 10.)
            .show_ui(view, |view| {
                for option in Rate::ALL {
                    view.selectable_value(&mut battle.mounts[slot].rate, option, option.name());
                }
            });
        if matches!(gun, Gun::Mortar | Gun::Artillery | Gun::Flamethrower) {
            let label = if gun == Gun::Flamethrower {
                "High fuel flow"
            } else {
                "Heavy shells"
            };
            view.checkbox(&mut battle.mounts[slot].heavy, label);
        }
    } else if battle.phase == Phase::Day {
        for gun in Gun::ALL.into_iter().filter(|&gun| mount.accepts(gun)) {
            let spec = gun.spec();
            let can_build = battle.can_install(slot, gun);
            let (rect, response) = view.allocate_exact_size(
                egui::vec2(view.available_width(), 40.),
                if can_build {
                    egui::Sense::click()
                } else {
                    egui::Sense::hover()
                },
            );
            let response = if can_build {
                response.on_hover_cursor(egui::CursorIcon::PointingHand)
            } else {
                response
            };
            let response = response.on_hover_text(spec.role);
            let painter = view.painter();
            row_surface(painter, rect, can_build, response.hovered());
            gun_icon(
                painter,
                Pos2::new(rect.left() + 23., rect.center().y),
                Some(gun),
                &ui.gun_textures,
                33.,
            );
            painter.text(
                Pos2::new(rect.left() + 46., rect.center().y),
                Align2::LEFT_CENTER,
                spec.name,
                FontId::proportional(14.),
                if can_build { INK } else { MUTED },
            );
            painter.text(
                Pos2::new(rect.right() - 9., rect.center().y),
                Align2::RIGHT_CENTER,
                format!("{} scrap", spec.build),
                FontId::monospace(11.),
                if can_build { ACCENT } else { MUTED },
            );
            if response.clicked() && battle.install(slot, gun) {
                break;
            }
        }
    } else {
        view.label(RichText::new("New weapons can be installed at dawn.").color(MUTED));
    }
    view.add_space(3.);
    if small(view, "All mounts · Armory", true, false) {
        ui.selected = Some(FortTarget::Site(Site::Armory));
    }
}

fn side_name(slot: usize) -> &'static str {
    ["NORTH", "EAST", "SOUTH", "WEST"][slot / WALL_MOUNTS_PER_SIDE]
}

fn mount_name(mount: Mount) -> &'static str {
    mount.gun.map_or(
        if mount.in_camp() {
            "Empty emplacement"
        } else {
            "Empty wall mount"
        },
        |gun| gun.spec().name,
    )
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

fn icon_button(view: &mut egui::Ui, icon: Glyph, tooltip: &str) -> bool {
    let (rect, response) = view.allocate_exact_size(egui::Vec2::splat(30.), egui::Sense::click());
    let response = response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tooltip);
    row_surface(view.painter(), rect, true, response.hovered());
    glyph(view.painter(), rect.center(), icon, ACCENT, 0.85);
    response.clicked()
}

#[derive(Clone, Copy)]
enum Glyph {
    Sun,
    Moon,
    Crosshair,
    Close,
    Plus,
    Research,
    Vehicle,
    Armory,
    Shelter,
    Engineering,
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

fn glyph_widget(view: &mut egui::Ui, icon: Glyph, color: Color32, size: f32) {
    let (rect, _) = view.allocate_exact_size(egui::Vec2::splat(size), egui::Sense::hover());
    glyph(view.painter(), rect.center(), icon, color, size / 21.);
}

fn glyph(painter: &egui::Painter, center: Pos2, icon: Glyph, color: Color32, scale: f32) {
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
        Glyph::Crosshair => {
            circle(0., 0., 6.);
            line(&[(-9., 0.), (-3., 0.)]);
            line(&[(3., 0.), (9., 0.)]);
            line(&[(0., -9.), (0., -3.)]);
            line(&[(0., 3.), (0., 9.)]);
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

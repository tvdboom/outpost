use bevy_egui::egui::{self, Align2, Color32, FontId, Id, RichText, Stroke, vec2};

use super::{
    PAD, WALL_DANGER, dismiss_overview_on_outside_click, draw_enemy_details, gun_icon, report,
    row_surface, status,
};
use crate::{
    combat::{Battle, Gun, Mount, Rate, world_to_meters},
    hive::Side,
    outposts::fort::FortTarget,
    ui::{
        interface::{
            ACCENT, INK, Interface, MUTED, MatchEnd, RESULTS_MAX_SIZE, RESULTS_READY, action,
            cover, window_frame,
        },
        menu::paint_wordmark,
        mobile,
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Action {
    Spectate,
    Results,
    Retry,
    Replay,
    MainMenu,
}

pub(super) fn draw(ctx: &egui::Context, battle: &Battle, ui: &mut Interface) -> Option<Action> {
    if ui.gameplay_blocked() {
        return None;
    }
    if ui.night_report_open {
        let panel = report::draw(ctx, ctx.content_rect(), battle, ui);
        dismiss_overview_on_outside_click(&panel, ui);
        return None;
    }
    match ui.match_end? {
        MatchEnd::Results { elapsed } => panel(ctx, battle, ui, elapsed),
        MatchEnd::Spectating => {
            status::draw(ctx, ctx.content_rect(), battle, ui);
            let back = spectator_bar(ctx, ui.touch_input);
            if !draw_enemy_details(ctx, battle, ui)
                && (ui.touch_input || !ctx.is_pointer_over_egui())
                && let Some(FortTarget::Mount(slot)) = ui.hovered
            {
                weapon_details(ctx, battle, ui, battle.mounts[slot]);
            }
            back.then_some(Action::Results)
        }
    }
}

fn panel(ctx: &egui::Context, battle: &Battle, ui: &mut Interface, elapsed: f32) -> Option<Action> {
    let vp = ctx.content_rect();
    let compact = mobile::compact(vp);
    let inset = if compact { mobile::INSET } else { 22. };
    let margin = if compact { 10 } else { 18 };
    let available = (vp.size() - egui::Vec2::splat(2. * inset)).min(RESULTS_MAX_SIZE);
    let size =
        (available - egui::Vec2::splat(2. * f32::from(margin) + 2.)).max(egui::Vec2::splat(1.));
    let button_height = if compact { mobile::TAP_HEIGHT } else { 42. };
    let gap = if compact { 6. } else { 10. };
    let final_night = battle
        .night_reports()
        .iter()
        .rev()
        .find(|report| report.night == battle.night);
    const TITLE_START: f32 = 0.18;
    let dim = (elapsed / 0.34).clamp(0., 1.);
    let opacity = ((elapsed - TITLE_START) / (RESULTS_READY - TITLE_START)).clamp(0., 1.);
    let edge = match battle.local_side {
        Side::Outpost => WALL_DANGER,
        Side::Hive => ACCENT,
    };
    let id = Id::new("match-results");
    egui::Modal::new(id)
        .area(egui::Modal::default_area(id).fade_in(false))
        .frame(egui::Frame::NONE)
        .backdrop_color(Color32::from_black_alpha((dim * 168.).round() as u8))
        .show(ctx, |view| {
            view.set_opacity(opacity);
            window_frame()
                .stroke(Stroke::new(1., edge.gamma_multiply(0.45)))
                .inner_margin(egui::Margin::same(margin))
                .shadow(egui::Shadow {
                    offset: [0, 10],
                    blur: 32,
                    spread: 0,
                    color: Color32::from_black_alpha(170),
                })
                .show(view, |view| {
                    view.set_width(size.x);
                    view.set_max_height(size.y);
                    view.spacing_mut().item_spacing.y = gap;
                    // Leave room for both touch targets when the damage cards stack.
                    let min_report_height = 2. * (mobile::TAP_HEIGHT + 8.) + 12.;
                    let banner_height = (size.x / 3.)
                        .min(size.y * 0.4)
                        .min((size.y - button_height - 2. * gap - min_report_height).max(1.));
                    banner(view, ui, battle, vec2(size.x, banner_height), compact);
                    if let Some(report) = final_night {
                        let report_height = (view.available_height() - button_height - gap).max(0.);
                        report::details(view, report, ui, compact, report_height);
                    } else {
                        view.colored_label(MUTED, "Night report unavailable.");
                    }
                    let enabled = elapsed >= RESULTS_READY;
                    let can_retry = ui.can_retry_night(battle);
                    let prefer_retry = can_retry && battle.local_side == Side::Outpost;
                    let buttons = [
                        ("Replay", Action::Replay, true, !prefer_retry),
                        ("Retry", Action::Retry, can_retry, prefer_retry),
                        ("Spectate", Action::Spectate, true, false),
                        ("Main menu", Action::MainMenu, true, battle.lan),
                    ];
                    let buttons = if battle.lan { &buttons[2..] } else { &buttons };
                    view.with_layout(egui::Layout::right_to_left(egui::Align::Center), |view| {
                        view.set_height(button_height);
                        let spacing = if compact { 4. } else { 8. };
                        view.spacing_mut().item_spacing.x = spacing;
                        let width = ((size.x + spacing) / buttons.len() as f32 - spacing).min(156.);
                        let text_size = if compact { 14. } else { 16. };
                        let mut clicked = None;
                        for &(label, choice, available, primary) in buttons {
                            if action(
                                view,
                                label,
                                enabled && available,
                                primary,
                                width,
                                button_height,
                                text_size,
                            ) {
                                clicked = Some(choice);
                            }
                        }
                        clicked
                    })
                    .inner
                })
                .inner
        })
        .inner
}

fn banner(view: &mut egui::Ui, ui: &Interface, battle: &Battle, size: egui::Vec2, compact: bool) {
    let (rect, response) = view.allocate_exact_size(size, egui::Sense::hover());
    let side = battle.local_side;
    let (title, label) = match side {
        Side::Outpost => ("DEFEAT", "Defeat"),
        Side::Hive => ("VICTORY", "Hive victory"),
    };
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Label,
            true,
            format!("{label} · Night {}", battle.night),
        )
    });
    let painter = view.painter().with_clip_rect(rect);
    cover(&painter, rect, ui.result_art[side.index()], 1.);
    painter.rect_filled(rect, 0, Color32::from_black_alpha(32));

    let scale = if compact { 0.72 } else { 1. };
    let padding = vec2(13., 6.) * scale;
    let number = painter.layout_no_wrap(
        battle.night.to_string(),
        FontId::proportional(28. * scale),
        INK,
    );
    let tag_size = number.size() + vec2(32., 0.) * scale + 2. * padding;
    let tag = Align2::RIGHT_BOTTOM.align_size_within_rect(tag_size, rect.shrink(10. * scale));
    painter.rect_filled(tag, 5, Color32::from_black_alpha(205));
    status::status_icon(
        &painter,
        tag.left_center() + vec2(24. * scale, 0.),
        &status::StatusIcon::Night,
        1.35 * scale,
    );
    painter.galley(tag.min + padding + vec2(32. * scale, 0.), number, INK);

    let mut bounds = vec2((size.x * 0.62).min(440.), size.y * 0.49);
    if tag.top() < rect.center().y + bounds.y / 2. + 4. {
        bounds.x = bounds
            .x
            .min(2. * (tag.left() - rect.center().x - 4.).max(1.));
    }
    paint_wordmark(
        &painter,
        rect.center(),
        title,
        ui.result_wordmarks[side.index()].map(|(texture, size)| (texture, vec2(size.x, size.y))),
        bounds,
    );
}

fn spectator_bar(ctx: &egui::Context, touch: bool) -> bool {
    egui::Area::new(Id::new("spectator-bar"))
        .anchor(Align2::CENTER_BOTTOM, [0., -PAD])
        .fade_in(false)
        .show(ctx, |view| {
            window_frame()
                .inner_margin(egui::Margin::symmetric(13, 9))
                .show(view, |view| {
                    view.horizontal(|view| {
                        view.vertical(|view| {
                            view.set_max_width((ctx.content_rect().width() - 185.).min(290.));
                            view.label(
                                RichText::new("Spectating").size(16.).color(ACCENT).strong(),
                            );
                            view.label(
                                RichText::new(if touch {
                                    "Tap an enemy or weapon to inspect."
                                } else {
                                    "Hover over enemies or weapons to inspect them."
                                })
                                .size(12.)
                                .color(MUTED),
                            );
                        });
                        view.add_space(10.);
                        action(view, "View results", true, false, 111., 34., 14.)
                    })
                    .inner
                })
                .inner
        })
        .inner
}

fn weapon_details(ctx: &egui::Context, battle: &Battle, ui: &Interface, mount: Mount) {
    let Some(gun) = mount.gun else {
        return;
    };
    let spec = battle.gun_spec(gun);
    let supply_label = if gun == Gun::Flamethrower {
        "Fuel per flame burst"
    } else {
        "Ammo per shot"
    };
    let supply = mount.shot_supply(&spec).to_string();
    let interval = mount.shot_interval(gun, &spec);
    let focus = if interval.is_none() {
        Rate::Hold.name()
    } else if gun == Gun::HeavyMachineGun {
        mount.anti_air_mode.name()
    } else {
        mount.target_priority(gun).name()
    };
    let (firing_label, firing_value) = if gun == Gun::Flamethrower {
        let value = if interval.is_none() {
            Rate::Hold.name().to_owned()
        } else {
            format!("{:.1}× range", mount.flame_range_multiplier())
        };
        ("Flame power", value)
    } else if matches!(gun, Gun::Artillery | Gun::HeavyMachineGun) {
        let value = interval.map_or_else(
            || Rate::Hold.name().to_owned(),
            |interval| format!("{:.0}", interval.recip()),
        );
        ("Shots per second", value)
    } else if gun.fires_salvos() {
        let count = mount.shots_per_salvo(&spec);
        let value = if interval.is_none() {
            Rate::Hold.name().to_owned()
        } else {
            count.to_string()
        };
        let label = if gun == Gun::Missile {
            "Missiles per salvo"
        } else {
            "Shells per salvo"
        };
        (label, value)
    } else {
        let value = interval.map_or_else(
            || Rate::Hold.name().to_owned(),
            |interval| format!("{interval:.2}s"),
        );
        ("Firing interval", value)
    };
    let contents = |view: &mut egui::Ui| {
        view.style_mut().interaction.selectable_labels = false;
        view.horizontal(|view| {
            let (rect, _) = view.allocate_exact_size(vec2(48., 48.), egui::Sense::hover());
            row_surface(view.painter(), rect, true, false);
            gun_icon(
                view.painter(),
                rect.center(),
                Some(gun),
                &ui.gun_textures,
                40.,
            );
            view.vertical(|view| {
                view.label(RichText::new(spec.name).size(19.).strong());
                view.label(
                    RichText::new(format!("Level {} · {}", battle.gun_level(gun), focus))
                        .color(ACCENT),
                );
            });
        });
        view.separator();
        view.columns(2, |columns| {
            stat(
                &mut columns[0],
                if gun == Gun::Flamethrower {
                    "Flame damage"
                } else {
                    "Damage per shot"
                },
                format!(
                    "{:.1}",
                    mount.weapon_damage(&spec) * battle.weapon_damage_bonus(gun.damage_kind())
                ),
                16.,
            );
            stat(&mut columns[1], firing_label, firing_value, 16.);
        });
        view.add_space(5.);
        view.columns(2, |columns| {
            stat(
                &mut columns[0],
                "Range",
                format!(
                    "{:.0} m",
                    world_to_meters(mount.weapon_range(&spec, battle.weapon_range_bonus()))
                ),
                16.,
            );
            stat(&mut columns[1], supply_label, supply, 16.);
        });
    };
    if ui.touch_input {
        super::bottom_details(ctx, "touch-spectator-weapon", 246., contents);
    } else {
        egui::Popup::new(
            Id::new("spectator-weapon-details"),
            ctx.clone(),
            egui::PopupAnchor::Pointer,
            egui::LayerId::background(),
        )
        .kind(egui::PopupKind::Tooltip)
        .interactable(false)
        .sense(egui::Sense::hover())
        .gap(14.)
        .width(246.)
        .frame(window_frame().inner_margin(egui::Margin::same(12)))
        .show(|view| {
            view.set_width(246.);
            contents(view);
        });
    }
}

fn stat(view: &mut egui::Ui, label: &str, value: String, size: f32) {
    view.label(RichText::new(label).size(12.).color(MUTED));
    view.label(RichText::new(value).size(size).color(INK).strong());
}

#[cfg(test)]
#[test]
fn results_offer_the_right_actions_for_each_side_in_solo_and_lan() {
    for (side, practice, lan, checkpoint) in [
        (Side::Outpost, true, false, true),
        (Side::Outpost, false, false, true),
        (Side::Outpost, false, false, false),
        (Side::Outpost, false, true, false),
        (Side::Hive, false, false, true),
        (Side::Hive, false, false, false),
        (Side::Hive, false, true, false),
    ] {
        let ctx = egui::Context::default();
        let mut interface = Interface::default();
        let mut battle = if practice {
            Battle::new(true)
        } else {
            Battle::siege(side)
        };
        battle.lan = lan;
        if checkpoint {
            interface.begin_night(&mut battle);
        }
        battle.phase = crate::combat::Phase::Lost;
        interface.match_end = Some(MatchEnd::Results {
            elapsed: RESULTS_READY,
        });
        let mut frame = |events| {
            let mut clicked = None;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        vec2(760., 570.),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| clicked = draw(ui.ctx(), &battle, &mut interface),
            );
            output.textures_delta.clear();
            (output, clicked)
        };
        // The centered modal needs to settle at its measured size before clicking it.
        frame(vec![]);
        frame(vec![]);
        let (output, _) = frame(vec![]);
        let label_position = |label| {
            output.shapes.iter().find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.text() == label => {
                    Some(text.pos + text.galley.size() / 2.)
                }
                _ => None,
            })
        };
        assert_eq!(label_position("Retry").is_some(), !lan);
        assert!(label_position("Night Report").is_none());
        assert_eq!(label_position("Replay").is_some(), !lan);
        assert!(label_position("Main menu").is_some());
        assert!(label_position("Spectate").is_some());
        for (label, expected) in [
            ("Main menu", Some(Action::MainMenu)),
            ("Spectate", Some(Action::Spectate)),
            ("Retry", checkpoint.then_some(Action::Retry)),
            ("Replay", Some(Action::Replay)),
        ] {
            let Some(pos) = label_position(label) else {
                continue;
            };
            let button = |pressed| egui::Event::PointerButton {
                pos,
                pressed,
                button: egui::PointerButton::Primary,
                modifiers: egui::Modifiers::NONE,
            };
            frame(vec![egui::Event::PointerMoved(pos)]);
            frame(vec![button(true)]);
            let (_, clicked) = frame(vec![button(false)]);
            assert_eq!(
                clicked, expected,
                "{label} with side={side:?}, practice={practice}, LAN={lan}"
            );
        }
    }
}

#[cfg(test)]
#[test]
fn siege_results_display_the_final_night_for_both_sides() {
    for side in Side::ALL {
        check_final_report(side);
    }
}

#[cfg(test)]
fn check_final_report(side: Side) {
    use crate::combat::Phase;

    let mut battle = Battle::siege(side);
    for _ in 0..2 {
        battle.start_night();
        let hive = battle.hive.as_mut().unwrap();
        hive.spawned = hive.wave.len();
        battle.tick(battle.duration);
    }
    battle.phase = Phase::Lost;
    battle.night = 2;
    battle.hive.as_mut().unwrap().soldier_kills = 4;

    for size in [
        vec2(1360., 850.),
        vec2(731., 354.),
        vec2(613., 433.),
        vec2(390., 740.),
        vec2(300., 280.),
    ] {
        let ctx = egui::Context::default();
        let viewport = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
        let texture = egui::TextureId::User(42);
        let wordmark = egui::TextureId::User(43);
        let mut interface = Interface::default();
        interface.match_end = Some(MatchEnd::Results {
            elapsed: RESULTS_READY,
        });
        interface.result_art[side.index()] = Some((texture, bevy::math::vec2(1920., 640.)));
        interface.result_wordmarks[side.index()] = Some((wordmark, bevy::math::vec2(1040., 326.)));
        // The final report should select Night 2 even if Night 1 was selected during the day.
        interface.report_night = Some(1);
        let mut frame = || {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(viewport),
                    ..Default::default()
                },
                |ui| {
                    draw(ui.ctx(), &battle, &mut interface);
                },
            );
            output.textures_delta.clear();
            output
        };
        frame();
        frame();
        let output = frame();
        let panel = ctx
            .memory(|memory| memory.area_rect(Id::new("match-results")))
            .unwrap();
        assert!(
            viewport.contains_rect(panel),
            "{panel:?} exceeds {viewport:?}"
        );
        let image_bounds = |texture| {
            output
                .shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::Shape::Mesh(mesh) if mesh.texture_id == texture => {
                        Some(mesh.calc_bounds())
                    }
                    _ => None,
                })
                .unwrap()
        };
        let banner = image_bounds(texture);
        assert!(banner.width() > panel.width() * 0.9);
        let label = |name| {
            output
                .shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::Shape::Text(text) if text.galley.text() == name => {
                        let rect = text.visual_bounding_rect();
                        clipped.clip_rect.contains_rect(rect).then_some(rect)
                    }
                    _ => None,
                })
        };
        let title = image_bounds(wordmark);
        let night = label("2").unwrap();
        assert!(banner.contains_rect(title));
        assert!(title.center().distance(banner.center()) < 1.);
        assert!(banner.contains_rect(night));
        assert!(night.left() > banner.center().x && night.top() > banner.center().y);
        assert!(!title.intersects(night));
        assert!(label("Night 2").is_none());
        assert!(label("Enemies killed  4").is_none());
        assert!(label("Night Report").is_none());
        let actions = ["Main menu", "Spectate", "Retry", "Replay"];
        let buttons = actions.map(|name| label(name).unwrap());
        for heading in ["Brood damage", "Outpost damage"] {
            let damage = label(heading).unwrap();
            assert!(banner.bottom() < damage.top() && damage.bottom() < buttons[0].top());
        }
        assert!(
            buttons
                .windows(2)
                .all(|pair| pair[0].right() < pair[1].left())
        );
        assert!(label("Night 1").is_none());
        if size.x == 1360. {
            assert!(label("Machine gun").is_some());
            assert!(label("Soldier rifle").is_some());
        }
    }
}

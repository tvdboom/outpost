use bevy_egui::egui::{self, Align2, Color32, Id, RichText, Stroke, vec2};

use super::{PAD, WALL_DANGER, draw_enemy_details, gun_icon, row_surface};
use crate::{
    battle::{Battle, EnemyState, Gun, Mount, Rate, world_to_meters},
    fort::FortTarget,
    interface::{ACCENT, DEFEAT_READY, DefeatView, INK, Interface, MUTED, action, window_frame},
};

pub(super) enum Action {
    Spectate,
    Results,
    Retry,
    MainMenu,
}

pub(super) fn draw(ctx: &egui::Context, battle: &Battle, ui: &Interface) -> Option<Action> {
    if ui.gameplay_blocked() {
        return None;
    }
    match ui.defeat? {
        DefeatView::Results { elapsed } => results(ctx, battle, elapsed),
        DefeatView::Spectating => {
            let back = spectator_bar(ctx, ui.touch_input);
            if (ui.touch_input || !ctx.is_pointer_over_egui())
                && !draw_enemy_details(ctx, battle, ui)
                && let Some(FortTarget::Mount(slot)) = ui.hovered
            {
                weapon_details(ctx, battle, ui, battle.mounts[slot]);
            }
            back.then_some(Action::Results)
        }
    }
}

fn results(ctx: &egui::Context, battle: &Battle, elapsed: f32) -> Option<Action> {
    let vp = ctx.content_rect();
    let width = (vp.width() - 2. * crate::mobile::INSET - 34.).min(420.);
    const TITLE_START: f32 = 0.18;
    let dim = (elapsed / 0.34).clamp(0., 1.);
    let opacity = ((elapsed - TITLE_START) / (DEFEAT_READY - TITLE_START)).clamp(0., 1.);
    let id = Id::new("defeat-results");
    egui::Modal::new(id)
        .area(egui::Modal::default_area(id).fade_in(false))
        .frame(egui::Frame::NONE)
        .backdrop_color(Color32::from_black_alpha((dim * 118.).round() as u8))
        .show(ctx, |view| {
            view.set_opacity(opacity);
            window_frame()
                .fill(Color32::from_rgb(27, 24, 23))
                .stroke(Stroke::new(1., Color32::from_rgb(116, 77, 65)))
                .inner_margin(egui::Margin::same(if crate::mobile::compact(vp) {
                    16
                } else {
                    26
                }))
                .shadow(egui::Shadow {
                    offset: [0, 10],
                    blur: 32,
                    spread: 0,
                    color: Color32::from_black_alpha(170),
                })
                .show(view, |view| {
                    view.set_width(width);
                    let (stripe, _) = view.allocate_exact_size(vec2(48., 3.), egui::Sense::hover());
                    view.painter().rect_filled(stripe, 1, WALL_DANGER);
                    view.add_space(4.);
                    view.label(RichText::new("Defeat").size(49.).color(INK).strong());
                    if !battle.guards.is_empty() {
                        let breach = battle.enemies.iter().find_map(|enemy| match enemy.state {
                            EnemyState::Breach { tile, .. } if enemy.inside_breach() => {
                                Some(["north", "east", "south", "west"][tile.side()])
                            }
                            _ => None,
                        });
                        let summary = breach.map_or_else(
                            || "The infected breached the outpost.".to_owned(),
                            |side| format!("The infected breached the {side} wall."),
                        );
                        view.label(RichText::new(summary).size(17.).color(MUTED));
                    }
                    view.add_space(13.);
                    view.separator();
                    view.add_space(6.);
                    view.columns(2, |columns| {
                        stat(
                            &mut columns[0],
                            "Night reached",
                            battle.night.to_string(),
                            24.,
                        );
                        stat(
                            &mut columns[1],
                            "Total kills",
                            battle.kills.to_string(),
                            24.,
                        );
                    });
                    view.add_space(10.);
                    view.separator();
                    view.add_space(13.);
                    let enabled = elapsed >= DEFEAT_READY;
                    view.horizontal(|view| {
                        view.spacing_mut().item_spacing.x = 8.;
                        let width = if battle.practice {
                            (width - 16.) / 3.
                        } else {
                            (width - 8.) / 2.
                        };
                        let spectate = action(view, "Spectate", enabled, false, width, 42., 16.);
                        let retry = battle.practice
                            && action(view, "Try again", enabled, false, width, 42., 16.);
                        let home = action(view, "Main menu", enabled, false, width, 42., 16.);
                        if spectate {
                            Some(Action::Spectate)
                        } else if retry {
                            Some(Action::Retry)
                        } else {
                            home.then_some(Action::MainMenu)
                        }
                    })
                    .inner
                })
                .inner
        })
        .inner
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
    let (supply_label, supply) = if gun == Gun::Flamethrower {
        (
            "Fuel per second",
            format!(
                "{:.1} fuel",
                spec.flame_fuel_per_second(mount.flame_power())
            ),
        )
    } else {
        (
            "Supply per shot",
            format!("{} ammo", mount.shot_supply(&spec)),
        )
    };
    let (firing_label, firing_value) = if gun == Gun::Flamethrower {
        let value = if mount.flame_power() == 0 {
            Rate::Hold.name().to_owned()
        } else {
            format!("{:.1}× range", mount.flame_range_multiplier())
        };
        ("Flame power", value)
    } else if gun == Gun::Artillery {
        let speed = mount.firing_speed(&spec, gun.max_firing_speed().unwrap());
        let value = if speed == 0. {
            Rate::Hold.name().to_owned()
        } else {
            format!("{speed:.0}")
        };
        ("Shots per second", value)
    } else if gun.fires_salvos() {
        let count = mount.shots_per_salvo(&spec);
        let value = if count == 0 {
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
        let value = mount.shot_interval(gun, &spec).map_or_else(
            || Rate::Hold.name().to_owned(),
            |interval| format!("{interval:.2} s"),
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
                    RichText::new(format!(
                        "Level {} · {}",
                        battle.gun_level(gun),
                        mount.target_priority(gun).name()
                    ))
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
                format!("{:.1}", spec.damage),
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
        super::touch_details(ctx, "touch-spectator-weapon", 246., contents);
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
fn retry_is_only_available_after_a_practice_loss() {
    for practice in [false, true] {
        let ctx = egui::Context::default();
        let battle = Battle::new(practice);
        let frame = |events| {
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
                |ui| clicked = results(ui.ctx(), &battle, DEFEAT_READY),
            );
            output.textures_delta.clear();
            (output, clicked)
        };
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
        let retry = label_position("Try again");
        assert_eq!(retry.is_some(), practice);
        let pos = retry.unwrap_or_else(|| label_position("Spectate").unwrap());
        let button = |pressed| egui::Event::PointerButton {
            pos,
            pressed,
            button: egui::PointerButton::Primary,
            modifiers: egui::Modifiers::NONE,
        };
        frame(vec![egui::Event::PointerMoved(pos), button(true)]);
        let (_, clicked) = frame(vec![button(false)]);
        assert!(matches!(
            (practice, clicked),
            (true, Some(Action::Retry)) | (false, Some(Action::Spectate))
        ));
    }
}

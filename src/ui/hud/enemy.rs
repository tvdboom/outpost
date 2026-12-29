use bevy_egui::egui::{self, Color32, Id, Rect, RichText, TextureId};
#[cfg(test)]
use egui::Pos2;

use super::{
    Glyph, day_panel_transform, glyph, glyph_widget, hud_transform, icon_button, inspector_bounds,
    inspector_panel,
};
use crate::{
    combat::{Battle, Enemy, EnemySpec, Kind, Phase, world_to_meters},
    hive::{Approach, AssaultMemory, AssaultPhase, Side, Trait, WaveOrder},
    ui::{
        interface::{
            ACCENT, INK, Interface, MUTED, brood_portrait_uv, scrollbar_cursor, window_frame,
        },
        mobile,
    },
};

const WIDTH: f32 = 284.;
pub(super) const OVERVIEW_MAX_WIDTH: f32 = 920.;
pub(super) const OVERVIEW_MARGIN: i8 = 13;
pub(super) const PORTRAIT_SIZE: f32 = 84.;
const TACTICAL_GREEN: Color32 = Color32::from_rgb(167, 193, 128);
pub(super) const STAT_FONT: f32 = 12.;

pub(super) fn overview(
    ctx: &egui::Context,
    vp: Rect,
    ui: &mut Interface,
    battle: &Battle,
) -> egui::Response {
    let phase = battle.phase;
    let side = battle.local_side;
    let solo_night = (battle.solo_opponent() == Some(Side::Hive)).then_some(battle.night);
    let id = Id::new("enemy-overview");
    let transform = if phase == Phase::Night && !mobile::compact(vp) && !ui.touch_input {
        hud_transform(vp)
    } else {
        day_panel_transform(vp, phase, ui.touch_input)
    };
    inspector_panel(
        ctx,
        inspector_bounds(vp, phase),
        transform,
        id,
        OVERVIEW_MAX_WIDTH,
        OVERVIEW_MARGIN,
        |view| {
            if overview_heading(view, vp, "Enemies", Glyph::Ant) {
                ui.enemy_overview_open = false;
            }
            let output = egui::ScrollArea::vertical()
                .id_salt("enemy-list")
                .max_height(view.available_height())
                .auto_shrink([false, false])
                .show(view, |view| {
                    view.style_mut().interaction.selectable_labels = false;
                    view.spacing_mut().item_spacing = egui::vec2(12., 6.);
                    if battle.lan
                        && side == Side::Outpost
                        && let Some(hive) = &battle.hive
                    {
                        hive_memory(view, &hive.memory);
                    }
                    let mut kinds = Kind::HIVE;
                    kinds.sort_by_key(|kind| kind.difficulty_level());
                    let mut level = None;
                    for kind in kinds {
                        let enemy_level = kind.difficulty_level();
                        if level != Some(enemy_level) {
                            view.add_space(5.);
                            view.label(
                                RichText::new(format!("Level {enemy_level}"))
                                    .size(15.)
                                    .strong()
                                    .color(ACCENT),
                            );
                            level = Some(enemy_level);
                        }
                        overview_entry(view, kind, ui.brood_texture, side, solo_night);
                        view.separator();
                    }
                });
            scrollbar_cursor(view, output);
        },
    )
}

// Show the human defender the same history the solo defender can see.
// The Hive's uncommitted orders are private.
fn hive_memory(view: &mut egui::Ui, memory: &AssaultMemory) {
    let directions = Approach::ALL.map(|side| memory.direction_bonus(side));
    if directions == [0; Approach::ALL.len()] {
        return;
    }
    view.label(
        RichText::new("Hive memory")
            .size(15.)
            .strong()
            .color(ACCENT),
    );
    view.colored_label(
        MUTED,
        "Brood deal more damage per hit when the Hive repeats these choices.",
    );
    view.horizontal_wrapped(|view| {
        for (name, bonus) in Approach::NAMES.into_iter().zip(directions) {
            if bonus > 0 {
                view.colored_label(INK, format!("{name} +{bonus}%"));
            }
        }
    });
    for phase in AssaultPhase::ALL {
        if let Some((formation, tactic)) = memory.last_tactics(phase) {
            view.horizontal_wrapped(|view| {
                view.colored_label(MUTED, phase.name());
                for order in [WaveOrder::Formation(formation), WaveOrder::Tactic(tactic)] {
                    let bonus = memory.tactic_bonus(phase, order);
                    if bonus > 0 {
                        view.colored_label(INK, format!("{} +{bonus}%", order.spec().name));
                    }
                }
            });
        }
    }
    view.separator();
}

pub(super) fn overview_heading(view: &mut egui::Ui, vp: Rect, title: &str, icon: Glyph) -> bool {
    let close = view
        .horizontal(|view| {
            glyph_widget(view, icon, ACCENT, 25.);
            view.label(RichText::new(title).size(22.).strong());
            view.with_layout(egui::Layout::right_to_left(egui::Align::Center), |view| {
                let size = if mobile::compact(vp) {
                    mobile::TAP_HEIGHT
                } else {
                    30.
                };
                icon_button(view, Glyph::Close, "Close  [E / S / Esc]", size)
            })
            .inner
        })
        .inner;
    view.add_space(3.);
    view.separator();
    close
}

fn overview_entry(
    view: &mut egui::Ui,
    kind: Kind,
    texture: Option<TextureId>,
    side: Side,
    solo_night: Option<u32>,
) {
    let spec = kind.spec();
    let boss = kind == Kind::CrownTarantula;
    let stats = solo_night.map_or_else(|| kind.stats(boss), |night| kind.solo_stats(boss, night));
    profile(view, kind, boss, texture, side, |view| {
        combat_stats(
            view,
            &spec,
            stats.health,
            stats.damage,
            stats.armor,
            STAT_FONT,
        );
    });
}

fn profile(
    view: &mut egui::Ui,
    kind: Kind,
    boss: bool,
    texture: Option<TextureId>,
    side: Side,
    stats: impl FnOnce(&mut egui::Ui),
) {
    let brood = kind.brood();
    let identity = |view: &mut egui::Ui| {
        view.horizontal_top(|view| {
            portrait(view, kind, texture);
            view.vertical(|view| {
                view.label(RichText::new(brood.name).size(20.).strong());
                view.add(
                    egui::Label::new(RichText::new(brood.description).size(14.).color(MUTED))
                        .wrap(),
                );
            });
        });
    };
    let statistics = |view: &mut egui::Ui| {
        view.label(RichText::new("Statistics").size(12.).strong().color(MUTED));
        stats(view);
    };
    let notes = |view: &mut egui::Ui| tactical_notes(view, kind, boss, side);
    let width = view.available_width();
    if width >= 665. {
        let stats_width = 216.;
        let notes_width = (width * 0.29).clamp(190., 250.);
        let gap = view.spacing().item_spacing.x;
        view.horizontal_top(|view| {
            let identity_width = width - stats_width - notes_width - 2. * gap;
            view.allocate_ui_with_layout(
                egui::vec2(identity_width, 0.),
                egui::Layout::top_down(egui::Align::Min),
                |view| {
                    view.set_width(identity_width);
                    identity(view);
                },
            );
            view.allocate_ui_with_layout(
                egui::vec2(stats_width, 0.),
                egui::Layout::top_down(egui::Align::Min),
                |view| {
                    view.set_width(stats_width);
                    statistics(view);
                },
            );
            view.vertical(notes);
        });
    } else {
        identity(view);
        view.add_space(4.);
        statistics(view);
        view.add_space(4.);
        notes(view);
    }
}

pub(super) fn draw_selected(
    ctx: &egui::Context,
    enemy: &Enemy,
    texture: Option<TextureId>,
    side: Side,
) {
    super::bottom_details(ctx, "selected-enemy-details", 790., |view| {
        view.style_mut().interaction.selectable_labels = false;
        view.spacing_mut().item_spacing = egui::vec2(12., 6.);
        profile(view, enemy.kind, enemy.boss, texture, side, |view| {
            level(view, enemy);
            health(view, enemy);
            live_stats(view, enemy);
        });
    });
}

fn level(view: &mut egui::Ui, enemy: &Enemy) {
    view.label(
        RichText::new(format!("Level {}", enemy.kind.difficulty_level()))
            .size(13.)
            .color(ACCENT),
    );
}

fn health(view: &mut egui::Ui, enemy: &Enemy) {
    let health = compact_stat(enemy.life.ceil());
    let max_health = compact_stat(enemy.max_life.ceil());
    view.add(
        egui::ProgressBar::new(enemy.life / enemy.max_life)
            .desired_height(19.)
            .corner_radius(2)
            .fill(Color32::from_rgb(170, 53, 49))
            .text(
                RichText::new(format!("{health} / {max_health}"))
                    .size(12.)
                    .strong()
                    .color(Color32::WHITE),
            ),
    );
    if enemy.mutation > 1 {
        view.label(RichText::new(format!("Mutation level {}", enemy.mutation)).size(13.));
    }
}

fn live_stats(view: &mut egui::Ui, enemy: &Enemy) {
    let spec = enemy.kind.spec();
    combat_stats(
        view,
        &spec,
        enemy.max_life,
        enemy.strike_damage(),
        enemy.kind.armor(enemy.boss),
        STAT_FONT,
    );
}

pub(super) fn draw(ctx: &egui::Context, enemy: &Enemy, texture: Option<TextureId>, side: Side) {
    egui::Popup::new(
        Id::new("enemy-details"),
        ctx.clone(),
        egui::PopupAnchor::Pointer,
        egui::LayerId::background(),
    )
    .kind(egui::PopupKind::Tooltip)
    .interactable(false)
    .sense(egui::Sense::hover())
    .gap(14.)
    .width(WIDTH)
    .frame(window_frame().inner_margin(egui::Margin::same(12)))
    .show(|view| {
        view.set_width(WIDTH);
        view.style_mut().interaction.selectable_labels = false;
        view.spacing_mut().item_spacing = egui::vec2(12., 6.);
        view.horizontal(|view| {
            portrait(view, enemy.kind, texture);
            view.vertical(|view| {
                view.label(RichText::new(enemy.kind.brood().name).size(20.).strong());
                level(view, enemy);
                health(view, enemy);
            });
        });
        view.separator();
        live_stats(view, enemy);
        view.separator();
        tactical_notes(view, enemy.kind, enemy.boss, side);
    });
}

fn portrait(view: &mut egui::Ui, kind: Kind, texture: Option<TextureId>) {
    if let Some(texture) = texture {
        view.add(
            egui::Image::new((texture, egui::Vec2::splat(PORTRAIT_SIZE)))
                .uv(brood_portrait_uv(kind))
                .corner_radius(5),
        );
    }
}

pub(crate) fn stat(
    view: &mut egui::Ui,
    icon: Glyph,
    value: &str,
    description: &str,
    font_size: f32,
) {
    let icon_size = font_size + 4.;
    let text_offset = icon_size + 2.;
    let text =
        view.painter()
            .layout_no_wrap(value.to_owned(), egui::FontId::proportional(font_size), INK);
    let (rect, response) = view.allocate_exact_size(
        egui::vec2(text_offset + text.size().x, icon_size.max(text.size().y)),
        egui::Sense::hover(),
    );
    let left = rect.left_center();
    glyph(
        view.painter(),
        left + egui::vec2(icon_size / 2., 0.),
        icon,
        ACCENT,
        icon_size / 21.,
    );
    let text_pos = left + egui::vec2(text_offset, -text.size().y * 0.5);
    view.painter().galley(text_pos, text, INK);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Label,
            true,
            format!("{description} {value}"),
        )
    });
    response.on_hover_text(description);
}

fn compact_stat(value: f32) -> String {
    if value < 1000. {
        return format!("{value:.0}");
    }
    // Round to the nearest hundred, rounding exact halfway values down.
    let thousands = (value / 100. - 0.5).ceil() / 10.;
    format!("{thousands}K")
}

pub(crate) fn combat_stats(
    view: &mut egui::Ui,
    spec: &EnemySpec,
    health: f32,
    strike_damage: f32,
    armor: f32,
    font_size: f32,
) {
    let health = health.ceil();
    let damage_per_second = strike_damage / spec.interval;
    let armor_percent = armor * 100.;
    let meters_per_second = world_to_meters(spec.speed);
    view.horizontal_wrapped(|view| {
        view.spacing_mut().item_spacing.x = 6.;
        stat(
            view,
            Glyph::Health,
            &compact_stat(health),
            "Health",
            font_size,
        );
        stat(
            view,
            Glyph::Damage,
            &compact_stat(damage_per_second),
            "Damage per second",
            font_size,
        );
        stat(
            view,
            Glyph::Shield,
            &format!("{armor_percent:.0}%"),
            "Armor",
            font_size,
        );
        stat(
            view,
            Glyph::Speed,
            &format!("{meters_per_second:.1}"),
            "Base movement speed",
            font_size,
        );
    });
}

pub(crate) fn tactical_notes(view: &mut egui::Ui, kind: Kind, boss: bool, side: Side) {
    let (threat_color, counter_color) = match side {
        Side::Hive => (TACTICAL_GREEN, ACCENT),
        Side::Outpost => (ACCENT, TACTICAL_GREEN),
    };
    let threat = match kind.ability() {
        Trait::Ground if kind.hatch_count() > 1 => "Swarm attacker",
        Trait::Ground if boss => Trait::Rally.name(),
        ability => ability.name(),
    };
    let counter = match kind.ability() {
        Trait::Carapace => "Rear attacks and traps bypass the shell.",
        Trait::Mortar => "The acid coating wears off after a few seconds.",
        Trait::Venom => "Long-range attacks can hit from beyond venom range.",
        Trait::Split => "Area-of-effect attacks can hit the brood it releases.",
        Trait::Rally => "Its speed boost ends when the chanter falls.",
        Trait::Winged if kind.has_special_ability(Trait::Transport) => {
            "An early takedown leaves its passengers injured."
        }
        _ if kind.has_special_ability(Trait::Bank) => {
            "It is easier to hit when it steadies to strike."
        }
        _ if kind.has_special_ability(Trait::Passage) => "Burrowers are exposed as they surface.",
        _ if kind.flies() => "Anti-air attacks can reach flying brood.",
        _ if boss || kind.armor(boss) >= 0.30 => "Armor-piercing attacks cut through heavy armor.",
        _ if kind.hatch_count() > 1 => "Area-of-effect attacks are effective against dense groups.",
        _ => "Ranged attacks can hit it before it closes in.",
    };
    view.scope(|view| {
        view.spacing_mut().item_spacing = egui::vec2(6., 2.);
        note(view, "Size", ACCENT, kind.size_class(boss).name());
        note(view, "Threat", threat_color, threat);
        let abilities = kind.special_abilities();
        if !abilities.is_empty() {
            let description = abilities
                .iter()
                .map(|ability| ability.name())
                .collect::<Vec<_>>()
                .join("\n");
            note(view, "Ability", threat_color, &description);
        }
        note(view, "Counter", counter_color, counter);
    });
}

fn caption(text: &str, color: Color32) -> RichText {
    RichText::new(text.to_ascii_uppercase())
        .monospace()
        .size(10.)
        .color(color)
}

fn note(view: &mut egui::Ui, label: &str, color: Color32, text: &str) {
    view.horizontal_top(|view| {
        let caption_size = egui::vec2(50., 17.);
        view.allocate_ui_with_layout(
            caption_size,
            egui::Layout::left_to_right(egui::Align::Center),
            |view| {
                view.set_min_size(caption_size);
                view.add(egui::Label::new(caption(label, color)).extend());
            },
        );
        view.add(egui::Label::new(RichText::new(text).size(13.)).wrap());
    });
}

#[cfg(test)]
#[test]
fn enemy_overview_scrolls_through_all_brood_tiers() {
    let ctx = egui::Context::default();
    let viewport = Rect::from_min_size(Pos2::ZERO, egui::vec2(2040., 1275.));
    let texture = TextureId::User(1);
    let mut ui = Interface::default();
    ui.enemy_overview_open = true;
    ui.brood_texture = Some(texture);
    let mut frame = |events| {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(viewport),
                events,
                ..Default::default()
            },
            |root| {
                let mut battle = Battle::new(false);
                battle.phase = Phase::Night;
                overview(root.ctx(), viewport, &mut ui, &battle);
            },
        );
        output.textures_delta.clear();
        output
    };
    let visible = |shapes: &[egui::epaint::ClippedShape], label: &str| {
        shapes.iter().any(|clipped| {
            matches!(&clipped.shape, egui::Shape::Text(text)
                if text.galley.text() == label
                    && clipped.clip_rect.contains_rect(text.visual_bounding_rect()))
        })
    };

    frame(vec![]);
    let top = frame(vec![egui::Event::PointerMoved(viewport.center())]);
    let id = Id::new("enemy-overview");
    let transform = ctx
        .layer_transform_to_global(egui::LayerId::new(egui::Order::Middle, id))
        .unwrap();
    let panel = transform * ctx.memory(|memory| memory.area_rect(id)).unwrap();
    assert_eq!(
        panel,
        Rect::from_center_size(viewport.center(), egui::vec2(1380., 900.))
    );
    for label in [
        "Enemies",
        "Level 1",
        "Bark ripper",
        Kind::WoodAnt.brood().description,
        "Statistics",
        "51",
        "8",
        "2%",
        "11.0",
        "SIZE",
        "Small",
        "THREAT",
        "COUNTER",
        "Ranged attacks can hit it before it closes in.",
        "Area-of-effect attacks are effective against dense groups.",
    ] {
        assert!(visible(&top.shapes, label), "missing {label}");
    }
    let position = |label| {
        top.shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) if text.galley.text() == label => Some(text.pos),
                _ => None,
            })
            .unwrap()
    };
    let name = position("Bark ripper");
    let description = position(Kind::WoodAnt.brood().description);
    let stats = position("Statistics");
    let size = position("SIZE");
    assert_eq!(name.x, description.x);
    assert!(name.y < description.y);
    assert!(description.x < stats.x && stats.x < size.x);
    for label in [
        "7.0 dmg / 1.18 s",
        "0% armor",
        "7.2 m/s",
        "75 units/s",
        "+2 scrap",
        "Strength ×1.00",
        "Night 1 stats",
        "CROSSING",
        "AURA",
        "Crown tarantula",
    ] {
        assert!(!visible(&top.shapes, label), "unexpected {label}");
    }
    assert!(ctx.tessellate(top.shapes, top.pixels_per_point).iter().any(
        |item| matches!(&item.primitive, egui::epaint::Primitive::Mesh(mesh)
            if mesh.texture_id == texture && !mesh.is_empty())
    ));

    for phase in [
        egui::TouchPhase::Start,
        egui::TouchPhase::Move,
        egui::TouchPhase::End,
    ] {
        frame(vec![egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0., -4000.),
            phase,
            modifiers: egui::Modifiers::NONE,
        }]);
    }
    let bottom = frame(vec![]);
    assert!(visible(&bottom.shapes, "Level 10"));
    assert!(visible(&bottom.shapes, "Crown tarantula"));
    assert!(visible(&bottom.shapes, "ABILITY"));
    assert!(visible(&bottom.shapes, Trait::Web.name()));
    assert!(!visible(&bottom.shapes, "Strength ×10.00"));
    assert!(visible(&bottom.shapes, "Ash shroud"));
    assert!(!visible(&bottom.shapes, "Bark ripper"));

    let close = panel.right_top() + egui::vec2(-29., 29.) * transform.scaling;
    frame(vec![egui::Event::PointerMoved(close)]);
    for pressed in [true, false] {
        frame(vec![egui::Event::PointerButton {
            pos: close,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }]);
    }
    assert!(!ui.enemy_overview_open);
}

#[cfg(test)]
#[test]
fn tactical_notes_align_wrapped_counters_in_both_factions() {
    let counter = "Area-of-effect attacks are effective against dense groups.";
    for side in Side::ALL {
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(egui::RawInput::default(), |view| {
            view.set_width(160.);
            tactical_notes(view, Kind::DustMite, false, side);
        });
        output.textures_delta.clear();
        let text_shape = |label| {
            output
                .shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::Shape::Text(text) if text.galley.text() == label => Some(text),
                    _ => None,
                })
        };
        let left = |label| text_shape(label).unwrap().pos.x;
        assert_eq!(left("SIZE"), left("THREAT"));
        assert_eq!(left("THREAT"), left("COUNTER"));
        assert_eq!(left("Tiny"), left("Swarm attacker"));
        assert_eq!(left("Swarm attacker"), left(counter));
        assert!(text_shape(counter).unwrap().galley.rows.len() > 1);
    }
}

#[cfg(test)]
#[test]
fn tactical_notes_include_every_special_ability() {
    for kind in Kind::HIVE {
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(egui::RawInput::default(), |view| {
            tactical_notes(view, kind, kind == Kind::CrownTarantula, Side::Hive);
        });
        output.textures_delta.clear();
        let labels: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) => Some(text.galley.text()),
                _ => None,
            })
            .collect();
        let abilities = kind.special_abilities();
        assert_eq!(labels.contains(&"ABILITY"), !abilities.is_empty());
        for ability in abilities {
            assert!(labels.iter().any(|label| label.contains(ability.name())));
        }
    }
}

#[cfg(test)]
#[test]
fn compact_statistics_round_to_one_decimal_in_thousands() {
    for (value, label) in [
        (999., "999"),
        (1000., "1K"),
        (1380., "1.4K"),
        (2550., "2.5K"),
        (2551., "2.6K"),
        (20000., "20K"),
    ] {
        assert_eq!(compact_stat(value), label);
    }
}

#[cfg(test)]
#[test]
fn armored_boss_card_wraps_near_the_window_edge() {
    use crate::combat::EnemyState;
    use bevy::prelude::Vec2;

    let boss = Enemy {
        id: 1,
        spawn_night: 0,
        solo_damage: None,
        pos: Vec2::ZERO,
        facing: Vec2::Y,
        life: 13657.,
        max_life: Kind::CrownTarantula.stats(true).health,
        kind: Kind::CrownTarantula,
        mutation: 1,
        adaptations: Default::default(),
        assault_bonus: Default::default(),
        ability_state: Default::default(),
        shielded: false,
        empowered: false,
        haste: false,
        split_released: false,
        boss: true,
        stride: 0.,
        approach: Vec2::NEG_Y,
        detour: None,
        barrier_detour: None,
        damage_flash: 0.,
        slow: 0.,
        burn: 0.,
        fence_contact_time: 0.,
        confusion: None,
        state: EnemyState::Advance,
        death_origin: Default::default(),
    };
    let ctx = egui::Context::default();
    let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(760., 570.));
    let pointer = screen.right_bottom() - egui::vec2(2., 2.);
    let texture = TextureId::User(1);
    for frame in 0..3 {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                time: Some(f64::from(frame) * 0.1),
                events: vec![egui::Event::PointerMoved(pointer)],
                ..Default::default()
            },
            |ui| draw(ui.ctx(), &boss, Some(texture), Side::Outpost),
        );
        output.textures_delta.clear();
        if frame == 2 {
            let labels: Vec<_> = output
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    egui::Shape::Text(text)
                        if clipped.clip_rect.contains_rect(text.visual_bounding_rect()) =>
                    {
                        Some((text.galley.text(), text.visual_bounding_rect().center().y))
                    }
                    _ => None,
                })
                .collect();
            let label_y = |label| {
                labels
                    .iter()
                    .find_map(|&(text, y)| (text == label).then_some(y))
                    .unwrap_or_else(|| panic!("missing {label}"))
            };
            let level_y = label_y("Level 10");
            let health_y = label_y("13.7K / 20K");
            let size_y = label_y("SIZE");
            assert!(level_y < health_y && health_y < size_y);
            assert!(
                !labels
                    .iter()
                    .any(|(label, _)| label.starts_with("Strength"))
            );
            for label in ["20K", "1.1K", "78%", "8.3"] {
                assert!((health_y..size_y).contains(&label_y(label)), "{label}");
                assert!((label_y(label) - label_y("20K")).abs() < 2., "{label}");
            }
            assert!(label_y("Crown tarantula") < level_y);
            assert!(!labels.iter().any(|(label, _)| *label == "BOSS"));
            assert!(size_y < label_y("THREAT") && label_y("THREAT") < label_y("ABILITY"));
            assert!(label_y("ABILITY") < label_y("COUNTER"));
            assert!(label_y(Trait::Web.name()) < label_y("COUNTER"));
            assert!(label_y("Huge") < label_y("THREAT"));
            assert!(label_y("THREAT") < label_y("Armor-piercing attacks cut through heavy armor."));
            assert!(!labels.iter().any(|(label, _)| label.contains("m/s")));
            assert!(!labels.iter().any(|(label, _)| *label == "ILLUMINATED"));
            assert!(
                !labels
                    .iter()
                    .any(|(label, _)| *label == boss.kind.brood().description)
            );
            assert!(
                ctx.tessellate(output.shapes, output.pixels_per_point)
                    .iter()
                    .any(
                        |item| matches!(&item.primitive, egui::epaint::Primitive::Mesh(mesh)
                    if mesh.texture_id == texture && !mesh.is_empty())
                    )
            );
        }
    }
    let card = ctx
        .memory(|memory| memory.area_rect(Id::new("enemy-details")))
        .unwrap();
    assert!(
        screen.contains_rect(card),
        "{card:?} extends outside {screen:?}"
    );
    assert!(card.width() <= WIDTH + 26., "card failed to wrap: {card:?}");
    assert!(!ctx.is_pointer_over_egui());
}

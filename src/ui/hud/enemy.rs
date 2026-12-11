use bevy_egui::egui::{self, Color32, Id, Rect, RichText, TextureId};
#[cfg(test)]
use egui::Pos2;

use super::{Glyph, glyph_widget, icon_button, inspector_panel, stat_with_icon};
use crate::{
    combat::{Enemy, EnemySpec, Kind, world_to_meters},
    ui::{
        interface::{ACCENT, Interface, brood_portrait_uv, scrollbar_cursor, window_frame},
        mobile,
    },
};

const WIDTH: f32 = 284.;
pub(super) const OVERVIEW_MAX_WIDTH: f32 = 920.;
pub(super) const OVERVIEW_MARGIN: i8 = 13;
const PORTRAIT_SIZE: f32 = 84.;
const COUNTER: Color32 = Color32::from_rgb(167, 193, 128);

pub(super) fn overview(ctx: &egui::Context, vp: Rect, ui: &mut Interface, solo_night: Option<u32>) {
    let id = Id::new("enemy-overview");
    inspector_panel(ctx, vp, id, OVERVIEW_MAX_WIDTH, OVERVIEW_MARGIN, |view| {
        view.horizontal(|view| {
            glyph_widget(view, Glyph::Ant, ACCENT, 25.);
            view.label(RichText::new("Enemies").size(22.).strong());
            if let Some(night) = solo_night {
                view.label(RichText::new(format!("Night {night} stats")).size(13.));
            }
            view.with_layout(egui::Layout::right_to_left(egui::Align::Center), |view| {
                let size = if mobile::compact(vp) {
                    mobile::TAP_HEIGHT
                } else {
                    30.
                };
                if icon_button(view, Glyph::Close, "Close  [E / S / Esc]", size) {
                    ui.enemy_overview_open = false;
                }
            });
        });
        view.add_space(3.);
        view.separator();
        let output = egui::ScrollArea::vertical()
            .id_salt("enemy-list")
            .max_height(view.available_height())
            .auto_shrink([false, false])
            .show(view, |view| {
                view.style_mut().interaction.selectable_labels = false;
                view.spacing_mut().item_spacing = egui::vec2(12., 6.);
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
                    overview_entry(view, kind, ui.brood_texture, solo_night);
                    view.separator();
                }
            });
        scrollbar_cursor(view, output);
    });
}

fn overview_entry(
    view: &mut egui::Ui,
    kind: Kind,
    texture: Option<TextureId>,
    solo_night: Option<u32>,
) {
    let spec = kind.spec();
    let boss = kind == Kind::CrownTarantula;
    let stats = kind.stats(boss);
    let (health, damage) = solo_night.map_or((stats.health, stats.damage), |night| {
        crate::hive::solo::brood_health_and_damage(kind, boss, night)
    });
    let identity = |view: &mut egui::Ui| {
        view.horizontal_top(|view| {
            portrait(view, kind, texture);
            view.vertical(|view| {
                view.label(RichText::new(spec.name).size(20.).strong());
                view.horizontal_wrapped(|view| {
                    combat_stats(view, &spec, health, damage, stats.armor);
                });
            });
        });
    };
    if view.available_width() >= 710. {
        view.columns_const(|[left, right]| {
            identity(left);
            tactical_notes(right, kind, boss);
        });
    } else {
        identity(view);
        tactical_notes(view, kind, boss);
    }
}

pub(super) fn draw(ctx: &egui::Context, enemy: &Enemy, texture: Option<TextureId>, touch: bool) {
    let spec = enemy.kind.spec();
    let contents = |view: &mut egui::Ui| {
        view.style_mut().interaction.selectable_labels = false;
        view.spacing_mut().item_spacing = egui::vec2(12., 6.);

        view.horizontal(|view| {
            portrait(view, enemy.kind, texture);
            view.vertical(|view| {
                if enemy.boss {
                    view.label(caption("Boss", ACCENT));
                }
                view.label(RichText::new(spec.name).size(20.).strong());
                let level = enemy.kind.difficulty_level();
                view.label(
                    RichText::new(format!("Level {level}"))
                        .size(13.)
                        .color(ACCENT),
                );
                let health = enemy.life.ceil();
                let max_health = enemy.max_life.ceil();
                view.add(
                    egui::ProgressBar::new(enemy.life / enemy.max_life)
                        .desired_height(19.)
                        .corner_radius(2)
                        .fill(Color32::from_rgb(170, 53, 49))
                        .text(
                            RichText::new(format!("{health:.0} / {max_health:.0}"))
                                .size(12.)
                                .strong()
                                .color(Color32::WHITE),
                        ),
                );
                if enemy.mutation > 1 {
                    view.label(
                        RichText::new(format!("Mutation level {}", enemy.mutation)).size(13.),
                    );
                }
            });
        });

        view.separator();
        view.horizontal_wrapped(|view| {
            combat_stats(
                view,
                &spec,
                enemy.max_life,
                enemy.strike_damage(),
                enemy.kind.armor(enemy.boss),
            );
        });
        view.separator();
        tactical_notes(view, enemy.kind, enemy.boss);
    };
    if touch {
        super::touch_details(ctx, "touch-enemy-details", WIDTH, contents);
    } else {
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
            contents(view);
        });
    }
}

fn portrait(view: &mut egui::Ui, kind: Kind, texture: Option<TextureId>) {
    if let Some(texture) = texture {
        view.add(
            egui::Image::new((texture, egui::Vec2::splat(PORTRAIT_SIZE)))
                .uv(brood_portrait_uv(kind.brood_index()))
                .corner_radius(5),
        );
    }
}

fn stat(view: &mut egui::Ui, icon: Glyph, value: &str, description: &str) {
    view.scope(|view| {
        view.spacing_mut().item_spacing.x = 2.;
        stat_with_icon(view, icon, value).on_hover_text(description);
    });
}

fn combat_stats(
    view: &mut egui::Ui,
    spec: &EnemySpec,
    health: f32,
    strike_damage: f32,
    armor: f32,
) {
    let health = health.ceil();
    let damage_per_second = strike_damage / spec.interval;
    let armor_percent = armor * 100.;
    let meters_per_second = world_to_meters(spec.speed);
    stat(view, Glyph::Health, &format!("{health:.0}"), "Health");
    stat(
        view,
        Glyph::Damage,
        &format!("{damage_per_second:.0}"),
        "Damage per second",
    );
    stat(
        view,
        Glyph::Shield,
        &format!("{armor_percent:.0}%"),
        "Armor",
    );
    stat(
        view,
        Glyph::Speed,
        &format!("{meters_per_second:.1}"),
        "Base movement speed",
    );
}

fn tactical_notes(view: &mut egui::Ui, kind: Kind, boss: bool) {
    note(view, "Size", ACCENT, kind.size_class(boss).name());
    if kind.hatch_count() > 1 {
        note(view, "Threat", ACCENT, "Often hatches in groups");
    } else {
        note(view, "Threat", ACCENT, kind.ability().name());
    }
    if !kind.flies() && kind.size_class(boss) >= crate::combat::EnemySize::Large {
        note(
            view,
            "Crossing",
            ACCENT,
            "Steps over outer fences and field barriers",
        );
    }
    if boss && kind.ability() != crate::hive::Trait::Queen {
        note(view, "Aura", ACCENT, "Speeds up nearby brood");
    }
    let tip = if kind.flies() {
        "Use anti-air or garrison fire."
    } else {
        "Use ground defenses and focus nearby support units."
    };
    note(view, "Counter", COUNTER, tip);
}

fn caption(text: &str, color: Color32) -> RichText {
    RichText::new(text.to_ascii_uppercase())
        .monospace()
        .size(10.)
        .color(color)
}

fn note(view: &mut egui::Ui, label: &str, color: Color32, text: impl Into<RichText>) {
    view.horizontal_top(|view| {
        let caption_size = egui::vec2(58., 17.);
        view.allocate_ui_with_layout(
            caption_size,
            egui::Layout::left_to_right(egui::Align::Center),
            |view| {
                view.set_min_size(caption_size);
                view.add(egui::Label::new(caption(label, color)).extend());
            },
        );
        view.add(egui::Label::new(text.into().size(13.)).wrap());
    });
}

#[cfg(test)]
#[test]
fn enemy_overview_scrolls_through_all_brood_tiers() {
    let ctx = egui::Context::default();
    let viewport = Rect::from_min_size(Pos2::ZERO, egui::vec2(1360., 850.));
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
            |root| overview(root.ctx(), viewport, &mut ui, None),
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
    let panel = ctx
        .memory(|memory| memory.area_rect(Id::new("enemy-overview")))
        .unwrap();
    assert_eq!(
        panel,
        Rect::from_center_size(viewport.center(), egui::vec2(920., 600.))
    );
    for label in [
        "Enemies",
        "Level 1",
        "Bark ripper",
        "51",
        "8",
        "2%",
        "11.0",
        "SIZE",
        "Small",
        "THREAT",
        "COUNTER",
    ] {
        assert!(visible(&top.shapes, label), "missing {label}");
    }
    for label in [
        "7.0 dmg / 1.18 s",
        "0% armor",
        "7.2 m/s",
        "75 units/s",
        "+2 scrap",
        "Strength ×1.00",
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
    assert!(!visible(&bottom.shapes, "Strength ×10.00"));
    assert!(visible(&bottom.shapes, "Ash shroud"));
    assert!(!visible(&bottom.shapes, "Bark ripper"));
}

#[cfg(test)]
#[test]
fn all_enemies_use_the_same_threat_label() {
    for kind in [Kind::PulseCicada, Kind::RhinoBeetle] {
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(egui::RawInput::default(), |view| {
            tactical_notes(view, kind, false);
        });
        output.textures_delta.clear();
        let label_left = |label| {
            output
                .shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::Shape::Text(text) if text.galley.text() == label => Some(text.pos.x),
                    _ => None,
                })
        };
        let left = label_left("THREAT").unwrap();
        assert_eq!(label_left("COUNTER"), Some(left));
        assert_eq!(label_left("SPECIAL ABILITY"), None);
        assert_eq!(label_left("RESISTS"), None);
        assert_eq!(label_left("ILLUMINATED"), None);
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
        pos: Vec2::ZERO,
        facing: Vec2::Y,
        life: 13657.,
        max_life: Kind::CrownTarantula.stats(true).health,
        kind: Kind::CrownTarantula,
        mutation: 1,
        adaptations: Default::default(),
        shielded: false,
        empowered: false,
        haste: false,
        split_released: false,
        solo_damage: None,
        boss: true,
        stride: 0.,
        approach: Vec2::NEG_Y,
        detour: None,
        damage_flash: 0.,
        slow: 0.,
        burn: 0.,
        fence_contact_time: 0.,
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
            |ui| draw(ui.ctx(), &boss, Some(texture), false),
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
            let health_y = label_y("13657 / 20000");
            let size_y = label_y("SIZE");
            assert!(level_y < health_y && health_y < size_y);
            assert!(
                !labels
                    .iter()
                    .any(|(label, _)| label.starts_with("Strength"))
            );
            for label in ["20000", "1134", "70%", "8.3"] {
                assert!((health_y..size_y).contains(&label_y(label)), "{label}");
            }
            assert!(label_y("Crown tarantula") < level_y);
            assert!(size_y < label_y("THREAT") && label_y("THREAT") < label_y("COUNTER"));
            assert!(label_y("Huge") < label_y("THREAT"));
            assert!(
                labels
                    .iter()
                    .any(|(label, _)| label.contains("nearby support units"))
            );
            assert!(!labels.iter().any(|(label, _)| label.contains("m/s")));
            assert!(!labels.iter().any(|(label, _)| *label == "ILLUMINATED"));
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

use bevy_egui::egui::{self, Color32, Id, Pos2, Rect, RichText, TextureId};

use super::{Glyph, glyph_widget, icon_button, inspector_panel, stat_with_icon};
use crate::{
    battle::{Battle, DamageKind, Enemy, EnemySpec, Gun, Kind, world_to_meters},
    interface::{ACCENT, Interface, brood_portrait_uv, scrollbar_cursor, window_frame},
    mobile,
};

const WIDTH: f32 = 284.;
const OVERVIEW_MAX_WIDTH: f32 = 920.;
const PORTRAIT_SIZE: f32 = 84.;
const COUNTER: Color32 = Color32::from_rgb(167, 193, 128);

pub(super) fn overview(ctx: &egui::Context, vp: Rect, battle: &Battle, ui: &mut Interface) {
    let id = Id::new("enemy-overview");
    inspector_panel(ctx, vp, id, OVERVIEW_MAX_WIDTH, 13, |view| {
        view.horizontal(|view| {
            glyph_widget(view, Glyph::Skull, ACCENT, 25.);
            view.label(RichText::new("Enemies").size(22.).strong());
            view.with_layout(egui::Layout::right_to_left(egui::Align::Center), |view| {
                let size = if mobile::compact(vp) {
                    mobile::TAP_HEIGHT
                } else {
                    30.
                };
                if icon_button(view, Glyph::Close, "Close  [M / S / Esc]", size) {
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
                let mut kinds = if battle.hive.is_some() {
                    Kind::HIVE.to_vec()
                } else {
                    Kind::ALL.to_vec()
                };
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
                    let portrait = if kind.brood().is_some() {
                        ui.brood_texture
                    } else {
                        ui.enemy_portrait_texture
                    };
                    overview_entry(view, battle, kind, portrait);
                    view.separator();
                }
            });
        scrollbar_cursor(view, output);
    });
}

fn overview_entry(view: &mut egui::Ui, battle: &Battle, kind: Kind, texture: Option<TextureId>) {
    let spec = kind.spec();
    let identity = |view: &mut egui::Ui| {
        view.horizontal_top(|view| {
            portrait(view, kind, texture);
            view.vertical(|view| {
                view.label(RichText::new(spec.name).size(20.).strong());
                view.horizontal_wrapped(|view| {
                    let health = battle.enemy_max_health(kind, false).ceil();
                    stat(view, Glyph::Health, &format!("{health:.0}"), "Health");
                    combat_stats(
                        view,
                        &spec,
                        spec.damage * battle.enemy_attack_power(),
                        kind.armor(false),
                    );
                });
            });
        });
    };
    if view.available_width() >= 710. {
        view.columns_const(|[left, right]| {
            identity(left);
            tactical_notes(right, kind, false);
        });
    } else {
        identity(view);
        tactical_notes(view, kind, false);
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
                if enemy.kind.brood().is_some() && enemy.mutation > 1 {
                    view.label(
                        RichText::new(format!("Mutation level {}", enemy.mutation)).size(13.),
                    );
                }
            });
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
                .uv(portrait_uv(kind))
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

fn combat_stats(view: &mut egui::Ui, spec: &EnemySpec, strike_damage: f32, armor: f32) {
    let damage_per_second = strike_damage / spec.interval;
    let armor_percent = armor * 100.;
    let meters_per_second = world_to_meters(spec.speed);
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
    let (threat, tip) = tactics(kind, boss);
    if kind.hatch_count() > 1 {
        note(
            view,
            "Threat",
            ACCENT,
            format!("Hatches in groups of {}", kind.hatch_count()),
        );
    } else {
        note(view, "Threat", ACCENT, threat);
    }
    let counter = if let Some((weakness, _)) = kind.weakness() {
        let multiplier = if weakness == DamageKind::Fire {
            Gun::Flamethrower.damage_multiplier(kind, boss)
        } else {
            kind.damage_multiplier(weakness, boss)
        };
        let bonus = (multiplier - 1.) * 100.;
        format!("{} · {bonus:+.0}% damage. {tip}", weakness.name())
    } else {
        tip.to_owned()
    };
    note(view, "Counter", COUNTER, counter);
}

fn portrait_uv(kind: Kind) -> Rect {
    if let Some(index) = kind.brood_index() {
        return brood_portrait_uv(index);
    }
    const COLUMNS: usize = 5;
    const ROWS: usize = Kind::ALL.len().div_ceil(COLUMNS);
    let index = kind as usize;
    let size = egui::vec2(1. / COLUMNS as f32, 1. / ROWS as f32);
    let origin = Pos2::new(
        (index % COLUMNS) as f32 * size.x,
        (index / COLUMNS) as f32 * size.y,
    );
    Rect::from_min_size(origin, size).shrink2(size / 384.)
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

fn tactics(kind: Kind, boss: bool) -> (&'static str, &'static str) {
    match kind {
        kind if kind.brood().is_some() => (
            kind.ability().name(),
            if kind.flies() {
                "Use anti-air or garrison fire."
            } else {
                "Use ground defenses and focus nearby support units."
            },
        ),
        Kind::Walker => (
            "Pressures the wall in groups.",
            "Use splash damage on clustered walkers.",
        ),
        Kind::Runner => (
            "Reaches the wall quickly.",
            "Use fast-firing guns or slow it with a pit.",
        ),
        Kind::Hound => (
            "Closes fast and attacks in quick bites.",
            "Use sustained fire before it gets close.",
        ),
        Kind::Husk => ("Takes more punishment than a Walker.", "Use a cannon."),
        Kind::Crawler => (
            "Moves slowly but hits harder than a Walker.",
            "Pick it off with long-range guns.",
        ),
        Kind::Feral => (
            "Rushes in and strikes in rapid succession.",
            "Slow it in a pit or focus it with fast guns.",
        ),
        Kind::Bear => (
            "Soaks up damage and hits walls hard.",
            "Focus heavy guns before it reaches the wall.",
        ),
        Kind::Ogre => (
            "Armor and high health keep it standing through sustained fire.",
            "Use armor-piercing weapons during its slow approach.",
        ),
        Kind::Burrower => (
            "Climbs out of disturbed ground near the fort.",
            "Focus fire as soon as it surfaces.",
        ),
        Kind::Warden => (
            "Heavy armor absorbs ordinary gunfire.",
            "Use artillery or a turret to punch through its armor.",
        ),
        Kind::Spitter => (
            "Spits at defenses from outside melee range.",
            "Use longer-range guns to reach it.",
        ),
        Kind::Bloater => (
            "Bursts on death and damages nearby defenses.",
            "Kill it early to keep the blast away from the wall.",
        ),
        Kind::Screamer => (
            "Closes faster than an ordinary Walker.",
            "Concentrate fire before it reaches the wall.",
        ),
        Kind::Ravager => (
            "Charges quickly and delivers heavy wall hits.",
            "Slow the charge with a pit and focus fire.",
        ),
        Kind::Mauler => (
            "Combines fast movement with heavy, frequent hits.",
            "Focus heavy fire on it before it reaches the wall.",
        ),
        Kind::Tinderwalker => (
            "Closes faster than an ordinary Walker.",
            "Use a flamethrower or a fire trap.",
        ),
        Kind::RiotHusk => (
            "Riot armor shrugs off standard rounds.",
            "Use artillery or a turret to punch through its armor.",
        ),
        Kind::Blisterback => (
            "Its armored hide absorbs sustained fire.",
            "Use explosive guns or a mine.",
        ),
        Kind::Shardling => ("Sprints to the wall and strikes rapidly.", "Use a cannon."),
        Kind::Ironback => (
            "Heavy plating protects a large health pool and crushing wall hits.",
            "Focus it with explosive guns.",
        ),
        Kind::Bonecrusher => (
            "Closes quickly for its size and hits the wall repeatedly.",
            "Slow it in a pit and concentrate fire on its approach.",
        ),
        Kind::DreadHound => (
            "Light armor lets this fast attacker survive scattered shots.",
            "Concentrate fast-firing guns on it as soon as it enters range.",
        ),
        Kind::ScrapKnight => (
            "Layers of scavenged armor blunt small-arms fire.",
            "Use artillery or turrets to pierce the plating.",
        ),
        Kind::Razorback => (
            "Charges the wall and hits hard.",
            "Use a pit to slow the charge and focus fire.",
        ),
        Kind::SiegeWarden => (
            "Thick armor lets it endure sustained fire on its approach.",
            "Aim high-penetration weapons at it while it is still at range.",
        ),
        Kind::GraveTitan if boss => (
            "Heavy armor and crushing wall strikes. Leaps over moats and wooden stakes.",
            "Focus artillery and turrets on its approach. Metal barriers stop its leap.",
        ),
        Kind::GraveTitan => (
            "Heavy armor blunts gunfire while it closes in for crushing wall strikes.",
            "Focus artillery and turrets on its approach.",
        ),
        Kind::DreadBear => (
            "Armor and high health protect a fast, heavy attacker.",
            "Slow it with traps and focus heavy guns before it reaches the wall.",
        ),
        _ => unreachable!(),
    }
}

#[cfg(test)]
#[test]
fn enemy_overview_scrolls_from_level_one_to_level_twelve() {
    let ctx = egui::Context::default();
    let viewport = Rect::from_min_size(Pos2::ZERO, egui::vec2(1360., 850.));
    let battle = Battle::new(false);
    let texture = TextureId::User(1);
    let mut ui = Interface::default();
    ui.enemy_overview_open = true;
    ui.enemy_portrait_texture = Some(texture);
    let mut frame = |events| {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(viewport),
                events,
                ..Default::default()
            },
            |root| overview(root.ctx(), viewport, &battle, &mut ui),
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
        "Enemies", "Level 1", "Walker", "49", "6", "0%", "7.2", "SIZE", "Small", "THREAT",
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
        "Ogre",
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
    assert!(visible(&bottom.shapes, "Level 12"));
    assert!(visible(&bottom.shapes, "Grave titan"));
    assert!(visible(&bottom.shapes, "Dread bear"));
    assert!(!visible(&bottom.shapes, "Walker"));
}

#[cfg(test)]
#[test]
fn all_enemies_use_the_same_threat_label() {
    for kind in [Kind::Screamer, Kind::Ironback] {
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
    use crate::battle::EnemyState;
    use bevy::prelude::Vec2;

    let boss = Enemy {
        id: 1,
        pos: Vec2::ZERO,
        facing: Vec2::Y,
        life: 220.,
        max_life: 405.,
        kind: Kind::GraveTitan,
        mutation: 1,
        adaptations: Default::default(),
        shielded: false,
        haste: false,
        split_released: false,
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
                    egui::Shape::Text(text) => Some(text.galley.text()),
                    _ => None,
                })
                .collect();
            for label in ["Grave titan", "SIZE", "Large", "THREAT", "COUNTER"] {
                assert!(labels.contains(&label), "missing {label}");
            }
            assert!(labels.iter().any(|label| label.contains("stop its leap")));
            assert!(!labels.iter().any(|label| label.contains("220 / 405")));
            assert!(!labels.iter().any(|label| label.contains("m/s")));
            assert!(!labels.contains(&"ILLUMINATED"));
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

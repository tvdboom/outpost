use bevy::prelude::Vec2;
use bevy_egui::egui::{self, Id, Rect, RichText};

use super::{
    Glyph, day_panel_transform,
    enemy::{OVERVIEW_MARGIN, OVERVIEW_MAX_WIDTH, STAT_FONT, overview_heading},
    glyph_widget, inspector_panel,
    report::{thumbnail_frame, weapon_thumbnail},
};
use crate::{
    combat::{
        Battle, FIRE_TRAP_DAMAGE_PER_SECOND, FIRE_TRAP_DURATION, FIRE_TRAP_RADIUS, GuardWeapon,
        Gun, KnifeStrike, MAX_GUN_LEVEL, MINE_BLAST_RADIUS, MINE_DAMAGE, Mount, PIT_DAMAGE,
        PIT_SLOW_DURATION, Phase, SHOCK_TRAP_DAMAGE, SHOCK_TRAP_RADIUS, SHOCK_TRAP_SLOW_DURATION,
        TrapKind, WeaponSource, world_to_meters,
    },
    ui::{
        interface::{ACCENT, INK, Interface, MUTED, scrollbar_cursor},
        mobile,
    },
};

type Stat = (Glyph, String, &'static str);

const STATS_WIDTH: f32 = 340.;

pub(crate) fn overview(
    ctx: &egui::Context,
    vp: Rect,
    ui: &mut Interface,
    phase: Phase,
) -> egui::Response {
    inspector_panel(
        ctx,
        vp,
        day_panel_transform(vp, phase, ui.touch_input),
        Id::new("weapons-overview"),
        OVERVIEW_MAX_WIDTH,
        OVERVIEW_MARGIN,
        |view| {
            if overview_heading(view, vp, "Weapons", Glyph::Armory) {
                ui.enemy_overview_open = false;
            }
            let output = egui::ScrollArea::vertical()
                .id_salt("weapons-list")
                .max_height(view.available_height())
                .auto_shrink([false, false])
                .show(view, |view| {
                    view.style_mut().interaction.selectable_labels = false;
                    view.spacing_mut().item_spacing = egui::vec2(12., 6.);
                    mounted_weapons(view, ui);
                    section(view, "Infantry");
                    for marine in [false, true] {
                        knife_entry(view, ui, marine);
                        for weapon in [GuardWeapon::Rifle, GuardWeapon::Bazooka] {
                            entry(
                                view,
                                ui,
                                WeaponSource::infantry(weapon, marine),
                                infantry_stats(weapon, marine),
                            );
                        }
                    }
                    section(view, "Traps");
                    for kind in Battle::FIELD_TRAPS {
                        entry(view, ui, WeaponSource::Trap(kind), trap_stats(kind));
                    }
                });
            scrollbar_cursor(view, output);
        },
    )
}

fn mounted_weapons(view: &mut egui::Ui, ui: &Interface) {
    let id = view.id().with("weapon-level");
    let level = view.data(|data| data.get_temp::<u8>(id).unwrap_or(1));
    let size = if ui.touch_input {
        egui::vec2(32., mobile::TAP_HEIGHT)
    } else {
        egui::vec2(26., 24.)
    };
    let header_height = 3. + size.y + 10.;
    let clip = view.clip_rect();
    let start = view.cursor().min;
    let width = view.available_width();
    let sticky_top = start.y.max(clip.top());

    // Reserve the selector's space and keep mounted rows from showing underneath it.
    view.add_space(header_height);
    let mut rows_clip = clip;
    rows_clip.min.y = sticky_top + header_height;
    view.set_clip_rect(rows_clip);
    for gun in Gun::ALL {
        entry(
            view,
            ui,
            WeaponSource::Mount(gun),
            mounted_stats(gun, level),
        );
    }
    view.set_clip_rect(clip);

    // The end of the mounted section pushes the sticky selector out of the viewport.
    let top = sticky_top.min(view.cursor().top() - header_height);
    let rect = Rect::from_min_size(egui::pos2(start.x, top), egui::vec2(width, header_height));
    let mut header = view.new_child(
        egui::UiBuilder::new()
            .id_salt("level-selector")
            .max_rect(rect),
    );
    header.shrink_clip_rect(rect);
    let selected = weapon_level(&mut header, size, level);
    if selected != level {
        view.data_mut(|data| data.insert_temp(id, selected));
        view.ctx().request_repaint();
    }
}

fn weapon_level(view: &mut egui::Ui, size: egui::Vec2, mut level: u8) -> u8 {
    view.add_space(3.);
    view.allocate_ui_with_layout(
        egui::vec2(view.available_width(), size.y),
        egui::Layout::right_to_left(egui::Align::Center),
        |view| {
            view.spacing_mut().item_spacing.x = 5.;
            for option in (1..=MAX_GUN_LEVEL).rev() {
                if view
                    .add(
                        egui::Button::selectable(level == option, option.to_string())
                            .min_size(size),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(format!("Show mounted weapon stats at level {option}"))
                    .clicked()
                {
                    level = option;
                }
            }
            view.add_space(6.);
            view.label(RichText::new("Weapon level").size(13.).color(MUTED));
        },
    );
    level
}

fn section(view: &mut egui::Ui, name: &str) {
    view.add_space(11.);
    view.label(RichText::new(name).size(20.).strong().color(ACCENT));
    view.add_space(8.);
}

fn entry(view: &mut egui::Ui, ui: &Interface, source: WeaponSource, stats: Vec<Stat>) {
    weapon_row(
        view,
        source.name(),
        description(source),
        &stats,
        |view, size| {
            weapon_thumbnail(view, source, ui, size);
        },
    );
}

// Night reports pool knife damage. The guide shows the two uniforms separately.
fn knife_entry(view: &mut egui::Ui, ui: &Interface, marine: bool) {
    let name = if marine {
        "Marine knife"
    } else {
        "Soldier knife"
    };
    let stats = [
        (
            Glyph::Damage,
            format!("{} damage", KnifeStrike::DAMAGE),
            "Base damage per knife strike",
        ),
        (
            Glyph::FiringRate,
            format!("{:.2} strike/s", KnifeStrike::INTERVAL.recip()),
            "Knife strikes per second",
        ),
    ];
    weapon_row(
        view,
        name,
        description(WeaponSource::Knife),
        &stats,
        |view, size| {
            if let Some(texture) = ui.knife_portrait_texture {
                let x = if marine { 0.5 } else { 0. };
                let uv = Rect::from_min_size(egui::pos2(x, 0.), egui::vec2(0.5, 1.));
                let rect = thumbnail_frame(view, size);
                egui::Image::new((texture, rect.size()))
                    .uv(uv)
                    .corner_radius(4)
                    .paint_at(view, rect.shrink(1.));
            } else {
                weapon_thumbnail(view, WeaponSource::Knife, ui, size);
            }
        },
    );
}

fn weapon_row(
    view: &mut egui::Ui,
    name: &str,
    description: &str,
    stats: &[Stat],
    portrait: impl FnOnce(&mut egui::Ui, f32),
) {
    let width = view.available_width();
    let wide = width >= 600.;
    let portrait_size = if wide {
        96.
    } else if width >= 340. {
        86.
    } else {
        72.
    };
    let gap = if wide { 16. } else { 8. };
    let mut identity_width = width - portrait_size - gap;
    if wide {
        identity_width -= (width * 0.46).min(STATS_WIDTH) + gap;
    }
    let statistics = |view: &mut egui::Ui| {
        view.label(RichText::new("Statistics").size(12.).strong().color(MUTED));
        stat_grid(view, name, stats);
    };
    view.horizontal_top(|view| {
        view.spacing_mut().item_spacing = egui::vec2(gap, 4.);
        portrait(view, portrait_size);
        view.vertical(|view| {
            view.set_width(identity_width);
            view.label(RichText::new(name).size(20.).strong().color(INK));
            view.add(egui::Label::new(RichText::new(description).size(14.).color(MUTED)).wrap());
        });
        if wide {
            view.vertical(statistics);
        }
    });
    if !wide {
        statistics(view);
    }
    view.separator();
}

fn stat_grid(view: &mut egui::Ui, name: &str, stats: &[Stat]) {
    const COLUMNS: usize = 2;
    let gap = view.spacing().item_spacing.x;
    let width = view.available_width().min(STATS_WIDTH);
    let column_width = ((width - gap) / COLUMNS as f32).floor();
    egui::Grid::new(("weapon-stats", name))
        .num_columns(COLUMNS)
        .min_col_width(column_width)
        .max_col_width(column_width)
        .min_row_height(STAT_FONT + 4.)
        .spacing(egui::vec2(gap, 4.))
        .show(view, |view| {
            for row in stats.chunks(COLUMNS) {
                for (icon, label, tooltip) in row {
                    view.horizontal(|view| {
                        view.spacing_mut().item_spacing.x = 3.;
                        glyph_widget(view, *icon, ACCENT, STAT_FONT + 4.);
                        view.add(egui::Label::new(RichText::new(label).size(STAT_FONT)).wrap());
                    })
                    .response
                    .on_hover_text(*tooltip);
                }
                view.end_row();
            }
        });
}

fn description(source: WeaponSource) -> &'static str {
    match source {
        WeaponSource::Mount(Gun::HeavyMachineGun) => {
            "Deals extra damage to flyers. The Outpost can switch to ground targets or both, with a lower fire rate."
        }
        WeaponSource::Mount(gun) => gun.spec().role,
        WeaponSource::Guard(GuardWeapon::Rifle) | WeaponSource::Marine(GuardWeapon::Rifle) => {
            "Hits the first brood in its path. Watchtowers extend its range."
        }
        WeaponSource::Guard(GuardWeapon::Bazooka) | WeaponSource::Marine(GuardWeapon::Bazooka) => {
            "Rockets damage groups of ground brood. Watchtowers extend their range."
        }
        WeaponSource::Knife => {
            "When ammo runs short, patrollers use knives against brood inside the fort. Armor absorbs most of the damage."
        }
        WeaponSource::Trap(TrapKind::Mine) => {
            "Ground brood trigger a single blast. Damage drops to half at the edge."
        }
        WeaponSource::Trap(kind) => kind.description(),
        WeaponSource::ElectricFence => unreachable!("The weapons guide only lists field traps"),
    }
}

fn mounted_stats(gun: Gun, level: u8) -> Vec<Stat> {
    let spec = gun.spec_at_level(level);
    let mount = Mount::new(Vec2::ZERO, Vec2::Y, Some(gun));
    let rate = mount.shot_interval(gun, &spec).unwrap().recip();
    let flame = gun == Gun::Flamethrower;
    let supply = mount.shot_supply(&spec);
    let (rate_label, rate_tooltip, supply_stat) = if gun.fires_salvos() {
        (
            format!("{rate:.1} salvos/s · {} shots max", spec.max_salvo_size),
            "Firing rate in salvos per second and maximum rounds per salvo at this weapon level",
            (
                Glyph::Ammo,
                format!("{supply} ammo/shot"),
                "Ammo per round at the default salvo size",
            ),
        )
    } else if flame {
        (
            format!("Up to {rate:.1} bursts/s"),
            "Maximum firing rate in flame bursts per second",
            (
                Glyph::Fuel,
                format!("{supply} fuel/burst"),
                "Fuel per flame burst",
            ),
        )
    } else {
        (
            format!("{rate:.1} shots/s"),
            "Firing rate in shots per second",
            (Glyph::Ammo, format!("{supply} ammo/shot"), "Ammo per shot"),
        )
    };
    let mut stats = vec![
        (
            Glyph::Damage,
            format!("{:.0} base damage", mount.weapon_damage(&spec)),
            if flame {
                "Damage per flame burst before target modifiers"
            } else {
                "Damage per projectile before target modifiers"
            },
        ),
        (
            Glyph::Crosshair,
            format!(
                "{:.1} m range",
                world_to_meters(mount.weapon_range(&spec, 0.))
            ),
            "Range",
        ),
        (Glyph::FiringRate, rate_label, rate_tooltip),
        supply_stat,
        (
            Glyph::ArmorPenetration,
            format!("{:.0}% armor pen.", spec.penetration * 100.),
            "Armor penetration",
        ),
    ];
    if spec.splash > 0. {
        stats.push(radius(spec.splash));
    }
    stats
}

fn infantry_stats(weapon: GuardWeapon, marine: bool) -> Vec<Stat> {
    let mut stats = vec![
        (
            Glyph::Damage,
            format!("{} damage", weapon.damage(marine)),
            "Base damage per shot",
        ),
        (
            Glyph::Crosshair,
            format!("{:.1} m range", world_to_meters(weapon.range(false))),
            "Base range outside watchtowers",
        ),
        (
            Glyph::FiringRate,
            format!("{:.1} shots/s", weapon.shot_interval().recip()),
            "Firing rate in shots per second",
        ),
        (
            Glyph::Ammo,
            format!("{} ammo/shot", weapon.ammo()),
            "Ammo per shot",
        ),
    ];
    if weapon.splash() > 0. {
        stats.push(radius(weapon.splash()));
    }
    stats
}

fn trap_stats(kind: TrapKind) -> Vec<Stat> {
    let mut stats = match kind {
        TrapKind::Mine => vec![
            (
                Glyph::Damage,
                format!("{MINE_DAMAGE} max damage"),
                "Base damage at the center of the blast",
            ),
            radius(MINE_BLAST_RADIUS),
        ],
        TrapKind::Pit => vec![
            (
                Glyph::Damage,
                format!("{PIT_DAMAGE} damage"),
                "Damage to the brood that triggers the pit",
            ),
            (
                Glyph::Clock,
                format!("{PIT_SLOW_DURATION}s slow"),
                "Slow duration",
            ),
        ],
        TrapKind::Fire => vec![
            (
                Glyph::Damage,
                format!("{FIRE_TRAP_DAMAGE_PER_SECOND} damage/s"),
                "Base damage per second to burning brood",
            ),
            (
                Glyph::Clock,
                format!("{FIRE_TRAP_DURATION}s fire"),
                "How long the fire stays on the ground",
            ),
            radius(FIRE_TRAP_RADIUS),
        ],
        TrapKind::Shock => vec![
            (
                Glyph::Damage,
                format!("{SHOCK_TRAP_DAMAGE} damage"),
                "Damage to nearby ground brood",
            ),
            (
                Glyph::Clock,
                format!("{SHOCK_TRAP_SLOW_DURATION}s slow"),
                "Slow duration",
            ),
            radius(SHOCK_TRAP_RADIUS),
        ],
        TrapKind::Stakes | TrapKind::MetalBarrier | TrapKind::StoneBarrier => {
            unreachable!("The weapons guide only lists field traps")
        }
    };
    stats.push((Glyph::Trap, kind.capacity_label(), "Capacity when new"));
    let rearm = kind.rearm_time();
    if rearm > 0. {
        stats.push((
            Glyph::Clock,
            format!("{rearm}s rearm"),
            "Time between activations",
        ));
    }
    stats
}

fn radius(units: f32) -> Stat {
    (
        Glyph::Group,
        format!("{:.1} m radius", world_to_meters(units)),
        "Area of effect",
    )
}

#[cfg(test)]
#[test]
fn hive_weapons_guide_uses_two_stat_columns_and_previews_upgrades() {
    use crate::{hive::Side, ui::hive::play};
    use egui::{Event, Modifiers, PointerButton, RawInput, vec2};

    for (size, night) in [(vec2(1360., 850.), true), (vec2(390., 740.), false)] {
        let ctx = egui::Context::default();
        let vp = Rect::from_min_size(egui::Pos2::ZERO, size);
        let mut ui = Interface::default();
        let mut battle = Battle::siege(Side::Hive);
        if night {
            battle.start_night();
        }
        let mut time = 0.;
        let mut frame = |events| {
            time += 0.1;
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(vp),
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |root| play(root.ctx(), vp, &mut battle, &mut ui),
            );
            output.textures_delta.clear();
            output
        };
        for _ in 0..4 {
            frame(vec![]);
        }
        let button = ctx.read_response(Id::new("hive-weapons")).unwrap();
        let pos = ctx
            .layer_transform_to_global(button.layer_id)
            .map_or(button.rect.center(), |transform| {
                transform * button.rect.center()
            });
        frame(vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            frame(vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }

        frame(vec![]);
        let top = frame(vec![]);
        let visible_text = |output: &egui::FullOutput, label: &str| {
            output
                .shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::Shape::Text(text) if text.galley.text() == label => {
                        let rect = text.visual_bounding_rect();
                        clipped.clip_rect.contains_rect(rect).then_some(rect)
                    }
                    _ => None,
                })
        };
        let label = visible_text(&top, "Weapon level").unwrap();
        for level in 1..=MAX_GUN_LEVEL {
            let number = level.to_string();
            assert!(top.shapes.iter().any(|clipped| {
                let egui::Shape::Text(text) = &clipped.shape else {
                    return false;
                };
                let rect = text.visual_bounding_rect();
                text.galley.text() == number
                    && clipped.clip_rect.contains_rect(rect)
                    && label.right() < rect.left()
                    && rect.y_range().contains(label.center().y)
            }));
        }
        let [damage, range, rate, ammo, penetration] = mounted_stats(Gun::MachineGun, 1)
            .iter()
            .map(|(_, label, _)| visible_text(&top, label).unwrap())
            .collect::<Vec<_>>()
            .try_into()
            .unwrap();
        let same_column = |a: Rect, b: Rect| (a.left() - b.left()).abs() < 2.;
        let same_row = |a: Rect, b: Rect| (a.center().y - b.center().y).abs() < 2.;
        assert!(same_column(damage, rate) && same_column(rate, penetration));
        assert!(same_column(range, ammo) && damage.right() < range.left());
        assert!(same_row(damage, range) && same_row(rate, ammo));
        assert!(damage.bottom() < rate.top() && rate.bottom() < penetration.top());

        let cannon = mounted_stats(Gun::Cannon, 1);
        let cannon_penetration = visible_text(&top, &cannon[4].1).unwrap();
        let cannon_radius = visible_text(&top, &cannon[5].1).unwrap();
        assert!(same_row(cannon_penetration, cannon_radius));
        assert!(same_column(range, cannon_radius));

        let name = visible_text(&top, Gun::MachineGun.spec().name).unwrap();
        let notes = visible_text(&top, description(WeaponSource::Mount(Gun::MachineGun))).unwrap();
        let heading = visible_text(&top, "Statistics").unwrap();
        assert!(same_column(name, notes) && name.bottom() < notes.top());
        assert!(heading.bottom() < damage.top());
        if night {
            assert!(notes.right() < heading.left() && notes.right() < damage.left());
        } else {
            assert!(notes.bottom() < heading.top());
        }

        let level_five = visible_text(&top, "5").unwrap().center();
        frame(vec![Event::PointerMoved(level_five)]);
        for pressed in [true, false] {
            frame(vec![Event::PointerButton {
                pos: level_five,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }
        let upgraded = frame(vec![Event::PointerMoved(vp.center())]);
        assert!(visible_text(&upgraded, "40 base damage").is_some());
        assert!(visible_text(&upgraded, "24 base damage").is_none());

        let infantry = [
            "Soldier knife",
            "Soldier rifle",
            "Soldier bazooka",
            "Marine knife",
            "Marine rifle",
            "Marine bazooka",
        ];
        let mut seen_infantry = Vec::new();
        let mut labels = std::collections::BTreeSet::new();
        let mut collect = |output: egui::FullOutput| {
            for clipped in output.shapes {
                if let egui::Shape::Text(text) = clipped.shape
                    && clipped.clip_rect.contains_rect(text.visual_bounding_rect())
                {
                    let label = text.galley.text();
                    if labels.insert(label.to_owned()) && infantry.contains(&label) {
                        seen_infantry.push(label.to_owned());
                    }
                }
            }
        };
        collect(upgraded);
        let wheel = |delta| {
            vec![Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: vec2(0., delta),
                phase: egui::TouchPhase::Move,
                modifiers: Modifiers::NONE,
            }]
        };
        let mut pinned_at_last_weapon = false;
        let mut scrolled_away = false;
        let mut reached_infantry = false;
        let mut reached_traps = false;
        for _ in 0..360 {
            let output = frame(wheel(-12.));
            let selector = visible_text(&output, "Weapon level");
            if visible_text(&output, Gun::Missile.spec().name).is_some() {
                assert!(selector.is_some_and(|rect| same_row(rect, label)));
                pinned_at_last_weapon = true;
            }
            scrolled_away |= output.shapes.iter().any(|clipped| {
                matches!(&clipped.shape, egui::Shape::Text(text)
                    if text.galley.text() == "Weapon level"
                        && text.visual_bounding_rect().center().y < label.center().y - 1.
                        && clipped.clip_rect.intersects(text.visual_bounding_rect()))
            });
            if visible_text(&output, "Infantry").is_some_and(|rect| rect.top() <= label.bottom()) {
                assert!(selector.is_none());
                reached_infantry = true;
            }
            if visible_text(&output, "Traps").is_some() {
                assert!(selector.is_none());
                reached_traps = true;
            }
            collect(output);
        }
        assert!(pinned_at_last_weapon, "selector never pinned at {size:?}");
        assert!(scrolled_away, "selector never moved upward at {size:?}");
        assert!(reached_infantry, "never scrolled into Infantry at {size:?}");
        assert!(reached_traps, "never scrolled into Traps at {size:?}");
        assert_eq!(seen_infantry, infantry, "infantry order at {size:?}");
        for label in [
            "Weapons",
            "Infantry",
            "21 damage",
            "31.5 damage",
            "74 damage",
            "111 damage",
            "23.6 m range",
            "31.4 m range",
            "1.0 shots/s",
            "1 ammo/shot",
            "1 damage",
            "0.87 strike/s",
            "Traps",
            "2400 max damage",
            "30 points",
            "12 uses",
            "20 uses",
        ]
        .into_iter()
        .chain(Gun::ALL.map(|gun| gun.spec().name))
        .chain(Battle::FIELD_TRAPS.map(TrapKind::name))
        {
            assert!(labels.contains(label), "missing {label} at {size:?}");
        }
        for gun in [Gun::Mortar, Gun::Missile] {
            let stats = mounted_stats(gun, MAX_GUN_LEVEL);
            assert_eq!(stats.len(), 6);
            assert!(labels.contains(&stats[2].1));
            assert!(labels.contains(&stats[5].1));
        }
        for label in [
            "Level 1 · Default settings",
            "Infantry weapons",
            "Knife",
            "Mines and traps",
            "5s rearm",
            "30 uses",
            "Mines, fire traps, and shock traps can ignore smaller brood.",
            "Barriers",
            "Electric fence",
        ]
        .into_iter()
        .chain(TrapKind::BARRIERS.map(TrapKind::name))
        {
            assert!(!labels.contains(label), "unexpected {label} at {size:?}");
        }

        for _ in 0..20 {
            frame(wheel(260.));
        }
        let returned = frame(vec![]);
        assert!(visible_text(&returned, "Weapon level").is_some_and(|rect| same_row(rect, label)));
        assert!(visible_text(&returned, "40 base damage").is_some());

        let panel = ctx
            .memory(|memory| memory.area_rect(Id::new("weapons-overview")))
            .unwrap();
        let close = panel.right_top() + vec2(-29., 29.);
        frame(vec![Event::PointerMoved(close)]);
        for pressed in [true, false] {
            frame(vec![Event::PointerButton {
                pos: close,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }
        assert!(!ui.enemy_overview_open);
    }
}

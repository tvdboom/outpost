use bevy::prelude::Vec2;
use bevy_egui::egui::{self, Id, Rect, RichText};

use super::{
    Glyph, day_panel_transform,
    enemy::{OVERVIEW_MARGIN, OVERVIEW_MAX_WIDTH, PORTRAIT_SIZE, STAT_FONT, overview_heading},
    glyph_widget, inspector_panel,
    report::weapon_thumbnail,
};
use crate::{
    combat::{
        Battle, FIRE_TRAP_DAMAGE_PER_SECOND, FIRE_TRAP_DURATION, FIRE_TRAP_RADIUS, GuardWeapon,
        Gun, Kick, MAX_GUN_LEVEL, MINE_BLAST_RADIUS, MINE_DAMAGE, Mount, PIT_DAMAGE,
        PIT_SLOW_DURATION, Phase, SHOCK_TRAP_DAMAGE, SHOCK_TRAP_RADIUS, SHOCK_TRAP_SLOW_DURATION,
        TrapKind, WeaponSource, world_to_meters,
    },
    ui::{
        interface::{ACCENT, Interface, MUTED, scrollbar_cursor},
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
            let level = weapon_level(view, ui.touch_input);
            let output = egui::ScrollArea::vertical()
                .id_salt("weapons-list")
                .max_height(view.available_height())
                .auto_shrink([false, false])
                .show(view, |view| {
                    view.style_mut().interaction.selectable_labels = false;
                    view.spacing_mut().item_spacing = egui::vec2(12., 6.);
                    for gun in Gun::ALL {
                        entry(
                            view,
                            ui,
                            WeaponSource::Mount(gun),
                            mounted_stats(gun, level),
                        );
                    }
                    section(view, "Infantry");
                    for weapon in [GuardWeapon::Rifle, GuardWeapon::Bazooka] {
                        entry(
                            view,
                            ui,
                            WeaponSource::Guard(weapon),
                            infantry_stats(weapon, false),
                        );
                    }
                    for weapon in [GuardWeapon::Rifle, GuardWeapon::Bazooka] {
                        entry(
                            view,
                            ui,
                            WeaponSource::Marine(weapon),
                            infantry_stats(weapon, true),
                        );
                    }
                    entry(
                        view,
                        ui,
                        WeaponSource::Kick,
                        vec![
                            (
                                Glyph::Damage,
                                format!("{} damage", Kick::DAMAGE),
                                "Base damage per kick",
                            ),
                            (
                                Glyph::Clock,
                                format!("{}s between kicks", Kick::INTERVAL),
                                "Time between kicks",
                            ),
                        ],
                    );
                    section(view, "Traps");
                    for kind in Battle::FIELD_TRAPS {
                        entry(view, ui, WeaponSource::Trap(kind), trap_stats(kind));
                    }
                });
            scrollbar_cursor(view, output);
        },
    )
}

fn weapon_level(view: &mut egui::Ui, touch: bool) -> u8 {
    let id = view.id().with("weapon-level");
    let mut level = view.data_mut(|data| data.get_temp::<u8>(id).unwrap_or(1));
    let size = if touch {
        egui::vec2(32., mobile::TAP_HEIGHT)
    } else {
        egui::vec2(26., 24.)
    };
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
                    .on_hover_text(format!("Show base weapon stats at level {option}"))
                    .clicked()
                {
                    level = option;
                }
            }
            view.label(RichText::new("Weapon level").size(13.).color(MUTED));
        },
    );
    view.add_space(10.);
    view.data_mut(|data| data.insert_temp(id, level));
    level
}

fn section(view: &mut egui::Ui, name: &str) {
    view.add_space(11.);
    view.label(RichText::new(name).size(20.).strong().color(ACCENT));
    view.add_space(8.);
}

fn entry(view: &mut egui::Ui, ui: &Interface, source: WeaponSource, stats: Vec<Stat>) {
    let width = view.available_width();
    let title = |view: &mut egui::Ui| {
        view.label(RichText::new(source.name()).size(20.).strong());
    };
    let notes = |view: &mut egui::Ui| {
        view.add(egui::Label::new(RichText::new(description(source)).size(13.)).wrap());
    };
    if width < 470. {
        view.horizontal_top(|view| {
            weapon_thumbnail(view, source, ui, 60.);
            view.vertical(|view| {
                title(view);
                notes(view);
            });
        });
        stat_grid(view, source.name(), &stats);
    } else {
        let notes_beside = width >= 710.;
        let gap = view.spacing().item_spacing.x;
        let details_width = width - PORTRAIT_SIZE - gap;
        view.horizontal_top(|view| {
            weapon_thumbnail(view, source, ui, PORTRAIT_SIZE);
            view.vertical(|view| {
                view.set_width(if notes_beside {
                    STATS_WIDTH
                } else {
                    details_width
                });
                title(view);
                stat_grid(view, source.name(), &stats);
                if !notes_beside {
                    notes(view);
                }
            });
            if notes_beside {
                notes(view);
            }
        });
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
            "Shoots the nearest brood in its line of fire. Watchtowers extend its range."
        }
        WeaponSource::Guard(GuardWeapon::Bazooka) | WeaponSource::Marine(GuardWeapon::Bazooka) => {
            "Fires rockets that splash against nearby ground brood. Watchtowers extend its range."
        }
        WeaponSource::Kick => {
            "When ammo runs short, patrollers close in and kick brood inside the fort. Kicks barely hurt armored brood."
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
    let uses = kind.charges();
    let unit = if uses == 1 { "use" } else { "uses" };
    stats.push((Glyph::Trap, format!("{uses} {unit}"), "Uses when new"));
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
        for level in 1..=MAX_GUN_LEVEL {
            assert!(visible_text(&top, &level.to_string()).is_some());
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

        let notes = visible_text(&top, description(WeaponSource::Mount(Gun::MachineGun))).unwrap();
        if night {
            assert!(notes.left() > range.right() && notes.left() - damage.left() < 350.);
        } else {
            assert!(notes.bottom() < damage.top());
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
        assert!(visible_text(&upgraded, "24 base damage").is_some());
        assert!(visible_text(&upgraded, "8 base damage").is_none());

        let mut labels = std::collections::BTreeSet::new();
        let mut collect = |output: egui::FullOutput| {
            for clipped in output.shapes {
                if let egui::Shape::Text(text) = clipped.shape
                    && clipped.clip_rect.contains_rect(text.visual_bounding_rect())
                {
                    labels.insert(text.galley.text().to_owned());
                }
            }
        };
        collect(upgraded);
        for _ in 0..20 {
            collect(frame(vec![Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: vec2(0., -260.),
                phase: egui::TouchPhase::Move,
                modifiers: Modifiers::NONE,
            }]));
        }
        for label in [
            "Weapons",
            "Infantry",
            "Soldier rifle",
            "Marine bazooka",
            "Traps",
            "2400 max damage",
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
            "Mines and traps",
            "Mines, fire traps, and shock traps can ignore smaller brood.",
            "Barriers",
            "Electric fence",
        ]
        .into_iter()
        .chain(TrapKind::BARRIERS.map(TrapKind::name))
        {
            assert!(!labels.contains(label), "unexpected {label} at {size:?}");
        }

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

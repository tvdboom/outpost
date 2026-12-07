use bevy_egui::egui::{self, Align2, Color32, Id, RichText};

use crate::{
    battle::{Battle, FenceTier, Job, SearchlightUpgrade, TrapKind, WALL_SIDES, WallEquipment},
    interface::{ACCENT, Interface, MUTED, Placement, small, window_frame},
};

pub fn engineering(view: &mut egui::Ui, battle: &mut Battle, ui: &mut Interface) {
    view.spacing_mut().item_spacing.y = 5.;
    view.columns(3, |columns| {
        fortifications(&mut columns[0], battle);
        wall_structures(&mut columns[1], battle, ui);
        let view = &mut columns[2];
        view.label(RichText::new("Traps").size(17.).strong());
        traps(view, battle, ui);
    });
}

fn fortifications(view: &mut egui::Ui, battle: &mut Battle) {
    view.label(RichText::new("Fortifications").size(17.).strong());
    view.label(
        RichText::new(format!(
            "{} wall · rank {}",
            battle.material.name(),
            battle.wall_level
        ))
        .color(ACCENT)
        .size(14.),
    );
    if small(
        view,
        "Repair wall   ·   12 scrap",
        battle.scrap >= 12 && battle.weakest_wall() < 1.,
        false,
    ) {
        battle.repair();
    }
    let cost = battle.wall_level * 32;
    if small(
        view,
        &format!("Reinforce wall   ·   {cost} scrap"),
        battle.scrap >= cost,
        false,
    ) {
        battle.reinforce();
    }
    if let Some((material, cost, _)) = battle.material.upgrade()
        && small(
            view,
            &format!(
                "Convert to {}   ·   {cost} scrap",
                material.name().to_lowercase()
            ),
            battle.scrap >= cost,
            false,
        )
    {
        battle.upgrade_material();
    }
    view.add_space(5.);
    if battle.fence.built {
        view.label(
            RichText::new(format!(
                "{} · {} / {} HP",
                battle.fence.tier.name(),
                battle.fence.health.ceil() as u32,
                battle.fence.max_health() as u32
            ))
            .color(MUTED)
            .size(13.),
        );
        if battle.fence.health < battle.fence.max_health()
            && small(
                view,
                "Repair fence   ·   15 scrap",
                battle.scrap >= 15,
                false,
            )
        {
            battle.repair_fence();
        }
        if let Some((tier, cost)) = battle.fence.tier.upgrade()
            && small(
                view,
                &format!(
                    "Upgrade to {}   ·   {cost} scrap",
                    tier.name().to_lowercase()
                ),
                battle.scrap >= cost,
                false,
            )
        {
            battle.upgrade_fence();
        }
        if !battle.fence.electric
            && small(
                view,
                "Electrify fence   ·   49 scrap",
                battle.scrap >= 49 && battle.fence.intact(),
                false,
            )
        {
            battle.electrify();
        }
        if battle.fence.electric {
            view.label(
                RichText::new("Electric fence · 2 fuel per pulse")
                    .color(MUTED)
                    .size(13.),
            );
        }
    } else if small(
        view,
        &format!(
            "Build {}   ·   39 scrap",
            FenceTier::Simple.name().to_lowercase()
        ),
        battle.scrap >= 39,
        false,
    ) {
        battle.build_fence();
    }
    if battle.moat {
        view.label(
            RichText::new("Water moat · slows enemies crossing it")
                .color(MUTED)
                .size(13.),
        );
    } else if small(
        view,
        &format!("Dig water moat   ·   {} scrap", Battle::MOAT_COST),
        battle.scrap >= Battle::MOAT_COST,
        false,
    ) {
        battle.dig_moat();
    }
}

fn wall_structures(view: &mut egui::Ui, battle: &mut Battle, ui: &mut Interface) {
    view.label(RichText::new("Wall structures").size(17.).strong());
    if battle.watchtower_tile().is_some() {
        let label = if battle.active_watchtower_tile().is_some() {
            "Watchtower · extends weapon and sight range"
        } else {
            "Watchtower · repair its wall section to restore it"
        };
        view.label(RichText::new(label).color(MUTED).size(13.));
    } else {
        place_wall_equipment(view, battle, ui, WallEquipment::Watchtower);
    }

    let installed = battle.searchlights().count();
    view.label(RichText::new(format!("Searchlights · {installed}/{}", WALL_SIDES.len())).strong());
    view.label(
        RichText::new(
            "One per wall. Tracks zombies at night and uses 1 fuel per 4 seconds of light.",
        )
        .color(MUTED)
        .size(13.),
    );
    if installed < WALL_SIDES.len() {
        place_wall_equipment(view, battle, ui, WallEquipment::Searchlight);
    }
    for light in battle.searchlights() {
        let names = ["North wall", "East wall", "South wall", "West wall"];
        egui::CollapsingHeader::new(names[light.tile.side()])
            .id_salt(("searchlight", light.tile.side()))
            .default_open(installed == 1)
            .show(view, |view| {
                let clarity = light.clarity();
                view.label(
                    RichText::new(format!(
                        "{:.0} range · −{}% speed · +{}% weapon damage",
                        light.range(),
                        clarity.slow,
                        clarity.damage
                    ))
                    .color(MUTED)
                    .size(13.),
                );
                if battle.wall_section(light.tile).integrity == 0. {
                    view.label(
                        RichText::new("Repair this wall section to restore the light.")
                            .color(MUTED)
                            .size(13.),
                    );
                }
                for upgrade in [SearchlightUpgrade::Range, SearchlightUpgrade::Clarity] {
                    if let Some((cost, next)) = upgrade.next(light) {
                        let label = match upgrade {
                            SearchlightUpgrade::Range => {
                                format!("Range {:.0}   ·   {cost} scrap", next.range())
                            }
                            SearchlightUpgrade::Clarity => {
                                let clarity = next.clarity();
                                view.label(
                                    RichText::new(format!(
                                        "Next clarity upgrade gives −{}% speed and +{}% weapon damage",
                                        clarity.slow, clarity.damage
                                    ))
                                    .color(MUTED)
                                    .size(12.),
                                );
                                format!("Improve clarity   ·   {cost} scrap")
                            }
                        };
                        if small(
                            view,
                            &label,
                            battle.can_upgrade_searchlight(light.tile, upgrade),
                            false,
                        ) {
                            battle.upgrade_searchlight(light.tile, upgrade);
                        }
                    } else {
                        view.label(
                            RichText::new(format!("{} fully upgraded", upgrade.name()))
                                .color(MUTED)
                                .size(13.),
                        );
                    }
                }
            });
    }
}

fn place_wall_equipment(
    view: &mut egui::Ui,
    battle: &Battle,
    ui: &mut Interface,
    equipment: WallEquipment,
) {
    if small(
        view,
        &format!(
            "Place {}   ·   {} scrap",
            equipment.name().to_lowercase(),
            equipment.cost()
        ),
        WallEquipment::tiles().any(|tile| battle.can_place_wall_equipment(equipment, tile)),
        false,
    ) {
        ui.start_placement(Placement::Wall(equipment));
    }
}

fn traps(view: &mut egui::Ui, battle: &Battle, ui: &mut Interface) {
    view.label(
        RichText::new(format!(
            "{} deployed · place on open ground",
            battle.traps.len()
        ))
        .color(MUTED)
        .size(13.),
    );
    for kind in TrapKind::ALL {
        let [scrap, ammo, fuel] = kind.cost();
        let mut cost = format!("{} · {scrap} scrap", kind.name());
        if ammo > 0 {
            cost.push_str(&format!(" + {ammo} ammo"));
        }
        if fuel > 0 {
            cost.push_str(&format!(" + {fuel} fuel"));
        }
        if small(
            view,
            &cost,
            battle.can_build_trap(kind),
            ui.placement == Some(Placement::Trap(kind)),
        ) {
            ui.start_placement(Placement::Trap(kind));
        }
        view.label(RichText::new(kind.description()).size(12.).color(MUTED));
    }
}

pub fn placement_hint(ctx: &egui::Context, message: &str) {
    egui::Area::new(Id::new("placement-hint"))
        .anchor(Align2::CENTER_BOTTOM, [0., -18.])
        .fade_in(false)
        .show(ctx, |view| {
            window_frame()
                .inner_margin(egui::Margin::symmetric(10, 7))
                .show(view, |view| {
                    view.label(RichText::new(message).size(13.).color(ACCENT));
                });
        });
}

pub fn shelter(view: &mut egui::Ui, battle: &mut Battle) {
    view.label(
        RichText::new(format!(
            "{} at the outpost · {} unassigned",
            battle.population,
            battle.unassigned()
        ))
        .color(ACCENT)
        .size(15.),
    );
    let away: u32 = battle
        .expeditions
        .routes
        .iter()
        .flatten()
        .map(|route| route.crew)
        .sum();
    if away > 0 {
        view.label(
            RichText::new(format!("{away} away on expeditions"))
                .color(MUTED)
                .size(13.),
        );
    }
    for job in Job::ALL {
        let (name, benefit) = job.details();
        let count = battle.assigned(job);
        let limit = battle.job_limit(job);
        view.separator();
        view.horizontal(|view| {
            view.vertical(|view| {
                view.label(RichText::new(name).size(16.).strong());
                view.label(RichText::new(benefit).size(12.).color(MUTED));
            });
            view.with_layout(egui::Layout::right_to_left(egui::Align::Center), |view| {
                let mut next = count;
                let increase = view
                    .add_enabled(
                        count < limit,
                        egui::Button::new("+").min_size(egui::vec2(23., 24.)),
                    )
                    .on_hover_text(format!("Assign to {name}"))
                    .clicked();
                view.add_sized([34., 24.], egui::DragValue::new(&mut next).range(0..=limit))
                    .on_hover_text(format!("{name} assignment"));
                let decrease = view
                    .add_enabled(
                        count > 0,
                        egui::Button::new("−").min_size(egui::vec2(23., 24.)),
                    )
                    .on_hover_text(format!("Unassign from {name}"))
                    .clicked();
                if increase {
                    next += 1;
                } else if decrease {
                    next = next.saturating_sub(1);
                }
                if next != count {
                    battle.assign(job, next);
                }
            });
        });
    }
    view.separator();
    let income = battle.production();
    let [ammo, fuel, scrap] = income.supplies;
    view.label(
        RichText::new(format!(
            "Next dawn · +{ammo} ammo · +{fuel} fuel · +{scrap} scrap · +{} research",
            income.research
        ))
        .color(ACCENT)
        .size(13.),
    );
    if battle.arrivals > 0 {
        let [ammo, fuel, scrap] = battle.last_production;
        view.label(
            RichText::new(format!(
                "Last dawn · +{} people · +{ammo} ammo · +{fuel} fuel · +{scrap} scrap · +{} research",
                battle.arrivals, battle.last_research
            ))
            .color(MUTED)
            .size(13.),
        );
    }
}

pub fn expedition_debriefs(view: &mut egui::Ui, battle: &Battle) {
    view.label(RichText::new("Recent debriefs").size(17.).strong());
    if battle.expeditions.recent.is_empty() {
        view.label(RichText::new("Reports appear here as expeditions return.").color(MUTED));
    }
    for report in battle.expeditions.recent.iter().take(3) {
        if report.missing {
            view.label(
                RichText::new(format!(
                    "{} missing · {} people lost",
                    report.route.spec().name,
                    report.crew
                ))
                .size(13.)
                .color(Color32::from_rgb(205, 132, 103)),
            );
        } else {
            let [ammo, fuel, scrap, tech] = report.resources;
            view.label(
                RichText::new(format!(
                    "{} returned · {}/{} crew, {} recruits",
                    report.route.spec().name,
                    report.returning,
                    report.crew,
                    report.recruits
                ))
                .size(13.)
                .color(ACCENT),
            );
            view.label(
                RichText::new(format!(
                    "+{ammo} ammo · +{fuel} fuel · +{scrap} scrap · +{tech} tech"
                ))
                .color(MUTED)
                .size(12.),
            );
        }
    }
}

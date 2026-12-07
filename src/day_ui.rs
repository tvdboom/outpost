use bevy_egui::egui::{self, Color32, RichText};

use crate::{
    battle::{Battle, Perimeter, TrapKind, Work},
    expeditions::Route,
    interface::{ACCENT, Interface, MUTED, small},
};

pub fn fortifications(view: &mut egui::Ui, battle: &mut Battle) {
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
        battle.scrap >= 12 && battle.wall < battle.wall_max,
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
                "Fence · {} / {} HP",
                battle.fence.health.ceil() as u32,
                Perimeter::HP as u32
            ))
            .color(MUTED)
            .size(13.),
        );
        if battle.fence.health < Perimeter::HP
            && small(
                view,
                "Repair fence   ·   15 scrap",
                battle.scrap >= 15,
                false,
            )
        {
            battle.repair_fence();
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
        "Build outer fence   ·   39 scrap",
        battle.scrap >= 39,
        false,
    ) {
        battle.build_fence();
    }
    if !battle.tower {
        if small(
            view,
            "Build watchtower   ·   55 scrap",
            battle.scrap >= 55,
            false,
        ) {
            battle.build_tower();
        }
    } else {
        view.label(
            RichText::new("Watchtower · extended weapon range")
                .color(MUTED)
                .size(13.),
        );
    }
    if !battle.searchlight {
        if small(
            view,
            "Install searchlight   ·   44 scrap",
            battle.scrap >= 44,
            false,
        ) {
            battle.build_light();
        }
    } else {
        view.label(
            RichText::new("Searchlight · lit targets take more damage")
                .color(MUTED)
                .size(13.),
        );
    }
}

pub fn traps(view: &mut egui::Ui, battle: &Battle, ui: &mut Interface) {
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
            ui.trap == Some(kind),
        ) {
            ui.trap = if ui.trap == Some(kind) {
                None
            } else {
                Some(kind)
            };
            ui.trap_hint = "Click clear ground beyond the walls to place. Esc cancels.";
        }
    }
}

pub fn shelter(view: &mut egui::Ui, battle: &mut Battle) {
    view.label(
        RichText::new(format!("{} survivors at the outpost", battle.population))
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
    egui::ComboBox::from_id_salt("workers")
        .selected_text(format!("Work focus · {}", battle.work.name()))
        .width(view.available_width())
        .show_ui(view, |view| {
            for work in Work::ALL {
                view.selectable_value(&mut battle.work, work, work.name());
            }
        });
    let [ammo, fuel, scrap] = battle.work.output(battle.population);
    view.label(
        RichText::new(format!(
            "Projected · {ammo} ammo / {fuel} fuel / {scrap} scrap"
        ))
        .color(MUTED)
        .size(13.),
    );
    if battle.arrivals > 0 {
        let [ammo, fuel, scrap] = battle.last_production;
        view.label(
            RichText::new(format!(
                "Last dawn · +{} people / +{ammo} ammo / +{fuel} fuel / +{scrap} scrap",
                battle.arrivals
            ))
            .color(MUTED)
            .size(13.),
        );
    }
}

pub fn expeditions(view: &mut egui::Ui, battle: &mut Battle) {
    view.label(
        RichText::new(format!(
            "{} technology · {} jeeps available",
            battle.expeditions.technology,
            battle.expeditions.available_jeeps()
        ))
        .color(ACCENT)
        .size(14.),
    );
    if battle.expeditions.jeeps > 0 {
        view.checkbox(
            &mut battle.expeditions.prefer_jeep,
            "Assign a jeep when available",
        );
    }
    for route in Route::ALL {
        let spec = route.spec();
        if let Some(departure) = &battle.expeditions.routes[route as usize] {
            view.label(
                RichText::new(format!(
                    "{} · returns Day {}{}",
                    spec.name,
                    departure.dawn,
                    if departure.jeep { " (jeep)" } else { "" }
                ))
                .color(ACCENT)
                .size(14.),
            );
        } else {
            let (enabled, jeep, fuel) = battle.quote_expedition(route);
            if small(
                view,
                &format!("Send {}{}", spec.name, if jeep { " (jeep)" } else { "" }),
                enabled,
                false,
            ) {
                battle.launch_expedition(route);
            }
            view.label(
                RichText::new(format!(
                    "{} night{} · {} people · {} ammo · {} fuel",
                    spec.nights,
                    if spec.nights == 1 { "" } else { "s" },
                    spec.crew,
                    spec.ammo,
                    fuel
                ))
                .color(MUTED)
                .size(12.),
            );
        }
        view.add_space(4.);
    }
    let (tech, scrap) = battle.expeditions.jeep_cost();
    if battle.expeditions.jeeps < 3
        && small(
            view,
            &format!("Repair a jeep · {tech} tech + {scrap} scrap"),
            battle.expeditions.technology >= tech && battle.scrap >= scrap,
            false,
        )
    {
        battle.repair_jeep();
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

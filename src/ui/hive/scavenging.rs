use bevy_egui::egui::{self, RichText};

use crate::{
    hive::{
        Evolution, Hive, Order, ScavengePlan, ScavengeReturn, ScavengeReward, ScavengeRoute,
        WorkerRole,
    },
    outposts::expeditions::Route,
    ui::{
        hud::{
            Glyph,
            expedition::{self, MissionAction, mission_card, mission_cards, readout, return_eta},
            inspector_balances, inspector_header_row,
        },
        interface::{ACCENT, INK, Interface, MUTED, scrollbar_cursor, window_frame},
        mobile,
    },
};

const RESOURCES: [(Glyph, &str); 3] = [
    (Glyph::Biomass, "Biomass"),
    (Glyph::Resin, "Resin"),
    (Glyph::Essence, "Essence"),
];

pub(super) fn draw(view: &mut egui::Ui, hive: &Hive, ui: &mut Interface) -> Option<Order> {
    let panel_height = view.available_height().max(0.);
    let crew = hive.assigned(WorkerRole::Queen);
    let row = inspector_header_row(view);
    inspector_balances(
        view,
        view.make_persistent_id("scavenger-crew"),
        row,
        ACCENT,
        16.,
        &[(Glyph::Ant, crew.to_string(), "Workers available")],
    );
    if hive.researched(Evolution::SafePassage) {
        plan_controls(view, row, hive, &mut ui.scavenge_plan);
    }
    if let Some(result) = hive.last_scavenge {
        view.label(RichText::new(format!("Day {} · {}", result.day, result.route.name())).strong());
        view.colored_label(MUTED, result_label(result));
    }

    let height = view.available_height().max(0.);
    let mut route = None;
    let body = egui::ScrollArea::vertical()
        .id_salt("scavenger-routes")
        .max_height(height)
        .auto_shrink([false, false])
        .show(view, |view| {
            mission_cards(
                view,
                ScavengeRoute::ALL,
                panel_height,
                height,
                |card, mission, compact, card_height| {
                    if route_card(card, hive, ui, mission, compact, card_height) {
                        route = Some(mission);
                    }
                },
            );
        });
    scrollbar_cursor(view, body);
    route.map(|route| Order::Scavenge(route, ui.scavenge_plan))
}

fn plan_controls(view: &mut egui::Ui, row: egui::Rect, hive: &Hive, plan: &mut ScavengePlan) {
    let guided = hive.researched(Evolution::GuidedSearch);
    let narrow = row.width() < 580.;
    let mut controls = view.new_child(
        egui::UiBuilder::new()
            .max_rect(row)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    if let Some(trip) = hive.scavenging {
        *plan = trip.plan;
    }
    if plan.target.is_some_and(|project| hive.researched(project)) {
        plan.target = None;
    }
    let active = hive.scavenging.is_some();
    controls.add_enabled_ui(!active, |view| {
        view.spacing_mut().interact_size.y = row.height() - 3.;
        view.checkbox(&mut plan.safe_passage, "Safe passage (+1 night)")
            .on_hover_text("The crew cannot go missing. Individual workers can still die.");
    });
    if !guided {
        return;
    }
    let mut picker = |view: &mut egui::Ui| {
        let mut projects: Vec<_> = hive.discoverable_evolutions().collect();
        if projects.is_empty() {
            return;
        }
        projects.sort_by_key(|project| project.spec().name);
        view.add_enabled_ui(!active, |view| {
            if mobile::compact(view.ctx().content_rect()) {
                view.spacing_mut().interact_size.y = mobile::TAP_HEIGHT;
            }
            view.label("Search for");
            egui::ComboBox::from_id_salt("scavenger-target")
                .width(view.available_width().min(200.))
                .selected_text(
                    plan.target
                        .map_or("Any project", |project| project.spec().name),
                )
                .show_ui(view, |view| {
                    view.selectable_value(&mut plan.target, None, "Any project");
                    for project in projects {
                        let spec = project.spec();
                        view.selectable_value(&mut plan.target, Some(project), spec.name)
                            .on_hover_text(spec.effect);
                    }
                })
                .response
                .on_hover_text("Choose what the crew discovers if the search succeeds.");
        });
    };
    if narrow {
        view.horizontal(picker);
    } else {
        picker(&mut controls);
    }
}

fn route_card(
    view: &mut egui::Ui,
    hive: &Hive,
    ui: &Interface,
    route: ScavengeRoute,
    compact: bool,
    card_height: f32,
) -> bool {
    let profile = route.profile();
    let crew = profile.spec().crew;
    let available = hive.assigned(WorkerRole::Queen);
    let active = hive.scavenging.filter(|trip| trip.route == route);
    let [biomass, resin] = route.costs();
    let art = ui.scavenger_textures[route as usize];
    mission_card(view, art, compact, card_height, |view| {
        view.label(
            RichText::new(route.name())
                .color(INK)
                .size(if compact { 18. } else { 21. })
                .strong(),
        );
        let plan = ui.scavenge_plan;
        let (short, long) = plan
            .nights(route, hive.researched(Evolution::ScentTrails))
            .into_inner();
        let timing = active.map_or_else(
            || match (short, long) {
                (1, 1) => "1 night".to_owned(),
                (a, b) if a == b => format!("{a} nights"),
                _ => format!("{short}–{long} nights"),
            },
            |trip| return_eta(trip.return_window()),
        );
        view.label(RichText::new(timing).size(14.).color(ACCENT));
        if !compact {
            view.separator();
        }
        view.label(RichText::new("Commit and risk").color(INK).strong());
        view.horizontal_wrapped(|view| {
            for (glyph, cost, name) in [
                (Glyph::Ant, crew, "workers"),
                (Glyph::Biomass, biomass, "Biomass"),
                (Glyph::Resin, resin, "Resin"),
            ] {
                readout(
                    view,
                    glyph,
                    cost.to_string(),
                    format!("{cost} {name} required"),
                );
            }
        });
        view.horizontal_wrapped(|view| {
            let missing = format!("{:.1}", 100. * plan.missing_chance(route));
            let missing = missing.trim_end_matches(".0");
            let casualties = format!("{:.0}", 100. * Route::CASUALTY_CHANCE);
            readout(
                view,
                Glyph::Skull,
                format!("{missing}%"),
                format!("{missing}% chance the whole crew goes missing"),
            );
            readout(
                view,
                Glyph::Health,
                format!("{casualties}%"),
                format!("{casualties}% chance of casualties on return"),
            );
        });
        if !compact {
            view.separator();
        }
        view.label(RichText::new("Recover on return").color(INK).strong());
        view.horizontal_wrapped(|view| {
            view.spacing_mut().item_spacing.x = 9.;
            for ((glyph, name), range) in RESOURCES.into_iter().zip(route.supply_ranges()) {
                let (low, high) = range.into_inner();
                let amount = format!("{low}–{high}");
                readout(
                    view,
                    glyph,
                    amount.clone(),
                    format!("{amount} {name} in a supply haul"),
                );
            }
        });
        let odds = format!("{:.0}%", hive.scavenge_discovery_chance(route) * 100.);
        let discovery = format!("{odds} chance to also discover an Evolution project on return");
        readout(view, Glyph::Research, odds, discovery);
        let blocker = if hive.scavenging.is_some() {
            Some("Only one scavenging mission can be active at a time.")
        } else if available < crew {
            Some("Release workers from other roles in the Queen’s chamber to send this crew.")
        } else if !hive.can_scavenge(route, plan) {
            Some("You need more Biomass or Resin to send this crew.")
        } else {
            None
        };
        MissionAction {
            name: route.name(),
            enabled: blocker.is_none(),
            blocker,
        }
    })
}

fn result_label(result: ScavengeReturn) -> String {
    let mut haul = match result.reward {
        ScavengeReward::Supplies([biomass, resin, essence]) => {
            format!("+{biomass} Biomass · +{resin} Resin · +{essence} Essence")
        }
        ScavengeReward::Discovery(project) => format!("Discovered {}", project.spec().name),
        ScavengeReward::Missing => return format!("Crew missing · {} workers lost", result.lost),
    };
    if let Some(discovery) = result.discovery {
        haul.push_str(&format!(" · Discovered {}", discovery.spec().name));
    }
    if result.lost == 0 {
        format!("{haul} · {} returned", result.returned)
    } else {
        format!(
            "{haul} · {} returned · {} lost",
            result.returned, result.lost
        )
    }
}

pub(super) fn notices(ctx: &egui::Context, hive: &Hive, day: u32, ui: &Interface) {
    if let Some((sent_on, start)) = ui.scavenge_sent_at
        && sent_on == day
        && let Some(trip) = hive.scavenging.filter(|trip| trip.sent_on == sent_on)
        && ctx.input(|input| input.time) as f32 - start < expedition::FOOT_DEPARTURE_CALLOUT_SECS
    {
        expedition::callout(ctx, "Scavengers", trip.return_window());
        return;
    }

    let Some(result) = hive.last_scavenge.filter(|trip| trip.day == day) else {
        return;
    };
    let id = egui::Id::new(("scavenge-return", day));
    if ctx.data(|data| data.get_temp::<bool>(id)).unwrap_or(false) {
        return;
    }
    let (area, width) = expedition::toast_area(id, ctx.content_rect());
    area.show(ctx, |view| {
        view.set_max_width(width);
        window_frame().show(view, |view| {
            view.horizontal(|view| {
                view.label(RichText::new(result.route.name()).color(ACCENT).strong());
                if view.button("×").on_hover_text("Dismiss").clicked() {
                    ctx.data_mut(|data| data.insert_temp(id, true));
                }
            });
            view.label(result_label(result));
        });
    });
}

#[test]
fn scavenging_options_update_risk_timing_and_target_on_desktop_and_phone() {
    use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect, vec2};

    for size in [vec2(1050., 530.), vec2(350., 585.)] {
        let ctx = egui::Context::default();
        let mut ui = Interface::default();
        let mut hive = Hive::default();
        hive.apply_cheat(false);
        for project in [
            Evolution::ScentTrails,
            Evolution::SafePassage,
            Evolution::GuidedSearch,
        ] {
            assert!(hive.apply(Order::Research(project), false, 0.));
        }
        let mut frame = |events| {
            let mut selected = None;
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                    events,
                    ..Default::default()
                },
                |view| selected = draw(view, &hive, &mut ui),
            );
            output.textures_delta.clear();
            (output, selected)
        };
        let position = |output: &egui::FullOutput, label: &str| {
            output
                .shapes
                .iter()
                .find_map(|shape| {
                    let egui::Shape::Text(text) = &shape.shape else {
                        return None;
                    };
                    let bounds = text.visual_bounding_rect();
                    (text.galley.text() == label && shape.clip_rect.contains_rect(bounds))
                        .then_some(bounds.center())
                })
                .unwrap_or_else(|| panic!("{label} is clipped at {size:?}"))
        };
        frame(vec![]);
        let (output, _) = frame(vec![]);
        position(&output, "1 night");
        position(&output, "7.5%");
        let mut click = |pos| {
            let button = |pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            frame(vec![Event::PointerMoved(pos), button(true)]);
            let (_, order) = frame(vec![button(false)]);
            (frame(vec![]).0, order)
        };
        let (output, _) = click(position(&output, "Safe passage (+1 night)"));
        position(&output, "2 nights");
        position(&output, "0%");
        let (output, _) = click(position(&output, "Any project"));
        let (output, _) = click(position(&output, "Chitin Brood"));
        position(&output, "Chitin Brood");
        let (_, order) = click(position(&output, "Send"));
        assert!(matches!(
            order,
            Some(Order::Scavenge(
                ScavengeRoute::RootHollows,
                ScavengePlan {
                    safe_passage: true,
                    target: Some(Evolution::ChitinBrood)
                }
            ))
        ));
    }
}

use bevy_egui::egui::{self, Align2, Color32, FontId, Id, RichText, Stroke, TextureId};

use crate::{
    battle::Battle,
    day_ui::expedition_debriefs,
    expeditions::{RESERVE_CREW, Route},
    fort::ExpeditionLaunch,
    interface::{ACCENT, BORDER, INK, Interface, MUTED, action, small, window_frame},
};

const REWARD: Color32 = Color32::from_rgb(175, 205, 143);
const RISK: Color32 = Color32::from_rgb(235, 155, 127);

pub(super) fn draw(view: &mut egui::Ui, battle: &mut Battle, ui: &mut Interface, height: f32) {
    let compact = height < 425.;
    view.horizontal_wrapped(|view| {
        view.label(
            RichText::new(format!(
                "{} tech  ·  {} / {} jeeps ready",
                battle.expeditions.technology,
                battle.expeditions.available_jeeps(),
                battle.expeditions.jeeps,
            ))
            .color(ACCENT)
            .size(15.),
        );
        if battle.expeditions.jeeps > 0 {
            view.checkbox(&mut battle.expeditions.prefer_jeep, "Prefer jeeps");
        }
        view.label(
            RichText::new(format!(
                "{} crew available · keep {RESERVE_CREW} at the fort",
                battle.expedition_crew(),
            ))
            .color(MUTED)
            .size(13.),
        );
    });
    view.add_space(4.);

    let mut launch = None;
    let mut draw_card = |card: &mut egui::Ui, route: Route| {
        if route_card(
            card,
            battle,
            route,
            ui.expedition_textures[route as usize],
            compact,
        ) {
            launch = Some(route);
        }
    };
    if view.available_width() >= 630. {
        view.spacing_mut().item_spacing.x = 12.;
        view.columns(Route::ALL.len(), |columns| {
            for (column, route) in columns.iter_mut().zip(Route::ALL) {
                draw_card(column, route);
            }
        });
    } else {
        for route in Route::ALL {
            draw_card(view, route);
        }
    }

    if let Some(route) = launch
        && battle.launch_expedition(route)
        && let Some(departure) = &battle.expeditions.routes[route as usize]
    {
        ui.departures.push_back(ExpeditionLaunch {
            route,
            dawn: departure.dawn,
            jeep: departure.jeep,
            elapsed: 0.,
        });
        ui.selected = None;
        ui.hovered = None;
    }

    view.add_space(5.);
    let (tech, scrap) = battle.expeditions.jeep_cost();
    if battle.expeditions.jeeps < 3
        && small(
            view,
            &format!("Repair a jeep   ·   {tech} tech + {scrap} scrap"),
            battle.expeditions.technology >= tech && battle.scrap >= scrap,
            false,
        )
    {
        battle.repair_jeep();
    }
    if !battle.expeditions.recent.is_empty() {
        view.separator();
        expedition_debriefs(view, battle);
    }
}

fn route_card(
    view: &mut egui::Ui,
    battle: &Battle,
    route: Route,
    art: Option<TextureId>,
    compact: bool,
) -> bool {
    let spec = route.spec();
    let active = battle.expeditions.routes[route as usize].as_ref();
    let (can_launch, assigned_jeep, _) = battle.quote_expedition(route);
    let jeep = active.map_or(assigned_jeep, |departure| departure.jeep);
    let fuel = route.fuel_cost(jeep);
    let [
        [ammo_low, fuel_low, scrap_low],
        [ammo_high, fuel_high, scrap_high],
    ] = route.supply_range(jeep);
    let [tech, recruit] = Route::bonus_chances();
    let missing = format!("{:.1}", 100. * route.missing_chance(jeep));
    let missing = missing.trim_end_matches(".0");
    let casualties = 100. * Route::casualty_chance(jeep);
    let width = (view.available_width() - 22.).max(1.);

    egui::Frame::new()
        .fill(Color32::from_rgb(29, 35, 31))
        .corner_radius(8)
        .stroke(Stroke::new(1., BORDER))
        .inner_margin(egui::Margin::symmetric(10, if compact { 7 } else { 10 }))
        .show(view, |view| {
            view.set_width(width);
            view.style_mut().override_font_id = Some(FontId::proportional(13.));
            view.spacing_mut().item_spacing.y = if compact { 2. } else { 4. };
            let height = (width * 0.5).min(if compact { 57. } else { 175. });
            let size = egui::vec2(width, height);
            if let Some(art) = art {
                let crop = 0.5 - height / width;
                let uv = egui::Rect::from_min_max(egui::pos2(0., crop), egui::pos2(1., 1. - crop));
                view.add(egui::Image::new((art, size)).uv(uv).corner_radius(4));
            } else {
                view.allocate_space(size);
            }
            view.add_space(3.);
            view.label(
                RichText::new(spec.name)
                    .color(INK)
                    .size(if compact { 18. } else { 21. })
                    .strong(),
            );
            let nights = if spec.nights == 1 { "night" } else { "nights" };
            let transport = if jeep { "Jeep" } else { "On foot" };
            view.label(
                RichText::new(format!("{} {nights}  ·  {transport}", spec.nights))
                    .size(14.)
                    .color(ACCENT),
            );
            if !compact {
                view.separator();
            }
            view.label(RichText::new("Recover on return").color(REWARD).strong());
            view.label(format!(
                "{ammo_low}–{ammo_high} ammo  ·  {fuel_low}–{fuel_high} fuel"
            ));
            view.label(format!("{scrap_low}–{scrap_high} scrap"));
            view.label(
                RichText::new(format!(
                    "{:.0}% tech  ·  {:.0}% recruits",
                    tech * 100.,
                    recruit * 100.
                ))
                .color(MUTED),
            );
            if !compact {
                view.separator();
            }
            view.label(RichText::new("Commit and risk").color(RISK).strong());
            view.horizontal_wrapped(|view| {
                for (cost, available, name) in [
                    (spec.crew, battle.expedition_crew(), "crew"),
                    (spec.ammo, battle.ammo, "ammo"),
                    (fuel, battle.fuel, "fuel"),
                ] {
                    let color = if active.is_none() && cost > available {
                        RISK
                    } else {
                        INK
                    };
                    view.label(RichText::new(format!("{cost} {name}")).color(color));
                }
            });
            view.label(RichText::new(format!("{missing}% entire crew missing")).color(RISK));
            view.label(
                RichText::new(format!("{casualties:.0}% chance of casualties on return"))
                    .color(MUTED),
            );
            view.add_space(if compact { 2. } else { 5. });
            let label = if let Some(departure) = active {
                format!("Away · returns Day {}", departure.dawn)
            } else if can_launch {
                format!("Send {}", spec.name)
            } else {
                "Crew or supplies needed".to_owned()
            };
            action(
                view,
                &label,
                can_launch,
                true,
                width,
                if compact { 40. } else { 46. },
                16.,
            )
        })
        .inner
}

#[test]
fn all_routes_can_be_dispatched_at_minimum_window_size() {
    use crate::fort::{FortTarget, Site};

    let ctx = egui::Context::default();
    let mut battle = Battle::new("Test".into(), true);
    battle.fuel = 300;
    battle.expeditions.jeeps = 1;
    let mut ui = Interface::default();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(760., 570.));
    let mut frame = || {
        ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            |_| {
                super::inspector(
                    &ctx,
                    screen,
                    &mut battle,
                    &mut ui,
                    FortTarget::Site(Site::Garage),
                )
            },
        )
    };
    frame().textures_delta.clear();
    let mut output = frame();
    output.textures_delta.clear();
    for route in Route::ALL {
        let label = format!("Send {}", route.spec().name);
        assert!(
            output.shapes.iter().any(|clipped| {
                let egui::Shape::Text(text) = &clipped.shape else {
                    return false;
                };
                text.galley.text() == label
                    && clipped
                        .clip_rect
                        .contains_rect(text.visual_bounding_rect().expand2(egui::vec2(0., 10.)))
            }),
            "{label} is clipped"
        );
    }
}

pub(super) fn callout(ctx: &egui::Context, departure: &ExpeditionLaunch) {
    let transport = if departure.jeep { "Jeep" } else { "On foot" };
    egui::Area::new(Id::new("expedition-departure"))
        .anchor(Align2::CENTER_TOP, [0., 88.])
        .fade_in(false)
        .show(ctx, |view| {
            window_frame()
                .inner_margin(egui::Margin::symmetric(16, 8))
                .show(view, |view| {
                    view.label(
                        RichText::new(format!("{} dispatched", departure.route.spec().name))
                            .color(ACCENT)
                            .size(17.)
                            .strong(),
                    );
                    view.label(
                        RichText::new(format!("{transport}  ·  Returns Day {}", departure.dawn))
                            .color(MUTED),
                    );
                });
        });
}

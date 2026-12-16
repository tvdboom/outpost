use bevy_egui::egui::{self, RichText, Vec2, vec2};

use crate::{
    hive::{Evolution, Hive, Order},
    ui::{
        day::{quantity_control, quantity_control_width},
        hud::purchase::PurchaseBlocker,
        interface::{ACCENT, INK, Interface, MUTED, action},
        mobile,
    },
};

pub(super) fn draw(view: &mut egui::Ui, hive: &Hive, ui: &Interface) -> Option<Order> {
    let mut order = None;
    let size = mobile::TAP_HEIGHT;
    option(
        view,
        ui.evolution_textures[Evolution::FermentationChamber as usize],
        "Ferment resin",
        "Brew one batch of Biomass per day. The pool refills at dawn.",
        format!(
            "{} Resin   ·   {} Biomass",
            hive.resources[1], hive.resources[0]
        ),
        |view| {
            let label = if hive.fermented_today {
                "Next batch at dawn".to_owned()
            } else {
                format!(
                    "Convert {} Resin into {} Biomass",
                    Hive::FERMENT_RESIN,
                    hive.ferment_biomass()
                )
            };
            if action(
                view,
                &label,
                hive.can_ferment(),
                true,
                view.available_width(),
                size,
                15.,
            ) {
                order = Some(Order::Ferment);
            }
            if !hive.fermented_today && hive.resources[1] < Hive::FERMENT_RESIN {
                PurchaseBlocker::Resources("Not enough Resin".into()).show_below(view, 0.);
            }
        },
    );
    view.separator();
    view.horizontal_wrapped(|view| {
        view.label(
            RichText::new(format!(
                "Preserved eggs   {} / {}",
                hive.stored_eggs(),
                Hive::EGG_LIMIT
            ))
            .size(18.)
            .strong()
            .color(INK),
        );
        view.colored_label(
            ACCENT,
            format!("At dusk   {} / {}", hive.eggs_at_dusk(), Hive::EGG_LIMIT),
        );
    });
    view.label("At dusk, the pool stores one egg for each unused point of breeding capacity. Eggs stay fresh until you use them.");
    view.separator();
    option(
        view,
        ui.evolution_textures[Evolution::IncubationBeds as usize],
        "Boost the Hatchery",
        "Each egg adds 1 point of breeding capacity today. You can take back unused eggs.",
        format!(
            "Breeding capacity left   {} / {}",
            hive.breeding_remaining(),
            hive.breeding_capacity()
        ),
        |view| {
            view.label("Eggs assigned");
            view.allocate_ui(vec2(quantity_control_width(size), size), |view| {
                if let Some(count) = quantity_control(
                    view,
                    size,
                    hive.hatchery_eggs(),
                    hive.hatchery_egg_range(),
                    [
                        "Eggs assigned to the Hatchery today",
                        "Assign an egg",
                        "Return an unused egg",
                    ],
                ) {
                    order = Some(Order::SetHatcheryEggs(count));
                }
            });
        },
    );
    view.separator();
    option(
        view,
        ui.evolution_textures[Evolution::QueenAttendants as usize],
        "Grow the workforce",
        "Hatch a permanent worker. It attends the queen until you give it a job.",
        format!("Colony workers   {}", hive.population()),
        |view| {
            let cost = format!("Hatch worker  ·  {} eggs", Hive::EGGS_PER_WORKER);
            if action(
                view,
                &cost,
                hive.can_hatch_worker(),
                true,
                view.available_width(),
                size,
                15.,
            ) {
                order = Some(Order::HatchWorker);
            }
        },
    );
    order
}

fn option(
    view: &mut egui::Ui,
    art: Option<egui::load::SizedTexture>,
    title: &str,
    description: &str,
    balance: String,
    controls: impl FnOnce(&mut egui::Ui),
) {
    let wide = view.available_width() >= 680.;
    let edge = if wide { 112. } else { 72. };
    let details = |view: &mut egui::Ui| {
        view.horizontal_top(|view| {
            if let Some(texture) = art {
                view.add(
                    egui::Image::new(texture)
                        .fit_to_exact_size(Vec2::splat(edge))
                        .corner_radius(5),
                );
            }
            view.vertical(|view| {
                if wide {
                    view.add_space(8.);
                }
                view.label(
                    RichText::new(title)
                        .size(if wide { 20. } else { 17. })
                        .strong()
                        .color(INK),
                );
                view.label(description);
                view.colored_label(MUTED, balance);
            });
        });
    };
    if wide {
        view.allocate_ui_with_layout(
            vec2(view.available_width(), edge),
            egui::Layout::left_to_right(egui::Align::Center),
            |view| {
                let width = view.available_width() - 280. - view.spacing().item_spacing.x;
                view.allocate_ui(vec2(width, edge), |view| {
                    view.set_width(width);
                    details(view);
                });
                view.vertical_centered(controls);
            },
        );
    } else {
        details(view);
        view.vertical_centered(controls);
    }
}

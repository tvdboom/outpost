use bevy_egui::egui::{self, Align2, Color32, FontId, RichText, Stroke, Vec2, vec2};

use crate::{
    combat::{Battle, CulturePreview},
    hive::{Culture, Evolution, Hive, Order},
    ui::{
        hud::{Glyph, currency_amount},
        interface::{ACCENT, BORDER, INK, Interface, MUTED, action, action_surface},
        mobile,
    },
};

pub(super) fn draw(view: &mut egui::Ui, hive: &Hive, ui: &Interface) -> Option<Order> {
    let mut order = None;
    view.style_mut().interaction.selectable_labels = false;
    view.spacing_mut().item_spacing = vec2(10., 10.);
    let columns = if view.available_width() >= 820. { 2 } else { 1 };
    let roomy = view.available_width() >= 960. && view.available_height() >= 500.;
    for row in Culture::ALL.chunks(columns) {
        view.columns(columns, |views| {
            for (&culture, view) in row.iter().zip(views) {
                view.push_id(culture as usize, |view| {
                    order = culture_card(view, hive, ui, culture, roomy).or(order);
                });
            }
        });
    }
    order
}

fn culture_card(
    view: &mut egui::Ui,
    hive: &Hive,
    ui: &Interface,
    culture: Culture,
    roomy: bool,
) -> Option<Order> {
    let prepared = hive
        .cultures
        .prepared
        .iter()
        .position(|&slot| slot == culture);
    let art = match culture {
        Culture::Bloom => Evolution::NestingBrood,
        Culture::Molt => Evolution::LayeredCarapace,
        Culture::Acid => Evolution::MortarBrood,
        Culture::Rebirth => Evolution::RoyalBrood,
        Culture::Pact => Evolution::AdrenalGlands,
        Culture::Echo => Evolution::DeepNurseries,
    };
    let mut order = None;
    let edge = if prepared.is_some() { ACCENT } else { BORDER };
    let frame = egui::Frame::new()
        .fill(Color32::from_rgb(28, 35, 30))
        .inner_margin(if roomy { 12 } else { 9 })
        .stroke(Stroke::new(1., edge))
        .corner_radius(6);
    frame.show(view, |view| {
        view.set_width(view.available_width());
        view.spacing_mut().item_spacing.y = if roomy { 8. } else { 4. };
        let compact = view.available_width() < 390.;
        let touch = mobile::compact(view.ctx().content_rect()) || ui.touch_input;
        let height = if touch { mobile::TAP_HEIGHT } else { 30. };
        view.horizontal_top(|view| {
            if let Some(texture) = ui.evolution_textures[art as usize] {
                let edge = if compact {
                    42.
                } else if roomy {
                    96.
                } else {
                    80.
                };
                view.add(
                    egui::Image::new(texture)
                        .fit_to_exact_size(Vec2::splat(edge))
                        .corner_radius(5),
                );
            }
            view.vertical(|view| {
                view.horizontal(|view| {
                    view.label(RichText::new(culture.name()).size(17.).strong().color(INK));
                    activation_costs(view, culture);
                });
                if !compact {
                    view.label(culture.description());
                }
            });
        });
        if compact {
            view.label(culture.description());
        }
        if let Some(slot) = prepared {
            let (row, _) = view
                .allocate_exact_size(vec2(view.available_width(), height), egui::Sense::hover());
            view.painter().text(
                row.center(),
                Align2::CENTER_CENTER,
                format!("Prepared in slot {}", slot + 1),
                FontId::proportional(14.),
                ACCENT,
            );
        } else if hive.cultures.knows(culture) {
            let half = (view.available_width() - view.spacing().item_spacing.x) * 0.5;
            view.horizontal(|view| {
                for (i, label) in ["Replace slot 1", "Replace slot 2"].iter().enumerate() {
                    if action(view, label, true, false, half, height, 14.) {
                        order = Some(Order::PrepareCulture(i, culture));
                    }
                }
            });
        } else {
            let label = format!("Unlock  ·  {} Essence", Culture::UNLOCK_COST);
            if action(
                view,
                &label,
                hive.essence() >= Culture::UNLOCK_COST,
                true,
                view.available_width(),
                height,
                14.,
            ) {
                order = Some(Order::UnlockCulture(culture));
            }
        }
    });
    order
}

fn activation_costs(view: &mut egui::Ui, culture: Culture) {
    let [resin, essence] = culture.cost();
    let costs = [
        (Glyph::Resin, resin, "Resin"),
        (Glyph::Essence, essence, "Essence"),
    ];
    let size = 13.;
    let gap = 10.;
    let (row, _) =
        view.allocate_exact_size(vec2(view.available_width(), 18.), egui::Sense::hover());
    let mut right = row.right_center();
    for (icon, amount, resource) in costs.into_iter().rev() {
        let left = currency_amount(view.painter(), right, icon, amount, ACCENT, size);
        let bounds = egui::Rect::from_min_max(
            egui::pos2(left, row.top()),
            egui::pos2(right.x, row.bottom()),
        );
        let description = format!("{amount} {resource} per activation");
        let response = view.interact(bounds, view.id().with(resource), egui::Sense::hover());
        response
            .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &description));
        response.on_hover_text(description);
        right.x = left - gap;
    }
}

pub(super) fn night(view: &mut egui::Ui, battle: &Battle, hive: &Hive) -> Option<Order> {
    let mut order = None;
    let last_chance = if hive.spawned == hive.wave.len() && battle.hostiles() == 0 {
        battle.last_culture_chance()
    } else {
        None
    };
    view.horizontal(|view| {
        view.label(RichText::new("Night cultures").size(18.).color(ACCENT));
        if let Some(left) = last_chance {
            view.colored_label(ACCENT, format!("Dawn in {left:.1}s"));
        }
    });
    view.colored_label(
        MUTED,
        format!(
            "{} Resin   ·   {} Essence",
            hive.resources[1],
            hive.essence()
        ),
    );
    for culture in hive.cultures.prepared {
        let spent = hive.cultures.spent(culture);
        let enough = hive.can_pay_culture(culture);
        let preview = (!spent && enough)
            .then(|| battle.culture_preview(culture))
            .flatten();
        let enabled = preview.is_some();
        let remaining = spent
            .then(|| battle.culture_seconds_left(culture))
            .flatten();
        let (row, response, color) =
            action_surface(view, enabled, enabled, view.available_width(), 51.);
        let painter = view.painter();
        let top = row.left_top() + vec2(9., 15.);
        painter.text(
            top,
            Align2::LEFT_CENTER,
            culture.name(),
            FontId::proportional(15.),
            color,
        );
        let right = row.right() - 9.;
        if spent {
            let label = if remaining.is_some() {
                "Active"
            } else if culture == Culture::Echo && hive.cultures.echo {
                "Armed"
            } else {
                "Used"
            };
            painter.text(
                egui::pos2(right, top.y),
                Align2::RIGHT_CENTER,
                label,
                FontId::proportional(13.),
                MUTED,
            );
        } else {
            for ((icon, amount), offset) in [Glyph::Resin, Glyph::Essence]
                .into_iter()
                .zip(culture.cost())
                .zip([40., 0.])
            {
                currency_amount(
                    painter,
                    egui::pos2(right - offset, top.y),
                    icon,
                    amount,
                    ACCENT,
                    13.,
                );
            }
        }
        let status = if spent {
            if let Some(left) = remaining {
                let effect = if culture == Culture::Pact {
                    "Stronger strikes"
                } else {
                    "Shielding mist"
                };
                format!("{effect}  ·  {left:.1}s")
            } else if culture == Culture::Echo && hive.cultures.echo {
                "Next hatch doubled".into()
            } else {
                "Ready next night".into()
            }
        } else if !enough {
            let [r, e] = culture.cost();
            format!("Need {r} Resin + {e} Essence")
        } else {
            match preview {
                Some(CulturePreview::Bloom {
                    clouds,
                    young,
                    acid,
                }) => format!("{clouds} mist  ·  {young} young  ·  {acid} acid"),
                Some(CulturePreview::Count(n)) if culture == Culture::Acid => {
                    format!("{n} acid strikes")
                }
                Some(CulturePreview::Count(n)) if culture == Culture::Molt => {
                    format!("Heal {n} brood")
                }
                Some(CulturePreview::Count(n)) => format!("Empower {n} brood"),
                Some(CulturePreview::Brood(kind)) => kind.spec().name.to_owned(),
                None => match culture {
                    Culture::Molt => "No wounded brood",
                    Culture::Pact => "No active brood",
                    Culture::Echo => "No more hatches",
                    Culture::Acid => "No remains near defenses",
                    Culture::Bloom if last_chance.is_some() => "Waiting for spores to ripen",
                    _ => "Waiting for casualties",
                }
                .into(),
            }
        };
        painter.text(
            top + vec2(0., 20.),
            Align2::LEFT_CENTER,
            &status,
            FontId::proportional(13.),
            if enabled {
                Color32::from_rgb(240, 211, 159)
            } else {
                MUTED
            },
        );
        response.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::WidgetType::Button,
                enabled,
                format!("{} · {status}", culture.name()),
            )
        });
        if response.on_hover_text(culture.description()).clicked() && enabled {
            order = Some(Order::ActivateCulture(culture));
        }
    }
    order
}

#[test]
fn culture_costs_stay_in_the_top_right_on_desktop_and_mobile() {
    use crate::ui::hud::CURRENCY_ICON_WIDTH;

    let hive = Hive::default();
    let mut ui = Interface::default();
    ui.evolution_textures
        .fill(Some(egui::load::SizedTexture::new(
            egui::TextureId::User(50),
            [320., 320.],
        )));
    for width in [520., 350., 280.] {
        for culture in Culture::ALL {
            let ctx = egui::Context::default();
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(width + 16., 300.));
            let mut right = 0.;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                },
                |view| {
                    view.set_width(width);
                    view.spacing_mut().item_spacing = vec2(10., 10.);
                    right = view.next_widget_position().x + view.available_width();
                    culture_card(view, &hive, &ui, culture, width >= 480.);
                },
            );
            output.textures_delta.clear();
            let text_rect = |label: &str| {
                output.shapes.iter().find_map(|shape| {
                    let egui::Shape::Text(text) = &shape.shape else {
                        return None;
                    };
                    let rect = text.visual_bounding_rect();
                    (text.galley.text() == label && shape.clip_rect.contains_rect(rect))
                        .then_some(rect)
                })
            };
            let title = text_rect(culture.name()).unwrap();
            let [resin, essence] = culture.cost();
            let price = |amount, name| {
                assert!(text_rect(&format!("{amount} {name}")).is_none());
                text_rect(&format!("{amount}"))
                    .unwrap_or_else(|| panic!("Missing {name} cost for {culture:?} at {width}"))
            };
            let resin = price(resin, "Resin");
            let essence = price(essence, "Essence");
            assert!(title.right() < resin.left() - CURRENCY_ICON_WIDTH);
            assert!(resin.right() < essence.left() - CURRENCY_ICON_WIDTH);
            assert!((title.center().y - essence.center().y).abs() < 4.);
            assert!((right - essence.right()).abs() < 20.);
        }
    }
}

use bevy_egui::egui::{self, Color32, FontId, RichText, Stroke, Vec2, vec2};

use super::{ACTION_TEXT_SIZE, NIGHT_SECTION_TITLE_SIZE};
use crate::{
    combat::{Battle, CulturePreview},
    hive::{Culture, Evolution, Hive, Order},
    ui::{
        hud::{
            BATTLE_BUTTON_SPACING, BattlePurchaseLabel, CURRENCY_ICON_WIDTH, Glyph, battle_button,
            battle_tooltip, currency_amount, paint_battle_purchase,
        },
        interface::{ACCENT, BORDER, INK, Interface, action},
        mobile,
    },
};

const CULTURE_NAME_SIZE: f32 = 17.;

pub(super) fn draw(view: &mut egui::Ui, hive: &Hive, ui: &Interface) -> Option<Order> {
    let mut order = None;
    view.style_mut().interaction.selectable_labels = false;
    view.spacing_mut().item_spacing = vec2(10., 6.);
    let wide = view.available_width() >= 820.;
    for culture in Culture::ALL {
        view.push_id(culture as usize, |view| {
            order = culture_card(view, hive, ui, culture, wide).or(order);
        });
    }
    order
}

fn culture_card(
    view: &mut egui::Ui,
    hive: &Hive,
    ui: &Interface,
    culture: Culture,
    wide: bool,
) -> Option<Order> {
    let prepared = hive.cultures.prepared.contains(&culture);
    let art = match culture {
        Culture::Bloom => Evolution::NestingBrood,
        Culture::Molt => Evolution::LayeredCarapace,
        Culture::Acid => Evolution::MortarBrood,
        Culture::Rebirth => Evolution::RoyalBrood,
        Culture::Pact => Evolution::AdrenalGlands,
        Culture::Echo => Evolution::DeepNurseries,
        Culture::Rush => Evolution::SpringTendons,
    };
    let mut order = None;
    let edge = if prepared { ACCENT } else { BORDER };
    let frame = egui::Frame::new()
        .fill(if prepared {
            Color32::from_rgb(42, 42, 31)
        } else {
            Color32::from_rgb(28, 35, 30)
        })
        .inner_margin(if wide { 7 } else { 8 })
        .stroke(Stroke::new(1., edge))
        .corner_radius(6);
    frame.show(view, |view| {
        view.set_width(view.available_width());
        view.spacing_mut().item_spacing.y = 4.;
        let compact = view.available_width() < 390.;
        let touch = mobile::compact(view.ctx().content_rect()) || ui.touch_input;
        let height = if touch { mobile::TAP_HEIGHT } else { 34. };
        let cost_width = 100.;
        let portrait = |view: &mut egui::Ui, edge: f32| {
            if let Some(texture) = ui.evolution_textures[art as usize] {
                view.add(
                    egui::Image::new(texture)
                        .fit_to_exact_size(Vec2::splat(edge))
                        .corner_radius(5),
                );
            }
        };
        let title = |view: &mut egui::Ui| {
            view.label(
                RichText::new(culture.name())
                    .size(CULTURE_NAME_SIZE)
                    .strong()
                    .color(INK),
            );
        };
        let mut selection = |view: &mut egui::Ui, width: f32| {
            if hive.cultures.knows(culture) {
                let label = if prepared { "Selected" } else { "Select" };
                if action(
                    view,
                    label,
                    !prepared,
                    prepared,
                    width,
                    height,
                    ACTION_TEXT_SIZE,
                ) {
                    order = Some(Order::SetCultureSelection {
                        culture,
                        selected: true,
                    });
                }
            } else {
                let label = format!("Unlock  ·  {} Essence", Culture::UNLOCK_COST);
                if action(
                    view,
                    &label,
                    hive.essence() >= Culture::UNLOCK_COST,
                    false,
                    width,
                    height,
                    ACTION_TEXT_SIZE,
                ) {
                    order = Some(Order::UnlockCulture(culture));
                }
            }
        };
        if wide {
            view.allocate_ui_with_layout(
                vec2(view.available_width(), 54.),
                egui::Layout::left_to_right(egui::Align::Center),
                |view| {
                    portrait(view, 54.);
                    let button_width = 148.;
                    let text_width = view.available_width()
                        - cost_width
                        - button_width
                        - 2. * view.spacing().item_spacing.x;
                    view.allocate_ui_with_layout(
                        vec2(text_width, 54.),
                        egui::Layout::top_down(egui::Align::Min),
                        |view| {
                            view.set_width(text_width);
                            title(view);
                            view.label(culture.description());
                        },
                    );
                    activation_costs(view, culture, cost_width);
                    selection(view, button_width);
                },
            );
        } else {
            view.horizontal_top(|view| {
                portrait(view, if compact { 42. } else { 64. });
                view.vertical(|view| {
                    title(view);
                    if !compact {
                        view.label(culture.description());
                    }
                });
            });
            if compact {
                view.label(culture.description());
            }
            view.allocate_ui_with_layout(
                vec2(view.available_width(), height),
                egui::Layout::left_to_right(egui::Align::Center),
                |view| {
                    activation_costs(view, culture, cost_width);
                    selection(view, view.available_width());
                },
            );
        }
    });
    order
}

fn activation_costs(view: &mut egui::Ui, culture: Culture, width: f32) {
    let [resin, essence] = culture.cost();
    let costs = [
        (Glyph::Resin, resin, "Resin"),
        (Glyph::Essence, essence, "Essence"),
    ];
    let size = 13.;
    let gap = 10.;
    let (row, _) = view.allocate_exact_size(vec2(width, 18.), egui::Sense::hover());
    let price_width = costs
        .iter()
        .map(|&(_, amount, _)| {
            view.painter()
                .layout_no_wrap(amount.to_string(), FontId::monospace(size), ACCENT)
                .size()
                .x
                + CURRENCY_ICON_WIDTH
        })
        .sum::<f32>()
        + gap;
    let mut right = row.center() + vec2(price_width * 0.5, 0.);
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
        view.label(
            RichText::new("Cultures")
                .size(NIGHT_SECTION_TITLE_SIZE)
                .color(ACCENT),
        );
        if let Some(left) = last_chance {
            view.colored_label(ACCENT, format!("Dawn in {left:.1}s"));
        }
    });
    view.add_space(4.);
    view.spacing_mut().item_spacing.y = BATTLE_BUTTON_SPACING;
    for &culture in &hive.cultures.prepared {
        let spent = hive.cultures.spent(culture);
        let enough = hive.can_pay_culture(culture);
        let preview = (!spent && enough)
            .then(|| battle.culture_preview(culture))
            .flatten();
        let enabled = preview.is_some();
        let remaining = spent
            .then(|| battle.culture_seconds_left(culture))
            .flatten();
        let status = if spent {
            if let Some(left) = remaining {
                let effect = match culture {
                    Culture::Pact => "Stronger strikes",
                    Culture::Rush => "Faster movement",
                    _ => "Shielding mist",
                };
                format!("Active · {effect} · {left:.1}s")
            } else if culture == Culture::Echo && hive.cultures.echo {
                "Armed · Next hatch doubled".into()
            } else {
                "Used · Ready next night".into()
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
                Some(CulturePreview::Count(n)) if culture == Culture::Rush => {
                    format!("Hasten {n} brood")
                }
                Some(CulturePreview::Count(n)) => format!("Empower {n} brood"),
                Some(CulturePreview::Brood(kind)) if culture == Culture::Rebirth => {
                    format!("Revive {}", kind.spec().name)
                }
                Some(CulturePreview::Brood(kind)) => {
                    format!("Double next hatch of {}", kind.spec().name)
                }
                None => match culture {
                    Culture::Molt => "No wounded brood",
                    Culture::Pact | Culture::Rush => "No active brood",
                    Culture::Echo => "No more hatches",
                    Culture::Acid => "No remains near defenses",
                    Culture::Bloom if last_chance.is_some() => "Waiting for spores to ripen",
                    _ => "Waiting for casualties",
                }
                .into(),
            }
        };
        let label = format!("{} · {status}", culture.name());
        let response = battle_button(view, view.available_width(), enabled, None, &label);
        let [resin, essence] = culture.cost();
        paint_battle_purchase(
            view,
            &response,
            enabled,
            0.,
            BattlePurchaseLabel::Name(culture.name()),
            &[(Glyph::Resin, resin), (Glyph::Essence, essence)],
        );
        if battle_tooltip(response, culture.description()).clicked() && enabled {
            order = Some(Order::ActivateCulture(culture));
        }
    }
    order
}

#[test]
fn night_culture_prices_align_and_hover_shows_only_the_description() {
    let mut battle = Battle::siege(crate::hive::Side::Hive);
    let hive = battle.hive.as_mut().unwrap();
    hive.cultures.prepared = [Culture::Molt, Culture::Rebirth];
    let ctx = egui::Context::default();
    ctx.global_style_mut(|style| {
        style.interaction.tooltip_delay = 0.;
        style.interaction.show_tooltips_only_when_still = false;
    });
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(600., 400.));
    let frame = |events| {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            },
            |view| {
                egui::Area::new(egui::Id::new("night-cultures-test"))
                    .fixed_pos(egui::pos2(32., 32.))
                    .show(view.ctx(), |view| {
                        view.set_width(220.);
                        night(view, &battle, battle.hive.as_ref().unwrap());
                    });
            },
        );
        output.textures_delta.clear();
        output
    };
    frame(vec![]);
    let output = frame(vec![]);
    let text_rect = |label: &str| {
        output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.text() == label => {
                    Some(egui::Rect::from_min_size(text.pos, text.galley.size()))
                }
                _ => None,
            })
            .unwrap()
    };
    assert!((text_rect("4").right() - text_rect("10").right()).abs() < 0.5);
    assert!((text_rect("2").right() - text_rect("6").right()).abs() < 0.5);
    for culture in [Culture::Molt, Culture::Rebirth] {
        let name = text_rect(culture.name());
        let row = output.shapes.iter().find_map(|shape| match &shape.shape {
            egui::Shape::Rect(row)
                if (row.rect.height() - 34.).abs() < 0.5 && row.rect.contains_rect(name) =>
            {
                Some(row.rect)
            }
            _ => None,
        });
        assert!((name.left() - row.unwrap().left() - 9.).abs() < 0.5);
    }

    let base_label_count = output
        .shapes
        .iter()
        .filter(|shape| matches!(shape.shape, egui::Shape::Text(_)))
        .count();

    for culture in [Culture::Molt, Culture::Rebirth] {
        frame(vec![egui::Event::PointerMoved(
            text_rect(culture.name()).min + vec2(5., 5.),
        )]);
        // Give the previous tooltip time to close and the new tooltip to lay out.
        frame(vec![]);
        frame(vec![]);
        let hovered = frame(vec![]);
        let description = culture.description();
        assert!(hovered.shapes.iter().any(|shape| matches!(
            &shape.shape,
            egui::Shape::Text(text) if text.galley.text() == description
                && text.galley.job.sections[0].format.font_id.size == 15.
        )));
        let labels: Vec<_> = hovered
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Text(text) => Some(text.galley.text()),
                _ => None,
            })
            .collect();
        assert!(
            labels.contains(&culture.description()),
            "{culture:?}: {labels:?}"
        );
        assert_eq!(labels.len(), base_label_count + 1);
    }
}

#[test]
fn culture_costs_and_selection_controls_stay_aligned_on_desktop_and_mobile() {
    let hive = Hive::default();
    let mut ui = Interface::default();
    ui.evolution_textures
        .fill(Some(egui::load::SizedTexture::new(
            egui::TextureId::User(50),
            [320., 320.],
        )));
    for width in [1040., 820., 520., 350., 280.] {
        let wide = width >= 820.;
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
                    culture_card(view, &hive, &ui, culture, wide);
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
            assert!(resin.right() < essence.left() - CURRENCY_ICON_WIDTH);
            let button = if hive.cultures.knows(culture) {
                text_rect("Selected").unwrap()
            } else {
                text_rect(&format!("Unlock  ·  {} Essence", Culture::UNLOCK_COST)).unwrap()
            };
            assert!(essence.right() < button.left());
            assert!((resin.center().y - button.center().y).abs() < 4.);
            assert!((essence.center().y - button.center().y).abs() < 4.);
            assert!(button.right() < right);
            if wide {
                assert!(title.right() < resin.left() - CURRENCY_ICON_WIDTH);
            } else {
                assert!(title.bottom() < resin.top());
            }
        }
    }
}

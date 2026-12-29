use crate::combat::orders::FortOrder;
use std::{borrow::Cow, ops::RangeInclusive, sync::Arc};

use bevy_egui::egui::{self, Align2, Color32, FontId, Id, RichText, Stroke, StrokeKind};

use crate::{
    combat::{
        BarrierLineStatus, Battle, EngineeringBlocker, FENCE_FUEL_PER_SECOND, Job, Material, Phase,
        TrapKind,
    },
    outposts::research::Research,
    ui::{
        assets::EngineeringArt,
        hud::{
            COMPACT_NIGHT_BUTTON_HEIGHT, CURRENCY_ICON_WIDTH, Glyph, WALL_DANGER, currency_amount,
            glyph, glyph_widget,
            purchase::{BlockedStyle, PurchaseBlocker},
            trap_trigger,
        },
        interface::{
            ACCENT, BORDER, INK, Interface, MUTED, action, action_surface, shelter_portrait_uv,
            window_frame,
        },
        mobile,
    },
};

pub(crate) const ENGINEERING_ACCENT: Color32 = Color32::from_rgb(170, 198, 180);

pub fn engineering(view: &mut egui::Ui, battle: &mut Battle, ui: &mut Interface, tab: usize) {
    let art = ui.engineering_textures;
    let placement = match tab {
        0 => {
            perimeter(view, battle, &art);
            None
        }
        _ => traps(view, battle, &art),
    };
    if let Some(kind) = placement {
        ui.start_placement(kind);
    }
}

type Icons = [Option<egui::load::SizedTexture>; EngineeringArt::COUNT];

struct Price {
    amounts: [u32; 3],
    balances: [u32; 3],
    blocker: Option<PurchaseBlocker>,
}

impl Price {
    fn new(battle: &Battle, amounts: [u32; 3], blocker: Option<PurchaseBlocker>) -> Self {
        let mut price = Self {
            amounts,
            balances: [battle.scrap, battle.ammo, battle.fuel],
            blocker,
        };
        if price.blocker.is_none() {
            if battle.phase != Phase::Day {
                price.blocker = Some(PurchaseBlocker::Unavailable("Available during the day"));
            } else {
                let missing = price
                    .resources()
                    .filter_map(|(_, _, name, short)| short.then_some(name))
                    .collect::<Vec<_>>();
                let message = match missing.as_slice() {
                    [] => return price,
                    [one] => format!("Not enough {one}"),
                    [first, second] => format!("Not enough {first} and {second}"),
                    [first, second, third] => format!("Not enough {first}, {second}, and {third}"),
                    _ => unreachable!("purchases use three resources"),
                };
                price.blocker = Some(PurchaseBlocker::Resources(message));
            }
        }
        price
    }

    fn scrap(battle: &Battle, amount: u32) -> Self {
        Self::new(battle, [amount, 0, 0], None)
    }

    fn engineering(
        battle: &Battle,
        amounts: [u32; 3],
        blocker: Option<EngineeringBlocker>,
    ) -> Self {
        let blocker = match blocker {
            Some(EngineeringBlocker::AtLimit) => Some(PurchaseBlocker::Limit("Trap limit reached")),
            Some(EngineeringBlocker::NoWallSlot) => {
                Some(PurchaseBlocker::Unavailable("No open wall slot"))
            }
            Some(EngineeringBlocker::Research(project)) => Some(PurchaseBlocker::Research(
                format!("Requires {}", project.spec().name),
            )),
            Some(
                EngineeringBlocker::Daylight
                | EngineeringBlocker::Resources
                | EngineeringBlocker::TowerCrew(_),
            )
            | None => None,
        };
        Self::new(battle, amounts, blocker)
    }

    fn resources(&self) -> impl DoubleEndedIterator<Item = (Glyph, u32, &'static str, bool)> {
        [
            (Glyph::Scrap, "scrap"),
            (Glyph::Ammo, "ammo"),
            (Glyph::Fuel, "fuel"),
        ]
        .into_iter()
        .zip(self.amounts.into_iter().zip(self.balances))
        .filter_map(|((glyph, name), (amount, balance))| {
            (amount > 0).then_some((glyph, amount, name, amount > balance))
        })
    }
}

struct PurchaseCards<'a> {
    art: &'a Icons,
    width: f32,
}

const CARD_SPACING: egui::Vec2 = egui::vec2(14., 8.);
const SECTION_TOP_GAP: f32 = 10.;
const TWO_COLUMN_MIN_WIDTH: f32 = 540.;
const CARD_ART_SIZE: f32 = 76.;
const CARD_PAD: f32 = 10.;
const COST_SIZE: f32 = 14.;
const COST_GAP: f32 = 8.;

struct PurchaseCard {
    icon: EngineeringArt,
    price: Price,
    blocked_style: Option<BlockedStyle>,
    title_color: Color32,
    title: Arc<egui::Galley>,
    lines: [Option<PurchaseCardLine>; 3],
    height: f32,
}

struct PurchaseCardLine {
    galley: Arc<egui::Galley>,
    color: Color32,
    top: f32,
}

impl PurchaseCards<'_> {
    fn button(
        &self,
        view: &mut egui::Ui,
        icon: EngineeringArt,
        label: &str,
        summary: &str,
        price: Price,
    ) -> egui::Response {
        self.button_with_status(view, icon, label, summary, price, None)
    }

    fn button_with_status(
        &self,
        view: &mut egui::Ui,
        icon: EngineeringArt,
        label: &str,
        summary: &str,
        price: Price,
        status: Option<&str>,
    ) -> egui::Response {
        let card = self.prepare(view, icon, label, summary, price, status);
        let height = card.height;
        self.show(view, card, height)
    }

    fn prepare(
        &self,
        view: &egui::Ui,
        icon: EngineeringArt,
        label: &str,
        summary: &str,
        price: Price,
        status: Option<&str>,
    ) -> PurchaseCard {
        const DESCRIPTION_SIZE: f32 = 13.;
        const DESCRIPTION_GAP: f32 = 8.;
        const STATUS_GAP: f32 = 12.;
        const BLOCKER_GAP: f32 = 4.;

        let enabled = price.blocker.is_none();
        let short_on_supplies = matches!(price.blocker, Some(PurchaseBlocker::Resources(_)));
        let title_color = if enabled || short_on_supplies {
            INK
        } else {
            MUTED
        };
        let blocked_style = price.blocker.as_ref().map(PurchaseBlocker::style);
        let painter = view.painter();
        let cost_width = price
            .resources()
            .map(|(_, amount, _, _)| {
                let number =
                    painter.layout_no_wrap(amount.to_string(), FontId::monospace(COST_SIZE), INK);
                number.size().x + CURRENCY_ICON_WIDTH + COST_GAP
            })
            .sum::<f32>();
        let text_width = (self.width - CARD_ART_SIZE - 3. * CARD_PAD).max(1.);
        let title = painter.layout(
            label.to_owned(),
            FontId::proportional(16.),
            title_color,
            (text_width - cost_width).max(1.),
        );
        let blocker = price
            .blocker
            .as_ref()
            .zip(blocked_style.as_ref())
            .filter(|(blocker, _)| status != Some(blocker.reason()));
        let mut content_height = title.size().y;
        let mut lines = [
            Some((summary, DESCRIPTION_SIZE, MUTED, DESCRIPTION_GAP)),
            status.map(|status| (status, DESCRIPTION_SIZE, ENGINEERING_ACCENT, STATUS_GAP)),
            blocker.map(|(blocker, style)| {
                (
                    blocker.reason(),
                    PurchaseBlocker::TEXT_SIZE,
                    style.text,
                    BLOCKER_GAP,
                )
            }),
        ]
        .map(|line| {
            line.map(|(text, size, color, gap)| {
                let top = content_height + gap;
                let galley =
                    painter.layout(text.into(), FontId::proportional(size), color, text_width);
                content_height = top + galley.size().y;
                PurchaseCardLine { galley, color, top }
            })
        });
        let height = content_height.max(CARD_ART_SIZE);
        if price.blocker.is_some()
            && let Some(warning) = lines.iter_mut().flatten().next_back()
        {
            warning.top += height - content_height;
        }
        PurchaseCard {
            icon,
            price,
            blocked_style,
            title_color,
            title,
            lines,
            height: height + 2. * CARD_PAD,
        }
    }

    fn show(&self, view: &mut egui::Ui, card: PurchaseCard, height: f32) -> egui::Response {
        let PurchaseCard {
            icon,
            price,
            blocked_style,
            title_color,
            title,
            lines,
            ..
        } = card;
        let enabled = price.blocker.is_none();
        let short_on_supplies = matches!(price.blocker, Some(PurchaseBlocker::Resources(_)));

        let sense = if enabled {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        };
        let (rect, response) = view.allocate_exact_size(egui::vec2(self.width, height), sense);
        response.widget_info(|| {
            let cost = price
                .resources()
                .map(|(_, amount, name, _)| format!("{amount} {name}"))
                .collect::<Vec<_>>()
                .join(", ");
            let mut spoken = title.text().to_owned();
            if !cost.is_empty() {
                spoken.push_str(" \u{b7} ");
                spoken.push_str(&cost);
            }
            for line in lines.iter().flatten() {
                spoken.push_str(" \u{b7} ");
                spoken.push_str(line.galley.text());
            }
            egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, spoken)
        });

        let (fill, edge) = if let Some(style) = &blocked_style {
            (style.fill, style.border)
        } else if response.is_pointer_button_down_on() {
            (Color32::from_rgb(54, 74, 65), ENGINEERING_ACCENT)
        } else if response.hovered() || response.has_focus() {
            (Color32::from_rgb(44, 58, 51), ENGINEERING_ACCENT)
        } else {
            (Color32::from_rgb(35, 44, 40), BORDER)
        };
        let painter = view.painter();
        painter.rect(rect, 7, fill, Stroke::new(1., edge), StrokeKind::Inside);

        let well = egui::Rect::from_min_size(
            rect.min + egui::Vec2::splat(CARD_PAD),
            egui::vec2(CARD_ART_SIZE, height - 2. * CARD_PAD),
        );
        painter.rect_filled(well, 5, Color32::from_rgb(24, 31, 28));
        if let Some(texture) = self.art[icon as usize] {
            let fit = ((well.size() - egui::Vec2::splat(4.)) / texture.size).min_elem();
            painter.image(
                texture.id,
                egui::Rect::from_center_size(well.center(), texture.size * fit),
                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
                if enabled || short_on_supplies {
                    Color32::WHITE
                } else {
                    Color32::from_gray(175)
                },
            );
        }
        let left = well.right() + CARD_PAD;
        let top = well.top();
        let mut right = egui::pos2(rect.right() - CARD_PAD, top + title.rows[0].size.y / 2.);
        for (resource, amount, _, short) in price.resources().rev() {
            let color = if short_on_supplies && short {
                WALL_DANGER
            } else if enabled || short_on_supplies {
                ENGINEERING_ACCENT
            } else {
                MUTED
            };
            right.x =
                currency_amount(painter, right, resource, amount, color, COST_SIZE) - COST_GAP;
        }
        painter.galley(egui::pos2(left, top), title, title_color);
        for line in lines.into_iter().flatten() {
            painter.galley(egui::pos2(left, top + line.top), line.galley, line.color);
        }

        if enabled {
            response.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            response
        }
    }
}

fn perimeter(view: &mut egui::Ui, battle: &mut Battle, art: &Icons) {
    view.scope(|view| {
        view.spacing_mut().item_spacing = CARD_SPACING;
        view.add_space(SECTION_TOP_GAP);
        if view.available_width() >= TWO_COLUMN_MIN_WIDTH {
            view.columns_const(|[wall, outer]| {
                wall_cards(wall, battle, art);
                outer_defense_cards(outer, battle, art);
            });
        } else {
            wall_cards(view, battle, art);
            view.add_space(6.);
            outer_defense_cards(view, battle, art);
        }
    });
}

fn perimeter_section<'a>(view: &mut egui::Ui, art: &'a Icons, label: &str) -> PurchaseCards<'a> {
    view.label(
        RichText::new(label)
            .size(16.)
            .strong()
            .color(ENGINEERING_ACCENT),
    );
    PurchaseCards {
        art,
        width: view.available_width().floor(),
    }
}

fn wall_cards(view: &mut egui::Ui, battle: &mut Battle, art: &Icons) {
    let cards = perimeter_section(view, art, "Wall");
    let (repair_art, reinforce_art) = match battle.material {
        Material::Wood => (EngineeringArt::RepairWall, EngineeringArt::ReinforceWall),
        Material::Metal => (EngineeringArt::MetalWall, EngineeringArt::MetalWall),
        Material::Stone => (EngineeringArt::StoneWall, EngineeringArt::StoneWall),
    };
    let repair_cost = battle.wall_repair_cost();
    let repair_status = (repair_cost == 0).then_some("Wall at full health.");
    if cards
        .button_with_status(
            view,
            repair_art,
            "Repair wall",
            "Restores every damaged wall section to full health.",
            Price::new(
                battle,
                [repair_cost, 0, 0],
                repair_status.map(PurchaseBlocker::NotNeeded),
            ),
            repair_status,
        )
        .clicked()
    {
        battle.issue_fort(FortOrder::Repair);
    }
    let cost = battle.wall_level * 32;
    if cards
        .button_with_status(
            view,
            reinforce_art,
            "Reinforce wall",
            &format!("Adds {} max wall health.", Battle::WALL_REINFORCE_HEALTH),
            Price::scrap(battle, cost),
            Some(&format!("Current max wall health: {:.0}", battle.wall_max)),
        )
        .clicked()
    {
        battle.issue_fort(FortOrder::Reinforce);
    }
    if let Some((material, cost, health)) = battle.material.upgrade() {
        let (label, icon) = match material {
            Material::Metal => ("Metal wall", EngineeringArt::MetalWall),
            Material::Stone => ("Stone wall", EngineeringArt::StoneWall),
            Material::Wood => unreachable!("wood is the starting wall material"),
        };
        let reduction = 100. * (1. - material.protection() / battle.material.protection());
        if cards
            .button(
                view,
                icon,
                label,
                &format!(
                    "Adds {health} max wall health. Takes {reduction:.0}% less damage than {}.",
                    battle.material.name().to_lowercase(),
                ),
                Price::scrap(battle, cost),
            )
            .clicked()
        {
            battle.issue_fort(FortOrder::UpgradeMaterial);
        }
    }
}

fn outer_defense_cards(view: &mut egui::Ui, battle: &mut Battle, art: &Icons) {
    let cards = perimeter_section(view, art, "Outer defenses");
    if battle.fence.built {
        let repair_cost = battle.fence_repair_cost();
        let repair =
            (repair_cost == 0).then_some(PurchaseBlocker::NotNeeded("Fence at full health"));
        if cards
            .button(
                view,
                battle.fence.tier.into(),
                "Repair fence",
                "Repairs damaged panels and closes gaps in the fence.",
                Price::new(battle, [repair_cost, 0, 0], repair),
            )
            .clicked()
        {
            battle.issue_fort(FortOrder::RepairFence);
        }
        if let Some((tier, cost)) = battle.fence.tier.upgrade()
            && cards
                .button(
                    view,
                    tier.into(),
                    tier.name(),
                    "Increases max fence health and restores it to full health.",
                    Price::scrap(battle, cost),
                )
                .clicked()
        {
            battle.issue_fort(FortOrder::UpgradeFence);
        }
        if !battle.fence.electric {
            let electrify = (!battle.fence.has_standing_panels())
                .then_some(PurchaseBlocker::Unavailable("Repair the fence first"));
            if cards
                .button(
                    view,
                    EngineeringArt::Generator,
                    "Electrify fence",
                    &format!(
                        "Shocks enemies when Night power is on. Uses {FENCE_FUEL_PER_SECOND} fuel/s.",
                    ),
                    Price::new(battle, [49, 0, 0], electrify),
                )
                .clicked()
            {
                battle.issue_fort(FortOrder::Electrify);
            }
        }
    } else if cards
        .button(
            view,
            EngineeringArt::OuterFence,
            "Build fence",
            "Blocks ground brood until broken. Sells traps and barriers in its path.",
            Price::scrap(battle, Battle::FENCE_BUILD_COST),
        )
        .clicked()
    {
        battle.issue_fort(FortOrder::BuildFence);
    }
    if !battle.moat
        && cards
            .button(
                view,
                EngineeringArt::WaterMoat,
                "Dig moat",
                "Slows ground brood as they cross. Sells traps and barriers in its path.",
                Price::scrap(battle, Battle::MOAT_COST),
            )
            .clicked()
    {
        battle.issue_fort(FortOrder::DigMoat);
    }
}

#[cfg(test)]
#[test]
fn engineering_perimeter_cards_follow_wall_and_fence_upgrades() {
    use EngineeringArt::{
        MetalWall, OuterFence, ReinforceWall, ReinforcedFence, RepairWall, StoneWall, TallFence,
    };

    let ctx = egui::Context::default();
    let viewport = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1080., 480.));
    let mut battle = Battle::new(true);
    battle.scrap = 1000;
    battle.build_fence();
    let texture_id = |index: usize| egui::TextureId::User(index as u64 + 1);
    let art = std::array::from_fn(|index| {
        Some(egui::load::SizedTexture::new(
            texture_id(index),
            [256., 256.],
        ))
    });

    for (repair, reinforce, fence) in [
        (RepairWall, ReinforceWall, OuterFence),
        (MetalWall, MetalWall, TallFence),
        (StoneWall, StoneWall, ReinforcedFence),
    ] {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(viewport),
                ..Default::default()
            },
            |view| perimeter(view, &mut battle, &art),
        );
        output.textures_delta.clear();
        let max_health = format!("Current max wall health: {:.0}", battle.wall_max);
        assert!(output.shapes.iter().any(|clipped| {
            matches!(&clipped.shape, egui::Shape::Text(text) if text.galley.text() == max_health)
        }));
        for (label, icon) in [
            ("Repair wall", repair),
            ("Reinforce wall", reinforce),
            ("Repair fence", fence),
        ] {
            let title = output
                .shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::Shape::Text(text) if text.galley.text() == label => {
                        Some(text.visual_bounding_rect())
                    }
                    _ => None,
                })
                .unwrap();
            let has_expected_art = output.shapes.iter().any(|clipped| {
                let thumbnail = clipped.shape.visual_bounding_rect();
                matches!(&clipped.shape, egui::Shape::Mesh(mesh) if mesh.texture_id == texture_id(icon as usize))
                    && thumbnail.right() < title.left()
                    && thumbnail.y_range().intersects(title.y_range())
            });
            assert!(has_expected_art, "{label} should show the installed tier");
        }
        battle.upgrade_material();
        battle.upgrade_fence();
    }
}

fn traps(view: &mut egui::Ui, battle: &Battle, art: &Icons) -> Option<TrapKind> {
    view.scope(|view| {
        view.spacing_mut().item_spacing = CARD_SPACING;
        view.add_space(SECTION_TOP_GAP);
        let traps =
            |view: &mut egui::Ui| trap_cards(view, battle, art, "Traps", &Battle::FIELD_TRAPS);
        let barriers =
            |view: &mut egui::Ui| trap_cards(view, battle, art, "Barriers", &TrapKind::BARRIERS);
        if view.available_width() >= TWO_COLUMN_MIN_WIDTH {
            view.columns_const(|[left, right]| traps(left).or(barriers(right)))
        } else {
            let selected = traps(view);
            view.add_space(6.);
            selected.or(barriers(view))
        }
    })
    .inner
}

fn trap_cards(
    view: &mut egui::Ui,
    battle: &Battle,
    art: &Icons,
    title: &str,
    kinds: &[TrapKind],
) -> Option<TrapKind> {
    let cards = perimeter_section(view, art, title);
    let mut selected = None;
    for &kind in kinds {
        let (cost, blocker, description) = if kind.is_barrier() {
            (
                [kind.barrier_segment_cost(), 0, 0],
                battle.barrier_build_blocker(kind),
                Cow::Borrowed(kind.description()),
            )
        } else {
            (
                kind.cost(),
                battle.trap_build_blocker(kind),
                Cow::Owned(format!("{} {}.", kind.description(), kind.capacity_label())),
            )
        };
        if cards
            .button(
                view,
                kind.into(),
                kind.name(),
                &description,
                Price::engineering(battle, cost, blocker),
            )
            .clicked()
        {
            selected = Some(kind);
        }
    }
    selected
}

pub fn placement_hint(ctx: &egui::Context, battle: &mut Battle, ui: &mut Interface) {
    if ui.barrier_sale.is_some() {
        barrier_sale_hint(ctx, battle, ui);
        return;
    }
    let Some(kind) = ui.placement else {
        return;
    };
    let title = if kind.is_barrier() {
        kind.name().to_owned()
    } else {
        let remaining = battle.trap_build_count(kind).unwrap_or_default();
        format!("{} · {remaining} left", kind.name())
    };
    let vp = ctx.content_rect();
    let touch_input = mobile::compact(vp) || ui.touch_input;
    let height = if touch_input { mobile::TAP_HEIGHT } else { 34. };
    egui::Area::new(Id::new("placement-hint"))
        .anchor(Align2::CENTER_BOTTOM, [0., placement_hint_offset(vp)])
        .fade_in(false)
        .show(ctx, |view| {
            window_frame()
                .inner_margin(egui::Margin::symmetric(10, 7))
                .show(view, |view| {
                    view.horizontal(|view| {
                        view.vertical(|view| {
                            view.set_max_width((vp.width() - 126.).clamp(100., 340.));
                            view.label(RichText::new(title).color(ENGINEERING_ACCENT).strong());
                            view.label(RichText::new(ui.placement_hint).size(13.).color(MUTED));
                            if let Some(line) = &ui.barrier_preview {
                                let count = line.segments.len();
                                let label = format!(
                                    "{count} {} · {} scrap · {} trap {}",
                                    if count == 1 { "segment" } else { "segments" },
                                    line.scrap,
                                    line.slots,
                                    if line.slots == 1 { "slot" } else { "slots" },
                                );
                                use BarrierLineStatus::*;
                                let status = match line.status {
                                    Clear => None,
                                    Blocked => Some("Needs clear, visible ground"),
                                    Occupied => Some("No open segments on this route"),
                                    Capacity => Some("Not enough trap slots"),
                                    Supplies => Some("Not enough scrap"),
                                    Unavailable => Some("Construction unavailable"),
                                };
                                view.label(RichText::new(label).size(13.).color(
                                    if status.is_none() {
                                        ENGINEERING_ACCENT
                                    } else {
                                        WALL_DANGER
                                    },
                                ));
                                if let Some(status) = status {
                                    view.label(RichText::new(status).size(13.).color(WALL_DANGER));
                                }
                            }
                        });
                        if action(view, "Finish", true, false, 78., height, 15.) {
                            ui.cancel_placement();
                        }
                    });
                    if battle.trap_trigger(kind).is_some() {
                        let option_width =
                            4. * mobile::TAP_HEIGHT + 3. * view.spacing().item_spacing.x;
                        view.set_width(view.min_size().x.max(option_width));
                        view.separator();
                        trap_trigger::draw(view, battle, kind, touch_input);
                    }
                });
        });
}

fn barrier_sale_hint(ctx: &egui::Context, battle: &mut Battle, ui: &mut Interface) {
    let Some(selection) = &ui.barrier_sale else {
        return;
    };
    let count = selection.quote.ids.len();
    let refund = selection.quote.scrap;
    let (start, end, locked) = (selection.start, selection.end, selection.locked);
    let touch = ui.touch_input;
    let height = if touch || mobile::compact(ctx.content_rect()) {
        mobile::TAP_HEIGHT
    } else {
        34.
    };
    let instruction = if touch {
        "Tap another barrier to extend the selection."
    } else {
        "Hover another barrier and click to lock the range."
    };
    egui::Area::new(Id::new("barrier-sale"))
        .anchor(
            Align2::CENTER_BOTTOM,
            [0., placement_hint_offset(ctx.content_rect())],
        )
        .fade_in(false)
        .show(ctx, |view| {
            window_frame()
                .inner_margin(egui::Margin::symmetric(10, 7))
                .show(view, |view| {
                    let noun = if count == 1 { "barrier" } else { "barriers" };
                    view.horizontal(|view| {
                        glyph_widget(view, Glyph::Trap, ENGINEERING_ACCENT, 18.);
                        view.label(
                            RichText::new(format!("{count} {noun} selected"))
                                .color(ENGINEERING_ACCENT)
                                .strong(),
                        );
                    });
                    if !locked {
                        view.label(RichText::new(instruction).size(13.).color(MUTED));
                    }
                    view.add_space(5.);
                    view.horizontal(|view| {
                        if barrier_sell_button(view, refund, height)
                            && battle.issue_fort(FortOrder::SellBarriers(start, end))
                        {
                            crate::ui::audio::set_ui_click(view.ctx(), false);
                            ui.cancel_placement();
                        }
                        if action(view, "Cancel", true, false, 86., height, 15.) {
                            ui.cancel_placement();
                        }
                    });
                });
        });
}

fn placement_hint_offset(vp: egui::Rect) -> f32 {
    if mobile::compact(vp) {
        -mobile::INSET - COMPACT_NIGHT_BUTTON_HEIGHT - 8.
    } else {
        -18.
    }
}

fn barrier_sell_button(view: &mut egui::Ui, refund: u32, height: f32) -> bool {
    let amount = refund.to_string();
    let refund_size = 13.5;
    let amount_width = view
        .painter()
        .layout_no_wrap(amount.clone(), FontId::monospace(refund_size), INK)
        .size()
        .x;
    let (rect, response, color) =
        action_surface(view, true, true, (84. + amount_width).max(108.), height);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            true,
            format!("Sell for {refund} scrap"),
        )
    });
    let painter = view.painter();
    glyph(
        painter,
        egui::pos2(rect.left() + 14., rect.center().y),
        Glyph::Sell,
        ACCENT,
        0.75,
    );
    painter.text(
        egui::pos2(rect.left() + 28., rect.center().y),
        Align2::LEFT_CENTER,
        "Sell",
        FontId::proportional(15.),
        color,
    );
    currency_amount(
        painter,
        rect.right_center() - egui::vec2(11., 0.),
        Glyph::Scrap,
        amount,
        color,
        refund_size,
    );
    response.clicked()
}

const SHELTER_READOUT_ICON_SIZE: f32 = 18.;
const SHELTER_READOUT_FONT_SIZE: f32 = 15.;

pub fn shelter(view: &mut egui::Ui, battle: &mut Battle, ui: &mut Interface, body_height: f32) {
    let portraits = ui.shelter_role_texture;
    let marine_portrait =
        ui.research_textures[Research::Marines as usize].map(|texture| texture.id);
    let rows = WorkforceRows::new(view, Job::ALL.len(), body_height);
    let workforce = ui.shelter_workforce(battle);
    let income = battle.production_for(workforce);
    let [ammo, fuel, scrap] = income.supplies;
    let marines = battle.researched(Research::Marines);
    let troops = if marines { "marines" } else { "soldiers" };
    let soldiers = workforce.assigned(battle, Job::Soldiers);
    let tower_crew = battle.watchtower_crew_for(soldiers);
    let soldier_readouts = [
        (
            Glyph::Patrol,
            Battle::day_patrol_size_for(soldiers - tower_crew),
            "on patrol",
        ),
        (Glyph::Watchtower, tower_crew, "on tower duty"),
        (
            Glyph::Bazooka,
            battle.bazooka_count(soldiers),
            "equipped with bazookas",
        ),
    ];
    for job in Job::ALL {
        let soldiers = job == Job::Soldiers;
        let name = if soldiers && marines {
            "Marines"
        } else {
            job.name()
        };
        let count = workforce.assigned(battle, job);
        let portrait = if let Some(texture) = marine_portrait.filter(|_| soldiers && marines) {
            Some((texture, FULL_PORTRAIT))
        } else {
            portraits.map(|texture| (texture, shelter_portrait_uv(job)))
        };
        let daily = |icon, amount, description| {
            (
                icon,
                format!("+{amount}"),
                format!("+{amount} {description} next day"),
            )
        };
        let readouts = match job {
            Job::Research => vec![daily(Glyph::Research, income.research, "research points")],
            Job::Engineering => vec![daily(Glyph::Scrap, scrap, "scrap")],
            Job::Armory => vec![daily(Glyph::Ammo, ammo, "ammo")],
            Job::Expeditions => vec![daily(Glyph::Fuel, fuel, "fuel")],
            Job::Soldiers => soldier_readouts
                .map(|(icon, amount, description)| {
                    (
                        icon,
                        amount.to_string(),
                        format!("{amount} {troops} {description}"),
                    )
                })
                .into(),
        };
        rows.row(view, name, portrait, soldiers, readouts, |view| {
            if soldiers {
                rows.fixed_count(
                    view,
                    count,
                    format!(
                        "Survivors without a specialist assignment become {troops}. Keep two per guard tower and at least one on patrol. You lose when the last patroller falls."
                    ),
                );
            } else if let Some(next) = rows.assign(
                view,
                name,
                count,
                workforce.job_limit(battle, job),
                &format!("Transfer one of the {troops} to this role"),
                &format!("Return a specialist to the {troops}"),
            ) {
                ui.edit_shelter(battle, job, next);
            }
        });
    }
}

pub(super) const FULL_PORTRAIT: egui::Rect =
    egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.));
const ROW_PADDING_Y: i8 = 4;

pub(super) struct WorkforceRows {
    narrow: bool,
    control_size: f32,
    portrait_size: f32,
    readout_height: f32,
}

impl WorkforceRows {
    pub(super) fn new(view: &mut egui::Ui, count: usize, height: f32) -> Self {
        const ROW_GAP: f32 = 6.;
        let row_height = (height - ROW_GAP * (count - 1) as f32) / count as f32;
        let narrow = view.available_width() < 520.;
        let portrait_size = (row_height - 2. * f32::from(ROW_PADDING_Y))
            .floor()
            .clamp(52., if narrow { 56. } else { 84. });
        let readout_height = view
            .fonts_mut(|fonts| fonts.row_height(&FontId::proportional(SHELTER_READOUT_FONT_SIZE)))
            .max(SHELTER_READOUT_ICON_SIZE);
        view.spacing_mut().item_spacing.y = ROW_GAP;
        Self {
            narrow,
            control_size: if narrow { mobile::TAP_HEIGHT } else { 36. },
            portrait_size,
            readout_height,
        }
    }

    pub(super) fn row(
        &self,
        view: &mut egui::Ui,
        name: &str,
        portrait: Option<(egui::TextureId, egui::Rect)>,
        highlight: bool,
        readouts: impl IntoIterator<Item = (Glyph, String, String)>,
        roles: impl FnOnce(&mut egui::Ui),
    ) {
        let fill = if highlight {
            Color32::from_rgb(44, 44, 33)
        } else {
            Color32::from_rgb(30, 36, 32)
        };
        egui::Frame::new()
            .fill(fill)
            .corner_radius(6)
            .inner_margin(egui::Margin::symmetric(14, ROW_PADDING_Y))
            .show(view, |view| {
                let details = |view: &mut egui::Ui| {
                    let size = egui::Vec2::splat(self.portrait_size);
                    if let Some((texture, uv)) = portrait {
                        view.add(egui::Image::new((texture, size)).uv(uv).corner_radius(4));
                    } else {
                        view.allocate_space(size);
                    }
                    view.vertical(|view| {
                        view.spacing_mut().item_spacing.y = 0.;
                        let title = view.label(RichText::new(name).size(20.).color(INK));
                        let gap = (self.portrait_size - title.rect.height() - self.readout_height)
                            .clamp(10., 14.);
                        view.add_space(gap);
                        view.horizontal_wrapped(|view| {
                            view.spacing_mut().item_spacing = egui::vec2(12., 5.);
                            for (icon, value, description) in readouts {
                                shelter_readout(view, icon, value, description);
                            }
                        });
                    });
                };
                if self.narrow {
                    view.horizontal(details);
                    view.horizontal(roles);
                } else {
                    view.horizontal(|view| {
                        details(view);
                        roles(view);
                    });
                }
            });
    }

    pub(super) fn fixed_count(&self, view: &mut egui::Ui, count: u32, hint: impl Into<String>) {
        view.with_layout(egui::Layout::right_to_left(egui::Align::Center), |view| {
            view.label(
                RichText::new(count.to_string())
                    .color(ACCENT)
                    .size(26.)
                    .strong(),
            )
            .on_hover_text(hint.into());
        });
    }

    pub(super) fn assign(
        &self,
        view: &mut egui::Ui,
        name: &str,
        count: u32,
        limit: u32,
        increase_hint: &str,
        decrease_hint: &str,
    ) -> Option<u32> {
        quantity_control(
            view,
            self.control_size,
            count,
            0..=limit,
            [&format!("{name} on duty"), increase_hint, decrease_hint],
        )
    }
}

const QUANTITY_VALUE_WIDTH: f32 = 54.;
const QUANTITY_GAP: f32 = 6.;

pub(super) fn quantity_control_width(size: f32) -> f32 {
    2. * size + QUANTITY_VALUE_WIDTH + 2. * QUANTITY_GAP
}

pub(super) fn quantity_control(
    view: &mut egui::Ui,
    size: f32,
    count: u32,
    range: RangeInclusive<u32>,
    [value_hint, increase_hint, decrease_hint]: [&str; 3],
) -> Option<u32> {
    let mut next = count;
    let (min, max) = (*range.start(), *range.end());
    let step = if view.input(|input| input.modifiers.shift) {
        5
    } else {
        1
    };
    view.with_layout(egui::Layout::right_to_left(egui::Align::Center), |view| {
        view.spacing_mut().item_spacing.x = QUANTITY_GAP;
        let style = view.style_mut();
        if let Some(font) = style.text_styles.get_mut(&style.drag_value_text_style) {
            font.size = 17.;
        }
        let increase = view
            .add_enabled(
                count < max,
                egui::Button::new(RichText::new("+").size(19.)).min_size(egui::Vec2::splat(size)),
            )
            .on_hover_text(format!("{increase_hint} · Shift-click for five"))
            .on_disabled_hover_text(increase_hint)
            .clicked();
        view.add_sized(
            [QUANTITY_VALUE_WIDTH, size],
            egui::DragValue::new(&mut next).range(range),
        )
        .on_hover_text(value_hint);
        let decrease = view
            .add_enabled(
                count > min,
                egui::Button::new(RichText::new("−").size(19.)).min_size(egui::Vec2::splat(size)),
            )
            .on_hover_text(format!("{decrease_hint} · Shift-click for five"))
            .on_disabled_hover_text(decrease_hint)
            .clicked();
        if increase {
            next = count.saturating_add(step).min(max);
        } else if decrease {
            next = count.saturating_sub(step).max(min);
        }
    });
    (next != count).then_some(next)
}

fn shelter_readout(view: &mut egui::Ui, icon: Glyph, value: String, description: String) {
    const ICON_SIZE: f32 = SHELTER_READOUT_ICON_SIZE;
    const GAP: f32 = 4.;

    let number = view.painter().layout_no_wrap(
        value,
        FontId::proportional(SHELTER_READOUT_FONT_SIZE),
        MUTED,
    );
    let (rect, response) = view.allocate_exact_size(
        egui::vec2(
            ICON_SIZE + GAP + number.size().x,
            ICON_SIZE.max(number.size().y),
        ),
        egui::Sense::hover(),
    );
    let left = rect.left_center();
    let painter = view.painter();
    glyph(
        painter,
        left + egui::vec2(ICON_SIZE / 2., 0.),
        icon,
        ACCENT,
        1.,
    );
    let number_pos = left + egui::vec2(ICON_SIZE + GAP, -number.size().y / 2.);
    painter.galley(number_pos, number, MUTED);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &description));
    response.on_hover_text(description);
}

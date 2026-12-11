use crate::combat::orders::FortOrder;
use std::sync::Arc;

use bevy_egui::egui::{self, Align2, Color32, FontId, Id, RichText, Stroke, StrokeKind};

use crate::{
    combat::{Battle, EngineeringBlocker, FENCE_FUEL_PER_SECOND, Job, Material, Phase, TrapKind},
    outposts::research::Research,
    ui::{
        assets::EngineeringArt,
        hud::{
            CURRENCY_ICON_WIDTH, Glyph, WALL_DANGER, currency_amount, glyph,
            purchase::{BlockedStyle, PurchaseBlocker},
            trap_trigger,
        },
        interface::{
            ACCENT, BORDER, INK, Interface, MUTED, action, shelter_portrait_uv, window_frame,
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
    if let Some(placement) = placement {
        ui.start_placement(placement);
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
    description: Arc<egui::Galley>,
    status: Option<Arc<egui::Galley>>,
    description_top: f32,
    status_top: f32,
    height: f32,
}

fn purchase_grid<T>(
    view: &mut egui::Ui,
    art: &Icons,
    prepare: impl FnOnce(&egui::Ui, &PurchaseCards) -> Vec<(T, PurchaseCard)>,
) -> Option<T> {
    let available = view.available_width();
    let columns = if available >= TWO_COLUMN_MIN_WIDTH {
        2.
    } else {
        1.
    };
    let cards = PurchaseCards {
        art,
        width: ((available - CARD_SPACING.x * (columns - 1.)) / columns).floor(),
    };
    let entries = prepare(view, &cards);
    if entries.is_empty() {
        return None;
    }
    let height = entries
        .iter()
        .map(|(_, card)| card.height)
        .fold(0., f32::max);
    let mut selected = None;
    view.scope(|view| {
        view.spacing_mut().item_spacing = CARD_SPACING;
        view.horizontal_wrapped(|view| {
            for (choice, card) in entries {
                if cards.show(view, card, height).clicked() {
                    selected = Some(choice);
                }
            }
        });
    });
    selected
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
        let card = self.prepare(view, icon, label, summary, price);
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
    ) -> PurchaseCard {
        const DESCRIPTION_GAP: f32 = 8.;
        const STATUS_GAP: f32 = 4.;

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
        let description = painter.layout(
            summary.to_owned(),
            FontId::proportional(13.),
            MUTED,
            text_width,
        );
        let status = price
            .blocker
            .as_ref()
            .zip(blocked_style.as_ref())
            .map(|(blocker, style)| {
                painter.layout(
                    blocker.reason().into(),
                    FontId::proportional(12.),
                    style.text,
                    text_width,
                )
            });
        let description_top = title.size().y + DESCRIPTION_GAP;
        let status_top = description_top + description.size().y + STATUS_GAP;
        let content_height = status
            .as_ref()
            .map_or(status_top - STATUS_GAP, |text| status_top + text.size().y);
        PurchaseCard {
            icon,
            price,
            blocked_style,
            title_color,
            title,
            description,
            status,
            description_top,
            status_top,
            height: content_height.max(CARD_ART_SIZE) + 2. * CARD_PAD,
        }
    }

    fn show(&self, view: &mut egui::Ui, card: PurchaseCard, height: f32) -> egui::Response {
        let PurchaseCard {
            icon,
            price,
            blocked_style,
            title_color,
            title,
            description,
            status,
            description_top,
            status_top,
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
            spoken.push_str(" \u{b7} ");
            spoken.push_str(description.text());
            if let Some(blocker) = &price.blocker {
                spoken.push_str(" · ");
                spoken.push_str(blocker.reason());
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
            egui::Vec2::splat(CARD_ART_SIZE),
        );
        painter.rect_filled(well, 5, Color32::from_rgb(24, 31, 28));
        if let Some(texture) = self.art[icon as usize] {
            let [u0, v0, u1, v1] = match icon {
                EngineeringArt::Wood => [0.14, 0., 0.54, 1.],
                EngineeringArt::Metal | EngineeringArt::Stone => [0.24, 0., 0.49, 1.],
                _ => [0., 0., 1., 1.],
            };
            let uv = egui::Rect::from_min_max(egui::pos2(u0, v0), egui::pos2(u1, v1));
            let source_size = texture.size * uv.size();
            let fit = ((well.size() - egui::Vec2::splat(4.)) / source_size).min_elem();
            painter.image(
                texture.id,
                egui::Rect::from_center_size(well.center(), source_size * fit),
                uv,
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
        painter.galley(egui::pos2(left, top + description_top), description, MUTED);
        if let (Some(status), Some(style)) = (status, blocked_style) {
            painter.galley(egui::pos2(left, top + status_top), status, style.text);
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
        view.add_space(10.);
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
    let repair = (repair_cost == 0).then_some(PurchaseBlocker::NotNeeded("Wall at full health"));
    if cards
        .button(
            view,
            repair_art,
            "Repair wall",
            "Restores every damaged wall section to full health.",
            Price::new(battle, [repair_cost, 0, 0], repair),
        )
        .clicked()
    {
        battle.issue_fort(FortOrder::Repair);
    }
    let cost = battle.wall_level * 32;
    if cards
        .button(
            view,
            reinforce_art,
            "Reinforce wall",
            &format!(
                "Wall health {:.0} / {:.0}\nAdds {} max wall health.",
                battle.wall,
                battle.wall_max,
                Battle::WALL_REINFORCE_HEALTH,
            ),
            Price::scrap(battle, cost),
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
            "Adds an outer barrier that ground brood must break through to reach the wall.",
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
                "Digs a water trench around the fort that slows ground brood as they cross.",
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
    purchase_grid(view, art, |view, cards| {
        battle
            .trap_choices()
            .into_iter()
            .map(|kind| {
                let card = cards.prepare(
                    view,
                    kind.into(),
                    kind.name(),
                    kind.description(),
                    Price::engineering(battle, kind.cost(), battle.trap_build_blocker(kind)),
                );
                (kind, card)
            })
            .collect()
    })
}

pub fn placement_hint(ctx: &egui::Context, battle: &mut Battle, ui: &mut Interface) {
    let Some(trap) = ui.placement else {
        return;
    };
    let kind = battle.trap_for_construction(trap);
    let remaining = battle.trap_build_count(kind).unwrap_or_default();
    let title = format!("{} · {remaining} left", kind.name());
    let vp = ctx.content_rect();
    let touch_input = mobile::compact(vp) || ui.touch_input;
    let height = if touch_input { mobile::TAP_HEIGHT } else { 34. };
    egui::Area::new(Id::new("placement-hint"))
        .anchor(Align2::CENTER_BOTTOM, [0., -18.])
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
                        });
                        if action(view, "Finish", true, false, 78., height, 15.) {
                            ui.placement = None;
                            ui.placement_preview = None;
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

const SHELTER_READOUT_ICON_SIZE: f32 = 18.;
const SHELTER_READOUT_FONT_SIZE: f32 = 15.;

pub fn shelter(
    view: &mut egui::Ui,
    battle: &mut Battle,
    portraits: Option<egui::TextureId>,
    marine_portrait: Option<egui::TextureId>,
    body_height: f32,
) {
    let rows = WorkforceRows::new(view, Job::ALL.len(), body_height);
    let income = battle.production();
    let [ammo, fuel, scrap] = income.supplies;
    let marines = battle.researched(Research::Marines);
    let troops = if marines { "marines" } else { "soldiers" };
    let soldier_readouts = [
        (Glyph::Patrol, battle.day_patrol_size(), "on patrol"),
        (Glyph::Watchtower, battle.watchtower_crew(), "on tower duty"),
        (
            Glyph::Bazooka,
            battle.bazooka_count(),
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
        let count = battle.assigned(job);
        let portrait = if let Some(texture) = marine_portrait.filter(|_| soldiers && marines) {
            Some((texture, FULL_PORTRAIT))
        } else {
            portraits.map(|texture| (texture, shelter_portrait_uv(job)))
        };
        let daily = |icon, amount, description| {
            (
                icon,
                format!("+{amount}"),
                format!("+{amount} {description}"),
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
                view.with_layout(egui::Layout::right_to_left(egui::Align::Center), |view| {
                    view.label(
                        RichText::new(count.to_string())
                            .color(ACCENT)
                            .size(26.)
                            .strong(),
                    )
                    .on_hover_text(format!(
                        "Survivors without a specialist assignment become {troops}. Keep two per guard tower and at least one on patrol. You lose when the last patroller falls."
                    ));
                });
            } else if let Some(next) = rows.assign(
                view,
                name,
                count,
                battle.job_limit(job),
                &format!("Transfer one of the {troops} to this role"),
                &format!("Return a specialist to the {troops}"),
            ) {
                battle.issue_fort(FortOrder::Assign(job, next));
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
        let style = view.style_mut();
        if let Some(font) = style.text_styles.get_mut(&style.drag_value_text_style) {
            font.size = 17.;
        }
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

    pub(super) fn assign(
        &self,
        view: &mut egui::Ui,
        name: &str,
        count: u32,
        limit: u32,
        increase_hint: &str,
        decrease_hint: &str,
    ) -> Option<u32> {
        let mut next = count;
        view.with_layout(egui::Layout::right_to_left(egui::Align::Center), |view| {
            let size = egui::Vec2::splat(self.control_size);
            let increase = view
                .add_enabled(
                    count < limit,
                    egui::Button::new(RichText::new("+").size(19.)).min_size(size),
                )
                .on_hover_text(increase_hint)
                .on_disabled_hover_text(increase_hint)
                .clicked();
            view.add_sized(
                [54., self.control_size],
                egui::DragValue::new(&mut next).range(0..=limit),
            )
            .on_hover_text(format!("{name} on duty"));
            let decrease = view
                .add_enabled(
                    count > 0,
                    egui::Button::new(RichText::new("−").size(19.)).min_size(size),
                )
                .on_hover_text(decrease_hint)
                .clicked();
            if increase {
                next = (next + 1).min(limit);
            } else if decrease {
                next = next.saturating_sub(1);
            }
        });
        (next != count).then_some(next)
    }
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

use crate::combat::orders::FortOrder;
use bevy_egui::egui::{
    self, Color32, CursorIcon, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, emath::GuiRounding,
    load::SizedTexture, pos2, vec2,
};

use super::{Glyph, PurchaseBlocker, currency_amount, inspector_tabs};
use crate::{
    combat::Battle,
    outposts::research::{Research, ResearchBlocker},
    ui::interface::{BORDER, INK, MUTED, scrollbar_cursor},
};

use Research::*;

const COMPLETE: Color32 = Color32::from_rgb(179, 205, 146);
pub(crate) const RESEARCH_ACCENT: Color32 = Color32::from_rgb(218, 164, 125);
const CARD_WIDTH: f32 = 288.;
const MIN_CARD_HEIGHT: f32 = 64.;
const COLUMN_GAP: f32 = 24.;
const ROW_GAP: f32 = 6.;
const COST_GAP: f32 = 10.;
const WEAPONS_COLUMNS: usize = 5;
const WEAPONS_ROWS: usize = 5;
pub(crate) type Node<T> = (T, usize, usize);

const WEAPONS: &[Node<Research>] = &[
    (CannonBlueprints, 0, 0),
    (ExplosiveOrdnance, 1, 0),
    (BlastEngineering, 2, 0),
    (MortarBlueprints, 3, 0),
    (MissileBlueprints, 4, 0),
    (HeavyMachineGunBlueprints, 0, 1),
    (Bazookas, 2, 1),
    (Marines, 3, 1),
    (PrecisionBallistics, 1, 2),
    (HardenedCores, 2, 2),
    (ArtilleryBlueprints, 3, 2),
    (TurretBlueprints, 4, 2),
    (Rangefinders, 0, 3),
    (SurveyOptics, 1, 3),
    (FieldEmplacements, 2, 3),
    (AreaDenial, 1, 4),
    (FlamethrowerBlueprints, 2, 4),
];

const UTILITY: &[Node<Research>] = &[
    (Jeep, 0, 0),
    (RouteMapping, 1, 0),
    (FieldRecovery, 2, 0),
    (CommunityOutreach, 0, 1),
    (RadioNetwork, 1, 1),
    (BroadcastAntenna, 2, 1),
    (WorkshopMethods, 0, 2),
    (AmmunitionWorks, 1, 2),
    (FuelRecovery, 1, 3),
    (SalvageSorting, 1, 4),
    (SonicSpeakerDesign, 2, 2),
    (TrapCapacity, 2, 3),
    (MetalBarriers, 2, 4),
    (GuardTowers, 3, 2),
    (SearchlightDesign, 3, 1),
    (ExpandedTrapCapacity, 3, 3),
    (StoneBarriers, 3, 4),
];

const BRANCHES: [(&str, &[Node<Research>]); 2] = [("Weapons", WEAPONS), ("Utility", UTILITY)];

pub(super) fn draw(
    view: &mut egui::Ui,
    battle: &mut Battle,
    textures: &[Option<SizedTexture>; Research::ALL.len()],
) {
    let tab = inspector_tabs(
        view,
        "research-branch",
        &BRANCHES.map(|(title, _)| title),
        RESEARCH_ACCENT,
        &[
            (
                Glyph::Research,
                battle.research_points.to_string(),
                "Available research points",
            ),
            (Glyph::Scrap, battle.scrap.to_string(), "Available scrap"),
        ],
    );
    let (_, nodes) = BRANCHES[tab];
    scroll_tree(view, ("research-tree", tab), nodes, |view, height, size| {
        tree(view, battle, textures, nodes, height, size);
    });
}

pub(crate) fn scroll_tree<T>(
    view: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    nodes: &[Node<T>],
    contents: impl FnOnce(&mut egui::Ui, f32, egui::Vec2),
) {
    let columns = nodes.iter().map(|&(_, column, _)| column).max().unwrap() + 1;
    let rows = nodes.iter().map(|&(_, _, row)| row).max().unwrap() + 1;
    let style = egui::style::ScrollStyle::solid();
    let bar_size = style.allocated_width();
    let visible_height = view.available_height().max(40.);
    let viewport = vec2(view.available_width(), visible_height);
    let scrollbars = |minimum: egui::Vec2| {
        // A solid scrollbar reduces the space available on the other axis.
        let overflow_x = minimum.x > viewport.x;
        let overflow_y = minimum.y > viewport.y;
        [
            overflow_x || (overflow_y && minimum.x + bar_size > viewport.x),
            overflow_y || (overflow_x && minimum.y + bar_size > viewport.y),
        ]
    };
    // Size every card as it appears in Weapons, even in shorter or narrower trees.
    let weapons_size = tree_size(
        WEAPONS_COLUMNS,
        WEAPONS_ROWS,
        vec2(CARD_WIDTH, MIN_CARD_HEIGHT),
    );
    let height_for_cards = visible_height
        - if scrollbars(weapons_size)[0] {
            bar_size
        } else {
            0.
        };
    let row_gaps = (WEAPONS_ROWS - 1) as f32 * ROW_GAP;
    let card_height = ((height_for_cards - row_gaps) / WEAPONS_ROWS as f32).max(MIN_CARD_HEIGHT);
    let canvas_size = tree_size(columns, rows, vec2(CARD_WIDTH, card_height));

    let tree_style = view.style_mut();
    tree_style.spacing.scroll = style;
    tree_style.always_scroll_the_only_direction = true;
    let output = egui::ScrollArea::new(scrollbars(canvas_size))
        .id_salt(id)
        .wheel_scroll_multiplier(vec2(1.35, 1.35))
        .max_height(visible_height)
        .auto_shrink([false, false])
        .show(view, |view| contents(view, card_height, canvas_size));
    scrollbar_cursor(view, output);
}

pub(crate) fn scroll_horizontal_tree<T>(
    view: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    nodes: &[Node<T>],
    contents: impl FnOnce(&mut egui::Ui, egui::Vec2, egui::Vec2),
) {
    let columns = nodes.iter().map(|&(_, column, _)| column).max().unwrap() + 1;
    let rows = nodes.iter().map(|&(_, _, row)| row).max().unwrap() + 1;
    let style = egui::style::ScrollStyle::solid();
    let viewport_height = view.available_height();
    let card_width = CARD_WIDTH.min(view.available_width());
    // Keep card heights aligned with Weapons even when the shorter Utility tree fits.
    let sizing_columns = columns.max(WEAPONS_COLUMNS);
    let scrollbar_height =
        if tree_size(sizing_columns, rows, vec2(card_width, 0.)).x > view.available_width() {
            style.allocated_width()
        } else {
            0.
        };
    let row_gaps = (rows - 1) as f32 * ROW_GAP;
    let card_height = ((viewport_height - scrollbar_height - row_gaps) / rows as f32).max(1.);
    let card_size = vec2(card_width, card_height);

    let tree_style = view.style_mut();
    tree_style.spacing.scroll = style;
    tree_style.always_scroll_the_only_direction = true;
    let output = egui::ScrollArea::horizontal()
        .id_salt(id)
        .wheel_scroll_multiplier(vec2(1.35, 1.))
        .max_height(viewport_height)
        .auto_shrink([false, false])
        .show(view, |view| {
            contents(view, card_size, tree_size(columns, rows, card_size));
        });
    scrollbar_cursor(view, output);
}

fn tree_size(columns: usize, rows: usize, card_size: egui::Vec2) -> egui::Vec2 {
    vec2(
        columns as f32 * card_size.x + (columns - 1) as f32 * COLUMN_GAP,
        rows as f32 * card_size.y + (rows - 1) as f32 * ROW_GAP,
    )
}

fn tree(
    view: &mut egui::Ui,
    battle: &mut Battle,
    textures: &[Option<SizedTexture>; Research::ALL.len()],
    nodes: &[Node<Research>],
    card_height: f32,
    canvas_size: egui::Vec2,
) {
    let (canvas, _) = view.allocate_exact_size(canvas_size, Sense::hover());
    let bounds = |column, row| card_bounds(canvas, vec2(CARD_WIDTH, card_height), column, row);
    for &(project, column, row) in nodes {
        let Some(previous) = project.prerequisite() else {
            continue;
        };
        let &(_, parent_column, parent_row) = nodes
            .iter()
            .find(|&&(node, _, _)| node == previous)
            .expect("Each project is in the same tree as its prerequisite");
        let from = bounds(parent_column, parent_row).right_center();
        let to = bounds(column, row).left_center();
        draw_link(view, from, to, battle.researched(previous));
    }
    for &(project, column, row) in nodes {
        card(
            view,
            battle,
            project,
            textures[project as usize],
            bounds(column, row),
        );
    }
}

pub(crate) fn card_bounds(canvas: Rect, size: egui::Vec2, column: usize, row: usize) -> Rect {
    Rect::from_min_size(
        pos2(
            canvas.left() + column as f32 * (size.x + COLUMN_GAP),
            canvas.top() + row as f32 * (size.y + ROW_GAP),
        ),
        size,
    )
}

pub(crate) fn draw_link(view: &egui::Ui, from: Pos2, to: Pos2, complete: bool) {
    let middle = (from.x + to.x) * 0.5;
    let edge = if complete { RESEARCH_ACCENT } else { BORDER };
    let stroke = Stroke::new(1.5, edge);
    view.painter().line(
        vec![from, Pos2::new(middle, from.y), Pos2::new(middle, to.y), to],
        stroke,
    );
    view.painter()
        .line(vec![to - vec2(5., 3.), to, to - vec2(5., -3.)], stroke);
}

fn card(
    view: &mut egui::Ui,
    battle: &mut Battle,
    project: Research,
    texture: Option<SizedTexture>,
    rect: Rect,
) {
    let spec = project.spec();
    let blocker = battle.research_blocker(project);
    let ready = blocker.is_none();
    let response = view.interact(
        rect,
        view.id().with(project as usize),
        if ready {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let response = if ready {
        response.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        response
    };
    if ready && response.clicked() {
        battle.issue_fort(FortOrder::Research(project));
    }
    let completed = battle.researched(project);
    let locked = matches!(blocker, Some(ResearchBlocker::Prerequisite(_)));
    let status = match blocker {
        Some(ResearchBlocker::Prerequisite(parent)) => Some(PurchaseBlocker::Research(format!(
            "Requires {}",
            parent.spec().name
        ))),
        Some(ResearchBlocker::Resources { scrap, points }) => Some(
            PurchaseBlocker::technology_shortage(("scrap", scrap), ("research points", points)),
        ),
        Some(ResearchBlocker::Daylight) => {
            Some(PurchaseBlocker::Unavailable("Available during the day"))
        }
        Some(ResearchBlocker::Retired) => Some(PurchaseBlocker::Unavailable("Research retired")),
        Some(ResearchBlocker::Complete) | None => None,
    };
    response.widget_info(|| {
        let mut label = format!(
            "{} \u{b7} {} research points, {} scrap \u{b7} {}",
            spec.name, spec.points, spec.scrap, spec.effect,
        );
        if let Some(status) = &status {
            label.push_str(" \u{b7} ");
            label.push_str(status.reason());
        } else if completed {
            label.push_str(" \u{b7} Researched");
        }
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ready, label)
    });

    technology_card(
        view,
        &response,
        TechnologyCard {
            name: spec.name,
            effect: spec.effect,
            texture,
            fit_art: matches!(
                project,
                BroadcastAntenna
                    | MetalBarriers
                    | GuardTowers
                    | ExpandedTrapCapacity
                    | StoneBarriers
            ),
            complete: completed,
            locked,
            status: status.as_ref(),
            costs: &[
                (Glyph::Research, spec.points, battle.research_points),
                (Glyph::Scrap, spec.scrap, battle.scrap),
            ],
        },
    );
}

pub(crate) struct TechnologyCard<'a> {
    pub name: &'a str,
    pub effect: &'a str,
    pub texture: Option<SizedTexture>,
    pub fit_art: bool,
    pub complete: bool,
    pub locked: bool,
    pub status: Option<&'a PurchaseBlocker>,
    pub costs: &'a [(Glyph, u32, u32)],
}

pub(crate) fn technology_card(
    view: &egui::Ui,
    response: &egui::Response,
    card: TechnologyCard,
) -> bool {
    let rect = response.rect;
    let (fill, edge, title_color) = if card.complete {
        (Color32::from_rgb(43, 61, 43), COMPLETE, COMPLETE)
    } else if let Some(status) = card.status {
        let style = status.style();
        (
            style.fill,
            style.border,
            if card.locked { MUTED } else { INK },
        )
    } else if response.hovered() || response.has_focus() {
        (Color32::from_rgb(55, 62, 51), RESEARCH_ACCENT, INK)
    } else {
        (Color32::from_rgb(38, 46, 39), RESEARCH_ACCENT, INK)
    };
    let painter = view.painter();
    painter.rect(rect, 5, fill, Stroke::new(1., edge), StrokeKind::Inside);

    let art = art_well(view, rect);
    if let Some(texture) = card.texture {
        let art = if card.fit_art {
            let scale = (art.size() / texture.size).min_elem();
            Rect::from_center_size(art.center(), texture.size * scale)
        } else {
            art
        };
        illustration(view, texture, art, card.locked);
    }

    // Keep the five rows at their existing height, even on short Hive screens.
    let compact = rect.height() < 74.;
    let single_row = rect.height() < 32.;
    let heading_height = if single_row {
        rect.height()
    } else if compact {
        (rect.height() - 17.).min(22.)
    } else {
        30.
    };
    let right = pos2(rect.right() - 8., rect.top() + heading_height * 0.5);
    let cost_color = |has_enough| {
        if card.complete {
            COMPLETE
        } else if card.locked {
            MUTED
        } else if has_enough {
            RESEARCH_ACCENT
        } else {
            super::WALL_DANGER
        }
    };
    let mut cost_left = right.x + COST_GAP;
    for &(glyph, cost, balance) in card.costs.iter().rev() {
        cost_left = currency_amount(
            painter,
            pos2(cost_left - COST_GAP, right.y),
            glyph,
            cost,
            cost_color(balance >= cost),
            11.5_f32.min(heading_height * 0.65),
        );
    }

    let left = art.right() + 8.;
    let text_width = right.x - left;
    let mut title_width = cost_left - 5. - left;
    let mut effect_bottom = rect.bottom() - 3.;
    if let Some(status) = card.status {
        let color = status.style().text;
        let size = if single_row {
            9_f32.min(heading_height * 0.65)
        } else if rect.height() < 40. {
            10.
        } else {
            PurchaseBlocker::TEXT_SIZE
        };
        let warning =
            painter.layout_no_wrap(status.reason().into(), FontId::proportional(size), color);
        let origin = if single_row {
            title_width -= warning.size().x + 6.;
            pos2(left + title_width + 6., right.y - warning.size().y * 0.5)
        } else {
            let top = art.bottom() - warning.size().y;
            effect_bottom = top - if compact { 1. } else { 3. };
            pos2(left, top)
        };
        painter.galley(origin, warning, color);
    }

    let title_font = 16_f32.min(heading_height * 0.75);
    let title = painter.layout_no_wrap(
        card.name.into(),
        FontId::proportional(title_font),
        title_color,
    );
    let title = if title.size().x > title_width {
        painter.layout_no_wrap(
            card.name.into(),
            FontId::proportional(title_font * title_width / title.size().x),
            title_color,
        )
    } else {
        title
    };
    let title_top = right.y - title.size().y * 0.5;
    let title_bottom = title_top + title.size().y;
    painter.galley(pos2(left, title_top), title, title_color);

    let effect_font = FontId::proportional(if compact { 10. } else { 11.5 });
    let mut effect =
        egui::text::LayoutJob::simple(card.effect.into(), effect_font, MUTED, text_width);
    let line_height = if compact { 11. } else { 13. };
    effect.sections[0].format.line_height = Some(line_height);
    effect.wrap.max_rows = ((effect_bottom - title_bottom) / line_height) as usize;
    if effect.wrap.max_rows == 0 {
        return true;
    }
    let galley = painter.layout_job(effect);
    let preferred_top = rect.top() + (rect.height() * 0.38).clamp(28., 39.);
    let effect_top = preferred_top.min(effect_bottom - galley.size().y);
    let elided = galley.elided;
    painter.galley(pos2(left, effect_top), galley, MUTED);
    elided
}

fn art_well(view: &egui::Ui, rect: Rect) -> Rect {
    let pixels_per_point = view.pixels_per_point();
    let height = rect.height().round_ui();
    let padding = (height / 3.).min(5.);
    // Round the size separately so artwork occupies the same number of pixels in every row.
    let art = Rect::from_min_size(
        (rect.min + vec2(padding, padding)).round_to_pixels(pixels_per_point),
        vec2(height.min(92.) - 2. * padding, height - 2. * padding)
            .round_to_pixels(pixels_per_point)
            .max(egui::Vec2::splat(1. / pixels_per_point)),
    );
    view.painter()
        .rect_filled(art, 3, Color32::from_rgb(18, 24, 22));
    art
}

fn illustration(view: &egui::Ui, texture: SizedTexture, art: Rect, locked: bool) {
    let scale = (art.size() / texture.size).max_elem();
    let uv = Rect::from_center_size(pos2(0.5, 0.5), art.size() / (texture.size * scale));
    egui::Image::new(texture)
        .uv(uv)
        .corner_radius(3)
        .tint(if locked {
            Color32::from_gray(166)
        } else {
            Color32::WHITE
        })
        .paint_at(view, art);
}

#[test]
fn research_titles_fit_at_full_font_size_for_both_factions() {
    use crate::hive::Evolution;

    let projects = Research::ALL
        .into_iter()
        .filter(|project| project.available_in_workshop())
        .map(|project| {
            let spec = project.spec();
            (
                spec.name,
                spec.effect,
                spec.points,
                spec.scrap,
                Glyph::Scrap,
            )
        })
        .chain(Evolution::ALL.into_iter().map(|project| {
            let spec = project.spec();
            (
                spec.name,
                spec.effect,
                spec.points,
                spec.essence,
                Glyph::Essence,
            )
        }))
        .collect::<Vec<_>>();
    let mut shrunk = Vec::new();
    for scale in [1., 1.25, 2.] {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(scale);
        for &(name, effect, points, amount, currency) in &projects {
            let mut output = ctx.run_ui(egui::RawInput::default(), |view| {
                // The card's artwork reaches its maximum width at this height.
                let rect = Rect::from_min_size(Pos2::ZERO, vec2(CARD_WIDTH, 96.));
                let response = view.interact(rect, view.id().with(name), Sense::hover());
                let costs = [
                    (Glyph::Research, points, points),
                    (currency, amount, amount),
                ];
                technology_card(
                    view,
                    &response,
                    TechnologyCard {
                        name,
                        effect,
                        texture: None,
                        fit_art: false,
                        complete: false,
                        locked: false,
                        status: None,
                        costs: &costs[usize::from(points == 0)..],
                    },
                );
            });
            output.textures_delta.clear();
            let title_size = output
                .shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::Shape::Text(text) if text.galley.text() == name => {
                        Some(text.galley.job.sections[0].format.font_id.size)
                    }
                    _ => None,
                })
                .expect(name);
            if title_size < 16. {
                shrunk.push((name, scale, title_size));
            }
        }
    }
    assert!(shrunk.is_empty(), "Shrunk research titles: {shrunk:?}");
}

#[test]
fn workshop_shortages_fit_below_wrapped_effects() {
    let ctx = egui::Context::default();
    let mut battle = Battle::new(true);
    battle.mark_researched(SalvageSorting);
    let spec = MetalBarriers.spec();
    for (height, scrap, points, warning) in [
        (MIN_CARD_HEIGHT, 0, spec.points, "Not enough scrap"),
        (90., spec.scrap, 0, "Not enough research points"),
        (96., 0, 0, "Not enough resources"),
    ] {
        battle.scrap = scrap;
        battle.research_points = points;
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(CARD_WIDTH, height));
        let mut output = ctx.run_ui(egui::RawInput::default(), |view| {
            card(view, &mut battle, MetalBarriers, None, rect);
        });
        output.textures_delta.clear();
        let bounds = |label: &str| {
            output
                .shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::Shape::Text(text) if text.galley.text() == label => {
                        assert!(!text.galley.elided);
                        Some(Rect::from_min_size(text.pos, text.galley.size()))
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("Missing {label} at {height}"))
        };
        assert!(bounds(spec.name).bottom() < bounds(spec.effect).top());
        assert!(bounds(spec.effect).bottom() < bounds(warning).top());
        assert_eq!(bounds(warning).bottom(), rect.bottom() - 5.);
    }
}

#[test]
fn utility_tree_only_shows_scrollbars_for_overflowing_axes() {
    for (size, expected) in [
        (vec2(1300., 560.), [false, false]),
        (vec2(1100., 560.), [true, false]),
        (vec2(760., 560.), [true, false]),
        (vec2(760., 415.), [true, false]),
        (vec2(1300., 360.), [false, true]),
        (vec2(760., 360.), [true, true]),
    ] {
        let ctx = egui::Context::default();
        ctx.global_style_mut(|style| style.animation_time = 0.);
        let mut battle = Battle::new(true);
        let mut scrollbars = [false; 2];
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                ..Default::default()
            },
            |view| {
                let tab = view.make_persistent_id("research-branch");
                view.data_mut(|data| data.insert_temp(tab, 1_usize));
                draw(view, &mut battle, &[None; Research::ALL.len()]);
                let scroll_area =
                    view.make_persistent_id(egui::IdSalt::new(("research-tree", 1_usize)));
                scrollbars = [0_usize, 1]
                    .map(|axis| view.ctx().read_response(scroll_area.with(axis)).is_some());
            },
        );
        output.textures_delta.clear();
        assert_eq!(scrollbars, expected, "{size:?}");
    }
}

#[test]
fn research_and_evolution_match_weapons_card_and_art_sizes() {
    use crate::{
        hive::{Evolution, Hive},
        ui::hive_evolution,
    };

    for size in [vec2(1050., 530.), vec2(360., 620.), vec2(700., 415.)] {
        let card_dimensions = |evolution: bool, tab: usize, title: &str| {
            let ctx = egui::Context::default();
            let mut battle = Battle::new(true);
            let mut hive = Hive::default();
            hive.resources[2] = 0;
            let texture = Some(SizedTexture::new(egui::TextureId::User(50), [192., 192.]));
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                    ..Default::default()
                },
                |view| {
                    if evolution {
                        let id = view.make_persistent_id("evolution-branch");
                        view.data_mut(|data| data.insert_temp(id, tab));
                        hive_evolution::draw(view, &hive, &[texture; Evolution::SLOTS]);
                    } else {
                        let id = view.make_persistent_id("research-branch");
                        view.data_mut(|data| data.insert_temp(id, tab));
                        draw(view, &mut battle, &[texture; Research::ALL.len()]);
                    }
                },
            );
            output.textures_delta.clear();
            let title = output
                .shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::Shape::Text(text) if text.galley.text() == title => {
                        Some(text.visual_bounding_rect())
                    }
                    _ => None,
                })
                .unwrap();
            let card = output
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    egui::Shape::Rect(card) if card.rect.contains_rect(title) => Some(card.rect),
                    _ => None,
                })
                .min_by(|a, b| a.area().total_cmp(&b.area()))
                .unwrap();
            let art = output
                .shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::Shape::Rect(art)
                        if art.fill_texture_id() == egui::TextureId::User(50)
                            && card.contains_rect(art.rect) =>
                    {
                        Some(art.rect)
                    }
                    _ => None,
                })
                .unwrap();
            if evolution {
                assert!(output.shapes.iter().any(|clipped| {
                    matches!(&clipped.shape, egui::Shape::Text(text)
                        if text.galley.text() == "Not enough Essence"
                            && text.fallback_color == super::WALL_DANGER
                            && card.contains(text.pos)
                            && (text.pos.y + text.galley.size().y - art.bottom()).abs() < 1.)
                }));
            }
            [card.size(), art.size()]
        };
        let weapons = card_dimensions(false, 0, "Cannon");
        for (evolution, tab, root) in [
            (false, 1, "Jeep"),
            (true, 0, "Swarm Brood"),
            (true, 0, "Winged Brood"),
            (true, 0, "Chitin Brood"),
            (true, 1, "Pool Sampling"),
        ] {
            for (actual, expected) in card_dimensions(evolution, tab, root)
                .into_iter()
                .zip(weapons)
            {
                assert!(
                    (actual - expected).abs().max_elem() < 0.01,
                    "{root} at {size:?}: {actual:?} vs {expected:?}"
                );
            }
        }
    }
}

#[test]
fn the_two_trees_include_every_available_project_and_its_prerequisite() {
    for (_, nodes) in BRANCHES {
        for (index, &(project, column, row)) in nodes.iter().enumerate() {
            assert!(project.available_in_workshop());
            assert!(column < WEAPONS_COLUMNS && row < WEAPONS_ROWS);
            assert!(
                !nodes[..index]
                    .iter()
                    .any(|&(_, x, y)| (x, y) == (column, row))
            );
        }
    }
    let mut illustrations = std::collections::HashSet::new();
    for (index, project) in Research::ALL.into_iter().enumerate() {
        assert_eq!(project as usize, index);
        let spec = project.spec();
        assert!(
            spec.effect.ends_with('.')
                || (spec.effect.is_empty() && !project.available_in_workshop()),
            "{}",
            spec.name
        );
        let owners = BRANCHES
            .iter()
            .filter(|(_, nodes)| nodes.iter().any(|&(node, _, _)| node == project))
            .collect::<Vec<_>>();
        assert_eq!(
            owners.len(),
            usize::from(project.available_in_workshop()),
            "{}",
            spec.name
        );
        if !project.available_in_workshop() {
            continue;
        }
        let image = spec.image;
        assert!(
            std::path::Path::new("assets").join(image).is_file(),
            "{image}"
        );
        assert!(
            illustrations.insert(image),
            "Duplicate illustration {image}"
        );
        let nodes = owners[0].1;
        if let Some(parent) = project.prerequisite() {
            let column = nodes
                .iter()
                .find(|&&(node, _, _)| node == project)
                .unwrap()
                .1;
            assert!(
                nodes
                    .iter()
                    .any(|&(node, parent_column, _)| node == parent && parent_column < column)
            );
        }
    }
}

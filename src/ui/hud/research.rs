use crate::combat::orders::FortOrder;
use bevy_egui::egui::{
    self, Color32, CursorIcon, FontId, Pos2, Rect, RichText, Sense, Stroke, StrokeKind,
    load::SizedTexture, pos2, vec2,
};

use super::{Glyph, PurchaseBlocker, currency_amount, inspector_tabs};
use crate::{
    combat::Battle,
    outposts::research::{Research, ResearchBlocker},
    ui::interface::{BORDER, INK, MUTED, scrollbar_cursor},
};

use Research::*;

pub(crate) const COMPLETE: Color32 = Color32::from_rgb(179, 205, 146);
pub(crate) const SHORTFALL: Color32 = Color32::from_rgb(222, 151, 124);
pub(crate) const RESEARCH_ACCENT: Color32 = Color32::from_rgb(218, 164, 125);
const CARD_WIDTH: f32 = 288.;
const MIN_CARD_HEIGHT: f32 = 64.;
const COLUMN_GAP: f32 = 24.;
const ROW_GAP: f32 = 6.;
const COST_GAP: f32 = 10.;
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
    (SustainedBarrage, 2, 3),
    (AreaDenial, 1, 4),
    (FlamethrowerBlueprints, 2, 4),
    (FieldEmplacements, 3, 4),
];

const UTILITY: &[Node<Research>] = &[
    (Jeep, 0, 0),
    (RouteMapping, 1, 0),
    (FieldRecovery, 2, 0),
    (CommunityOutreach, 0, 1),
    (RadioNetwork, 1, 1),
    (BroadcastAntenna, 2, 1),
    (SearchlightDesign, 0, 2),
    (EfficientBallasts, 1, 2),
    (WorkshopMethods, 0, 3),
    (AmmunitionWorks, 1, 3),
    (FuelRecovery, 1, 4),
    (TrapCapacity, 2, 4),
    (SalvageSorting, 1, 5),
    (MetalBarriers, 2, 5),
];

#[derive(Clone, Copy)]
enum Branch {
    Weapons,
    Utility,
}

const BRANCHES: [(&str, &[Node<Research>], Branch); 2] = [
    ("Weapons", WEAPONS, Branch::Weapons),
    ("Utility", UTILITY, Branch::Utility),
];

pub(super) fn draw(
    view: &mut egui::Ui,
    battle: &mut Battle,
    textures: &[Option<SizedTexture>; Research::ALL.len()],
) {
    let tab = inspector_tabs(
        view,
        "research-branch",
        &BRANCHES.map(|(title, _, _)| title),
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
    let (_, nodes, branch) = BRANCHES[tab];
    scroll_tree(view, ("research-tree", tab), nodes, |view, height, size| {
        tree(view, battle, textures, nodes, branch, height, size);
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
    let width = CARD_WIDTH + (columns - 1) as f32 * (CARD_WIDTH + COLUMN_GAP);
    let gaps = (rows - 1) as f32 * ROW_GAP;
    let min_height = rows as f32 * MIN_CARD_HEIGHT + gaps;

    let style = egui::style::ScrollStyle::solid();
    let bar_size = style.allocated_width();
    let available_width = view.available_width();
    let visible_height = view.available_height().max(40.);
    // A solid scrollbar reduces the space available on the other axis.
    let scroll_y = min_height > visible_height
        || (width > available_width && min_height + bar_size > visible_height);
    let available_width = available_width - if scroll_y { bar_size } else { 0. };
    let scroll_x = width > available_width;
    let available_height = visible_height - if scroll_x { bar_size } else { 0. };
    let card_height = ((available_height - gaps) / rows as f32).max(MIN_CARD_HEIGHT);
    let canvas_size = vec2(width, rows as f32 * card_height + gaps);

    let tree_style = view.style_mut();
    tree_style.spacing.scroll = style;
    tree_style.always_scroll_the_only_direction = true;
    let output = egui::ScrollArea::new([scroll_x, scroll_y])
        .id_salt(id)
        .wheel_scroll_multiplier(vec2(1.35, 1.35))
        .max_height(visible_height)
        .auto_shrink([false, false])
        .show(view, |view| contents(view, card_height, canvas_size));
    scrollbar_cursor(view, output);
}

fn tree(
    view: &mut egui::Ui,
    battle: &mut Battle,
    textures: &[Option<SizedTexture>; Research::ALL.len()],
    nodes: &[Node<Research>],
    branch: Branch,
    card_height: f32,
    canvas_size: egui::Vec2,
) {
    let (canvas, _) = view.allocate_exact_size(canvas_size, Sense::hover());
    let bounds = |column, row| card_bounds(canvas, card_height, column, row);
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
            branch,
        );
    }
}

pub(crate) fn card_bounds(canvas: Rect, height: f32, column: usize, row: usize) -> Rect {
    Rect::from_min_size(
        pos2(
            canvas.left() + column as f32 * (CARD_WIDTH + COLUMN_GAP),
            canvas.top() + row as f32 * (height + ROW_GAP),
        ),
        vec2(CARD_WIDTH, height),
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
    branch: Branch,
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
        Some(ResearchBlocker::Resources { .. }) => {
            Some(PurchaseBlocker::Resources("Not enough resources".into()))
        }
        Some(ResearchBlocker::Daylight) => Some(PurchaseBlocker::Unavailable(
            "Research is available during the day",
        )),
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
    if response.hovered()
        && let Some(status) = &status
    {
        let color = status.style().text;
        if let Some(ResearchBlocker::Resources { scrap, points }) = blocker {
            research_banner(
                &response,
                [
                    (scrap > 0).then(|| format!("Not enough scrap \u{b7} {scrap} more needed")),
                    (points > 0)
                        .then(|| format!("Not enough research points \u{b7} {points} more needed")),
                ]
                .into_iter()
                .flatten(),
                color,
            );
        } else {
            research_banner(&response, [status.reason().to_owned()], color);
        }
    }

    technology_card(
        view,
        &response,
        TechnologyCard {
            name: spec.name,
            effect: spec.effect,
            texture,
            fit_art: matches!(project, BroadcastAntenna | MetalBarriers),
            utility: matches!(branch, Branch::Utility),
            complete: completed,
            locked,
            status: status.as_ref(),
            costs: [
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
    pub utility: bool,
    pub complete: bool,
    pub locked: bool,
    pub status: Option<&'a PurchaseBlocker>,
    pub costs: [(Glyph, u32, u32); 2],
}

pub(crate) fn technology_card(view: &egui::Ui, response: &egui::Response, card: TechnologyCard) {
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

    let costs_below = card.utility && rect.height() >= 80.;
    let right = pos2(
        rect.right() - 8.,
        if costs_below {
            rect.bottom() - 13.
        } else {
            rect.top() + 15.
        },
    );
    let cost_color = |has_enough| {
        if card.complete {
            COMPLETE
        } else if card.locked {
            MUTED
        } else if has_enough {
            RESEARCH_ACCENT
        } else {
            SHORTFALL
        }
    };
    let mut cost_left = right.x + COST_GAP;
    for (glyph, cost, balance) in card.costs.into_iter().rev() {
        cost_left = currency_amount(
            painter,
            pos2(cost_left - COST_GAP, right.y),
            glyph,
            cost,
            cost_color(balance >= cost),
            11.5,
        );
    }

    let left = pos2(art.right() + 8., rect.top() + 6.);
    let title_right = if costs_below { right.x } else { cost_left - 7. };
    let title_width = title_right - left.x;
    let title_font = 16.;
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
    let effect_offset = (rect.height() * 0.38).clamp(28., 39.);
    let effect_offset = effect_offset + if card.utility { 3. } else { 0. };
    let effect_top = pos2(left.x, rect.top() + effect_offset);
    painter.galley(left, title, title_color);
    let effect = painter.layout(
        card.effect.into(),
        FontId::proportional(11.5),
        MUTED,
        right.x - left.x,
    );
    painter.galley(effect_top, effect, MUTED);
}

pub(crate) fn research_banner(
    response: &egui::Response,
    lines: impl IntoIterator<Item = String>,
    color: Color32,
) {
    egui::Tooltip::for_widget(response)
        .at_pointer()
        .show(|view| {
            for line in lines {
                view.label(RichText::new(line).color(color));
            }
        });
}

fn art_well(view: &egui::Ui, rect: Rect) -> Rect {
    let art = rect
        .shrink(5.)
        .with_max_x(rect.left() + rect.height().min(92.) - 5.);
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
fn utility_tree_only_shows_scrollbars_for_overflowing_axes() {
    for (size, expected) in [
        (vec2(1100., 560.), [false, false]),
        (vec2(760., 560.), [true, false]),
        (vec2(1100., 420.), [false, true]),
        (vec2(760., 420.), [true, true]),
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
fn hive_cards_match_the_workshop_weapons_cards_in_both_tabs() {
    use crate::{
        hive::{Evolution, Hive},
        ui::hive_evolution,
    };

    for size in [vec2(1050., 530.), vec2(360., 620.), vec2(700., 415.)] {
        let card_dimensions = |tab: Option<usize>, title: &str| {
            let ctx = egui::Context::default();
            let mut battle = Battle::new(true);
            let hive = Hive::default();
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                    ..Default::default()
                },
                |view| {
                    if let Some(tab) = tab {
                        let id = view.make_persistent_id("evolution-branch");
                        view.data_mut(|data| data.insert_temp(id, tab));
                        hive_evolution::draw(view, &hive, &[None; Evolution::ALL.len()]);
                    } else {
                        draw(view, &mut battle, &[None; Research::ALL.len()]);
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
            output
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    egui::Shape::Rect(card) if card.rect.contains_rect(title) => Some(card.rect),
                    _ => None,
                })
                .min_by(|a, b| a.area().total_cmp(&b.area()))
                .unwrap()
                .size()
        };
        let human = card_dimensions(None, "Cannon");
        assert_eq!(card_dimensions(Some(0), "Chitin Brood"), human, "{size:?}");
        assert_eq!(
            card_dimensions(Some(1), "Scavenger Castes"),
            human,
            "{size:?}"
        );
    }
}

#[test]
fn the_two_trees_include_every_available_project_and_its_prerequisite() {
    for (_, nodes, _) in BRANCHES {
        for (index, &(project, column, row)) in nodes.iter().enumerate() {
            assert!(project.available_in_workshop());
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
        let owners = BRANCHES
            .iter()
            .filter(|(_, nodes, _)| nodes.iter().any(|&(node, _, _)| node == project))
            .collect::<Vec<_>>();
        assert_eq!(
            owners.len(),
            usize::from(project.available_in_workshop()),
            "{}",
            project.spec().name
        );
        if !project.available_in_workshop() {
            continue;
        }
        let image = project.spec().image;
        assert!(image.starts_with("art/research/"), "{image}");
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

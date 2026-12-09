use bevy_egui::egui::{
    self, Color32, CursorIcon, FontId, Rect, Sense, Stroke, StrokeKind, load::SizedTexture, pos2,
};

use crate::{
    hive::{Evolution, EvolutionBlocker, Hive, Order},
    hud::{
        Glyph, currency_amount, inspector_tabs,
        purchase::PurchaseBlocker,
        research::{
            COMPLETE, RESEARCH_ACCENT, SHORTFALL, art_well, card_bounds, draw_link, illustration,
            research_banner, scroll_tree,
        },
    },
    interface::{INK, MUTED},
};

use Evolution::*;

type Node = (Evolution, usize, usize);

const BROODS: &[Node] = &[
    (ChitinBrood, 0, 0),
    (SiegeBrood, 1, 0),
    (WingedBrood, 0, 1),
    (SkyBrood, 1, 1),
    (DeepBrood, 0, 2),
    (RoyalBrood, 1, 2),
];

const MUTATIONS: &[Node] = &[
    (SpringTendons, 0, 0),
    (AdrenalGlands, 1, 0),
    (LayeredCarapace, 0, 1),
];

const COLONY: &[Node] = &[
    (ScavengerCastes, 0, 0),
    (FermentationChamber, 1, 0),
    (NurseryExpansion, 1, 1),
];

const BRANCHES: [(&str, &[Node], usize); 3] = [
    ("Broods", BROODS, 3),
    ("Mutations", MUTATIONS, 2),
    ("Colony", COLONY, 2),
];

pub(super) fn draw(
    view: &mut egui::Ui,
    hive: &Hive,
    textures: &[Option<SizedTexture>; Evolution::ALL.len()],
) -> Option<Order> {
    let tab = inspector_tabs(
        view,
        "evolution-branch",
        &BRANCHES.map(|(title, _, _)| title),
        RESEARCH_ACCENT,
        &[
            (
                Glyph::Essence,
                hive.resources[2].to_string(),
                "Available Essence",
            ),
            (
                Glyph::Resin,
                hive.resources[1].to_string(),
                "Available Resin",
            ),
        ],
    );
    let (_, nodes, rows) = BRANCHES[tab];
    let mut selected = None;
    scroll_tree(
        view,
        ("evolution-tree", tab),
        2,
        rows,
        |view, height, size| {
            let (canvas, _) = view.allocate_exact_size(size, Sense::hover());
            let bounds = |column, row| card_bounds(canvas, height, column, row);
            for &(project, column, row) in nodes {
                if let Some(parent) = project.spec().prerequisite {
                    let &(_, parent_column, parent_row) = nodes
                        .iter()
                        .find(|&&(candidate, _, _)| candidate == parent)
                        .expect("Evolution prerequisite is in the same branch");
                    draw_link(
                        view,
                        bounds(parent_column, parent_row).right_center(),
                        bounds(column, row).left_center(),
                        hive.researched(parent),
                    );
                }
            }
            for &(project, column, row) in nodes {
                if card(
                    view,
                    hive,
                    project,
                    textures[project as usize],
                    bounds(column, row),
                ) {
                    selected = Some(Order::Research(project));
                }
            }
        },
    );
    selected
}

fn card(
    view: &mut egui::Ui,
    hive: &Hive,
    project: Evolution,
    texture: Option<SizedTexture>,
    rect: Rect,
) -> bool {
    let spec = project.spec();
    let blocker = hive.evolution_blocker(project);
    let ready = blocker.is_none();
    let complete = matches!(blocker, Some(EvolutionBlocker::Complete));
    let locked = matches!(blocker, Some(EvolutionBlocker::Prerequisite(_)));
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
    let status = match blocker {
        Some(EvolutionBlocker::Prerequisite(parent)) => Some(PurchaseBlocker::Research(format!(
            "Requires {}",
            parent.spec().name
        ))),
        Some(EvolutionBlocker::Resources { .. }) => {
            Some(PurchaseBlocker::Resources("Not enough resources".into()))
        }
        Some(EvolutionBlocker::Complete) | None => None,
    };
    response.widget_info(|| {
        let status_text = status.as_ref().map_or_else(
            || if complete { "Researched" } else { "Available" },
            PurchaseBlocker::reason,
        );
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            ready,
            format!(
                "{} · {} Essence, {} Resin · {} · {status_text}",
                spec.name, spec.essence, spec.resin, spec.effect
            ),
        )
    });
    if response.hovered() {
        if let Some(EvolutionBlocker::Resources { resin, essence }) = blocker {
            research_banner(
                &response,
                [
                    (essence > 0).then(|| format!("Not enough Essence · {essence} more needed")),
                    (resin > 0).then(|| format!("Not enough Resin · {resin} more needed")),
                ]
                .into_iter()
                .flatten(),
                SHORTFALL,
            );
        } else if let Some(status) = &status {
            research_banner(&response, [status.reason().to_owned()], status.style().text);
        } else if complete {
            research_banner(&response, ["Researched".to_owned()], COMPLETE);
        }
    }

    let (fill, edge, title_color) = if complete {
        (Color32::from_rgb(43, 61, 43), COMPLETE, COMPLETE)
    } else if let Some(status) = &status {
        let style = status.style();
        (style.fill, style.border, if locked { MUTED } else { INK })
    } else if response.hovered() || response.has_focus() {
        (Color32::from_rgb(55, 62, 51), RESEARCH_ACCENT, INK)
    } else {
        (Color32::from_rgb(38, 46, 39), RESEARCH_ACCENT, INK)
    };
    let painter = view.painter();
    painter.rect(rect, 5, fill, Stroke::new(1., edge), StrokeKind::Inside);
    let art = art_well(view, rect);
    if let Some(texture) = texture {
        let square = Rect::from_center_size(art.center(), egui::Vec2::splat(art.width()));
        illustration(view, texture, square, locked);
    }

    let title_pos = pos2(art.right() + 8., rect.top() + 6.);
    let right = rect.right() - 8.;
    let costs_below = rect.height() >= 88.;
    let cost_pos = pos2(
        right,
        if costs_below {
            rect.bottom() - 14.
        } else {
            rect.top() + 15.
        },
    );
    let cost_color = |has_enough| {
        if complete {
            COMPLETE
        } else if locked {
            MUTED
        } else if has_enough {
            RESEARCH_ACCENT
        } else {
            SHORTFALL
        }
    };
    let resin_left = currency_amount(
        painter,
        cost_pos,
        Glyph::Resin,
        spec.resin,
        cost_color(hive.resources[1] >= spec.resin),
        11.5,
    );
    let essence_left = currency_amount(
        painter,
        pos2(resin_left - 10., cost_pos.y),
        Glyph::Essence,
        spec.essence,
        cost_color(hive.resources[2] >= spec.essence),
        11.5,
    );
    let title = painter.layout_no_wrap(spec.name.into(), FontId::proportional(16.), title_color);
    let title_right = if costs_below {
        right
    } else {
        essence_left - 7.
    };
    let title_width = title_right - title_pos.x;
    let title = if title.size().x > title_width {
        painter.layout_no_wrap(
            spec.name.into(),
            FontId::proportional(16. * title_width / title.size().x),
            title_color,
        )
    } else {
        title
    };
    painter.galley(title_pos, title, title_color);
    let effect = painter.layout(
        spec.effect.into(),
        FontId::proportional(11.5),
        MUTED,
        right - title_pos.x,
    );
    let effect_y = rect.top() + (rect.height() * 0.26).clamp(24., 37.);
    painter.galley(pos2(title_pos.x, effect_y), effect, MUTED);
    ready && response.clicked()
}

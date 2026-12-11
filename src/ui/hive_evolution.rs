use bevy_egui::egui::{self, CursorIcon, Rect, Sense, load::SizedTexture};

use crate::{
    hive::{Evolution, EvolutionBlocker, Hive, Order},
    ui::hud::{
        Glyph, inspector_tabs,
        purchase::PurchaseBlocker,
        research::{
            COMPLETE, Node, RESEARCH_ACCENT, SHORTFALL, TechnologyCard, card_bounds, draw_link,
            research_banner, scroll_tree, technology_card,
        },
    },
};

use Evolution::*;

const SWARM: &[Node<Evolution>] = &[
    (ChitinBrood, 0, 0),
    (SiegeBrood, 1, 0),
    (SiegePlates, 2, 0),
    (CrushingMandibles, 3, 0),
    (RelentlessSwarm, 4, 0),
    (WingedBrood, 0, 1),
    (SkyBrood, 1, 1),
    (Slipstream, 2, 1),
    (DeepBrood, 0, 2),
    (RoyalBrood, 1, 2),
    (RallyPheromones, 2, 2),
    (SpringTendons, 0, 3),
    (AdrenalGlands, 1, 3),
    (LayeredCarapace, 0, 4),
    (ReinforcedCarapace, 1, 4),
];

const COLONY: &[Node<Evolution>] = &[
    (ScavengerCastes, 0, 0),
    (FermentationChamber, 1, 0),
    (EfficientFermentation, 2, 0),
    (LarderChambers, 3, 0),
    (BroodProvisions, 4, 0),
    (NurseryExpansion, 1, 1),
    (DeepNurseries, 2, 1),
    (ResinChannels, 0, 2),
    (EssencePools, 0, 3),
    (EssenceVeins, 1, 3),
    (IncubationBeds, 0, 4),
    (EggStudies, 1, 4),
    (HatcheryTunnels, 2, 4),
];

const BRANCHES: [(&str, &[Node<Evolution>]); 2] = [("Swarm", SWARM), ("Colony", COLONY)];

pub(super) fn draw(
    view: &mut egui::Ui,
    hive: &Hive,
    textures: &[Option<SizedTexture>; Evolution::ALL.len()],
) -> Option<Order> {
    let tab = inspector_tabs(
        view,
        "evolution-branch",
        &BRANCHES.map(|(title, _)| title),
        RESEARCH_ACCENT,
        &[
            (
                Glyph::Research,
                hive.research_points.to_string(),
                &format!(
                    "Available Evolution points\n+{} at dawn",
                    hive.research_income()
                ),
            ),
            (
                Glyph::Resin,
                hive.resources[1].to_string(),
                "Available Resin",
            ),
        ],
    );
    let (_, nodes) = BRANCHES[tab];
    let mut selected = None;
    scroll_tree(
        view,
        ("evolution-tree", tab),
        nodes,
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
                "{} · {} Evolution points, {} Resin · {} · {status_text}",
                spec.name, spec.points, spec.resin, spec.effect
            ),
        )
    });
    if response.hovered() {
        if let Some(EvolutionBlocker::Resources { resin, points }) = blocker {
            research_banner(
                &response,
                [
                    (points > 0)
                        .then(|| format!("Not enough Evolution points · {points} more needed")),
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

    technology_card(
        view,
        &response,
        TechnologyCard {
            name: spec.name,
            effect: spec.effect,
            texture,
            fit_art: false,
            utility: false,
            complete,
            locked,
            status: status.as_ref(),
            costs: [
                (Glyph::Research, spec.points, hive.research_points),
                (Glyph::Resin, spec.resin, hive.resources[1]),
            ],
        },
    );
    ready && response.clicked()
}

#[test]
fn both_evolution_branches_have_five_tiers_and_cover_every_project() {
    let mut seen = [false; Evolution::ALL.len()];
    for (_, nodes) in BRANCHES {
        let mut positions = [[false; 5]; 5];
        for &(project, column, row) in nodes {
            assert!(!std::mem::replace(&mut seen[project as usize], true));
            assert!(!std::mem::replace(&mut positions[column][row], true));
            if let Some(parent) = project.spec().prerequisite {
                assert!(
                    nodes
                        .iter()
                        .any(|&(candidate, x, _)| candidate == parent && x + 1 == column)
                );
            } else {
                assert_eq!(column, 0);
            }
        }
        assert!(positions[4].iter().any(|&occupied| occupied));
    }
    assert!(seen.into_iter().all(|project| project));
}

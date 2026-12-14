use bevy_egui::egui::{self, CursorIcon, Rect, Sense, load::SizedTexture};

use crate::{
    hive::{Evolution, EvolutionBlocker, Hive, Order},
    ui::{
        hud::{
            Glyph, inspector_tabs,
            purchase::PurchaseBlocker,
            research::{
                COMPLETE, Node, RESEARCH_ACCENT, TechnologyCard, card_bounds, draw_link,
                research_banner, scroll_horizontal_tree, technology_card,
            },
        },
        interface::INK,
    },
};

use Evolution::*;

const COLONY: &[Node<Evolution>] = &[
    (DeepBrood, 0, 0),
    (HuskBrood, 1, 0),
    (VenomBrood, 2, 0),
    (LeapingBrood, 3, 0),
    (NestingBrood, 4, 0),
    (RelentlessSwarm, 5, 0),
    (SpringTendons, 2, 1),
    (AdrenalGlands, 3, 1),
    (ChanterBrood, 4, 1),
    (RallyPheromones, 5, 1),
    (WingedBrood, 0, 2),
    (SkyBrood, 1, 2),
    (ShroudedBrood, 2, 2),
    (Slipstream, 3, 2),
    (FlintwingBrood, 4, 2),
    (ChitinBrood, 0, 3),
    (BurrowingBrood, 1, 3),
    (SiegeBrood, 2, 3),
    (GravecoilBrood, 3, 3),
    (RoyalBrood, 4, 3),
    (SiegePlates, 5, 3),
    (CrushingMandibles, 5, 2),
    (LayeredCarapace, 2, 4),
    (ReinforcedCarapace, 3, 4),
    (BastionBrood, 4, 4),
    (MortarBrood, 5, 4),
];

const UTILITY: &[Node<Evolution>] = &[
    (EggStudies, 0, 1),
    (ResinForaging, 1, 0),
    (ResinChannels, 2, 0),
    (ScavengerCastes, 1, 1),
    (BroodProvisions, 2, 2),
    (EssenceForaging, 1, 2),
    (FermentationChamber, 2, 1),
    (EfficientFermentation, 3, 1),
    (LarderChambers, 2, 3),
    (QueenAttendants, 0, 3),
    (RoyalNurses, 1, 3),
    (IncubationBeds, 0, 4),
    (NurseryExpansion, 1, 4),
    (DeepNurseries, 2, 4),
    (HatcheryTunnels, 3, 4),
];

const BRANCHES: [(&str, &[Node<Evolution>]); 2] = [("Colony", COLONY), ("Utility", UTILITY)];

pub(super) fn draw(
    view: &mut egui::Ui,
    hive: &Hive,
    textures: &[Option<SizedTexture>; Evolution::SLOTS],
) -> Option<Order> {
    let tab = inspector_tabs(
        view,
        "evolution-branch",
        &BRANCHES.map(|(title, _)| title),
        RESEARCH_ACCENT,
        &[
            (
                Glyph::Research,
                hive.evolution_points().to_string(),
                &format!(
                    "Available Evolution Points\n+{} next day",
                    hive.evolution_income()
                ),
            ),
            (
                Glyph::Essence,
                hive.essence().to_string(),
                &format!("Available Essence\n+{} next day", hive.income()[2]),
            ),
        ],
    );
    let (_, nodes) = BRANCHES[tab];
    let mut selected = None;
    view.scope(|view| {
        scroll_horizontal_tree(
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
                            .expect("Evolution prerequisite is in the same tree");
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
    });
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
    let costs = [
        (Glyph::Research, spec.points, hive.evolution_points()),
        (Glyph::Essence, spec.essence, hive.essence()),
    ];
    let costs = &costs[usize::from(spec.points == 0)..];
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
        let cost_text = if spec.points == 0 {
            format!("{} Essence", spec.essence)
        } else {
            format!("{} Evolution Points, {} Essence", spec.points, spec.essence)
        };
        let status_text = status.as_ref().map_or_else(
            || if complete { "Researched" } else { "Available" },
            PurchaseBlocker::reason,
        );
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            ready,
            format!(
                "{} · {cost_text} · {} · {status_text}",
                spec.name, spec.effect
            ),
        )
    });
    let effect_elided = technology_card(
        view,
        &response,
        TechnologyCard {
            name: spec.name,
            effect: spec.effect,
            texture,
            fit_art: false,
            fit_effect: true,
            complete,
            locked,
            status: status.as_ref(),
            costs,
        },
    );
    if response.hovered() {
        let mut lines = match blocker {
            Some(EvolutionBlocker::Resources { essence, points }) => [
                (points > 0).then(|| format!("Not enough Evolution Points · {points} more needed")),
                (essence > 0).then(|| format!("Not enough Essence · {essence} more needed")),
            ]
            .into_iter()
            .flatten()
            .collect(),
            Some(EvolutionBlocker::Complete) => vec!["Researched".to_owned()],
            _ => status
                .iter()
                .map(|status| status.reason().to_owned())
                .collect(),
        };
        if effect_elided {
            lines.push(spec.effect.into());
        }
        if !lines.is_empty() {
            let color = status
                .as_ref()
                .map_or(if complete { COMPLETE } else { INK }, |status| {
                    status.style().text
                });
            research_banner(&response, lines, color);
        }
    }
    ready && response.clicked()
}

#[test]
fn evolution_paths_cover_every_project_and_keep_predecessors_together() {
    use crate::{combat::Kind, hive::BroodPath};

    let mut seen = [false; Evolution::SLOTS];
    let mut illustrations = std::collections::HashSet::new();
    for (branch, nodes) in BRANCHES {
        let mut positions = std::collections::HashSet::new();
        for &(project, column, row) in nodes {
            let spec = project.spec();
            assert!(!std::mem::replace(&mut seen[project as usize], true));
            assert!(positions.insert((column, row)));
            assert!(
                illustrations.insert(spec.image),
                "{project:?} shares artwork"
            );
            assert!(row < 5, "{project:?} in {branch} exceeds five rows");
            assert!(spec.effect.ends_with('.'), "{project:?}");
            assert!(spec.essence > 0);
            assert!(spec.broods.len() <= 1, "{project:?}");
            if let Some(parent) = spec.prerequisite {
                assert!(
                    nodes
                        .iter()
                        .any(|&(candidate, x, _)| candidate == parent && x + 1 == column)
                );
            } else {
                assert_eq!(column, 0);
            }
        }
    }
    assert!(
        Evolution::ALL
            .into_iter()
            .all(|project| seen[project as usize])
    );

    let roots: Vec<_> = COLONY
        .iter()
        .filter_map(|&(project, column, _)| (column == 0).then_some(project))
        .collect();
    assert_eq!(roots, [DeepBrood, WingedBrood, ChitinBrood]);
    for ((root, path), count) in roots.into_iter().zip(BroodPath::ALL).zip([4, 3, 4]) {
        let mut project = root;
        for column in 0..count {
            let [kind] = project.spec().broods else {
                panic!("{project:?} must unlock exactly one unit");
            };
            assert_eq!(kind.brood_path(), path);
            if column + 1 < count {
                project = COLONY
                    .iter()
                    .map(|&(child, _, _)| child)
                    .find(|&child| {
                        child.spec().prerequisite == Some(project)
                            && !child.spec().broods.is_empty()
                    })
                    .expect("the next brood unlock follows its lineage");
            }
        }
    }
    for kind in Kind::HIVE {
        let unlocks = COLONY
            .iter()
            .filter(|&&(project, _, _)| project.spec().broods.contains(&kind))
            .count();
        assert_eq!(unlocks, usize::from(kind.brood().tier > 1), "{kind:?}");
    }
}

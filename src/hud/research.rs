use bevy_egui::egui::{
    self, Align, Align2, Color32, CursorIcon, FontId, Layout, Pos2, Rect, RichText, Sense, Stroke,
    vec2,
};

use crate::{
    battle::{Battle, Research},
    interface::{ACCENT, BORDER, MUTED},
};

const COMPLETE: Color32 = Color32::from_rgb(179, 205, 146);
const SHORTFALL: Color32 = Color32::from_rgb(222, 151, 124);
const BRANCHES: [(&str, Color32, Research); 4] = [
    (
        "WEAPONS & SIGHT",
        Color32::from_rgb(150, 203, 192),
        Research::SurveyOptics,
    ),
    ("FUEL PRODUCTION", ACCENT, Research::ClosedLoopStills),
    (
        "SCRAP PRODUCTION",
        Color32::from_rgb(192, 190, 145),
        Research::ReclamationBench,
    ),
    (
        "RECRUITMENT",
        Color32::from_rgb(197, 172, 217),
        Research::RadioNetwork,
    ),
];

pub(super) fn draw(
    view: &mut egui::Ui,
    battle: &mut Battle,
    textures: &[Option<egui::TextureId>; Research::ALL.len()],
    height: f32,
) {
    view.spacing_mut().item_spacing.y = 4.;
    let completed = Research::ALL
        .into_iter()
        .filter(|&research| battle.researched(research))
        .count();
    view.horizontal(|view| {
        view.label(
            RichText::new(format!(
                "{} research points   ·   {} scrap",
                battle.research_points, battle.scrap
            ))
            .size(15.)
            .color(ACCENT),
        );
        view.label(
            RichText::new("Assign researchers for more points at dawn")
                .size(12.)
                .color(MUTED),
        );
        view.with_layout(Layout::right_to_left(Align::Center), |view| {
            view.label(
                RichText::new(format!("{completed}/{} researched", Research::ALL.len()))
                    .monospace()
                    .size(12.)
                    .color(MUTED),
            );
        });
    });
    view.add_space(6.);

    let art_height = ((height - 288.) / 2.).clamp(34., 122.);
    let [_, _, salvage, recruitment] = view.columns(BRANCHES.len(), |columns| {
        let mut foundations = [Rect::NOTHING; BRANCHES.len()];
        for ((column, foundation_rect), (title, tint, advanced)) in
            columns.iter_mut().zip(&mut foundations).zip(BRANCHES)
        {
            let foundation = advanced
                .prerequisite()
                .expect("Branches start with a prerequisite");
            let (rect, _) =
                column.allocate_exact_size(vec2(column.available_width(), 22.), Sense::hover());
            column
                .painter()
                .rect_filled(rect, 4, tint.gamma_multiply(0.13));
            column.painter().text(
                rect.left_center() + vec2(9., 0.),
                Align2::LEFT_CENTER,
                title,
                FontId::monospace(12.),
                tint,
            );
            *foundation_rect = card(
                column,
                battle,
                foundation,
                textures[foundation as usize],
                art_height,
                tint,
            );
            connector(column, battle.researched(foundation), tint);
            card(
                column,
                battle,
                advanced,
                textures[advanced as usize],
                art_height,
                tint,
            );
        }
        foundations
    });
    let from = salvage.right_center();
    let to = Pos2::new(recruitment.left(), from.y);
    let color = if battle.researched(Research::SalvageSorting) {
        BRANCHES[3].1
    } else {
        BORDER
    };
    arrow(view.painter(), from, to, color);
}

fn connector(view: &mut egui::Ui, unlocked: bool, tint: Color32) {
    let (rect, _) = view.allocate_exact_size(vec2(view.available_width(), 14.), Sense::hover());
    let color = if unlocked { tint } else { BORDER };
    let end = rect.center_bottom();
    let start = rect.center_top() - vec2(0., 4.);
    arrow(view.painter(), start, end, color);
}

fn arrow(painter: &egui::Painter, from: Pos2, to: Pos2, color: Color32) {
    let stroke = Stroke::new(1.5, color);
    let direction = (to - from).normalized();
    let base = to - direction * 4.;
    let wing = vec2(-direction.y, direction.x) * 4.;
    painter.line_segment([from, to], stroke);
    painter.line(vec![base - wing, to, base + wing], stroke);
}

fn card(
    view: &mut egui::Ui,
    battle: &mut Battle,
    research: Research,
    texture: Option<egui::TextureId>,
    art_height: f32,
    tint: Color32,
) -> Rect {
    let spec = research.spec();
    let completed = battle.researched(research);
    let missing = research
        .prerequisite()
        .filter(|&previous| !battle.researched(previous));
    let can_buy = battle.can_research(research);
    let inset = if art_height < 56. { 6 } else { 8 };
    let edge = if completed {
        COMPLETE
    } else if can_buy {
        tint
    } else {
        BORDER
    };
    let width = view.available_width();
    egui::Frame::new()
        .fill(Color32::from_rgb(28, 35, 31))
        .stroke(Stroke::new(1., edge))
        .corner_radius(6)
        .inner_margin(egui::Margin::same(inset))
        .show(view, |view| {
            view.set_width(width - 2. * (f32::from(inset) + 1.));
            illustration(view, texture, art_height, missing.is_some());
            let title_size = if width < 180. { 15. } else { 17. };
            view.label(RichText::new(spec.name).size(title_size).strong());
            view.allocate_ui_with_layout(
                vec2(view.available_width(), 31.),
                Layout::top_down(Align::Min),
                |view| {
                    view.set_min_height(31.);
                    view.label(RichText::new(spec.effect).size(13.).color(MUTED));
                },
            );
            view.horizontal(|view| {
                view.set_min_height(24.);
                view.spacing_mut().item_spacing.x = 5.;
                if completed {
                    view.label(RichText::new("Researched").size(13.).color(COMPLETE));
                    return;
                }
                let costs = [
                    (
                        format!("{} RP", spec.points),
                        battle.research_points >= spec.points,
                    ),
                    (format!("{} scrap", spec.scrap), battle.scrap >= spec.scrap),
                ];
                for (cost, affordable) in costs {
                    view.label(RichText::new(cost).size(12.).color(
                        if affordable || missing.is_some() {
                            MUTED
                        } else {
                            SHORTFALL
                        },
                    ));
                }
                view.with_layout(Layout::right_to_left(Align::Center), |view| {
                    let label = if missing.is_some() {
                        "Locked"
                    } else {
                        "Research"
                    };
                    let button =
                        egui::Button::new(RichText::new(label).size(13.)).min_size(vec2(61., 24.));
                    let response = view.add_enabled(can_buy, button);
                    if let Some(previous) = missing {
                        response
                            .on_disabled_hover_text(format!("Requires {}", previous.spec().name));
                    } else if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        battle.complete_research(research);
                    }
                });
            });
        })
        .response
        .rect
}

fn illustration(view: &mut egui::Ui, texture: Option<egui::TextureId>, height: f32, locked: bool) {
    let (rect, _) = view.allocate_exact_size(vec2(view.available_width(), height), Sense::hover());
    view.painter()
        .rect_filled(rect, 4, Color32::from_rgb(17, 25, 22));
    if let Some(texture) = texture {
        let aspect_ratio = rect.aspect_ratio() / 2.4;
        let half_width = 0.5 * aspect_ratio.min(1.);
        let half_height = 0.5 / aspect_ratio.max(1.);
        let uv =
            Rect::from_center_size(Pos2::new(0.5, 0.5), vec2(2. * half_width, 2. * half_height));
        let modulation = if locked {
            Color32::from_gray(176)
        } else {
            Color32::WHITE
        };
        view.painter().image(texture, rect, uv, modulation);
    }
}

#[test]
fn all_projects_are_visible_at_the_default_and_minimum_window_sizes() {
    use crate::{
        fort::{FortTarget, Site},
        interface::Interface,
    };

    let ctx = egui::Context::default();
    let mut battle = Battle::new("Test".into(), true);
    let target = FortTarget::Site(Site::Workshop);
    let mut ui = Interface::default();
    for dims in [vec2(1360., 850.), vec2(760., 570.)] {
        let screen = Rect::from_min_size(Pos2::ZERO, dims);
        let mut frame = || {
            ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                },
                |_| {
                    super::inspector(&ctx, screen, &mut battle, &mut ui, target);
                },
            )
        };
        frame().textures_delta.clear();
        let mut output = frame();
        output.textures_delta.clear();
        let visible = output
            .shapes
            .iter()
            .filter_map(|clipped| {
                let egui::Shape::Text(text) = &clipped.shape else {
                    return None;
                };
                clipped
                    .clip_rect
                    .contains_rect(text.visual_bounding_rect())
                    .then(|| text.galley.text())
            })
            .collect::<Vec<_>>();
        for project in Research::ALL {
            assert!(
                visible.contains(&project.spec().name),
                "{dims:?} {visible:?}"
            );
        }
        assert_eq!(
            visible.iter().filter(|&&label| label == "Locked").count(),
            Research::ALL
                .into_iter()
                .filter(|research| research.prerequisite().is_some())
                .count(),
            "{dims:?} {visible:?}"
        );
    }
}

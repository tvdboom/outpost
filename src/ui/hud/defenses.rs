use bevy_egui::egui::{self, Align2, Color32, FontId, Pos2, Stroke, vec2};

use super::{
    DETAIL_OPTION_HEIGHT, FIRING_CONTROL_GAP, fence, firing_controls, row_surface, searchlight,
    speaker, trap_trigger,
};
use crate::{
    combat::{Battle, Gun, Mount, TrapKind, TrapTrigger, orders::FortOrder},
    ui::{
        interface::{ACCENT, INK, MUTED},
        mobile,
    },
};

const ROW_GAP: f32 = 3.;
const GROUP_GAP: f32 = 13.;
pub(super) const HEADING_HEIGHT: f32 = 27.;
const HEADER_HEIGHT: f32 = 24.;
const TITLE_HEIGHT: f32 = 16.;
const SLIDER_HEIGHT: f32 = 20.;
const BODY_MARGIN: i8 = 5;
const BODY_PADDING: f32 = 2. * BODY_MARGIN as f32 + ROW_GAP;
const WEAPON_SPACING: f32 = BODY_PADDING + 2. * TITLE_HEIGHT + 3. * ROW_GAP + FIRING_CONTROL_GAP;

pub(super) struct Installed {
    weapons: Vec<(Gun, Mount)>,
    traps: Vec<(TrapKind, TrapTrigger)>,
    fence: bool,
    searchlights: bool,
    speakers: bool,
}

impl Installed {
    pub(super) fn new(battle: &Battle, fence: bool) -> Self {
        let weapons = Gun::ALL
            .into_iter()
            .filter_map(|gun| {
                battle
                    .mounts
                    .iter()
                    .find(|mount| mount.gun == Some(gun))
                    .map(|&mount| (gun, mount))
            })
            .collect();
        let traps = TrapKind::WITH_TRIGGER_OPTIONS
            .into_iter()
            .filter(|&kind| battle.traps.iter().any(|trap| trap.kind == kind))
            .filter_map(|kind| battle.trap_trigger(kind).map(|trigger| (kind, trigger)))
            .collect();
        Self {
            weapons,
            traps,
            fence,
            searchlights: battle.searchlights().next().is_some(),
            speakers: battle.speakers().next().is_some(),
        }
    }

    fn utility_count(&self) -> usize {
        usize::from(self.fence) + usize::from(self.searchlights) + usize::from(self.speakers)
    }

    pub(super) fn is_empty(&self) -> bool {
        self.weapons.is_empty() && self.traps.is_empty() && self.utility_count() == 0
    }

    pub(super) fn first_heading(&self) -> Option<&'static str> {
        [
            (!self.weapons.is_empty(), "Weapons"),
            (!self.traps.is_empty(), "Traps"),
            (self.utility_count() > 0, "Utility"),
        ]
        .into_iter()
        .find_map(|(present, heading)| present.then_some(heading))
    }

    fn collapsed_height(&self, touch: bool) -> f32 {
        let counts = [self.weapons.len(), self.traps.len(), self.utility_count()];
        let groups = counts.into_iter().filter(|&count| count > 0).count() as f32;
        let rows = counts.into_iter().sum::<usize>() as f32;
        groups * (HEADING_HEIGHT + ROW_GAP)
            + rows * (header_height(touch) + ROW_GAP)
            + (groups - 1.).max(0.) * GROUP_GAP
    }

    pub(super) fn expanded_height(&self, touch: bool) -> f32 {
        let slider = if touch {
            mobile::TAP_HEIGHT
        } else {
            SLIDER_HEIGHT
        };
        let options = if touch {
            mobile::TAP_HEIGHT
        } else {
            DETAIL_OPTION_HEIGHT
        };
        let single_control = BODY_PADDING + TITLE_HEIGHT + ROW_GAP;
        self.collapsed_height(touch)
            + self.weapons.len() as f32 * (WEAPON_SPACING + slider + options)
            + self.traps.len() as f32 * (single_control + options)
            + self.utility_count() as f32 * (single_control + slider)
    }

    pub(super) fn draw(
        &self,
        view: &mut egui::Ui,
        battle: &mut Battle,
        expanded: bool,
        touch: bool,
        fixed_heading: Option<&str>,
    ) {
        view.spacing_mut().item_spacing.y = ROW_GAP;
        view.style_mut().interaction.selectable_labels = false;
        if !self.weapons.is_empty() {
            heading(view, "Weapons", fixed_heading);
            for &(gun, mount) in &self.weapons {
                let spec = battle.gun_spec(gun);
                disclosure(view, spec.name, expanded, touch, |view| {
                    for setting in firing_controls(view, mount, gun, &spec, true)
                        .into_iter()
                        .flatten()
                    {
                        battle.issue_fort(FortOrder::Firing(gun, setting));
                    }
                });
            }
        }
        if !self.traps.is_empty() {
            if !self.weapons.is_empty() {
                view.add_space(GROUP_GAP);
            }
            heading(view, "Traps", fixed_heading);
            for &(kind, trigger) in &self.traps {
                disclosure(
                    view,
                    trap_trigger::group_name(kind),
                    expanded,
                    touch,
                    |view| {
                        if let Some(trigger) = trap_trigger::trigger_controls(view, trigger, touch)
                        {
                            battle.issue_fort(FortOrder::TrapTrigger(kind, trigger));
                        }
                    },
                );
            }
        }
        if self.utility_count() > 0 {
            if !self.weapons.is_empty() || !self.traps.is_empty() {
                view.add_space(GROUP_GAP);
            }
            heading(view, "Utility", fixed_heading);
            if self.fence {
                disclosure(view, "Electric fence", expanded, touch, |view| {
                    fence::draw(view, battle);
                });
            }
            if self.searchlights {
                disclosure(view, "Searchlights", expanded, touch, |view| {
                    searchlight::power_controls(view, battle, None);
                });
            }
            if self.speakers {
                disclosure(view, "Sonic speakers", expanded, touch, |view| {
                    speaker::power_controls(view, battle, None);
                });
            }
        }
    }
}

fn heading(view: &mut egui::Ui, title: &str, fixed_heading: Option<&str>) {
    if fixed_heading == Some(title) {
        return;
    }
    let (rect, _) = view.allocate_exact_size(
        vec2(view.available_width(), HEADING_HEIGHT),
        egui::Sense::hover(),
    );
    paint_heading(view, rect, title);
}

pub(super) fn paint_heading(view: &egui::Ui, rect: egui::Rect, title: &str) {
    view.painter().text(
        rect.left_center() + vec2(3., 0.),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(18.),
        ACCENT,
    );
}

fn header_height(touch: bool) -> f32 {
    if touch {
        mobile::TAP_HEIGHT
    } else {
        HEADER_HEIGHT
    }
}

#[derive(Clone, Copy, Default)]
struct Disclosure {
    // A click overrides the viewport-based default. Hover never changes that preference.
    open: Option<bool>,
    preview_height: f32,
    holding_controls: bool,
    dismissed: bool,
}

fn disclosure(
    view: &mut egui::Ui,
    title: &str,
    expanded: bool,
    touch: bool,
    contents: impl FnOnce(&mut egui::Ui),
) {
    view.push_id(title, |view| {
        let id = view.id();
        let mut state = view.data_mut(|data| data.get_temp::<Disclosure>(id).unwrap_or_default());
        let (header, response) = view.allocate_exact_size(
            vec2(view.available_width(), header_height(touch)),
            egui::Sense::click(),
        );
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
        let over_header = response.contains_pointer() && view.rect_contains_pointer(header);
        state.dismissed &= over_header;
        if response.clicked() {
            let open = !state.open.unwrap_or(expanded);
            state.open = Some(open);
            state.dismissed = !open;
        }

        let mut body = header;
        body.min.y = header.bottom();
        body.max.y += state.preview_height;
        let over_body = state.preview_height > 0. && view.rect_contains_pointer(body);
        let pointer_down = view.input(|input| input.pointer.primary_down());
        let preview = !touch
            && !state.dismissed
            && ((over_header && response.hovered()) || over_body || state.holding_controls);
        state.holding_controls = pointer_down && (over_body || state.holding_controls);
        let open = state.open.unwrap_or(expanded) || preview;

        draw_header(
            view,
            header,
            title,
            open,
            response.hovered() || response.has_focus(),
        );
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::CollapsingHeader, true, open, title)
        });
        state.preview_height = if open {
            let frame = egui::Frame::new()
                .inner_margin(egui::Margin::same(BODY_MARGIN))
                .corner_radius(5)
                .fill(Color32::from_rgb(27, 34, 29))
                .show(view, |view| {
                    view.spacing_mut().interact_size.y = if touch {
                        mobile::TAP_HEIGHT
                    } else {
                        SLIDER_HEIGHT
                    };
                    contents(view);
                });
            frame.response.rect.bottom() - header.bottom()
        } else {
            0.
        };
        view.data_mut(|data| data.insert_temp(id, state));
    });
}

fn draw_header(view: &egui::Ui, rect: egui::Rect, title: &str, open: bool, hovered: bool) {
    let painter = view.painter();
    row_surface(painter, rect, true, hovered);
    painter.text(
        rect.left_center() + vec2(8., 0.),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(14.),
        INK,
    );
    let arrow = rect.right_center() - vec2(12., 0.);
    let points = if open {
        [vec2(-3.5, -2.), vec2(0., 1.5), vec2(3.5, -2.)]
    } else {
        [vec2(-1.5, -3.5), vec2(2., 0.), vec2(-1.5, 3.5)]
    };
    let points: Vec<Pos2> = points.into_iter().map(|point| arrow + point).collect();
    painter.add(egui::Shape::line(
        points,
        Stroke::new(1.3, if open || hovered { ACCENT } else { MUTED }),
    ));
}

#[test]
fn crowded_battle_panel_previews_on_hover_and_keeps_clicked_rows_open() {
    use bevy::prelude::Vec2;
    use egui::{Event, Modifiers, PointerButton, RawInput, Rect, epaint::ClippedShape};

    use crate::{
        combat::{FORT, Resupply, WALL_MOUNT_COUNT, WallEquipment},
        ui::interface::Interface,
    };

    let mut battle = Battle::new(true);
    battle.apply_cheat(true);
    for (slot, gun) in [
        Gun::Cannon,
        Gun::HeavyMachineGun,
        Gun::Flamethrower,
        Gun::Turret,
    ]
    .into_iter()
    .enumerate()
    {
        assert!(battle.install(slot, gun));
    }
    for (slot, gun) in [Gun::Artillery, Gun::Mortar, Gun::Missile]
        .into_iter()
        .enumerate()
    {
        assert!(battle.install(WALL_MOUNT_COUNT + slot, gun));
    }
    assert!(battle.place_trap(TrapKind::Mine, Vec2::Y * (FORT + 66.)));
    assert!(battle.place_trap(TrapKind::Fire, -Vec2::Y * (FORT + 66.)));
    assert!(battle.place_trap(TrapKind::Shock, Vec2::X * (FORT + 66.)));
    assert!(battle.place_wall_equipment(
        WallEquipment::Searchlight,
        WallEquipment::tiles().next().unwrap()
    ));
    battle.build_fence();
    battle.electrify();
    battle.start_night();

    let visible_text = |shapes: &[ClippedShape], label: &str| {
        shapes.iter().find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text)
                if text.galley.text() == label
                    && clipped.clip_rect.contains_rect(text.visual_bounding_rect()) =>
            {
                Some(text.visual_bounding_rect().center())
            }
            _ => None,
        })
    };

    for (touch, size) in [(false, [1360., 850.]), (true, [390., 700.])] {
        let ctx = egui::Context::default();
        let mut ui = Interface::default();
        ui.touch_input = touch;
        ui.battle_controls_open = touch;
        let viewport = Rect::from_min_size(Pos2::ZERO, size.into());
        let mut frame = |events| {
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(viewport),
                    events,
                    ..Default::default()
                },
                |_| super::battle_controls(&ctx, &mut battle, &mut ui, None),
            );
            output.textures_delta.clear();
            output.shapes
        };
        frame(vec![]);
        let collapsed = frame(vec![]);
        let header = visible_text(&collapsed, "Machine gun").unwrap();
        assert!(visible_text(&collapsed, "Weapons").unwrap().y < header.y);
        assert!(visible_text(&collapsed, "Firing speed").is_none());
        if !touch {
            for gun in Gun::ALL {
                assert!(visible_text(&collapsed, gun.spec().name).is_some());
            }
            let missile = visible_text(&collapsed, "Missile launcher").unwrap();
            let traps = visible_text(&collapsed, "Traps").unwrap();
            let shock = visible_text(&collapsed, "Shock traps").unwrap();
            let utility = visible_text(&collapsed, "Utility").unwrap();
            let lights = visible_text(&collapsed, "Searchlights").unwrap();
            assert!(
                missile.y < traps.y
                    && traps.y < shock.y
                    && shock.y < utility.y
                    && utility.y < lights.y
            );
        }

        let panel = || ctx.memory(|memory| memory.area_rect(egui::Id::new("battle-controls")));
        let collapsed_panel = panel();
        frame(vec![Event::PointerMoved(header)]);
        let hovered = frame(vec![]);
        assert_eq!(visible_text(&hovered, "Firing speed").is_some(), !touch);
        if !touch {
            let before = collapsed_panel.unwrap();
            let after = panel().unwrap();
            assert!((before.top() - viewport.height() * 0.2).abs() <= 1.);
            assert_eq!(after.top(), before.top());
            assert!(after.bottom() > before.bottom());
            let priority = visible_text(&hovered, "Target priority").unwrap();
            let resupply_label = format!("+{}", Resupply::AMOUNT);
            let resupply_rows = hovered
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    egui::Shape::Text(text) if text.galley.text() == resupply_label => {
                        Some(text.visual_bounding_rect().center().y)
                    }
                    _ => None,
                })
                .collect::<Vec<_>>();
            assert_eq!(resupply_rows.len(), 2);
            assert!(
                resupply_rows[1] - resupply_rows[0] >= 34.,
                "{resupply_rows:?}"
            );
            let body = frame(vec![Event::PointerMoved(priority)]);
            assert!(visible_text(&body, "Firing speed").is_some());
            let left = frame(vec![Event::PointerMoved(viewport.center())]);
            assert!(visible_text(&left, "Firing speed").is_none());
            assert_eq!(visible_text(&left, "Machine gun"), Some(header));
            frame(vec![Event::PointerMoved(header)]);
        }

        let button = |pressed| {
            vec![Event::PointerButton {
                pos: header,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]
        };
        frame(button(true));
        frame(button(false));
        let pinned = frame(vec![Event::PointerMoved(viewport.center())]);
        assert!(visible_text(&pinned, "Firing speed").is_some());
        assert!(visible_text(&pinned, "Target priority").is_some());
        assert!(visible_text(&pinned, "Weakest").is_some());
        assert_eq!(visible_text(&pinned, "Machine gun"), Some(header));

        frame(vec![Event::PointerMoved(header)]);
        frame(button(true));
        frame(button(false));
        let closed = frame(vec![]);
        assert!(visible_text(&closed, "Firing speed").is_none());
    }
}

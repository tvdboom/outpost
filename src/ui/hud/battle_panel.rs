use bevy_egui::egui::{self, Align2, Id, Order, Rect, Stroke, Vec2, vec2};

use super::{
    HIVE_WAVES_HEADING, PANEL_INSET, battle_tooltip,
    defenses::{Installed, section_heading},
    hud_transform, resupply, row_surface, scaled_panel, status,
};
use crate::{
    combat::Battle,
    ui::{
        controls::HUD_BOTTOM,
        interface::{ACCENT, Interface, MUTED, scrollbar_cursor, window_frame},
    },
};

const PANEL_MARGIN: i8 = 9;
const RESUPPLY_SPACE: f32 = 110.;
const SLIDE_SECONDS: f32 = 0.22;
const PREVIEW_GRACE: f64 = 0.30;
const TOGGLE_SIZE: Vec2 = vec2(25., 24.);

pub(super) fn draw(
    ctx: &egui::Context,
    battle: &mut Battle,
    ui: &mut Interface,
    defenses: Option<&Installed>,
    toast_bottom: Option<f32>,
    toggle_pressed: bool,
) {
    let vp = ctx.content_rect();
    let mut transform = hud_transform(vp);
    if defenses.is_none() {
        transform.scaling = transform.scaling.max(1.);
    }
    let panel_id = Id::new("battle-controls");
    let visibility_id = panel_id.with("visibility");
    let mut visibility = ctx.data(|data| {
        data.get_temp::<Visibility>(visibility_id)
            .unwrap_or_default()
    });
    let time = ctx.input(|input| input.time);
    let show = visibility.pinned || visibility.preview_until > time;
    let openness = ctx.animate_bool_with_time_and_easing(
        visibility_id.with("slide"),
        show,
        SLIDE_SECONDS,
        egui::emath::easing::cubic_out,
    );
    let clearance = (HUD_BOTTOM + 8.).max(status::desktop_bottom(vp) + 6.);
    let mut bounds = vp.shrink2(vec2(PANEL_INSET, clearance));
    bounds.min.y = bounds.top().max(vp.top() + vp.height() * 0.2);
    // Keep room for the resupply buttons and at least one row of defenses below a toast.
    if let Some(bottom) = toast_bottom {
        bounds.min.y = bounds
            .top()
            .max((bottom + 8.).min(bounds.bottom() - (RESUPPLY_SPACE + 56.) * transform.scaling));
    }
    let footer = if defenses.is_some() {
        RESUPPLY_SPACE
    } else {
        2. * f32::from(PANEL_MARGIN) + 2.
    };
    let scroll_height = (bounds.height() / transform.scaling - footer).max(0.);
    let expanded = defenses.is_some_and(|d| d.expanded_height(false) <= scroll_height);
    let fixed_heading = defenses.and_then(Installed::first_heading);
    let has_body = defenses.is_none() || fixed_heading.is_some();
    let anchor = transform.inverse() * bounds.right_top();
    let area = egui::Area::new(panel_id).order(Order::Foreground);
    let layer = area.layer();
    let resting_panel = (openness > 0.).then(|| {
        let width = if has_body { 220. } else { 126. };
        let mut slide = transform;
        let outer_width = width + 2. * f32::from(PANEL_MARGIN) + 2.;
        slide.translation.x += (1. - openness) * outer_width * transform.scaling;
        let area = area
            .pivot(Align2::RIGHT_TOP)
            .fixed_pos(anchor)
            .interactable(show && openness >= 1.);
        let area = scaled_panel(ctx, area, transform, bounds);
        ctx.set_transform_layer(layer, slide);
        let panel = area.show(ctx, |view| {
            view.set_clip_rect(slide.inverse() * bounds);
            window_frame()
                .inner_margin(PANEL_MARGIN)
                .show(view, |view| {
                    view.set_width(width);
                    if has_body {
                        view.set_max_height(scroll_height + footer);
                    }
                    let top = view.next_widget_position();
                    let title = if defenses.is_some() {
                        fixed_heading.unwrap_or("Resupply")
                    } else {
                        HIVE_WAVES_HEADING
                    };
                    let heading = section_heading(view, title);
                    if has_body {
                        let heading_space = view.next_widget_position().y - top.y;
                        let scroll = egui::ScrollArea::vertical()
                            .max_height((scroll_height - heading_space).max(0.))
                            .show(view, |view| {
                                if let Some(defenses) = defenses {
                                    defenses.draw(view, battle, expanded, false, fixed_heading);
                                } else {
                                    crate::ui::hive::night_commands(view, battle);
                                }
                            });
                        scrollbar_cursor(view, scroll);
                        if defenses.is_some() {
                            view.separator();
                            view.add_space(4.);
                        }
                    }
                    if defenses.is_some() {
                        resupply(view, battle, ui);
                    }
                    heading.right_center() - vec2(TOGGLE_SIZE.x * 0.5, 0.)
                })
                .inner
        });
        visibility.toggle_offset = panel.inner - anchor;
        let mut resting = transform * panel.response.rect;
        resting.max.x = vp.right();
        resting
    });

    // Keep the toggle at the header's resting position while the panel slides underneath it.
    let toggle_area = egui::Area::new(panel_id.with("toggle"))
        .order(Order::Foreground)
        .pivot(Align2::CENTER_CENTER)
        .fixed_pos(anchor + visibility.toggle_offset)
        .default_size(TOGGLE_SIZE);
    ctx.set_sublayer(layer, toggle_area.layer());
    let toggle = scaled_panel(ctx, toggle_area, transform, vp)
        .show(ctx, |view| panel_toggle(view, visibility.pinned, show))
        .inner;
    visibility.update(
        ctx,
        &toggle,
        resting_panel.filter(|_| show),
        time,
        toggle_pressed,
    );
    ctx.data_mut(|data| data.insert_temp(visibility_id, visibility));
}

#[derive(Clone, Copy)]
struct Visibility {
    pinned: bool,
    preview_until: f64,
    toggle_offset: Vec2,
    dismissed: bool,
}

impl Default for Visibility {
    fn default() -> Self {
        Self {
            pinned: true,
            preview_until: 0.,
            toggle_offset: Vec2::ZERO,
            dismissed: false,
        }
    }
}

impl Visibility {
    fn update(
        &mut self,
        ctx: &egui::Context,
        toggle: &egui::Response,
        preview_panel: Option<Rect>,
        time: f64,
        toggle_pressed: bool,
    ) {
        if toggle.clicked() || toggle_pressed {
            self.pinned = !self.pinned;
            self.dismissed = !self.pinned;
            self.preview_until = 0.;
            ctx.request_repaint();
            return;
        }
        if self.pinned {
            return;
        }

        // A click to hide dismisses the hover preview until the pointer leaves the toggle.
        self.dismissed &= toggle.contains_pointer();
        let over_preview = preview_panel.is_some_and(|rect| {
            ctx.input(|input| {
                let pointer = &input.pointer;
                let drag_origin = pointer
                    .primary_down()
                    .then(|| pointer.press_origin())
                    .flatten();
                [pointer.hover_pos(), drag_origin]
                    .into_iter()
                    .flatten()
                    .any(|pos| rect.contains(pos))
            })
        });
        if over_preview || (toggle.hovered() && !self.dismissed) {
            if self.preview_until <= time {
                ctx.request_repaint();
            }
            self.preview_until = time + PREVIEW_GRACE;
        }
        if self.preview_until > time {
            ctx.request_repaint_after_secs((self.preview_until - time) as f32);
        }
    }
}

fn panel_toggle(view: &mut egui::Ui, pinned: bool, show: bool) -> egui::Response {
    let (button, response) = view.allocate_exact_size(TOGGLE_SIZE, egui::Sense::click());
    let lit = response.hovered() || response.has_focus();
    if lit {
        row_surface(view.painter(), button, true, true);
    }
    let (label, direction) = if pinned {
        ("Hide battle controls", 1.)
    } else if show {
        ("Keep battle controls open", -1.)
    } else {
        ("Show battle controls", -1.)
    };
    let center = button.center();
    let stroke = Stroke::new(1.5, if lit { ACCENT } else { MUTED });
    view.painter().vline(
        center.x + 5. * direction,
        center.y - 6. ..=center.y + 6.,
        stroke,
    );
    view.painter().add(egui::Shape::line(
        vec![
            center + vec2(-4. * direction, -4.),
            center,
            center + vec2(-4. * direction, 4.),
        ],
        stroke,
    ));
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    battle_tooltip(
        response.on_hover_cursor(egui::CursorIcon::PointingHand),
        format!("{label} ({})", super::BATTLE_CONTROLS_KEY.name()),
    )
}

#[test]
fn the_battle_panel_toggle_stays_in_place_and_reopens_the_panel() {
    use egui::{Event, Modifiers, PointerButton, RawInput, epaint::ClippedShape};

    let vp = Rect::from_min_size(egui::Pos2::ZERO, vec2(1360., 850.));
    let ctx = egui::Context::default();
    let mut battle = Battle::new(false);
    let mut ui = Interface::default();
    battle.start_night();
    let mut time = 0.;
    let mut frame = |events| {
        time += 0.05;
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(vp),
                time: Some(time),
                events,
                ..Default::default()
            },
            |_| super::battle_controls(&ctx, &mut battle, &mut ui, None),
        );
        output.textures_delta.clear();
        output.shapes
    };
    let weapons_heading = |shapes: &[ClippedShape]| {
        shapes.iter().find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text)
                if text.galley.text() == "Weapons"
                    && clipped.clip_rect.contains_rect(text.visual_bounding_rect()) =>
            {
                Some(text.visual_bounding_rect().center())
            }
            _ => None,
        })
    };
    let panel_id = Id::new("battle-controls");
    let layer = egui::LayerId::new(Order::Foreground, panel_id);
    let toggle_id = panel_id.with("toggle");
    let toggle_layer = egui::LayerId::new(Order::Foreground, toggle_id);
    let toggle_rect = || ctx.memory(|memory| memory.area_rect(toggle_id).unwrap());
    let translation = || {
        ctx.layer_transform_to_global(layer)
            .unwrap_or_default()
            .translation
            .x
    };
    for _ in 0..3 {
        frame(vec![]);
    }
    let open = frame(vec![]);
    let original = weapons_heading(&open).unwrap();
    let panel_rect = open
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape)
                if shape.rect.width() > 230. && shape.rect.contains(original) =>
            {
                Some(shape.rect)
            }
            _ => None,
        })
        .unwrap();
    let hide = toggle_rect();
    assert!(
        panel_rect.contains_rect(hide),
        "Panel {panel_rect:?}, button {hide:?}"
    );
    assert!(hide.center().x > panel_rect.center().x);
    assert!(hide.right() >= panel_rect.right() - 11.);
    assert!((hide.center().y - original.y).abs() <= 2.);
    let button = |pos, pressed| {
        vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }]
    };

    let toggle = hide.center();
    frame(vec![Event::PointerMoved(toggle)]);
    frame(button(toggle, true));
    frame(button(toggle, false));
    frame(vec![]);
    let distance = translation();
    assert!(
        distance > 0. && distance < 240.,
        "Slide moved {distance} pixels"
    );
    assert_eq!(toggle_rect(), hide);
    for _ in 0..8 {
        frame(vec![]);
    }
    let hidden = frame(vec![]);
    assert!(weapons_heading(&hidden).is_none());
    assert_ne!(ctx.layer_id_at(original), Some(layer));
    assert_eq!(toggle_rect(), hide);
    assert_eq!(ctx.layer_id_at(toggle), Some(toggle_layer));
    assert!(hidden.iter().any(|clipped| {
        let points = [toggle + vec2(-5., -6.), toggle + vec2(-5., 6.)];
        matches!(&clipped.shape, egui::Shape::LineSegment { points: line, .. } if *line == points)
    }));
    assert!(hidden.iter().any(|clipped| {
        let points = [toggle + vec2(4., -4.), toggle, toggle + vec2(4., 4.)];
        matches!(&clipped.shape, egui::Shape::Path(path) if path.points == points)
    }));

    frame(vec![Event::PointerMoved(vp.center())]);
    frame(vec![Event::PointerMoved(toggle)]);
    for _ in 0..7 {
        frame(vec![]);
    }
    assert_eq!(weapons_heading(&frame(vec![])), Some(original));
    frame(vec![Event::PointerMoved(original)]);
    for _ in 0..8 {
        frame(vec![]);
    }
    assert_eq!(weapons_heading(&frame(vec![])), Some(original));
    assert_eq!(ctx.layer_id_at(toggle), Some(toggle_layer));

    frame(vec![Event::PointerMoved(vp.center())]);
    for _ in 0..14 {
        frame(vec![]);
    }
    assert!(weapons_heading(&frame(vec![])).is_none());

    frame(vec![Event::PointerMoved(toggle)]);
    frame(button(toggle, true));
    frame(button(toggle, false));
    frame(vec![Event::PointerMoved(vp.center())]);
    for _ in 0..14 {
        frame(vec![]);
    }
    assert_eq!(weapons_heading(&frame(vec![])), Some(original));
    assert_eq!(toggle_rect(), hide);

    let key = |pressed, modifiers| {
        vec![Event::Key {
            key: egui::Key::B,
            physical_key: Some(egui::Key::B),
            pressed,
            repeat: false,
            modifiers,
        }]
    };
    frame(key(true, Modifiers::CTRL));
    frame(key(false, Modifiers::CTRL));
    assert_eq!(weapons_heading(&frame(vec![])), Some(original));

    frame(key(true, Modifiers::NONE));
    for _ in 0..8 {
        frame(key(true, Modifiers::NONE));
    }
    assert!(weapons_heading(&frame(key(false, Modifiers::NONE))).is_none());

    frame(key(true, Modifiers::NONE));
    frame(key(false, Modifiers::NONE));
    for _ in 0..8 {
        frame(vec![]);
    }
    assert_eq!(weapons_heading(&frame(vec![])), Some(original));
}

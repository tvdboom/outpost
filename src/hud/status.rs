use bevy_egui::egui::{
    self, Align2, Color32, FontId, Id, Painter, Pos2, Rect, Sense, Stroke, StrokeKind, vec2,
};

use super::{Glyph, PAD, glyph};
use crate::{
    battle::{Battle, Phase},
    controls::HUD_SPACE,
    interface::{ACCENT, BORDER, INK, Interface, MUTED, window_frame},
};

const CELL_WIDTH: f32 = 88.;
const MIN_CELL_WIDTH: f32 = 79.;
const CELL_COUNT: f32 = 5.;
const CLOCK_WIDTH: f32 = 184.;
const OUTPOST_WIDTH: f32 = 160.;
const ROW_HEIGHT: f32 = 52.;
const FRAME_INSET: i8 = 12;

pub(super) fn draw(ctx: &egui::Context, vp: Rect, battle: &Battle, ui: &mut Interface) {
    let room = vp.width() - 2. * PAD - HUD_SPACE - 2. * (f32::from(FRAME_INSET) + 1.);
    let night = battle.phase == Phase::Night;
    let inline_clock = night && room >= CELL_COUNT * MIN_CELL_WIDTH + CLOCK_WIDTH;
    let show_outpost =
        battle.phase == Phase::Day && room >= CELL_COUNT * CELL_WIDTH + OUTPOST_WIDTH;
    let extra_width = if inline_clock {
        CLOCK_WIDTH
    } else if show_outpost {
        OUTPOST_WIDTH
    } else {
        0.
    };
    let cell_width = ((room - extra_width) / CELL_COUNT).clamp(64., CELL_WIDTH);
    let status_width = CELL_COUNT * cell_width;

    egui::Area::new(Id::new("outpost-status"))
        .fade_in(false)
        .fixed_pos(vp.min + vec2(PAD, PAD))
        .show(ctx, |view| {
            window_frame()
                .inner_margin(egui::Margin::symmetric(FRAME_INSET, 0))
                .show(view, |view| {
                    let (row, painter) = view.allocate_painter(
                        vec2(status_width + extra_width, ROW_HEIGHT),
                        Sense::hover(),
                    );
                    let row = row.rect;
                    let day = battle.phase == Phase::Day;
                    let origin = row.left_center();
                    glyph(
                        &painter,
                        origin + vec2(10., 0.),
                        if day { Glyph::Sun } else { Glyph::Moon },
                        ACCENT,
                        1.,
                    );
                    readout(
                        &painter,
                        origin + vec2(27., 0.),
                        cell_width - 35.,
                        if day { "DAY" } else { "NIGHT" },
                        battle.night.to_string(),
                        INK,
                    );
                    divider(&painter, origin + vec2(cell_width - 5., 0.));

                    for (index, (icon, amount)) in [
                        (ResourceIcon::Ammo, battle.ammo),
                        (ResourceIcon::Fuel, battle.fuel),
                        (ResourceIcon::Scrap, battle.scrap),
                        (ResourceIcon::People, battle.population),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        let left = origin + vec2((index + 1) as f32 * cell_width, 0.);
                        resource(&painter, left, cell_width, icon, amount);
                    }
                    let end = origin + vec2(status_width, 0.);
                    if inline_clock || show_outpost {
                        divider(&painter, end);
                    }
                    if inline_clock {
                        clock(
                            view,
                            &painter,
                            end + vec2(14., 0.),
                            CLOCK_WIDTH - 14.,
                            battle,
                            ui,
                        );
                    } else if show_outpost {
                        let left = end + vec2(14., 0.);
                        caption(&painter, left, "OUTPOST");
                        let mut job = egui::text::LayoutJob::simple(
                            battle.name.clone(),
                            FontId::proportional(19.),
                            INK,
                            OUTPOST_WIDTH - 14.,
                        );
                        job.wrap.max_rows = 1;
                        let name = painter.layout_job(job);
                        painter.galley(left + vec2(0., 7. - name.size().y / 2.), name, INK);
                    }
                });
        });

    if night && !inline_clock {
        egui::Area::new(Id::new("night-timer"))
            .anchor(Align2::RIGHT_BOTTOM, [-PAD, -PAD])
            .fade_in(false)
            .show(ctx, |view| {
                window_frame()
                    .inner_margin(egui::Margin::symmetric(FRAME_INSET, 0))
                    .show(view, |view| {
                        let (row, painter) =
                            view.allocate_painter(vec2(CLOCK_WIDTH, ROW_HEIGHT), Sense::hover());
                        clock(
                            view,
                            &painter,
                            row.rect.left_center(),
                            CLOCK_WIDTH,
                            battle,
                            ui,
                        );
                    });
            });
    }
}

fn divider(painter: &Painter, center: Pos2) {
    painter.line_segment(
        [center - vec2(0., 15.), center + vec2(0., 15.)],
        Stroke::new(1., BORDER),
    );
}

fn caption(painter: &Painter, left: Pos2, label: &str) {
    painter.text(
        left - vec2(0., 10.),
        Align2::LEFT_CENTER,
        label,
        FontId::monospace(11.),
        MUTED,
    );
}

fn readout(painter: &Painter, left: Pos2, width: f32, label: &str, value: String, color: Color32) {
    caption(painter, left, label);
    let size = 19.;
    let mut value = painter.layout_no_wrap(value, FontId::monospace(size), color);
    if value.size().x > width {
        value = painter.layout_no_wrap(
            value.text().to_owned(),
            FontId::monospace(size * width / value.size().x),
            color,
        );
    }
    let top = left + vec2(0., 7. - value.size().y / 2.);
    painter.galley(top, value, color);
}

fn clock(
    view: &egui::Ui,
    painter: &Painter,
    left: Pos2,
    width: f32,
    battle: &Battle,
    ui: &mut Interface,
) {
    let enabled = !ui.gameplay_blocked() && ui.reveal <= 0.18;
    let pause = Rect::from_center_size(left + vec2(86., 7.), vec2(27., 23.));
    if enabled {
        let label = if ui.paused {
            "Unpause  [Space]"
        } else {
            "Pause  [Space]"
        };
        let response = view.interact(pause, Id::new("night-pause"), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
        if response.hovered() || response.has_focus() {
            painter.rect_filled(pause, 4, Color32::from_rgb(63, 54, 38));
        }
        let response = response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(label);
        // The game handles Space before the egui pass.
        if response.clicked() && !view.input(|input| input.key_pressed(egui::Key::Space)) {
            ui.paused = !ui.paused;
        }
    }
    painter.rect_stroke(pause, 4, Stroke::new(1., BORDER), StrokeKind::Inside);
    let color = if enabled { ACCENT } else { MUTED };
    let center = pause.center();
    if ui.paused {
        painter.add(egui::Shape::convex_polygon(
            vec![
                center + vec2(-3., -5.),
                center + vec2(5., 0.),
                center + vec2(-3., 5.),
            ],
            color,
            Stroke::NONE,
        ));
    } else {
        for offset in [-2.5, 2.5] {
            painter.line_segment(
                [center + vec2(offset, -5.), center + vec2(offset, 5.)],
                Stroke::new(2., color),
            );
        }
    }

    let remaining = (battle.duration - battle.time).max(0.);
    let seconds = remaining.ceil() as u32;
    let label = if ui.paused {
        "PAUSED"
    } else if seconds > 0 {
        "UNTIL DAWN"
    } else {
        "CLEAR THE FIELD"
    };
    let color = if seconds > 0 { ACCENT } else { MUTED };
    let hostile_offset = 114.;
    readout(
        painter,
        left,
        hostile_offset - 8.,
        label,
        format!("{:02}:{:02}", seconds / 60, seconds % 60),
        color,
    );
    let visible_hostiles = battle
        .enemies
        .iter()
        .filter(|enemy| enemy.inspectable() && battle.can_see(enemy.pos))
        .count();
    readout(
        painter,
        left + vec2(hostile_offset, 0.),
        width - hostile_offset,
        "IN SIGHT",
        visible_hostiles.to_string(),
        INK,
    );
    if remaining > 0. {
        let track = Rect::from_min_size(left + vec2(0., 21.), vec2(width, 2.));
        let fraction = (remaining / battle.duration).clamp(0., 1.);
        painter.rect_filled(track, 1, ACCENT.gamma_multiply(0.23));
        painter.rect_filled(
            Rect::from_min_size(track.min, vec2(track.width() * fraction, track.height())),
            1,
            ACCENT,
        );
    }
}

enum ResourceIcon {
    Ammo,
    Fuel,
    Scrap,
    People,
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Modifiers, PointerButton, RawInput};

    #[test]
    fn pause_button_toggles_the_night_clock_at_both_layout_widths() {
        let mut battle = Battle::new("Test".into(), false);
        battle.start_night();
        for width in [1360., 700.] {
            let ctx = egui::Context::default();
            let mut ui = Interface::default();
            let mut frame = |events| {
                let mut output = ctx.run_ui(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 850.))),
                        events,
                        ..Default::default()
                    },
                    |view| draw(view.ctx(), view.ctx().content_rect(), &battle, &mut ui),
                );
                output.textures_delta.clear();
                (ui.paused, ui.game_menu_open)
            };
            frame(vec![]);
            frame(vec![]);
            frame(vec![]);
            let pos = ctx
                .read_response(Id::new("night-pause"))
                .unwrap()
                .rect
                .center();
            frame(vec![Event::PointerMoved(pos)]);
            for expected in [true, false] {
                let click = |pressed| Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                };
                frame(vec![click(true)]);
                assert_eq!(frame(vec![click(false)]), (expected, false));
            }
        }
    }
}

fn resource(painter: &Painter, left: Pos2, width: f32, icon: ResourceIcon, amount: u32) {
    let (label, color) = match icon {
        ResourceIcon::Ammo => ("AMMO", Color32::from_rgb(203, 172, 118)),
        ResourceIcon::Fuel => ("FUEL", ACCENT),
        ResourceIcon::Scrap => ("SCRAP", Color32::from_rgb(160, 183, 183)),
        ResourceIcon::People => ("PEOPLE", Color32::from_rgb(184, 197, 149)),
    };
    let center = left + vec2(13., 0.);
    let at = |x, y| center + egui::vec2(x, y);
    let outline = Stroke::new(1.55, color);
    let line = |points: &[(f32, f32)]| {
        painter.add(egui::Shape::line(
            points.iter().map(|&(x, y)| at(x, y)).collect(),
            outline,
        ));
    };
    match icon {
        ResourceIcon::Ammo => {
            for x in [-5., 2.] {
                line(&[
                    (x, 7.),
                    (x, -3.),
                    (x + 2., -8.),
                    (x + 4., -3.),
                    (x + 4., 7.),
                    (x, 7.),
                ]);
                line(&[(x, 4.), (x + 4., 4.)]);
            }
        }
        ResourceIcon::Fuel => {
            line(&[
                (-6., 7.),
                (-6., -4.),
                (-2., -8.),
                (5., -8.),
                (7., -4.),
                (7., 7.),
                (-6., 7.),
            ]);
            line(&[(-1., -8.), (-1., -4.), (4., -4.), (4., -8.)]);
            line(&[(-2., -1.), (4., 4.)]);
            line(&[(4., -1.), (-2., 4.)]);
        }
        ResourceIcon::Scrap => {
            line(&[
                (-8., 2.),
                (-3., -3.),
                (7., -3.),
                (2., 2.),
                (-8., 2.),
                (-8., 6.),
                (2., 6.),
                (7., 1.),
                (7., -3.),
            ]);
            line(&[(-4., -5.), (-1., -8.), (8., -8.), (5., -5.)]);
        }
        ResourceIcon::People => {
            painter.circle_stroke(at(0., -5.), 2.8, outline);
            painter.circle_filled(at(-6., -1.), 1.65, color);
            painter.circle_filled(at(6., -1.), 1.65, color);
            line(&[
                (-4.5, 7.),
                (-4.5, 4.),
                (-2., 1.),
                (2., 1.),
                (4.5, 4.),
                (4.5, 7.),
            ]);
            line(&[(-9., 7.), (-9., 4.), (-6., 2.)]);
            line(&[(9., 7.), (9., 4.), (6., 2.)]);
        }
    }
    readout(
        painter,
        left + vec2(30., 0.),
        width - 34.,
        label,
        amount.to_string(),
        INK,
    );
}

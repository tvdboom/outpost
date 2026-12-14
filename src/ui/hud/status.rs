use std::{ops::RangeInclusive, sync::Arc};

use bevy_egui::egui::{
    self, Align2, Color32, FontId, Galley, Id, LayerId, Order, Painter, Pos2, Rect, Sense, Stroke,
    StrokeKind, emath::TSTransform, epaint::TextShape, pos2, vec2,
};

use super::{Glyph, PANEL_INSET, glyph, hud_transform, scaled_panel};
use crate::{
    combat::{Battle, Phase, Resupply},
    hive::Side,
    ui::{
        controls::{HUD_INSET, HUD_SPACE},
        interface::{ACCENT, BORDER, INK, Interface, MUTED, PANEL, SPEED_LEVELS, window_frame},
        mobile,
    },
};

const TEXT_OFFSET: f32 = 33.;
const MIN_READOUT_GAP: f32 = 12.;
const READOUT_GAP: f32 = 24.;
const CLOCK_WIDTH: f32 = 202.;
const CLOCK_INSET: f32 = 14.;
const ROW_HEIGHT: f32 = 52.;
const FRAME_INSET: i8 = 12;
const OVERVIEW_BUTTONS_WIDTH: f32 = 96.;
const WEAPONS_BUTTON_WIDTH: f32 = 52.;
const RESUPPLY_GAINS_LAYER: &str = "resupply-gains";
const DAWN_GAIN_LAYER: &str = "dawn-gain-banner";

#[derive(Clone, Copy)]
pub(crate) enum OverviewAction {
    Enemies,
    Weapons,
    NightReport,
}

impl OverviewAction {
    pub(crate) fn apply(self, ctx: &egui::Context, ui: &mut Interface) {
        match self {
            Self::Enemies | Self::Weapons => {
                ui.toggle_enemy_overview();
                crate::ui::audio::set_ui_click(ctx, ui.enemy_overview_open);
            }
            Self::NightReport => {
                ui.toggle_night_report();
                crate::ui::audio::set_ui_click(ctx, ui.night_report_open);
            }
        }
    }
}

pub(super) fn desktop_bottom(vp: Rect) -> f32 {
    PANEL_INSET + (ROW_HEIGHT + 2.) * hud_transform(vp).scaling
}

pub(crate) fn draw(
    ctx: &egui::Context,
    vp: Rect,
    battle: &Battle,
    ui: &Interface,
) -> Option<OverviewAction> {
    let compact = mobile::compact(vp) || ui.touch_input;
    let transform = if compact {
        TSTransform::IDENTITY
    } else {
        hud_transform(vp)
    };
    let scale = transform.scaling;
    for id in [RESUPPLY_GAINS_LAYER, DAWN_GAIN_LAYER] {
        ctx.set_transform_layer(LayerId::new(Order::Tooltip, Id::new(id)), transform);
    }
    let night = battle.phase == Phase::Night;
    let reveal = ctx.animate_bool_with_time_and_easing(
        Id::new("night-status-reveal"),
        night,
        0.28,
        egui::emath::easing::cubic_out,
    );
    let phase_icon = if battle.phase == Phase::Day {
        StatusIcon::Day
    } else {
        StatusIcon::Night
    };
    let readouts: Vec<_> = faction_status(battle, phase_icon)
        .map(|(icon, count, gain)| {
            let text = Readout::new(ctx, icon.label(), count.to_string(), scale);
            (icon, text, gain)
        })
        .collect();
    let (actions, action_space): (&[_], _) = match (battle.local_side, battle.phase) {
        (Side::Outpost, Phase::Day) => (
            &[OverviewAction::Enemies, OverviewAction::NightReport],
            OVERVIEW_BUTTONS_WIDTH,
        ),
        (Side::Hive, Phase::Day) => (
            &[OverviewAction::Weapons, OverviewAction::NightReport],
            OVERVIEW_BUTTONS_WIDTH,
        ),
        (Side::Hive, Phase::Night) => (&[OverviewAction::Weapons], WEAPONS_BUTTON_WIDTH),
        _ => (&[], 0.),
    };
    if compact {
        return draw_compact(
            ctx,
            vp,
            battle,
            ui,
            readouts,
            reveal,
            (actions, action_space),
        );
    }
    let frame_width = 2. * (f32::from(FRAME_INSET) + 1.);
    // Reserve room on both sides so the centered bar clears the settings and audio controls.
    let room = (vp.width() - 2. * (HUD_INSET + HUD_SPACE)) / scale - frame_width - action_space;
    let text_width = readouts
        .iter()
        .map(|(_, text, _)| text.width())
        .sum::<f32>()
        / scale;
    let gap_count = (readouts.len() - 1) as f32;
    let base_width = readouts.len() as f32 * TEXT_OFFSET + MIN_READOUT_GAP;
    let gap = ((room - base_width - text_width) / gap_count).clamp(MIN_READOUT_GAP, READOUT_GAP);
    let fixed_width = base_width + gap_count * gap;
    let text_scale = ((room - fixed_width) / text_width).min(1.);
    let status_width = fixed_width + text_width * text_scale;
    let clock_section = CLOCK_INSET + CLOCK_WIDTH;
    let inline_clock = room >= status_width + clock_section;
    let extra_width = if night && inline_clock {
        let starting_width = if battle.local_side == Side::Outpost {
            OVERVIEW_BUTTONS_WIDTH
        } else {
            0.
        };
        egui::lerp(starting_width..=clock_section, reveal)
    } else {
        0.
    };
    let to_local = transform.inverse();
    let local_vp = to_local * vp;
    let pointer = ctx.pointer_hover_pos().map(|pos| to_local * pos);
    let row_width = status_width + action_space + extra_width;
    let panel_width = row_width + frame_width;

    let mut overview = None;
    let area = egui::Area::new(Id::new("outpost-status"))
        .default_size(vec2(panel_width, ROW_HEIGHT + 2.))
        .fixed_pos(pos2(
            local_vp.center().x - panel_width / 2.,
            local_vp.top() + PANEL_INSET / scale,
        ));
    scaled_panel(ctx, area, transform, vp).show(ctx, |view| {
        window_frame()
            .inner_margin(egui::Margin::symmetric(FRAME_INSET, 0))
            .show(view, |view| {
                let (row, painter) =
                    view.allocate_painter(vec2(row_width, ROW_HEIGHT), Sense::hover());
                let mut left = row.rect.left_center();
                for (icon, text, gain) in readouts {
                    let width = text.width() * text_scale;
                    status_icon(&painter, left + vec2(13., 0.), &icon, 1.25);
                    text.draw(&painter, left + vec2(TEXT_OFFSET, 0.), width, scale);
                    let width = width / scale;
                    resupply_gain(
                        ctx,
                        ui,
                        &icon,
                        pos2(left.x + (TEXT_OFFSET + width) / 2., row.rect.bottom()),
                        scale,
                    );
                    if let Some(gain) = gain {
                        let cell = Rect::from_min_size(
                            pos2(left.x, row.rect.top()),
                            vec2(TEXT_OFFSET + width, ROW_HEIGHT),
                        );
                        let response = view.interact(
                            cell,
                            Id::new(("dawn-gain", icon.label())),
                            Sense::hover(),
                        );
                        if response.hovered() && pointer.is_some_and(|pos| cell.contains(pos)) {
                            dawn_gain_banner(ctx, local_vp, cell, &icon, gain, scale);
                        }
                    }
                    left.x += TEXT_OFFSET + width + gap;
                    if matches!(icon, StatusIcon::Day | StatusIcon::Night) {
                        divider(&painter, left - vec2(gap / 2., 0.));
                    }
                }
                if !actions.is_empty() {
                    let start = row.rect.left_center() + vec2(status_width, 0.);
                    overview = overview_buttons(view, start, ui, 38., actions, action_space);
                }
                if extra_width > 0. {
                    let section_start =
                        row.rect.left_center() + vec2(status_width + action_space, 0.);
                    let clip =
                        Rect::from_min_max(pos2(section_start.x, row.rect.top()), row.rect.max);
                    let mut painter = painter.with_clip_rect(clip);
                    painter.multiply_opacity(reveal);
                    divider(&painter, section_start + vec2(0.5, 0.));
                    let clock_row = Rect::from_min_max(clip.min + vec2(CLOCK_INSET, 0.), clip.max);
                    overview = clock(view, &painter, clock_row, battle, ui, scale).or(overview);
                }
            });
    });

    if night && !inline_clock && reveal > 0. {
        let area = egui::Area::new(Id::new("night-timer")).anchor(
            Align2::RIGHT_BOTTOM,
            vec2(-HUD_INSET, -HUD_INSET + 8. * (1. - reveal)) / scale,
        );
        scaled_panel(ctx, area, transform, vp).show(ctx, |view| {
            view.multiply_opacity(reveal);
            window_frame()
                .inner_margin(egui::Margin::symmetric(FRAME_INSET, 0))
                .show(view, |view| {
                    let (row, painter) =
                        view.allocate_painter(vec2(CLOCK_WIDTH, ROW_HEIGHT), Sense::hover());
                    overview = clock(view, &painter, row.rect, battle, ui, scale).or(overview);
                });
        });
    }
    overview
}

fn faction_status(
    battle: &Battle,
    phase: StatusIcon,
) -> impl Iterator<Item = (StatusIcon, u32, Option<RangeInclusive<i64>>)> {
    let phase = (phase, battle.night, None);
    let day = battle.phase == Phase::Day;
    let income = |value: i64| day.then_some(value..=value);
    if battle.local_side == Side::Hive
        && let Some(hive) = &battle.hive
    {
        let [biomass, resin, essence] = hive.resources;
        let [biomass_gain, resin_gain, essence_gain] = hive.income().map(i64::from);
        return [
            phase,
            (StatusIcon::Biomass, biomass, income(biomass_gain)),
            (StatusIcon::Resin, resin, income(resin_gain)),
            (StatusIcon::Essence, essence, income(essence_gain)),
            (
                StatusIcon::Workers,
                hive.population(),
                income(i64::from(hive.worker_growth())),
            ),
        ]
        .into_iter();
    }
    let [ammo, fuel, scrap, people] = if day {
        let [ammo, fuel, scrap] = battle.production().supplies.map(i64::from);
        let fuel = fuel - i64::from(battle.forecast_broadcast().fuel());
        let (min, max) = battle.next_dawn_arrivals_range().into_inner();
        [
            income(ammo),
            income(fuel),
            income(scrap),
            Some(i64::from(min)..=i64::from(max)),
        ]
    } else {
        [const { None }; 4]
    };
    [
        phase,
        (StatusIcon::Ammo, battle.ammo, ammo),
        (StatusIcon::Fuel, battle.fuel, fuel),
        (StatusIcon::Scrap, battle.scrap, scrap),
        (StatusIcon::People, battle.population, people),
    ]
    .into_iter()
}

type StatusReadout = (StatusIcon, Readout, Option<RangeInclusive<i64>>);

fn draw_compact(
    ctx: &egui::Context,
    vp: Rect,
    battle: &Battle,
    ui: &Interface,
    readouts: Vec<StatusReadout>,
    reveal: f32,
    (actions, action_space): (&[OverviewAction], f32),
) -> Option<OverviewAction> {
    let inset = mobile::INSET;
    let stacked = mobile::stack_status(vp);
    let width = if stacked {
        vp.width() - 2. * inset
    } else {
        (vp.width() - 292.).min(440.)
    };
    let top = if stacked {
        mobile::TOOLBAR_BOTTOM + 6.
    } else {
        inset
    };
    let mut overview = None;
    egui::Area::new(Id::new("compact-outpost-status"))
        .pivot(Align2::CENTER_TOP)
        .fixed_pos(pos2(
            vp.center().x + if stacked { 0. } else { 23. },
            vp.top() + top,
        ))
        .fade_in(false)
        .show(ctx, |view| {
            window_frame()
                .inner_margin(egui::Margin::symmetric(4, 0))
                .show(view, |view| {
                    let (row, painter) = view.allocate_painter(
                        vec2(width - 10., mobile::TAP_HEIGHT - 2.),
                        Sense::hover(),
                    );
                    let readout_width = row.rect.width() - action_space;
                    let cell_width = readout_width / readouts.len() as f32;
                    let gain_id = Id::new("compact-status-gain");
                    for (index, (icon, text, gain)) in readouts.into_iter().enumerate() {
                        let cell = Rect::from_min_size(
                            row.rect.min + vec2(index as f32 * cell_width, 0.),
                            vec2(cell_width, row.rect.height()),
                        );
                        if index > 0 {
                            divider(&painter, cell.left_center());
                        }
                        let center = cell.center();
                        let number_width = text.value.size().x * (15. / Readout::VALUE_SIZE);
                        let number_size = 15. * ((cell_width - 6.) / number_width.max(1.)).min(1.);
                        let label_width = text.label.size().x * (9. / Readout::LABEL_SIZE);
                        let label_size = 9. * ((cell_width - 4.) / label_width.max(1.)).min(1.);
                        painter.text(
                            center - vec2(0., 8.),
                            Align2::CENTER_CENTER,
                            text.value.text(),
                            FontId::monospace(number_size),
                            INK,
                        );
                        painter.text(
                            center + vec2(0., 10.),
                            Align2::CENTER_CENTER,
                            icon.label(),
                            FontId::monospace(label_size),
                            MUTED,
                        );
                        resupply_gain(ctx, ui, &icon, cell.center_bottom(), 1.);
                        if let Some(gain) = gain {
                            let active = ctx.data(|data| data.get_temp::<usize>(gain_id));
                            let response = view.interact(cell, gain_id.with(index), Sense::click());
                            if response.clicked() {
                                crate::ui::audio::set_ui_click(ctx, active != Some(index));
                                ctx.data_mut(|data| {
                                    if active == Some(index) {
                                        data.remove::<usize>(gain_id);
                                    } else {
                                        data.insert_temp(gain_id, index);
                                    }
                                });
                            } else if active == Some(index)
                                || (!ui.touch_input && response.hovered())
                            {
                                dawn_gain_banner(ctx, vp, cell, &icon, gain, 1.);
                            }
                        }
                    }
                    if !actions.is_empty() {
                        let start = row.rect.left_center() + vec2(readout_width, 0.);
                        overview = overview_buttons(
                            view,
                            start,
                            ui,
                            mobile::TAP_HEIGHT,
                            actions,
                            action_space,
                        );
                    }
                });
        });

    if battle.phase == Phase::Night && reveal > 0. {
        egui::Area::new(Id::new("compact-night-timer"))
            .anchor(Align2::RIGHT_BOTTOM, [-inset, -inset])
            .fade_in(false)
            .show(ctx, |view| {
                view.multiply_opacity(reveal);
                window_frame()
                    .inner_margin(egui::Margin::symmetric(6, 0))
                    .show(view, |view| {
                        let (row, painter) = view.allocate_painter(
                            vec2(CLOCK_WIDTH, mobile::TAP_HEIGHT - 2.),
                            Sense::hover(),
                        );
                        overview = clock(view, &painter, row.rect, battle, ui, 1.).or(overview);
                    });
            });
    }
    overview
}

fn overview_buttons(
    view: &egui::Ui,
    start: Pos2,
    ui: &Interface,
    size: f32,
    actions: &[OverviewAction],
    width: f32,
) -> Option<OverviewAction> {
    divider(view.painter(), start);
    let stride = (width - 8.) / actions.len() as f32;
    for (index, &action) in actions.iter().enumerate() {
        let (label, tooltip, icon, selected) = match action {
            OverviewAction::Enemies => (
                "Enemies",
                "Enemies  [E]",
                Glyph::Ant,
                ui.enemy_overview_open,
            ),
            OverviewAction::Weapons => (
                "Weapons",
                "Weapons  [E]",
                Glyph::Armory,
                ui.enemy_overview_open,
            ),
            OverviewAction::NightReport => (
                "Night Report",
                "Night Report  [R]",
                Glyph::NightReport,
                ui.night_report_open,
            ),
        };
        let id = match action {
            OverviewAction::Weapons => Id::new("hive-weapons"),
            _ => Id::new(("day-overview", label)),
        };
        let enabled = !ui.gameplay_blocked();
        let center = start + vec2(8. + stride * (index as f32 + 0.5), 0.);
        let hitbox =
            Rect::from_center_size(center, vec2(size, size.min(view.clip_rect().height())));
        let response = view.interact(
            hitbox,
            id,
            if enabled {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::Button, enabled, selected, label)
        });
        let response = response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(tooltip);
        let surface = Rect::from_center_size(center, vec2(32., 32.));
        super::row_surface(
            view.painter(),
            surface,
            enabled,
            selected || response.hovered(),
        );
        glyph(
            view.painter(),
            center,
            icon,
            if selected || response.hovered() {
                INK
            } else {
                ACCENT
            },
            1.,
        );
        if response.clicked() {
            return Some(action);
        }
    }
    None
}

fn resupply_gain(ctx: &egui::Context, ui: &Interface, icon: &StatusIcon, anchor: Pos2, scale: f32) {
    const DURATION: f64 = 0.85;
    let supply = match icon {
        StatusIcon::Ammo => Resupply::Ammo,
        StatusIcon::Fuel => Resupply::Fuel,
        _ => return,
    };
    let Some(start) = ui.resupply_times[supply as usize] else {
        return;
    };
    let progress = ((ctx.input(|input| input.time) - start) / DURATION) as f32;
    if progress >= 1. {
        return;
    }

    ctx.request_repaint();
    let mut painter =
        ctx.layer_painter(LayerId::new(Order::Tooltip, Id::new(RESUPPLY_GAINS_LAYER)));
    painter.multiply_opacity(((1. - progress) / 0.5).clamp(0., 1.));
    let center = anchor + vec2(0., 21. - 30. * progress);
    let badge = Rect::from_center_size(center, vec2(58., 24.));
    painter.rect(badge, 5, PANEL, Stroke::new(1., ACCENT), StrokeKind::Inside);
    status_icon(&painter, badge.left_center() + vec2(12., 0.), icon, 0.82);
    centered_status_text(
        &painter,
        center + vec2(7., 0.),
        format!("+{}", Resupply::AMOUNT),
        13.,
        INK,
        scale,
    );
}

fn dawn_gain_banner(
    ctx: &egui::Context,
    vp: Rect,
    cell: Rect,
    icon: &StatusIcon,
    gain: RangeInclusive<i64>,
    scale: f32,
) {
    let (min, max) = gain.into_inner();
    let amount = if min == max {
        format!("{min:+}")
    } else {
        format!("+{min}–{max}")
    };
    let painter = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::new(DAWN_GAIN_LAYER)));
    let amount = painter.layout_no_wrap(amount, FontId::monospace(13. * scale), INK);
    let size = vec2(32. + amount.size().x / scale, 26.);
    let left = (cell.center().x - size.x / 2.)
        .min(vp.right() - size.x)
        .max(vp.left());
    let banner = Rect::from_min_size(pos2(left, cell.bottom() + 4.), size);
    painter.rect(
        banner,
        5,
        PANEL,
        Stroke::new(1., BORDER),
        StrokeKind::Inside,
    );
    status_icon(&painter, banner.left_center() + vec2(15., 0.), icon, 0.85);
    paint_status_galley(
        &painter,
        banner.left_center() + vec2(25., 0.),
        Align2::LEFT_CENTER,
        amount,
        INK,
        scale,
    );
}

fn divider(painter: &Painter, center: Pos2) {
    painter.line_segment(
        [center - vec2(0., 15.), center + vec2(0., 15.)],
        Stroke::new(1., BORDER),
    );
}

fn paint_status_galley(
    painter: &Painter,
    pos: Pos2,
    align: Align2,
    galley: Arc<Galley>,
    color: Color32,
    scale: f32,
) {
    // The galley is already rasterized at the displayed size. Keep its geometry at that size
    // after egui applies the layer transform.
    let top = align.anchor_size(pos, galley.size() / scale).min;
    let mut shape = TextShape::new(Pos2::ZERO, galley, color);
    if scale != 1. {
        shape.transform(TSTransform::from_scaling(scale.recip()));
    }
    shape.pos = top;
    painter.add(shape);
}

fn centered_status_text(
    painter: &Painter,
    center: Pos2,
    text: String,
    size: f32,
    color: Color32,
    scale: f32,
) {
    let galley = painter.layout_no_wrap(text, FontId::monospace(size * scale), color);
    paint_status_galley(painter, center, Align2::CENTER_CENTER, galley, color, scale);
}

struct Readout {
    label: Arc<Galley>,
    value: Arc<Galley>,
}

impl Readout {
    const LABEL_SIZE: f32 = 11.;
    const VALUE_SIZE: f32 = 19.;

    fn new(ctx: &egui::Context, label: &str, value: String, scale: f32) -> Self {
        ctx.fonts_mut(|fonts| Self {
            label: fonts.layout_no_wrap(
                label.to_owned(),
                FontId::monospace(Self::LABEL_SIZE * scale),
                MUTED,
            ),
            value: fonts.layout_no_wrap(
                value,
                FontId::monospace(Self::VALUE_SIZE * scale),
                Color32::PLACEHOLDER,
            ),
        })
    }

    fn width(&self) -> f32 {
        self.label.size().x.max(self.value.size().x)
    }

    fn draw(self, painter: &Painter, left: Pos2, width: f32, scale: f32) {
        for (mut text, size, offset, color) in [
            (self.label, Self::LABEL_SIZE, -10., MUTED),
            (self.value, Self::VALUE_SIZE, 7., INK),
        ] {
            if text.size().x > width {
                text = painter.layout_no_wrap(
                    text.text().to_owned(),
                    FontId::monospace(size * scale * width / text.size().x),
                    color,
                );
            }
            paint_status_galley(
                painter,
                left + vec2(0., offset),
                Align2::LEFT_CENTER,
                text,
                color,
                scale,
            );
        }
    }
}

fn clock(
    view: &egui::Ui,
    painter: &Painter,
    row: Rect,
    battle: &Battle,
    ui: &Interface,
    scale: f32,
) -> Option<OverviewAction> {
    let left = row.left_center();
    let remaining = (battle.duration - battle.time).max(0.);
    let seconds = remaining.ceil() as u32;
    glyph(painter, left + vec2(13., 0.), Glyph::Clock, ACCENT, 1.25);
    let timer = left + vec2(TEXT_OFFSET, 0.);
    let speed = Rect::from_min_size(timer + vec2(0., 11.), vec2(57., 4.));
    centered_status_text(
        painter,
        pos2(speed.center().x, timer.y - 5.),
        format!("{seconds}s"),
        Readout::VALUE_SIZE,
        ACCENT,
        scale,
    );

    let hostiles = pos2(speed.right() + READOUT_GAP, left.y);
    glyph(painter, hostiles + vec2(13., 0.), Glyph::Ant, ACCENT, 1.25);
    let hive = battle.local_side == Side::Hive;
    let enemy_count = if remaining > 0. && !hive {
        battle
            .enemies
            .iter()
            .filter(|enemy| enemy.inspectable() && battle.can_see(enemy.pos))
            .count()
    } else {
        battle.hostiles()
    };
    Readout::new(
        painter.ctx(),
        if hive { "BROOD" } else { "ENEMIES" },
        enemy_count.to_string(),
        scale,
    )
    .draw(
        painter,
        hostiles + vec2(TEXT_OFFSET, 0.),
        (CLOCK_WIDTH - (hostiles.x - left.x) - TEXT_OFFSET) * scale,
        scale,
    );

    let hitbox = Rect::from_min_max(pos2(hostiles.x, row.top()), row.max);
    let overview = if !hive && !ui.gameplay_blocked() && hitbox.is_positive() {
        let response = view
            .interact(hitbox, Id::new("night-enemy-overview"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text("Enemies  [E]");
        response
            .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Enemies"));
        response.clicked().then_some(OverviewAction::Enemies)
    } else {
        None
    };

    if battle.lan {
        centered_status_text(painter, speed.center(), "LIVE".to_owned(), 9., MUTED, scale);
        return overview;
    }

    let gap = 2.;
    let bar_width = (speed.width() - gap * (SPEED_LEVELS - 1) as f32) / SPEED_LEVELS as f32;
    let active = ui.active_speed_levels();
    for index in 0..SPEED_LEVELS {
        let bar = Rect::from_min_size(
            speed.min + vec2(index as f32 * (bar_width + gap), 0.),
            vec2(bar_width, speed.height()),
        );
        let fill = if index < active { ACCENT } else { BORDER };
        painter.rect_filled(bar, 0.5, fill);
    }
    let hover_rect = speed.expand(2.).intersect(painter.clip_rect());
    if hover_rect.is_positive() {
        view.interact(hover_rect, Id::new("night-speed"), Sense::hover())
            .on_hover_text(format!(
                "{}\u{00d7} speed  [Ctrl+Left / Right]",
                ui.speed_multiplier()
            ));
    }
    overview
}

pub(super) enum StatusIcon {
    Day,
    Night,
    Ammo,
    Fuel,
    Scrap,
    People,
    Biomass,
    Resin,
    Essence,
    Workers,
}

impl StatusIcon {
    fn label(&self) -> &'static str {
        match self {
            Self::Day => "DAY",
            Self::Night => "NIGHT",
            Self::Ammo => "AMMO",
            Self::Fuel => "FUEL",
            Self::Scrap => "SCRAP",
            Self::People => "SURVIVORS",
            Self::Biomass => "BIOMASS",
            Self::Resin => "RESIN",
            Self::Essence => "ESSENCE",
            Self::Workers => "WORKERS",
        }
    }
}

pub(super) fn status_icon(painter: &Painter, center: Pos2, icon: &StatusIcon, scale: f32) {
    let (icon, scale) = match icon {
        StatusIcon::Day => (Glyph::Sun, 1.28),
        StatusIcon::Night => (Glyph::Moon, 1.28),
        StatusIcon::Ammo => (Glyph::Ammo, scale),
        StatusIcon::Fuel => (Glyph::Fuel, scale),
        StatusIcon::Scrap => (Glyph::Scrap, scale),
        StatusIcon::People => (Glyph::Survivors, scale),
        StatusIcon::Biomass => (Glyph::Biomass, scale),
        StatusIcon::Resin => (Glyph::Resin, scale),
        StatusIcon::Essence => (Glyph::Essence, scale),
        StatusIcon::Workers => (Glyph::Nest, scale),
    };
    glyph(painter, center, icon, ACCENT, scale);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat::Job;
    use egui::{Event, RawInput};

    #[test]
    fn large_header_text_matches_the_display_pixel_density() {
        let ctx = egui::Context::default();
        let ui = Interface::default();
        let battle = Battle::new(false);
        let ammo = battle.ammo.to_string();
        for (size, pixels_per_point) in [([3840., 2160.], 1.), ([2560., 1440.], 1.5)] {
            let mut input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size.into())),
                ..Default::default()
            };
            input
                .viewports
                .get_mut(&input.viewport_id)
                .unwrap()
                .native_pixels_per_point = Some(pixels_per_point);
            let frame = || {
                let mut output = ctx.run_ui(input.clone(), |view| {
                    draw(view.ctx(), view.ctx().content_rect(), &battle, &ui);
                });
                output.textures_delta.clear();
                output
            };
            frame();
            let output = frame();
            assert_eq!(output.pixels_per_point, pixels_per_point);
            for label in ["AMMO", ammo.as_str()] {
                let text = output
                    .shapes
                    .iter()
                    .find_map(|clipped| match &clipped.shape {
                        egui::Shape::Text(text) if text.galley.text() == label => Some(text),
                        _ => None,
                    })
                    .unwrap();
                let vertices = &text.galley.rows[0].visuals.mesh.vertices;
                let glyph_pixels = (vertices[3].pos - vertices[0].pos) * output.pixels_per_point;
                let glyph_texels = vertices[3].uv - vertices[0].uv;
                assert!(
                    (glyph_pixels - glyph_texels).length() < 0.01,
                    "{label} at {pixels_per_point}×: {glyph_pixels:?} pixels for {glyph_texels:?} texels"
                );
            }
        }
    }

    #[test]
    fn hive_and_outpost_share_the_top_night_readout() {
        fn captions(battle: &Battle, names: &[&str]) -> Vec<Pos2> {
            let ctx = egui::Context::default();
            let ui = Interface::default();
            let mut shown = Vec::new();
            for frame in 0..4 {
                let mut output = ctx.run_ui(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1360., 850.))),
                        time: Some(f64::from(frame) * 0.15),
                        ..Default::default()
                    },
                    |view| {
                        draw(view.ctx(), view.ctx().content_rect(), battle, &ui);
                    },
                );
                output.textures_delta.clear();
                shown = names
                    .iter()
                    .filter_map(|name| {
                        output
                            .shapes
                            .iter()
                            .find_map(|clipped| match &clipped.shape {
                                egui::Shape::Text(text) if text.galley.text() == *name => {
                                    Some(text.pos)
                                }
                                _ => None,
                            })
                    })
                    .collect();
            }
            shown
        }

        let mut outpost = Battle::siege(Side::Outpost);
        outpost.start_night();
        let human = captions(
            &outpost,
            &["NIGHT", "AMMO", "FUEL", "SCRAP", "SURVIVORS", "ENEMIES"],
        );
        let mut hive = Battle::siege(Side::Hive);
        hive.start_night();
        let brood = captions(
            &hive,
            &["NIGHT", "BIOMASS", "RESIN", "ESSENCE", "WORKERS", "BROOD"],
        );
        assert_eq!(human.len(), 6);
        assert_eq!(brood.len(), 6);
        assert!(captions(&hive, &["EVOLUTION"]).is_empty());
        assert!(brood[0].y < 70.);
        assert!(brood.iter().zip(human).all(|(a, b)| a.y == b.y));
    }

    #[test]
    fn resource_readouts_keep_their_gap_as_counts_grow() {
        let labels = ["AMMO", "FUEL", "SCRAP", "SURVIVORS"];
        for (width, counts, expected_gap) in [
            (1360., [7, 80, 146, 9], 24.),
            (760., [7, 80, 146, 9], 24.),
            (1360., [89_698, 90_026, 88_642, 916], 24.),
            (
                760.,
                [u32::MAX, 4_000_000_000, 3_000_000_000, 2_000_000_000],
                12.,
            ),
        ] {
            let ctx = egui::Context::default();
            let ui = Interface::default();
            let mut battle = Battle::new(false);
            [battle.ammo, battle.fuel, battle.scrap, battle.population] = counts;
            let vp = Rect::from_min_size(Pos2::ZERO, vec2(width, 850.));
            let scale = hud_transform(vp).scaling;
            let frame = || {
                let mut output = ctx.run_ui(
                    RawInput {
                        screen_rect: Some(vp),
                        ..Default::default()
                    },
                    |view| {
                        draw(view.ctx(), view.ctx().content_rect(), &battle, &ui);
                    },
                );
                output.textures_delta.clear();
                output.shapes
            };
            frame();
            let shapes = frame();
            let text = |value: &str| {
                shapes
                    .iter()
                    .find_map(|clipped| match &clipped.shape {
                        egui::Shape::Text(text) if text.galley.text() == value => Some(text),
                        _ => None,
                    })
                    .unwrap_or_else(|| panic!("missing HUD text {value}"))
            };
            for (index, (label, count)) in labels.into_iter().zip(counts).enumerate() {
                let caption = text(label);
                let value = text(&count.to_string());
                let right = caption.pos.x + caption.galley.size().x.max(value.galley.size().x);
                if let Some(next) = labels.get(index + 1) {
                    let gap = (text(next).pos.x - right) / scale - TEXT_OFFSET;
                    assert!((gap - expected_gap).abs() <= 2., "{label} gap: {gap}");
                }
                assert!(right <= width - HUD_INSET - HUD_SPACE);
            }
        }
    }

    #[test]
    fn night_hud_reveals_the_timer_with_speed_and_enemies() {
        for width in [1360., 760.] {
            let ctx = egui::Context::default();
            let mut ui = Interface::default();
            ui.paused = true;
            let mut battle = Battle::new(false);
            let mut time = 0.;
            let vp = Rect::from_min_size(Pos2::ZERO, vec2(width, 850.));
            let transform = hud_transform(vp);
            let mut frame = |battle: &Battle| {
                time += 1. / 60.;
                let mut output = ctx.run_ui(
                    RawInput {
                        screen_rect: Some(vp),
                        time: Some(time),
                        ..Default::default()
                    },
                    |view| {
                        draw(view.ctx(), view.ctx().content_rect(), battle, &ui);
                    },
                );
                output.textures_delta.clear();
                output.shapes
            };
            let panel_width = || {
                ctx.memory(|memory| memory.area_rect(Id::new("outpost-status")).unwrap().width())
            };
            frame(&battle);
            frame(&battle);
            let day_width = panel_width();
            battle.start_night();
            frame(&battle);
            let opening_width = panel_width();
            for _ in 0..20 {
                frame(&battle);
            }
            let shapes = frame(&battle);

            let find_text = |label| {
                shapes.iter().find_map(|clipped| match &clipped.shape {
                    egui::Shape::Text(text) if text.galley.text() == label => Some(text),
                    _ => None,
                })
            };
            for label in ["ENEMIES", "SURVIVORS"] {
                assert!(find_text(label).is_some(), "missing {label}");
            }
            for label in ["PAUSED", "UNTIL DAWN"] {
                assert!(find_text(label).is_none(), "unexpected {label}");
            }
            assert!(ctx.read_response(Id::new("night-pause")).is_none());
            let speed = transform * ctx.read_response(Id::new("night-speed")).unwrap().rect;
            let enemies = find_text("ENEMIES").unwrap();
            let enemy_gap = (enemies.pos.x - speed.right()) / transform.scaling + 2. - TEXT_OFFSET;
            assert!(
                (enemy_gap - READOUT_GAP).abs() <= 1.,
                "enemy counter gap: {enemy_gap}"
            );
            let panel = if width == 1360. {
                Id::new("outpost-status")
            } else {
                Id::new("night-timer")
            };
            let panel_right =
                (transform * ctx.memory(|memory| memory.area_rect(panel).unwrap())).right();
            let right_inset = panel_right - enemies.pos.x - enemies.galley.size().x;
            assert!(
                right_inset >= 18. * transform.scaling,
                "enemy counter right inset: {right_inset}"
            );
            if width == 1360. {
                assert!(day_width < opening_width && opening_width < panel_width());
                assert!(speed.center().y < 100.);
            } else {
                assert!(speed.center().y > 750.);
            }

            battle.tick(0.16);
            assert_eq!(battle.hostiles(), 1);
            assert!(battle.can_see(battle.enemies[0].emergence_pos()));
            battle.time = battle.duration;
            let end_shapes = frame(&battle);
            for (label, frame_shapes) in [("40s", &shapes), ("0s", &end_shapes)] {
                assert!(
                    frame_shapes.iter().any(|clipped| matches!(
                        &clipped.shape,
                        egui::Shape::Text(text) if text.galley.text() == label
                            && (text.pos.x + text.galley.size().x / 2. - speed.center().x).abs() <= 1.
                    )),
                    "missing centered timer {label}"
                );
            }
            assert!(end_shapes.iter().any(|clipped| matches!(
                &clipped.shape,
                egui::Shape::Text(text) if text.galley.text() == "1" && text.pos.x == enemies.pos.x
            )));
        }
    }

    #[test]
    fn night_enemy_count_acts_as_an_overview_button() {
        for (size, lan) in [
            ([2040., 1275.], false),
            ([760., 850.], false),
            ([600., 850.], true),
        ] {
            let ctx = egui::Context::default();
            let ui = Interface::default();
            let mut battle = if lan {
                Battle::siege(Side::Outpost)
            } else {
                Battle::new(false)
            };
            battle.lan = lan;
            battle.start_night();
            let mut time = 0.;
            let mut frame = |events| {
                time += 0.1;
                let mut action = None;
                let mut output = ctx.run_ui(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size.into())),
                        time: Some(time),
                        events,
                        ..Default::default()
                    },
                    |view| {
                        action = draw(view.ctx(), view.ctx().content_rect(), &battle, &ui);
                    },
                );
                output.textures_delta.clear();
                (action, output.platform_output.cursor_icon)
            };
            for _ in 0..4 {
                frame(vec![]);
            }
            let response = ctx.read_response(Id::new("night-enemy-overview")).unwrap();
            let transform = ctx
                .layer_transform_to_global(response.layer_id)
                .unwrap_or(TSTransform::IDENTITY);
            let pos = transform * response.rect.center();
            frame(vec![Event::PointerMoved(pos)]);
            let (_, cursor) = frame(vec![]);
            assert_eq!(cursor, egui::CursorIcon::PointingHand, "viewport {size:?}");

            let click = |pressed| Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            assert!(frame(vec![click(true)]).0.is_none());
            assert!(matches!(
                frame(vec![click(false)]).0,
                Some(OverviewAction::Enemies)
            ));
        }
    }

    #[test]
    fn daytime_banners_show_live_dawn_gains_immediately_below_the_readouts() {
        let ctx = egui::Context::default();
        let ui = Interface::default();
        let mut battle = Battle::new(false);
        let mut time = 0.;
        let vp = Rect::from_min_size(Pos2::ZERO, vec2(2040., 1275.));
        let transform = hud_transform(vp);
        let mut frame = |battle: &Battle, events| {
            time += 1. / 60.;
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(vp),
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |view| {
                    draw(view.ctx(), view.ctx().content_rect(), battle, &ui);
                },
            );
            output.textures_delta.clear();
            output.shapes
        };
        frame(&battle, vec![]);
        frame(&battle, vec![]);
        let [ammo, fuel, scrap] = battle.production().supplies;
        for (resource, expected) in [
            ("AMMO", format!("+{ammo}")),
            ("FUEL", format!("+{fuel}")),
            ("SCRAP", format!("+{scrap}")),
            ("SURVIVORS", "+2–4".to_owned()),
        ] {
            let cell = transform
                * ctx
                    .read_response(Id::new(("dawn-gain", resource)))
                    .unwrap()
                    .rect;
            let shapes = frame(&battle, vec![Event::PointerMoved(cell.center())]);
            let gains: Vec<_> = shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    egui::Shape::Text(text) if text.galley.text().starts_with('+') => Some(text),
                    _ => None,
                })
                .collect();
            assert_eq!(gains.len(), 1, "expected one banner for {resource}");
            let text = gains[0];
            assert_eq!(text.galley.text(), expected);
            assert!(text.pos.y > cell.bottom());
            assert!(
                shapes.iter().any(|clipped| matches!(
                    clipped.shape,
                    egui::Shape::Path(_) | egui::Shape::LineSegment { .. }
                ) && {
                    let icon = clipped.shape.visual_bounding_rect();
                    icon.top() > cell.bottom() && icon.right() < text.pos.x
                }),
                "missing icon next to {resource} gain"
            );
        }

        battle.population = 144;
        assert!(frame(&battle, vec![]).iter().any(|clipped| matches!(
            &clipped.shape,
            egui::Shape::Text(text) if text.galley.text() == "+2–4"
        )));

        let ammo_cell = transform
            * ctx
                .read_response(Id::new(("dawn-gain", "AMMO")))
                .unwrap()
                .rect;
        frame(&battle, vec![Event::PointerMoved(ammo_cell.center())]);
        battle.assign(Job::Armory, battle.assigned(Job::Armory) - 1);
        let new_ammo = battle.production().supplies[0];
        assert_ne!(ammo, new_ammo);
        let expected = format!("+{new_ammo}");
        assert!(frame(&battle, vec![]).iter().any(|clipped| matches!(
            &clipped.shape,
            egui::Shape::Text(text) if text.galley.text() == expected
        )));

        let shows_gain = |shapes: &[egui::epaint::ClippedShape]| {
            shapes.iter().any(|clipped| {
                matches!(
                    &clipped.shape,
                    egui::Shape::Text(text) if text.galley.text().starts_with('+')
                )
            })
        };
        assert!(!shows_gain(&frame(&battle, vec![Event::PointerGone])));
        frame(&battle, vec![Event::PointerMoved(ammo_cell.center())]);
        battle.start_night();
        assert!(!shows_gain(&frame(&battle, vec![])));
    }
}

use bevy_egui::egui::{self, Align2, Color32, Id, Rect, RichText, Stroke, StrokeKind};

use crate::{
    battle::{Battle, Phase},
    interface::{ACCENT, MUTED, small, window_frame},
    save::{self, Entry},
};

pub enum Outcome {
    Stay,
    Back,
    Load(Box<Battle>),
}

pub struct SaveBrowser {
    entries: Vec<Entry>,
    selected: usize,
    title: String,
    feedback: Option<(String, bool)>,
}

impl SaveBrowser {
    pub fn open(battle: Option<&Battle>) -> Self {
        let mut browser = Self {
            entries: Vec::new(),
            selected: 0,
            title: battle.map_or_else(String::new, |battle| {
                format!(
                    "{} · {}",
                    battle.name,
                    phase_label(battle.phase, battle.night)
                )
            }),
            feedback: None,
        };
        browser.refresh();
        browser
    }

    fn refresh(&mut self) {
        match save::list() {
            Ok(library) => {
                self.entries = library.entries;
                self.selected = 0;
                if library.unreadable > 0 {
                    self.feedback =
                        Some((format!("Unreadable saves: {}", library.unreadable), false));
                }
            }
            Err(error) => self.feedback = Some((format!("Could not list saves. {error}"), false)),
        }
    }

    pub fn show(&mut self, ctx: &egui::Context, vp: Rect, battle: Option<&Battle>) -> Outcome {
        let saving = battle.is_some();
        egui::Area::new(Id::new(("save-browser", saving)))
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_CENTER, [0., 0.])
            .default_height(vp.height() - 96.)
            .fade_in(false)
            .show(ctx, |view| {
                window_frame()
                    .show(view, |view| {
                        view.set_width(506.0_f32.min(vp.width() - 72.));
                        view.spacing_mut().item_spacing.y = 8.;
                        view.label(
                            RichText::new("LOCAL CAMPAIGNS")
                                .monospace()
                                .size(11.)
                                .color(ACCENT),
                        );
                        view.heading(
                            RichText::new(if saving { "Save Game" } else { "Load Game" }).size(31.),
                        );
                        if let Some(battle) = battle {
                            view.label(
                                RichText::new(phase_label(battle.phase, battle.night)).color(MUTED),
                            );
                            view.add_sized(
                                [view.available_width(), 31.],
                                egui::TextEdit::singleline(&mut self.title)
                                    .char_limit(64)
                                    .hint_text("Save name"),
                            );
                        }
                        view.separator();
                        if self.entries.is_empty() {
                            view.label(RichText::new("No saved games yet").color(MUTED));
                        }
                        egui::ScrollArea::vertical()
                            .id_salt("saved-campaigns")
                            .max_height((vp.height() * 0.36).min(260.))
                            .auto_shrink([false, true])
                            .show(view, |view| {
                                for (index, entry) in self.entries.iter().enumerate() {
                                    let active = index == self.selected && !saving;
                                    let row = egui::Frame::new()
                                        .fill(if active {
                                            Color32::from_rgb(63, 54, 38)
                                        } else {
                                            Color32::from_rgb(28, 35, 32)
                                        })
                                        .stroke(Stroke::new(
                                            1.,
                                            if active {
                                                ACCENT
                                            } else {
                                                Color32::from_rgb(50, 62, 56)
                                            },
                                        ))
                                        .corner_radius(4)
                                        .inner_margin(egui::Margin::symmetric(10, 7))
                                        .show(view, |view| {
                                            view.set_width(view.available_width());
                                            view.label(RichText::new(&entry.title).size(16.));
                                            view.label(
                                                RichText::new(format!(
                                                    "{}   ·   {}   ·   {}",
                                                    entry.player,
                                                    phase_label(entry.phase, entry.night),
                                                    if entry.practice {
                                                        "Practice"
                                                    } else {
                                                        "Campaign"
                                                    },
                                                ))
                                                .size(12.)
                                                .color(MUTED),
                                            );
                                        });
                                    if !saving {
                                        let response = view
                                            .interact(
                                                row.response.rect,
                                                view.id().with(index),
                                                egui::Sense::click(),
                                            )
                                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                                        if response.hovered() && !active {
                                            view.painter().rect_stroke(
                                                response.rect,
                                                4,
                                                Stroke::new(1., MUTED),
                                                StrokeKind::Inside,
                                            );
                                        }
                                        if response.clicked() {
                                            self.selected = index;
                                        }
                                    }
                                }
                            });
                        if let Some((message, success)) = &self.feedback {
                            let color = if *success {
                                Color32::from_rgb(176, 202, 137)
                            } else {
                                Color32::from_rgb(230, 150, 117)
                            };
                            view.label(RichText::new(message).color(color));
                        }
                        if let Some(battle) = battle {
                            if small(view, "Save snapshot", !self.title.trim().is_empty(), true) {
                                match save::write(&self.title, battle) {
                                    Ok(()) => {
                                        self.refresh();
                                        self.feedback = Some(("Game saved".into(), true));
                                    }
                                    Err(error) => {
                                        self.feedback =
                                            Some((format!("Could not save. {error}"), false))
                                    }
                                }
                            }
                        } else if small(view, "Load selected game", !self.entries.is_empty(), true)
                            && let Some(entry) = self.entries.get(self.selected)
                        {
                            match entry.load() {
                                Ok(battle) => return Outcome::Load(Box::new(battle)),
                                Err(error) => {
                                    self.feedback =
                                        Some((format!("Could not load. {error}"), false))
                                }
                            }
                        }
                        if small(view, "Back", true, false) {
                            return Outcome::Back;
                        }
                        Outcome::Stay
                    })
                    .inner
            })
            .inner
    }
}

fn phase_label(phase: Phase, number: u32) -> String {
    match phase {
        Phase::Day => format!("Day {number}"),
        Phase::Night => format!("Night {number}"),
        Phase::Lost => format!("Day {number} · Outpost lost"),
    }
}

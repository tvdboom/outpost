use std::{io, path::Path, time::Duration};

#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;

use bevy::{platform::time::Instant, prelude::Entity};
use bevy_egui::egui::{self, Align2, Color32, Id, RichText};

use crate::{
    combat::Battle,
    platform::save,
    ui::{
        controls::HUD_INSET,
        interface::{INK, window_frame},
        mobile,
    },
};

const SAVE_TOAST_DURATION: Duration = Duration::from_secs(2);

#[derive(Clone, Copy)]
pub(crate) enum SaveConfirmation {
    Saved,
    Autosaved,
    #[cfg(target_arch = "wasm32")]
    DownloadStarted,
}

struct SaveToast {
    confirmation: SaveConfirmation,
    shown_at: Option<Instant>,
}

#[derive(Default)]
pub(crate) struct FilePicker {
    error: Option<(String, Instant)>,
    save_toast: Option<SaveToast>,
    #[cfg(not(target_arch = "wasm32"))]
    path: Option<PathBuf>,
    #[cfg(target_arch = "wasm32")]
    name: Option<String>,
    #[cfg(target_arch = "wasm32")]
    pending: Option<web::Pending>,
}

impl FilePicker {
    pub(crate) fn reset(&mut self) {
        *self = Self::default();
        #[cfg(target_arch = "wasm32")]
        web::reset();
    }

    pub(crate) fn report(&mut self, action: &str, error: io::Error) {
        self.error = Some((format!("{action}. {error}"), Instant::now()));
    }

    pub(crate) fn confirm_save(&mut self, confirmation: SaveConfirmation) {
        self.save_toast = Some(SaveToast {
            confirmation,
            shown_at: None,
        });
    }

    /// Returns true on the first frame so the confirmation sound plays once.
    pub(crate) fn show_save_toast(&mut self, ctx: &egui::Context) -> bool {
        let Some(toast) = &mut self.save_toast else {
            return false;
        };
        let now = Instant::now();
        let first_frame = toast.shown_at.is_none();
        let shown_at = *toast.shown_at.get_or_insert(now);
        let elapsed = now.duration_since(shown_at);
        if elapsed >= SAVE_TOAST_DURATION {
            self.save_toast = None;
            return false;
        }
        ctx.request_repaint_after(SAVE_TOAST_DURATION - elapsed);

        let message = match toast.confirmation {
            SaveConfirmation::Saved => "Game saved",
            SaveConfirmation::Autosaved => "Game autosaved",
            #[cfg(target_arch = "wasm32")]
            SaveConfirmation::DownloadStarted => "Save download started",
        };
        // Leave room for the Begin Night button at the bottom right.
        let (inset, bottom) = if mobile::compact(ctx.content_rect()) {
            (mobile::INSET, mobile::INSET + 60.)
        } else {
            (HUD_INSET, HUD_INSET + 72.)
        };
        egui::Area::new(Id::new("save-confirmation"))
            .order(egui::Order::Tooltip)
            .interactable(false)
            .fade_in(false)
            .anchor(Align2::RIGHT_BOTTOM, [-inset, -bottom])
            .show(ctx, |view| {
                window_frame()
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .show(view, |view| {
                        view.horizontal(|view| {
                            let (icon, painter) =
                                view.allocate_painter(egui::vec2(14., 14.), egui::Sense::hover());
                            let center = icon.rect.center();
                            painter.add(egui::Shape::line(
                                vec![
                                    center + egui::vec2(-5., 0.),
                                    center + egui::vec2(-1., 4.),
                                    center + egui::vec2(6., -4.),
                                ],
                                egui::Stroke::new(1.8, Color32::from_rgb(150, 203, 140)),
                            ));
                            view.label(RichText::new(message).color(INK).size(15.).strong());
                        });
                    });
            });
        first_frame
    }

    pub(crate) fn show_error(&mut self, ctx: &egui::Context) {
        let Some((message, started)) = &self.error else {
            return;
        };
        if started.elapsed() > Duration::from_secs(8) {
            self.error = None;
            return;
        }
        egui::Area::new(Id::new("save-file-error"))
            .order(egui::Order::Foreground)
            .interactable(false)
            .anchor(Align2::CENTER_TOP, [0., 64.])
            .show(ctx, |view| {
                window_frame().show(view, |view| {
                    view.set_max_width((ctx.content_rect().width() - 64.).min(480.));
                    view.label(RichText::new(message).color(Color32::from_rgb(230, 150, 117)));
                });
            });
    }

    pub(crate) fn is_open(&self) -> bool {
        #[cfg(target_arch = "wasm32")]
        return self.pending.is_some();
        #[cfg(not(target_arch = "wasm32"))]
        false
    }

    pub(crate) fn save(&mut self, window: Entity, battle: &Battle) {
        self.error = None;
        #[cfg(not(target_arch = "wasm32"))]
        if let Err(error) = self.save_native(battle, |suggested| {
            let mut dialog = native_dialog(window, false)
                .set_file_name(suggested.file_name()?.to_string_lossy());
            if let Some(folder) = suggested.parent().filter(|folder| folder.is_absolute()) {
                dialog = dialog.set_directory(folder);
            }
            dialog.save_file()
        }) {
            self.report("Could not save game", error);
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = window;
            let name = self
                .name
                .clone()
                .unwrap_or_else(|| save::suggested_name(battle));
            match save::encode_binary(&name, battle) {
                Ok(bytes) => self.pending = Some(web::save(&name, &bytes, self.name.is_some())),
                Err(error) => self.report("Could not save game", error),
            }
        }
    }

    pub(crate) fn load(&mut self, window: Entity) -> Option<Battle> {
        self.error = None;
        #[cfg(not(target_arch = "wasm32"))]
        {
            let path = native_dialog(window, true).pick_file()?;
            match self.load_native(path) {
                Ok(battle) => Some(battle),
                Err(error) => {
                    self.report("Could not load game", error);
                    None
                }
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = window;
            self.pending = Some(web::load());
            None
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn save_native(
        &mut self,
        battle: &Battle,
        choose_path: impl FnOnce(&Path) -> Option<PathBuf>,
    ) -> io::Result<()> {
        let path = if let Some(path) = &self.path
            && !path
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("ron"))
        {
            path.clone()
        } else {
            let suggested = self.path.as_ref().map_or_else(
                || PathBuf::from(save::suggested_name(battle)),
                |path| path.with_extension(save::EXTENSION),
            );
            let Some(path) = choose_path(&suggested) else {
                return Ok(());
            };
            path
        };
        save::write_path(&path, battle)?;
        self.remember_path(path);
        self.confirm_save(SaveConfirmation::Saved);
        Ok(())
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn load_native(&mut self, path: PathBuf) -> io::Result<Battle> {
        let battle = save::load_path(&path)?;
        self.remember_path(path);
        Ok(battle)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn remember_path(&mut self, path: PathBuf) {
        self.path = Some(path).filter(|path| {
            !path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .is_some_and(save::is_default_title)
        });
    }

    #[cfg(target_arch = "wasm32")]
    pub(crate) fn remember_title(&mut self, title: &str) {
        self.reset();
        if let Some(title) = Path::new(title.trim())
            .file_name()
            .and_then(|name| name.to_str())
        {
            self.remember_name(&format!("{title}.{}", save::EXTENSION));
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn remember_name(&mut self, name: &str) {
        let path = Path::new(name);
        self.name = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .filter(|stem| !save::is_default_title(stem))
            .map(|stem| {
                if path
                    .extension()
                    .is_some_and(|extension| extension.eq_ignore_ascii_case(save::EXTENSION))
                {
                    name.to_owned()
                } else {
                    format!("{stem}.{}", save::EXTENSION)
                }
            });
    }

    #[cfg(target_arch = "wasm32")]
    pub(crate) fn poll(&mut self) -> Option<Battle> {
        use std::sync::mpsc::TryRecvError;

        let pending = self.pending.as_mut()?;
        let result = match pending.receiver.get().try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => {
                Err(io::Error::other("File picker closed unexpectedly"))
            }
        };
        let action = pending.action;
        self.pending = None;
        match result {
            Ok(Some(web::Selection::Saved {
                name,
                download_started,
            })) => {
                self.remember_name(&name);
                self.confirm_save(if download_started {
                    SaveConfirmation::DownloadStarted
                } else {
                    SaveConfirmation::Saved
                });
                None
            }
            Ok(Some(web::Selection::Loaded { name, battle })) => {
                self.remember_name(&name);
                Some(*battle)
            }
            Ok(None) => None,
            Err(error) => {
                self.report(action, error);
                None
            }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn native_dialog(window: Entity, loading: bool) -> rfd::FileDialog {
    let extensions: &[_] = if loading {
        &[save::EXTENSION, "ron"]
    } else {
        &[save::EXTENSION]
    };
    let mut dialog = rfd::FileDialog::new()
        .set_title(if loading { "Load Game" } else { "Save Game" })
        .add_filter("Outpost save files", extensions);
    if loading {
        dialog = dialog.add_filter("All files", &["*"]);
    }
    if let Ok(folder) = save::save_folder(loading) {
        dialog = dialog.set_directory(folder);
    }
    bevy::winit::WINIT_WINDOWS.with_borrow(|windows| {
        if let Some(parent) = windows.get_window(window) {
            dialog.set_parent(&**parent)
        } else {
            dialog
        }
    })
}

#[cfg(target_arch = "wasm32")]
mod web {
    use super::*;
    use bevy::platform::cell::SyncCell;
    use std::sync::mpsc::{self, Receiver};
    use wasm_bindgen::prelude::*;
    use wasm_bindgen_futures::{JsFuture, spawn_local};

    #[wasm_bindgen(module = "/web/save-files.js")]
    extern "C" {
        #[wasm_bindgen(js_name = pickSaveFile)]
        fn pick_save_file() -> js_sys::Promise;

        #[wasm_bindgen(js_name = saveGameFile)]
        fn save_game_file(name: &str, bytes: &[u8], reuse: bool) -> js_sys::Promise;

        #[wasm_bindgen(js_name = resetSaveFile)]
        pub(super) fn reset();
    }

    pub(super) enum Selection {
        Saved {
            name: String,
            download_started: bool,
        },
        Loaded {
            name: String,
            battle: Box<Battle>,
        },
    }

    pub(super) struct Pending {
        pub(super) action: &'static str,
        pub(super) receiver: SyncCell<Receiver<io::Result<Option<Selection>>>>,
    }

    fn begin(
        action: &'static str,
        promise: js_sys::Promise,
        finish: fn(JsValue) -> io::Result<Selection>,
    ) -> Pending {
        let (sender, receiver) = mpsc::channel();
        spawn_local(async move {
            let result = JsFuture::from(promise)
                .await
                .map_err(|error| io::Error::other(format!("{error:?}")))
                .and_then(|value| {
                    if value.is_null() || value.is_undefined() {
                        Ok(None)
                    } else {
                        finish(value).map(Some)
                    }
                });
            let _ = sender.send(result);
        });
        Pending {
            action,
            receiver: SyncCell::new(receiver),
        }
    }

    pub(super) fn save(name: &str, bytes: &[u8], reuse: bool) -> Pending {
        begin(
            "Could not save game",
            save_game_file(name, bytes, reuse),
            |result| {
                let result = js_sys::Array::from(&result);
                Ok(Selection::Saved {
                    name: file_name(&result.get(0))?,
                    download_started: result.get(1).is_truthy(),
                })
            },
        )
    }

    pub(super) fn load() -> Pending {
        begin("Could not load game", pick_save_file(), |file| {
            let file = js_sys::Array::from(&file);
            let name = file_name(&file.get(0))?;
            let battle = save::load_bytes(&js_sys::Uint8Array::new(&file.get(1)).to_vec())?;
            Ok(Selection::Loaded {
                name,
                battle: Box::new(battle),
            })
        })
    }

    fn file_name(value: &JsValue) -> io::Result<String> {
        value
            .as_string()
            .ok_or_else(|| io::Error::other("Missing filename"))
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn named_saves_reuse_the_same_file_after_saving_or_loading() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Road camp.outpost");
        let mut picker = FilePicker::default();
        let mut battle = Battle::new(true);
        picker
            .save_native(&battle, |suggested| {
                assert_eq!(suggested, Path::new("Outpost Day 1.outpost"));
                Some(path.clone())
            })
            .unwrap();
        assert!(matches!(
            picker.save_toast.take().unwrap().confirmation,
            SaveConfirmation::Saved
        ));

        battle.night = 2;
        picker.save_native(&battle, |_| unreachable!()).unwrap();
        assert!(picker.save_toast.is_some());
        assert_eq!(save::load_path(&path).unwrap().night, 2);

        picker.reset();
        let mut battle = picker.load_native(path.clone()).unwrap();
        assert!(picker.save_toast.is_none());
        battle.night = 3;
        picker.save_native(&battle, |_| unreachable!()).unwrap();
        assert_eq!(save::load_path(&path).unwrap().night, 3);
        assert_eq!(dir.path().read_dir().unwrap().count(), 1);
    }

    #[test]
    fn generated_save_names_follow_the_day_and_reset_between_campaigns() {
        let dir = tempfile::tempdir().unwrap();
        let mut picker = FilePicker::default();
        let mut battle = Battle::new(true);
        let default_path = dir.path().join("Outpost Day 1.outpost");
        save::write_path(&default_path, &battle).unwrap();
        picker.load_native(default_path).unwrap();
        battle.night = 2;
        picker
            .save_native(&battle, |suggested| {
                assert_eq!(suggested, Path::new("Outpost Day 2.outpost"));
                Some(dir.path().join("Road camp.outpost"))
            })
            .unwrap();

        picker.reset();
        picker
            .save_native(&Battle::new(true), |suggested| {
                assert_eq!(suggested, Path::new("Outpost Day 1.outpost"));
                None
            })
            .unwrap();
        assert!(picker.save_toast.is_none());

        let missing = dir.path().join("missing").join("Outpost.outpost");
        assert!(picker.save_native(&battle, |_| Some(missing)).is_err());
        assert!(picker.save_toast.is_none());
    }

    #[test]
    fn save_toast_stays_on_the_right_and_expires_after_two_seconds() {
        for size in [egui::vec2(1360., 850.), egui::vec2(300., 280.)] {
            let ctx = egui::Context::default();
            let mut picker = FilePicker::default();
            picker.confirm_save(SaveConfirmation::Saved);
            let frame = |picker: &mut FilePicker, play_sound| {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                        ..Default::default()
                    },
                    |_| assert_eq!(picker.show_save_toast(&ctx), play_sound),
                );
                output.textures_delta.clear();
                output
            };

            frame(&mut picker, true);
            let visible = frame(&mut picker, false);
            assert!(visible.shapes.iter().any(|clipped| {
                matches!(&clipped.shape, egui::Shape::Text(text)
                    if text.galley.text() == "Game saved"
                        && text.pos.x > size.x * 0.5
                        && text.pos.x + text.galley.size().x < size.x)
            }));

            picker.save_toast.as_mut().unwrap().shown_at =
                Some(Instant::now() - Duration::from_secs(2));
            let expired = frame(&mut picker, false);
            assert!(!expired.shapes.iter().any(|clipped| {
                matches!(&clipped.shape, egui::Shape::Text(text) if text.galley.text() == "Game saved")
            }));
            assert!(picker.save_toast.is_none());
        }
    }
}

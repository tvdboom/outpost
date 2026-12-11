use std::{io, time::Duration};

use bevy::{platform::time::Instant, prelude::Entity};
use bevy_egui::egui::{self, Align2, Color32, Id, RichText};

use crate::{combat::Battle, platform::save, ui::interface::window_frame};

#[derive(Default)]
pub(crate) struct FilePicker {
    error: Option<(String, Instant)>,
    #[cfg(target_arch = "wasm32")]
    pending: Option<web::Pending>,
}

impl FilePicker {
    pub(crate) fn report(&mut self, action: &str, error: io::Error) {
        self.error = Some((format!("{action}. {error}"), Instant::now()));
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
        if let Some(path) = native_dialog(window, false)
            .set_file_name(save::suggested_name(battle))
            .save_file()
            && let Err(error) = save::write_path(&path, battle)
        {
            self.report("Could not save game", error);
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = window;
            let name = save::suggested_name(battle);
            match save::encode_binary(&name, battle) {
                Ok(bytes) => self.pending = Some(web::save(&name, &bytes)),
                Err(error) => self.report("Could not save game", error),
            }
        }
    }

    pub(crate) fn load(&mut self, window: Entity) -> Option<Battle> {
        self.error = None;
        #[cfg(not(target_arch = "wasm32"))]
        {
            let path = native_dialog(window, true).pick_file()?;
            match save::load_path(&path) {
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
            Ok(battle) => battle,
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
        fn save_game_file(name: &str, bytes: &[u8]) -> js_sys::Promise;
    }

    pub(super) struct Pending {
        pub(super) action: &'static str,
        pub(super) receiver: SyncCell<Receiver<io::Result<Option<Battle>>>>,
    }

    fn begin(
        action: &'static str,
        promise: js_sys::Promise,
        finish: fn(JsValue) -> io::Result<Option<Battle>>,
    ) -> Pending {
        let (sender, receiver) = mpsc::channel();
        spawn_local(async move {
            let result = JsFuture::from(promise)
                .await
                .map_err(|error| io::Error::other(format!("{error:?}")))
                .and_then(finish);
            let _ = sender.send(result);
        });
        Pending {
            action,
            receiver: SyncCell::new(receiver),
        }
    }

    pub(super) fn save(name: &str, bytes: &[u8]) -> Pending {
        begin("Could not save game", save_game_file(name, bytes), |_| {
            Ok(None)
        })
    }

    pub(super) fn load() -> Pending {
        begin("Could not load game", pick_save_file(), |bytes| {
            if bytes.is_null() || bytes.is_undefined() {
                return Ok(None);
            }
            save::load_bytes(&js_sys::Uint8Array::new(&bytes).to_vec()).map(Some)
        })
    }
}

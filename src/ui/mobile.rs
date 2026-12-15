//! Layout rules shared by the HUD and the battlefield camera.
use bevy_egui::egui::Rect;

pub(crate) const INSET: f32 = 8.;
pub(crate) const TAP_HEIGHT: f32 = 44.;
pub(crate) const TOOLBAR_GAP: f32 = 8.;
pub(crate) const TOOLBAR_WIDTH: f32 = 2. * TAP_HEIGHT + TOOLBAR_GAP;
pub(crate) const TOOLBAR_BOTTOM: f32 = INSET + TAP_HEIGHT;
pub(crate) const STATUS_STACK_WIDTH: f32 = 580.;

pub(crate) fn compact(viewport: Rect) -> bool {
    compact_size(viewport.width(), viewport.height())
}

pub(crate) fn compact_size(width: f32, height: f32) -> bool {
    width < 720. || height < 540.
}

pub(crate) fn stack_status(viewport: Rect) -> bool {
    viewport.width() < STATUS_STACK_WIDTH
}

pub(crate) fn touch_device() -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        web_sys::window().is_some_and(|window| {
            window.navigator().max_touch_points() > 0
                && window
                    .match_media("(pointer: coarse)")
                    .ok()
                    .flatten()
                    .is_some_and(|query| query.matches())
        })
    }
    #[cfg(not(target_arch = "wasm32"))]
    false
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn sync_canvas_resolution(
    mut window: bevy::prelude::Single<&mut bevy::prelude::Window>,
    _main_thread: bevy::ecs::system::NonSendMarker,
) {
    let Some(container) = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id("field"))
    else {
        return;
    };
    let width = container.client_width() as f32;
    let height = container.client_height() as f32;
    // The parent reports CSS pixels, even when a browser resize event reports a
    // backing size that omits the device pixel ratio.
    if width > 0.
        && height > 0.
        && ((width - window.width()).abs() >= 1. || (height - window.height()).abs() >= 1.)
    {
        window.resolution.set(width, height);
    }
}

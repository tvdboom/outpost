use bevy::{ecs::system::NonSendMarker, prelude::*, window::PrimaryWindow, winit::WINIT_WINDOWS};
use winit::{
    dpi::{LogicalSize, PhysicalSize},
    platform::windows::{IconExtWindows, WindowExtWindows},
    window::Icon,
};

// Matches the icon group in scripts/outpost.rc.
const ICON_ID: u16 = 1;

pub fn apply(primary_window: Single<Entity, With<PrimaryWindow>>, _main_thread: NonSendMarker) {
    WINIT_WINDOWS.with_borrow(|windows| {
        let Some(window) = windows.get_window(*primary_window) else {
            return;
        };

        let icon = |size| {
            let size: PhysicalSize<u32> =
                LogicalSize::new(size, size).to_physical(window.scale_factor());
            Icon::from_resource(ICON_ID, Some(size))
        };

        match (icon(16), icon(32)) {
            (Ok(window_icon), Ok(taskbar_icon)) => {
                window.set_window_icon(Some(window_icon));
                window.set_taskbar_icon(Some(taskbar_icon));
            }
            (Err(error), _) | (_, Err(error)) => warn!("Could not load the Outpost icon: {error}"),
        }
    });
}

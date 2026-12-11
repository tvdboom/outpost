#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod lan;
pub(crate) mod save;
#[cfg(windows)]
pub(crate) mod window_icon;

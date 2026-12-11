#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;

#[cfg(target_arch = "wasm32")]
pub(crate) fn asset_path() -> String {
    "assets".to_owned()
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn asset_path() -> String {
    let exe = std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(|directory| directory.to_path_buf()));
    [
        std::env::current_dir().ok(),
        exe,
        Some(PathBuf::from(env!("CARGO_MANIFEST_DIR"))),
    ]
    .into_iter()
    .flatten()
    .map(|directory| directory.join("assets"))
    .find(|path| path.join("art/menu.jpg").is_file())
    .map_or_else(
        || "assets".to_owned(),
        |path| path.to_string_lossy().into_owned(),
    )
}

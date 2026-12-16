use std::{path::PathBuf, sync::LazyLock};

struct AssetRoot {
    directory: PathBuf,
    webp: bool,
}

static ASSETS: LazyLock<AssetRoot> = LazyLock::new(find_assets);

pub(crate) fn asset_path() -> String {
    ASSETS.directory.to_string_lossy().into_owned()
}

// Keep source names in the game and sprite generator. Packages use the same
// directory layout with a single WebP for each PNG or JPEG.
pub(crate) fn image_path(source: impl Into<PathBuf>) -> PathBuf {
    let mut path = source.into();
    if ASSETS.webp {
        path.set_extension("webp");
    }
    path
}

#[cfg(target_arch = "wasm32")]
fn find_assets() -> AssetRoot {
    AssetRoot {
        directory: "assets".into(),
        webp: true,
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn find_assets() -> AssetRoot {
    let exe = std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(|directory| directory.to_path_buf()));
    // A packaged executable should still use its own assets when launched from the checkout.
    for root in [
        exe,
        std::env::current_dir().ok(),
        Some(PathBuf::from(env!("CARGO_MANIFEST_DIR"))),
    ]
    .into_iter()
    .flatten()
    {
        let directory = root.join("assets");
        let webp = directory.join("art/menu.webp").is_file();
        if webp || directory.join("art/menu.jpg").is_file() {
            return AssetRoot { directory, webp };
        }
    }
    AssetRoot {
        directory: "assets".into(),
        webp: false,
    }
}

//! Stage runtime files for both native and web archives, without modifying source art.

use std::{
    env,
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
    thread,
};

use walkdir::WalkDir;

const QUALITY: f32 = 82.;

fn main() -> io::Result<()> {
    let mut args = env::args_os().skip(1);
    let (stage, check) = match (args.next(), args.next(), args.next()) {
        (Some(path), None, None) => (PathBuf::from(path), false),
        (Some(path), Some(flag), None) if flag == "--check" => (PathBuf::from(path), true),
        _ => return Err(io::Error::other("usage: package-assets STAGE [--check]")),
    };
    let output = stage.join("assets");
    // Packaging always provides a new staging directory. Never merge with stale files.
    fs::create_dir(&output)?;
    let mut images = Vec::new();
    for entry in WalkDir::new("assets").min_depth(1) {
        let entry = entry?;
        let source = entry.path();
        let relative = source.strip_prefix("assets").unwrap();
        let destination = output.join(relative);
        if entry.file_type().is_dir() {
            fs::create_dir(destination)?;
        } else if !entry.file_type().is_file() {
            return Err(io::Error::other(format!(
                "unexpected asset: {}",
                source.display()
            )));
        } else if relative == Path::new("art/hive/brood-atlas.png") {
            // Only the sprite generator reads the original atlas.
            continue;
        } else if matches!(
            source.extension().and_then(|s| s.to_str()),
            Some("png" | "jpg" | "jpeg")
        ) {
            images.push((source.to_owned(), destination.with_extension("webp")));
        } else {
            fs::copy(source, destination)?;
        }
    }

    // Several atlases decode to over 50 MiB each. Bound simultaneous encodes.
    encode_images(&images, check)?;

    // Leave the gallery in the repository and keep the player guide usable offline.
    let mut guide = File::create_new(stage.join("README.md"))?;
    for line in fs::read_to_string("README.md")?.lines() {
        if !line.contains("src=\"scenery/") {
            writeln!(guide, "{line}")?;
        }
    }
    println!("Packaged {} WebP images at quality {QUALITY}", images.len());
    Ok(())
}

fn encode_images(images: &[(PathBuf, PathBuf)], check: bool) -> io::Result<()> {
    let jobs = thread::available_parallelism()?.get().min(6);
    thread::scope(|scope| {
        let mut workers = Vec::new();
        for index in 0..jobs {
            let batch = images.iter().skip(index).step_by(jobs);
            workers.push(scope.spawn(move || {
                for (source, destination) in batch {
                    encode(source, destination, check).map_err(|error| {
                        io::Error::other(format!("{}: {error}", source.display()))
                    })?;
                }
                Ok::<_, io::Error>(())
            }));
        }
        for worker in workers {
            worker.join().unwrap()?;
        }
        Ok(())
    })
}

fn encode(source: &Path, destination: &Path, check: bool) -> io::Result<()> {
    let image = image::open(source).map_err(io::Error::other)?.into_rgba8();
    let (width, height) = image.dimensions();
    let mut config =
        webp::WebPConfig::new().map_err(|_| io::Error::other("WebP configuration failed"))?;
    config.quality = QUALITY;
    // Method 6 makes lossless alpha compression many times slower on large atlases.
    config.method = if image.pixels().any(|pixel| pixel[3] < 255) {
        5
    } else {
        6
    };
    let encoded = webp::Encoder::from_rgba(&image, width, height)
        .encode_advanced(&config)
        .map_err(|error| io::Error::other(format!("WebP encoding failed: {error:?}")))?;
    // Reject colliding source names, e.g. both menu.png and menu.jpg.
    File::create_new(destination)?.write_all(&encoded)?;
    if check {
        // Use the same decoder as Bevy. Sprite layouts and silhouettes must stay exact.
        let decoded = image::open(destination)
            .map_err(io::Error::other)?
            .into_rgba8();
        if decoded.dimensions() != (width, height)
            || image
                .pixels()
                .zip(decoded.pixels())
                .any(|(a, b)| a[3] != b[3])
        {
            return Err(io::Error::other("WebP dimensions or alpha changed"));
        }
    }
    Ok(())
}

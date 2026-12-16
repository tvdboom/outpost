//! Builds the infantry and Hive sprite sheets and the soil and debris used during emergence.

#[path = "../src/hive/animation.rs"]
mod animation;
#[path = "assets/brood.rs"]
mod brood;
#[path = "assets/colony_brood.rs"]
mod colony_brood;
#[path = "assets/colony_worker.rs"]
mod colony_worker;
#[path = "assets/ground.rs"]
mod ground;
#[path = "assets/infantry.rs"]
mod infantry;
#[path = "assets/legs.rs"]
mod legs;
#[path = "assets/pixels.rs"]
mod pixels;
#[path = "assets/rigs.rs"]
mod rigs;

use std::{
    env,
    error::Error,
    fs::File,
    io::BufWriter,
    path::{Path, PathBuf},
    process::ExitCode,
};

use image::{ExtendedColorType, ImageEncoder, RgbaImage, codecs::png};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(Default)]
struct Options {
    check: bool,
    force: bool,
    colony_brood_only: bool,
    review: Option<PathBuf>,
}

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("Asset build failed: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<bool> {
    let mut args = env::args_os().skip(1);
    let mut options = Options::default();
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--check") => options.check = true,
            Some("--force") => options.force = true,
            Some("--colony-brood-only") => options.colony_brood_only = true,
            Some("--review") => {
                options.review = Some(args.next().ok_or("--review requires a directory")?.into());
            }
            Some("--help" | "-h") => {
                println!(
                    "Usage: build-assets [--check | --force] [--colony-brood-only] [--review DIRECTORY]"
                );
                return Ok(true);
            }
            _ => return Err(format!("Unknown option: {}", arg.to_string_lossy()).into()),
        }
    }
    if options.check && options.force {
        return Err("--check and --force are mutually exclusive".into());
    }

    let art = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/art");
    let colony_brood_current = colony_brood::build(&art.join("hive"), &options)?;
    if options.colony_brood_only {
        return Ok(colony_brood_current);
    }
    let brood_current = brood::build(&art.join("hive"), &options)?;
    let worker_current = colony_worker::build(&art.join("hive"), &options)?;
    let ground_current = ground::build(&art, &options)?;
    let infantry_current = infantry::build(&art, &options)?;
    Ok(colony_brood_current
        && brood_current
        && worker_current
        && ground_current
        && infantry_current)
}

fn update(image: &RgbaImage, path: &Path, options: &Options) -> Result<bool> {
    if !options.force
        && let Ok(previous) = image::open(path)
        && previous.width() == image.width()
        && previous.height() == image.height()
        && previous
            .into_rgba8()
            .pixels()
            .zip(image.pixels())
            .all(|(a, b)| {
                // Allow a byte of platform rounding per channel. Compare larger RGB differences
                // after applying alpha so nearly transparent pixels can still match.
                a.0[3].abs_diff(b.0[3]) <= 1
                    && (0..3).all(|c| {
                        a.0[c].abs_diff(b.0[c]) <= 1 || {
                            let a = u16::from(a.0[c]) * u16::from(a.0[3]);
                            let b = u16::from(b.0[c]) * u16::from(b.0[3]);
                            a.abs_diff(b) <= 255
                        }
                    })
            })
    {
        return Ok(true);
    }
    if options.check {
        eprintln!("Missing or out of date: {}", path.display());
        return Ok(false);
    }
    let writer = BufWriter::new(File::create(path)?);
    png::PngEncoder::new_with_quality(
        writer,
        png::CompressionType::Best,
        png::FilterType::Adaptive,
    )
    .write_image(
        image,
        image.width(),
        image.height(),
        ExtendedColorType::Rgba8,
    )?;
    println!("Wrote {}", path.display());
    Ok(true)
}

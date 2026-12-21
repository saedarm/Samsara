//! `samsara --bake-presets` (native only)
//!
//! The built-in presets ship with precomputed `assignments.json` files that were
//! solved against whatever target face was compiled in at the time. After swapping
//! `src/app/calculate/target256.png`, run this once to re-solve every folder in
//! `./presets/` against the new target, then rebuild so the new files get embedded.

use std::path::Path;
use std::sync::{Arc, atomic::AtomicBool};

use uuid::Uuid;

use crate::app::calculate::{self, ProgressMsg, util::GenerationSettings};
use crate::app::preset::{Preset, UnprocessedPreset};

pub fn bake_presets(presets_dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let mut dirs: Vec<_> = std::fs::read_dir(presets_dir)?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.join("source.png").exists())
        .collect();
    dirs.sort();

    if dirs.is_empty() {
        return Err(format!(
            "no preset folders with a source.png found in {}",
            presets_dir.display()
        )
        .into());
    }

    for dir in dirs {
        let name = dir.file_name().unwrap().to_string_lossy().to_string();
        println!("baking {name}...");

        let source = image::open(dir.join("source.png"))?.to_rgb8();
        let settings = GenerationSettings::default(Uuid::new_v4(), name.clone());
        let unprocessed = UnprocessedPreset {
            name: name.clone(),
            width: source.width(),
            height: source.height(),
            source_img: source.into_raw(),
        };

        let mut result: Option<Preset> = None;
        let mut error: Option<String> = None;
        let mut last_pct = -1;
        let mut sink = |msg: ProgressMsg| match msg {
            ProgressMsg::Progress(p) => {
                let pct = (p * 100.0) as i32;
                if pct / 10 != last_pct / 10 {
                    println!("  {pct}%");
                    last_pct = pct;
                }
            }
            ProgressMsg::Done(preset) => result = Some(preset),
            ProgressMsg::Error(e) => error = Some(e),
            _ => {}
        };
        calculate::process(
            unprocessed,
            settings.clone(),
            &mut sink,
            Arc::new(AtomicBool::new(false)),
        )?;

        if let Some(e) = error {
            return Err(format!("{name}: {e}").into());
        }
        let preset = result.ok_or_else(|| format!("{name}: generation finished without a result"))?;
        let side = preset.inner.width;

        // source.png is overwritten with the cropped/resized source so it lines up
        // with the assignments exactly.
        let source_img: image::RgbImage =
            image::ImageBuffer::from_vec(side, side, preset.inner.source_img.clone()).unwrap();
        source_img.save(dir.join("source.png"))?;

        let mut output = image::RgbImage::new(side, side);
        for (target_idx, &source_idx) in preset.assignments.iter().enumerate() {
            let px = *source_img.get_pixel(source_idx as u32 % side, source_idx as u32 / side);
            output.put_pixel(target_idx as u32 % side, target_idx as u32 / side, px);
        }
        output.save(dir.join("output.png"))?;

        let (target, _) = settings.get_target()?;
        target.save(dir.join("target.png"))?;

        let json = format!(
            "[{}]",
            preset
                .assignments
                .iter()
                .map(|a| a.to_string())
                .collect::<Vec<_>>()
                .join(",")
        );
        std::fs::write(dir.join("assignments.json"), json)?;
        println!("  done -> {}", dir.display());
    }

    println!(
        "\nall presets baked. rebuild (cargo run --release) so the new files are embedded.\n\
         new folders also need adding to include_presets! at the bottom of src/app.rs."
    );
    Ok(())
}

/// `samsara --set-target <photo> [--flat]`
///
/// Center-crops `photo` to a square, writes it as the compiled-in target
/// (`src/app/calculate/target256.png`) and writes a matching weights mask
/// (`weights256.png`). The default mask is a soft head-shaped oval: white
/// (matters most) over the face, fading to dark at the edges. `--flat` writes
/// an all-white mask instead, so every pixel counts the same.
pub fn set_target(photo: &Path, flat: bool) -> Result<(), Box<dyn std::error::Error>> {
    const SIDE: u32 = 256;
    let out_dir = Path::new("src/app/calculate");
    if !out_dir.exists() {
        return Err("run this from the repo root (src/app/calculate not found)".into());
    }

    let img = image::open(photo)?.to_rgb8();
    let side = img.width().min(img.height());
    let x0 = (img.width() - side) / 2;
    let y0 = (img.height() - side) / 2;
    let square = image::imageops::crop_imm(&img, x0, y0, side, side).to_image();
    let target =
        image::imageops::resize(&square, SIDE, SIDE, image::imageops::FilterType::Lanczos3);
    target.save(out_dir.join("target256.png"))?;

    let weights = image::RgbImage::from_fn(SIDE, SIDE, |x, y| {
        if flat {
            return image::Rgb([255, 255, 255]);
        }
        // head oval, slightly above center, plus a dimmer band for neck/shoulders
        let (cx, cy, rx, ry) = (128.0, 116.0, 92.0, 112.0);
        let dx = (x as f32 - cx) / rx;
        let dy = (y as f32 - cy) / ry;
        let d = (dx * dx + dy * dy).sqrt(); // 1.0 = edge of the oval
        let head = (1.0 - (d - 0.85) / 0.35).clamp(0.0, 1.0);
        let shoulders = if y > 200 { 0.45 } else { 0.0 };
        let v = (head.max(shoulders) * 255.0) as u8;
        image::Rgb([v, v, v])
    });
    weights.save(out_dir.join("weights256.png"))?;

    println!(
        "wrote {}/target256.png and weights256.png{}.\n\
         next: cargo run --release -- --bake-presets, then cargo run --release",
        out_dir.display(),
        if flat { " (flat)" } else { "" }
    );
    Ok(())
}

//! Draw the pictures of the Plymouth theme `niwoe` from the tokens
//! (`niwoe_scene::boot_images`).
//!
//!   cargo run -p niwoe-scene --example plymouth-images [-- [--shapes] OUT_DIR]
//!
//! Writes `*.png` and `*@2x.png` into OUT_DIR, by default
//! `system/plymouth/niwoe`. The lines of text need Inter Regular through
//! fontconfig (Void: `font-inter`); the example refuses to draw them with
//! another face. Draw them in Void (the build container with
//! `font-inter`), so they carry Void's FreeType and Inter. With `--shapes`
//! it writes only the pictures without text (bar, pill, dot, wordmark),
//! which need no font and come out the same on every machine.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use niwoe_freetype::fontconfig;
use niwoe_scene::boot_images::{file_name, shapes, square_shapes, texts, SCALES, SQUARE};

/// The bytes of `pattern`'s face, only when fontconfig found a file of
/// Inter in `style` (not a substitute, not another weight).
fn inter(pattern: &str, style: &str) -> Result<Vec<u8>, String> {
    let path =
        fontconfig::resolve(pattern).ok_or(format!("{pattern}: fontconfig found nothing"))?;
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    if !(name.starts_with("Inter") && name.contains(style)) {
        return Err(format!(
            "{pattern}: found {}, not Inter {style} (font-inter)",
            path.display()
        ));
    }
    println!("{pattern}: {}", path.display());
    fontconfig::load(pattern).ok_or(format!("{}: unreadable", path.display()))
}

fn run(out: &Path, with_texts: bool) -> Result<(), String> {
    if with_texts {
        let ui = inter("Inter:weight=regular", "Regular")?;
        if !niwoe_ui::set_ui_font(&ui) {
            return Err("Inter Regular does not open".into());
        }
    }
    let square = out.join(SQUARE);
    std::fs::create_dir_all(&square).map_err(|e| format!("{}: {e}", square.display()))?;
    for scale in SCALES {
        let texts = if with_texts { texts(scale) } else { Vec::new() };
        let round = shapes(scale).into_iter().chain(texts).map(|p| (out, p));
        let pictures = round.chain(square_shapes(scale).into_iter().map(|p| (&*square, p)));
        for (dir, (stem, picture)) in pictures {
            let path = dir.join(file_name(stem, scale));
            let png = picture.encode_png().map_err(|e| format!("{stem}: {e}"))?;
            std::fs::write(&path, png).map_err(|e| format!("{}: {e}", path.display()))?;
            println!(
                "{} {}x{}",
                path.display(),
                picture.width(),
                picture.height()
            );
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    let mut args: Vec<_> = std::env::args_os().skip(1).collect();
    let shapes_only = args.first().is_some_and(|a| a == "--shapes");
    if shapes_only {
        args.remove(0);
    }
    let out = args
        .into_iter()
        .next()
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../system/plymouth/niwoe")
        });
    match run(&out, !shapes_only) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("plymouth-images: {error}");
            ExitCode::FAILURE
        }
    }
}

//! Draw the pictures of the Plymouth theme `niwoe` from the tokens
//! (`niwoe_scene::boot_images`).
//!
//!   cargo run -p niwoe-scene --example plymouth-images [-- OUT_DIR]
//!
//! Writes `*.png` and `*@2x.png` into OUT_DIR, by default
//! `system/plymouth/niwoe`. Needs Inter SemiBold and Inter Regular through
//! fontconfig (Void: `font-inter`) and refuses to draw with another face.
//! Draw the shipped pictures in Void (the build container with
//! `font-inter`), so they carry Void's FreeType and Inter.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use niwoe_freetype::{fontconfig, Font};
use niwoe_scene::boot_images::{file_name, shapes, texts, SCALES};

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

fn run(out: &Path) -> Result<(), String> {
    let mark = inter(niwoe_tokens::Boot::DEFAULT.wordmark_family, "SemiBold")?;
    let ui = inter("Inter:weight=regular", "Regular")?;
    if !niwoe_ui::set_ui_font(&ui) {
        return Err("Inter Regular does not open".into());
    }
    let mut face = Font::from_bytes(mark).ok_or("Inter SemiBold does not open")?;
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    for scale in SCALES {
        let pictures = shapes(scale)
            .into_iter()
            .chain(texts(scale, Some(&mut face)));
        for (stem, picture) in pictures {
            let path = out.join(file_name(stem, scale));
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
    let out = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../system/plymouth/niwoe")
        });
    match run(&out) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("plymouth-images: {error}");
            ExitCode::FAILURE
        }
    }
}

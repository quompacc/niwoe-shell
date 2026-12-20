//! The shipped pictures of the Plymouth theme against the generator.
//!
//! The shapes need no font: they must match byte for byte. The pictures
//! with text depend on the font files and FreeType of the machine that
//! drew them (Void, `font-inter`); another machine, or one without Inter,
//! draws other pixels. For them the test checks what the tokens decide:
//! the colour, the cut to the ink, the scales, and, where Inter is
//! installed, the wordmark's size.

use super::*;
use std::path::PathBuf;

fn shipped_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../system/plymouth/niwoe")
}

fn shipped(stem: &str, scale: u32) -> Pixmap {
    let path = shipped_dir().join(file_name(stem, scale));
    Pixmap::load_png(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[test]
fn the_shapes_are_the_shipped_ones_byte_for_byte() {
    for scale in SCALES {
        let made = shapes(scale);
        assert_eq!(made.len(), 4);
        for (stem, picture) in made {
            let path = shipped_dir().join(file_name(stem, scale));
            let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            assert!(
                picture.encode_png().unwrap() == bytes,
                "{} differs from the generator: run `cargo run -p niwoe-scene --example \
                 plymouth-images` (in Void with font-inter)",
                path.display()
            );
        }
    }
}

/// Every well covered pixel has `color`, and the first and last column and
/// row carry ink.
fn assert_ink(stem: &str, picture: &Pixmap, color: Color) {
    let (w, h) = (picture.width(), picture.height());
    let mut columns = vec![false; w as usize];
    let mut rows = vec![false; h as usize];
    for y in 0..h {
        for x in 0..w {
            let px = picture.pixel(x, y).unwrap().demultiply();
            if px.alpha() == 0 {
                continue;
            }
            columns[x as usize] = true;
            rows[y as usize] = true;
            if px.alpha() >= 200 {
                for (got, want) in [
                    (px.red(), color.r),
                    (px.green(), color.g),
                    (px.blue(), color.b),
                ] {
                    assert!(
                        got.abs_diff(want) <= 3,
                        "{stem}: colour {got} at {x},{y}, token {want}"
                    );
                }
            }
        }
    }
    assert!(rows.iter().any(|&r| r), "{stem}: no ink");
    if stem == "wordmark" {
        // Cut to the ink: the login centres the ink, Plymouth the picture.
        assert!(columns[0] && columns[w as usize - 1], "{stem}: not cut");
        assert!(rows[0] && rows[h as usize - 1], "{stem}: not cut");
    }
}

#[test]
fn the_shipped_text_pictures_follow_the_tokens() {
    let boot = Boot::DEFAULT;
    for (stem, color) in [
        ("wordmark", boot.wordmark_color()),
        ("encrypted", Boot::PALETTE.text_dim),
        ("shutdown", Boot::PALETTE.text_dim),
        ("reboot", Boot::PALETTE.text_dim),
    ] {
        let one = shipped(stem, 1);
        let two = shipped(stem, 2);
        assert_ink(stem, &one, color);
        assert_ink(stem, &two, color);
        // @2x is the same picture at twice the size.
        for (a, b) in [(one.width(), two.width()), (one.height(), two.height())] {
            assert!((2 * a).abs_diff(b) <= 3, "{stem}: {a} and {b} at @2x");
        }
    }
    // The wordmark: capitals with wide tracking, about the cap height high.
    let mark = shipped("wordmark", 1);
    assert!(mark.height() < boot.wordmark_size as u32);
    assert!(mark.width() > 5 * mark.height());
    // The lines in their line box (about 1.5 times the size).
    let line = shipped("encrypted", 1);
    let size = LockScreen::DEFAULT.line_size;
    assert!((size * 1.2..size * 1.8).contains(&(line.height() as f32)));
}

#[test]
fn where_inter_is_installed_the_wordmark_has_the_shipped_size() {
    let Some(mut face) =
        niwoe_freetype::fontconfig::load(Boot::DEFAULT.wordmark_family).and_then(Font::from_bytes)
    else {
        eprintln!("Inter SemiBold not installed: wordmark size not compared");
        return;
    };
    for scale in SCALES {
        let made = crate::wordmark::render(
            Some(&mut face),
            Boot::DEFAULT.wordmark_size * scale as f32,
            Boot::DEFAULT.wordmark_color(),
        )
        .unwrap();
        let shipped = shipped("wordmark", scale);
        assert!(made.width().abs_diff(shipped.width()) <= 1);
        assert!(made.height().abs_diff(shipped.height()) <= 1);
    }
}

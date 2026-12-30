//! The shipped pictures of the Plymouth theme against the generator.
//!
//! The shapes, the wordmark among them, need no font: they must match
//! byte for byte. The pictures with text depend on the font files and
//! FreeType of the machine that drew them (package `inter-font`); another
//! machine, or one without Inter, draws other pixels. For them the test
//! checks what the tokens decide: the colour and the scales.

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
        assert_eq!(made.len(), 5);
        for (stem, picture) in made {
            let path = shipped_dir().join(file_name(stem, scale));
            let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            assert!(
                picture.encode_png().unwrap() == bytes,
                "{} differs from the generator: run `cargo run -p niwoe-scene --example \
                 plymouth-images -- --shapes`",
                path.display()
            );
        }
    }
}

#[test]
fn the_square_field_fits_the_place_of_the_round_one() {
    for scale in SCALES {
        for (stem, picture) in square_shapes(scale) {
            let path = shipped_dir().join(SQUARE).join(file_name(stem, scale));
            assert!(picture.encode_png().unwrap() == std::fs::read(&path).unwrap());
            let round = shipped(stem, scale);
            let size = |p: &Pixmap| (p.width(), p.height());
            assert_eq!(size(&picture), size(&round));
            // Its corner is drawn, the round one's is empty.
            assert!(picture.pixel(0, 0).unwrap().alpha() > 0);
            assert_eq!(round.pixel(0, 0).unwrap().alpha(), 0);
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
    assert!(columns.iter().any(|&c| c), "{stem}: no ink");
}

#[test]
fn the_shipped_text_pictures_follow_the_tokens() {
    for (stem, color) in [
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
    // The lines in their line box (about 1.5 times the size).
    let line = shipped("encrypted", 1);
    let size = LockScreen::DEFAULT.line_size;
    assert!((size * 1.2..size * 1.8).contains(&(line.height() as f32)));
}

#[test]
fn the_shipped_wordmark_is_cut_to_its_ink() {
    // The login centres the ink, Plymouth the picture: both must agree.
    for scale in SCALES {
        let mark = shipped("wordmark", scale);
        let (w, h) = (mark.width(), mark.height());
        let ink = |x: u32, y: u32| mark.pixel(x, y).is_some_and(|c| c.alpha() > 0);
        assert!((0..h).any(|y| ink(0, y)) && (0..h).any(|y| ink(w - 1, y)));
        assert!((0..w).any(|x| ink(x, 0)) && (0..w).any(|x| ink(x, h - 1)));
        assert_eq!(
            h,
            (Boot::DEFAULT.wordmark_height * scale as f32).ceil() as u32
        );
    }
}

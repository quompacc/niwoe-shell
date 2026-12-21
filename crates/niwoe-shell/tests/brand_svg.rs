//! The brand as `niwoe_ui::brand` draws it from the tokens, against the
//! user's SVG originals in `assets/brand` drawn by resvg: same place, same
//! size, same colours, at the sizes the system uses.
//!
//! Print the numbers with
//! `cargo test -p niwoe-shell --test brand_svg -- --nocapture`; with
//! `NIWOE_BRAND_PNG_DIR` set, both pictures are written there.

use niwoe_tokens::brand::{Brand, BrandColors, Mark};
use resvg::{tiny_skia, usvg};
use tiny_skia::Pixmap;

fn original(name: &str) -> usvg::Tree {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/brand/").to_string() + name;
    let data = std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    usvg::Tree::from_data(&data, &usvg::Options::default()).unwrap()
}

/// Largest and mean difference over all channels of premultiplied RGBA.
fn difference(a: &Pixmap, b: &Pixmap) -> (u8, f64) {
    let (mut max, mut sum) = (0u8, 0u64);
    for (x, y) in a.data().iter().zip(b.data()) {
        let d = x.abs_diff(*y);
        max = max.max(d);
        sum += u64::from(d);
    }
    (max, sum as f64 / a.data().len() as f64)
}

/// Both drawings of the view box `width` pixels wide.
fn both(svg: &usvg::Tree, mark: &Mark, colors: BrandColors, width: f32) -> (Pixmap, Pixmap) {
    let [_, _, vw, vh] = mark.view_box;
    let (w, h) = (width.ceil() as u32, (width * vh / vw).ceil() as u32);
    let transform = niwoe_ui::brand::box_transform(mark, 0.0, 0.0, width);
    let mut ours = Pixmap::new(w, h).unwrap();
    niwoe_ui::brand::paint_mark(&mut ours.as_mut(), mark, colors, transform);
    let mut theirs = Pixmap::new(w, h).unwrap();
    let s = width / svg.size().width();
    resvg::render(
        svg,
        tiny_skia::Transform::from_scale(s, s),
        &mut theirs.as_mut(),
    );
    (ours, theirs)
}

#[test]
fn the_brand_matches_the_originals() {
    let cases = [
        (
            "niwoe_schriftzug_dunkel.svg",
            Brand::WORDMARK,
            BrandColors::DARK,
        ),
        (
            "niwoe_schriftzug_hell.svg",
            Brand::WORDMARK,
            BrandColors::LIGHT,
        ),
        ("niwoe_symbol_dunkel.svg", Brand::SYMBOL, BrandColors::DARK),
        ("niwoe_symbol_hell.svg", Brand::SYMBOL, BrandColors::LIGHT),
        (
            "niwoe_symbol_klein_dunkel.svg",
            Brand::SYMBOL_SMALL,
            BrandColors::DARK,
        ),
        (
            "niwoe_symbol_klein_hell.svg",
            Brand::SYMBOL_SMALL,
            BrandColors::LIGHT,
        ),
    ];
    for (name, mark, colors) in cases {
        let svg = original(name);
        let [_, _, vw, _] = mark.view_box;
        assert_eq!(svg.size().width(), vw, "{name}: view box");
        let widths: &[f32] = if mark == Brand::SYMBOL_SMALL {
            &[16.0, 24.0, 32.0]
        } else if mark == Brand::SYMBOL {
            &[32.0, 64.0, 256.0]
        } else {
            &[85.0, 190.0, 380.0, 636.0]
        };
        for &width in widths {
            let (ours, theirs) = both(&svg, &mark, colors, width);
            let (max, mean) = difference(&ours, &theirs);
            if let Some(dir) = std::env::var_os("NIWOE_BRAND_PNG_DIR") {
                let dir = std::path::PathBuf::from(dir);
                ours.save_png(dir.join(format!("{name}-{width}-ours.png")))
                    .unwrap();
                theirs
                    .save_png(dir.join(format!("{name}-{width}-svg.png")))
                    .unwrap();
            }
            println!("{name} {width}px: largest {max}/255, mean {mean:.3}/255");
            // Both draw with tiny-skia and build the circle from the same
            // four arcs: the pictures are the same.
            assert!(max <= 1, "{name} at {width}: {max}, {mean}");
        }
    }
}

use std::sync::Arc;

use super::*;
use crate::files::preview::Preview;
use crate::ui::content::Mode;
use crate::ui::dialog::tests::{previews as pictures, sample};
use crate::ui::dialog_keys::{Key, Mods};

/// A picture with a light frame and a dark middle, as a stand-in photo.
fn picture(w: u32, h: u32) -> Arc<tiny_skia::Pixmap> {
    let mut p = tiny_skia::Pixmap::new(w, h).unwrap();
    // guard:allow: test picture, not drawing code
    p.fill(tiny_skia::Color::from_rgba8(70, 120, 180, 255));
    Arc::new(p)
}

fn with_previews(mode: Mode, text: bool) -> Dialog {
    let mut d = sample(false);
    d.set_mode(mode);
    d.browser.click(3, false, false);
    d.after_choice();
    let dir = d.browser.dir.clone();
    let (facts, tile) = (d.facts_px(), d.tile_px());
    for vis in 0..d.browser.visible.len() {
        let e = d.browser.entry(vis).unwrap().clone();
        let k = key(&dir, &e);
        let shown = if text {
            Preview::Text {
                head: vec![
                    "# Umzug".into(),
                    String::new().into(),
                    "- Strom ummelden".into(),
                ]
                .into(),
                lines: Some(48),
            }
        } else {
            Preview::Image {
                image: picture(180, 240),
                width: 1240,
                height: 1754,
            }
        };
        d.previews.arrived(k, facts, shown.clone());
        d.previews.arrived(k, tile, shown);
    }
    d.refresh_texts();
    d
}

#[test]
fn the_facts_name_the_size_of_a_picture_and_the_lines_of_a_text() {
    let d = with_previews(Mode::List, false);
    assert!(d
        .texts
        .facts
        .iter()
        .any(|(l, v)| *l == "Abmessungen" && v == "1240 × 1754 px"));
    let d = with_previews(Mode::List, true);
    assert!(d.texts.facts[0].1.ends_with("48 Zeilen"));
}

#[test]
fn large_pictures_are_limited_by_their_size() {
    let mut p = Previews::default();
    for key in 0..40 {
        p.arrived(
            key,
            2000,
            Preview::Image {
                image: picture(2000, 2000),
                width: 1,
                height: 1,
            },
        );
    }
    let sum: usize = p.held.values().map(|(p, _)| bytes(p.as_ref())).sum();
    assert!(sum <= MAX_BYTES, "{sum}");
    assert!(p.get(39, 2000).is_some() && p.get(38, 2000).is_some());
    assert!(p.get(0, 2000).is_none());
}

#[test]
fn a_new_listing_asks_again_for_what_never_came() {
    let mut p = Previews::default();
    p.listing(1);
    assert!(p.want(7, 100));
    assert!(!p.want(7, 100));
    p.arrived(8, 100, Preview::None);
    p.listing(2);
    assert!(p.want(7, 100));
    assert!(!p.want(8, 100));
}

#[test]
fn space_opens_and_closes_the_large_view() {
    let mut d = with_previews(Mode::List, false);
    d.key(Key::Space, Mods::default(), " ");
    assert!(d.quick);
    let wants = d.wanted();
    assert!(wants.iter().any(|w| w.px == d.quick_px()));
    d.key(Key::Escape, Mods::default(), "");
    assert!(!d.quick);
}

#[test]
fn preview_pictures() {
    pictures("vorschau-bild", || with_previews(Mode::List, false));
    pictures("vorschau-text", || with_previews(Mode::List, true));
    pictures("vorschau-raster", || with_previews(Mode::Grid, false));
    pictures("vorschau-gross", || {
        let mut d = with_previews(Mode::Grid, false);
        d.quick = true;
        let (k, px) = {
            let e = d.browser.focused().unwrap();
            (key(&d.browser.dir, e), d.quick_px())
        };
        d.previews.arrived(
            k,
            px,
            Preview::Image {
                image: picture(px * 3 / 4, px),
                width: 1240,
                height: 1754,
            },
        );
        d
    });
}

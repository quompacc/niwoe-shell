//! Pictures of the window, for looking at: `NIWOE_FILES_PREVIEW=<folder>
//! cargo test -p niwoe-files preview`. Without the variable it only draws.

use std::sync::Arc;

use niwoe_folder::held::key;
use niwoe_folder::preview::Preview;
use niwoe_scene::keys::Mods;
use niwoe_tokens::{FileDialog, Files};

use super::app::App;
use super::app_tests::app;
use super::layout::Target;
use super::menu::Menu;
use super::render::{render, Frame, Scratch};
use crate::settings::Settings;

fn photo(i: u8) -> Preview {
    let mut image = tiny_skia::Pixmap::new(360, if i == 1 { 480 } else { 240 }).unwrap();
    let (w, h) = (image.width() as usize, image.height() as usize);
    for (n, px) in image
        .data_mut()
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .enumerate()
    {
        let (x, y) = (n % w, n / w);
        let hill = h * 6 / 10 - (x * (usize::from(i) + 2) / 7) % (h / 3);
        let v = if y > hill { 60 } else { 210 - (y / 4) as u8 };
        px.copy_from_slice(&[v / (i + 1), v / 2 + 30 * i, v, 255]);
    }
    Preview::Image {
        image: Arc::new(image),
        width: 6000,
        height: 4000,
    }
}

fn with_photos(app: &mut App) {
    let scale = niwoe_ui::scale::current();
    let dir = app.browser.dir.clone();
    for (i, name) in ["Abendlicht.jpg", "Bergsee am Morgen.jpg", "Küste.png"]
        .iter()
        .enumerate()
    {
        let entry = app.browser.entries.iter().find(|e| &*e.name == *name);
        let Some(entry) = entry.cloned() else {
            continue;
        };
        for px in [app.tile_px(scale), app.details_px(scale)] {
            app.previews.arrived(key(&dir, &entry), px, photo(i as u8));
        }
    }
    app.describe();
}

#[test]
fn preview() {
    let dir = std::env::var_os("NIWOE_FILES_PREVIEW").map(std::path::PathBuf::from);
    let m = Files::DEFAULT;
    let mut scratch = Scratch::default();
    type Setup = fn(&mut App);
    let pages: [(&str, Setup); 7] = [
        ("ruhe", |_| {}),
        ("menue", |a| {
            a.moved(700.0, 700.0);
            a.menu = Some(Menu::new(&a.layout, &a.settings));
            a.hover = Target::Menu;
        }),
        ("liste", |a| {
            a.settings.list = true;
            a.settings.details = true;
            a.arrange();
            a.moved(700.0, 700.0);
            a.browser.click(3, false, false);
        }),
        ("details", |a| {
            a.settings.details = true;
            a.arrange();
            a.browser.click(2, false, false);
        }),
        ("suche", |a| {
            a.start_search("kü");
            let g = a.browser.generation;
            let mut hit = super::app_tests::entry("Küste.png", "image/png", 72, "7,2 MB", "");
            hit.place = "Bilder › Urlaub".into();
            a.browser.receive(g, vec![hit], true, None);
        }),
        ("leer", |a| {
            let g = a.browser.start();
            a.browser.receive(g, Vec::new(), true, None);
        }),
        ("rahmen", |a| {
            a.settings.tiles = 0;
            a.arrange();
            a.press(1100.0, 600.0, Mods::default());
            a.moved(500.0, 120.0);
        }),
    ];
    for theme in ["dark", "light"] {
        let style = niwoe_scene::Style::load(theme);
        for (name, setup) in &pages {
            for (w, h) in [(m.min_width, m.min_height), (m.width, m.height)] {
                if dir.is_none() && w == m.width {
                    continue; // Nobody looks: the small one is enough.
                }
                let scale = niwoe_ui::Scale::from_steps(180);
                let _scale = niwoe_ui::scale::enter(scale);
                let mut app = app(Settings::default());
                app.resize(w, h);
                setup(&mut app);
                app.arrange();
                with_photos(&mut app);
                let (w, h) = (w as u32, h as u32);
                let mut bytes = vec![0u8; niwoe_ui::scale::canvas_bytes(w, h)];
                let mut frame = Frame {
                    style: &style,
                    cover: FileDialog::cover(style.palette, true),
                    scratch: &mut scratch,
                };
                render(&mut bytes, w, h, &app, &mut frame);
                assert!(bytes.iter().any(|&b| b > 0));
                let Some(dir) = &dir else { continue };
                // Wayland's byte order is blue first.
                for px in bytes.as_chunks_mut::<4>().0 {
                    px.swap(0, 2);
                    px[3] = 255;
                }
                image::RgbaImage::from_raw(scale.len(w), scale.len(h), bytes)
                    .unwrap()
                    .save(dir.join(format!("{name}-{theme}-{w}.png")))
                    .unwrap();
            }
        }
    }
}

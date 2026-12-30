//! Pictures of the window, for looking at: `NIWOE_FILES_PREVIEW=<folder>
//! cargo test -p niwoe-files preview`. Without the variable it only draws.

use std::sync::Arc;

use niwoe_folder::held::key;
use niwoe_folder::preview::Preview;
use niwoe_scene::keys::Mods;
use niwoe_tokens::Files;

use super::app::App;
use super::app_tests::app;
use super::columns::Column;
use super::context::{for_items, About, Context, Do};
use super::layout::Target;
use super::render::{render, Frame, Scratch};
use crate::ops::{Clash, Progress, Question, Task};
use crate::settings::Settings;

fn picture() -> About {
    About {
        count: 1,
        picture: true,
        writable: true,
        ..About::default()
    }
}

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

/// A white page with lines on it.
fn paper() -> Preview {
    let mut image = tiny_skia::Pixmap::new(484, 684).unwrap();
    for (n, px) in image
        .data_mut()
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .enumerate()
    {
        let (x, y) = (n % 484, n / 484);
        let line = (60..420).contains(&x) && (60..620).contains(&y) && y % 22 < 5;
        let v = if line { 90 } else { 255 };
        px.copy_from_slice(&[v, v, v, 255]);
    }
    Preview::Image {
        image: Arc::new(image),
        width: 0,
        height: 0,
    }
}

fn with_photos(app: &mut App) {
    let sheets = app.browser.entries.iter();
    let sheets: Vec<_> = sheets
        .filter(|e| e.name.ends_with(".pdf"))
        .cloned()
        .collect();
    for e in sheets {
        let scale = niwoe_ui::scale::current();
        let own = key(&app.browser.dir, &e);
        for px in [app.tile_px(scale), app.details_px(scale)] {
            app.previews.arrived(own, px, paper());
        }
    }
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

/// The home folder with the user's own folders.
fn folders(a: &mut App) {
    use niwoe_folder::theme::Theme;
    let all = [
        ("Bilder", Some(Theme::Pictures)),
        ("Dokumente", Some(Theme::Documents)),
        ("Downloads", Some(Theme::Downloads)),
        ("Garten", None),
        ("Musik", Some(Theme::Music)),
        ("Öffentlich", Some(Theme::Public)),
        ("Projekte", Some(Theme::Projects)),
        ("Schreibtisch", Some(Theme::Desktop)),
        ("Videos", Some(Theme::Videos)),
        ("Vorlagen", Some(Theme::Templates)),
    ];
    let entries = all.map(|(name, theme)| niwoe_folder::Entry {
        theme,
        ..super::app_tests::entry(name, "inode/directory", 0, "12 Objekte", "21.12.2026")
    });
    let mut entries = entries.to_vec();
    let text = "text/plain";
    entries.push(super::app_tests::entry(
        "Notizen.txt",
        text,
        2,
        "2 kB",
        "01.09.2026",
    ));
    let g = a.browser.start();
    a.browser.receive(g, entries, true, None);
}

#[test]
fn preview_dark() {
    preview("dark", 0);
}

#[test]
fn preview_dark_over() {
    preview("dark", 1);
}

#[test]
fn preview_light() {
    preview("light", 0);
}

#[test]
fn preview_light_over() {
    preview("light", 1);
}

/// Every second page, from the first: the tests run beside each other.
fn preview(theme: &str, first: usize) {
    let dir = std::env::var_os("NIWOE_FILES_PREVIEW").map(std::path::PathBuf::from);
    let m = Files::DEFAULT;
    let mut scratch = Scratch::default();
    type Setup = fn(&mut App);
    let pages: [(&str, Setup); 24] = [
        ("ruhe", |_| {}),
        ("ordner", folders),
        ("ordnerliste", |a| {
            folders(a);
            a.settings.list = true;
            a.settings.details = true;
            a.arrange();
            a.browser.click(5, false, false);
        }),
        ("menue", |a| {
            a.moved(700.0, 700.0);
            a.menu = Some(a.new_menu());
            a.hover = Target::Menu;
        }),
        ("liste", |a| {
            a.settings.list = true;
            a.settings.details = true;
            a.arrange();
            a.moved(700.0, 700.0);
            a.browser.click(3, false, false);
        }),
        ("spalten", |a| {
            a.settings.list = true;
            a.settings.details = false;
            a.settings.columns = Column::ALL.to_vec();
            a.arrange();
            a.browser.click(3, false, false);
        }),
        ("spaltenwahl", |a| {
            a.settings.list = true;
            a.arrange();
            let heads = a.layout.heads;
            let (x, y) = (heads.x + heads.w / 2.0, heads.y + 10.0);
            a.right(x.into(), y.into());
        }),
        ("details", |a| {
            a.settings.details = true;
            a.arrange();
            a.browser.click(2, false, false);
        }),
        ("seite", |a| {
            a.settings.details = true;
            a.arrange();
            let vis = (0..a.browser.visible.len()).find(|v| {
                let e = a.browser.entry(*v);
                e.is_some_and(|e| e.name.ends_with(".pdf"))
            });
            a.browser.click(vis.unwrap(), false, false);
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
        ("rechtsklick", |a| {
            let r = a.grid.rect(2, 0.0);
            a.browser.click(2, false, false);
            a.right(f64::from(r.x + 60.0), f64::from(r.y + 60.0));
            a.work.context = Some(Context::new(
                for_items(picture()),
                (r.x + 60.0, r.y + 30.0),
                (a.layout.width, a.layout.height),
            ));
            a.programs_known(vec![
                ("a".into(), "Bildbetrachter".into()),
                ("b".into(), "GIMP".into()),
            ]);
            a.act(Do::With);
            a.hover = Target::Entry(Do::Program(0));
        }),
        ("name", |a| {
            a.ask_name("/home/mara/Bilder/Bergsee am Morgen.jpg".into());
        }),
        ("frage", |a| {
            let (reply, _) = std::sync::mpsc::channel();
            a.ask_clash(
                1,
                Question {
                    clash: Clash::File,
                    name: "Bergsee am Morgen.jpg".into(),
                    place: "/home/mara/Bilder/Urlaub 2026".into(),
                    old: (4_800_000, 1_765_000_000),
                    new: (5_100_000, 1_766_000_000),
                    reply,
                },
            );
        }),
        ("eigenschaften", |a| {
            a.show_properties(vec!["/etc/hostname".into()]);
        }),
        ("aufgaben", |a| {
            let task = Task::Copy {
                items: Vec::new(),
                to: "/".into(),
            };
            for (id, name, done) in [(1, "Film vom Sommer.mkv", 9), (2, "Musik.zip", 0)] {
                a.started(id, &task, Default::default());
                let job = a.work.jobs.last_mut().unwrap();
                job.shown = true;
                job.progress = Progress {
                    done: done * 400_000_000,
                    total: if done > 0 { 6_000_000_000 } else { 0 },
                    name: name.into(),
                    speed: 80_000_000,
                    percent: false,
                };
            }
        }),
        ("packen", |a| {
            a.ask_pack(vec!["/home/mara/Bilder/Urlaub 2026".into()]);
        }),
        ("passwort", |a| {
            let (reply, _) = std::sync::mpsc::channel();
            a.ask_password("Urlaub.zip".into(), true, reply);
            a.card().unwrap().inputs[0].field.insert("geheim");
        }),
        ("netz", |a| {
            super::connect_tests::plugged(a);
            a.browse();
            let g = a.browser.generation;
            a.browser
                .receive(g, super::connect_tests::found(), true, None);
        }),
        ("anmelden", |a| {
            let (reply, _) = tokio::sync::oneshot::channel();
            let ask = crate::net::gvfs::Ask::Login {
                user: "mara".into(),
                wrong: false,
                can_keep: true,
                guest: true,
                reply,
            };
            a.ask_near("Heimserver", ask);
        }),
        ("gesagt", |a| {
            a.work.told = Some(niwoe_i18n::t!("Moved to trash"))
        }),
        ("geteilt", |a| {
            a.split();
            folders(a);
            a.cross();
            a.browser.click(2, false, false);
            a.moved(700.0, 400.0);
        }),
        ("geteiltliste", |a| {
            a.settings.list = true;
            a.split();
            folders(a);
            a.browser.click(3, false, false);
        }),
    ];
    {
        let style = niwoe_scene::Style::load(theme);
        for (name, setup) in pages.iter().skip(first).step_by(2) {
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
                    ground: niwoe_tokens::WindowBar::ground(style.palette, true),
                    scratch: &mut scratch,
                };
                render(&mut bytes, w, h, &mut app, &mut frame);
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

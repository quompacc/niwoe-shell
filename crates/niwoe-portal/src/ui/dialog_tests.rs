use super::*;
use crate::files::places::Kind;
use crate::files::theme::Theme;
use crate::files::{format, Entry};
use crate::ui::crumbs::crumbs;
use crate::ui::dialog_keys::{Key, Mods};

pub(crate) fn entry(name: &str, dir: bool, size: u64, filters: u64) -> Entry {
    Entry {
        theme: None,
        name: name.into(),
        key: name.to_lowercase().into(),
        dir,
        size,
        mtime: 0,
        mime: Arc::from(if dir {
            "inode/directory"
        } else {
            "application/pdf"
        }),
        kind: Arc::from(if dir { "Ordner" } else { "PDF-Dokument" }),
        hidden: false,
        filters: if dir { u64::MAX } else { filters },
        date: "12.11.2026".into(),
        amount: if dir {
            "8 Objekte".into()
        } else {
            format::size(size).into()
        },
        chosen: false,
        from: None,
        place: Box::from(""),
        hit: None,
        used: 0,
        stored: None,
        more: Default::default(),
    }
}

pub(crate) fn sample(multiple: bool) -> Dialog {
    let options = Options {
        multiple,
        filters: vec![
            Filter::new("PDF-Dokumente", [(0, "*.pdf".into())]),
            Filter::new("Alle Dateien", [(0, "*".into())]),
        ],
        ..Options::default()
    };
    let mut d = Dialog::new("Dokument öffnen".into(), &options, "/home/ed".into());
    d.browser.dir = "/home/ed/Dokumente/Anleitungen".into();
    d.places = vec![
        Place {
            kind: Kind::Home,
            label: "Persönlicher Ordner".into(),
            path: "/home/ed".into(),
            note: String::new(),
        },
        Place {
            kind: Kind::Own(Theme::Documents),
            label: "Dokumente".into(),
            path: "/home/ed/Dokumente".into(),
            note: String::new(),
        },
        Place {
            kind: Kind::Device,
            label: "USB-Stick".into(),
            path: "/run/media/ed/USB-Stick".into(),
            note: "16 GB".into(),
        },
    ];
    d.app = Some(App {
        name: "Papers".into(),
        icon: None,
    });
    let g = d.browser.start();
    d.browser.receive(
        g,
        vec![
            entry("Archiv", true, 0, 0),
            entry("Haushalt", true, 0, 0),
            entry("Fahrrad – Wartungsplan.pdf", false, 712_000, 3),
            entry(
                "Kaffeemaschine KM 300 – Bedienungsanleitung mit sehr langem Namen.pdf",
                false,
                2_400_000,
                3,
            ),
            entry("Garantiebedingungen.pdf", false, 188_000, 3),
            entry("Notizen.txt", false, 1_000, 2),
        ],
        true,
        None,
    );
    d.resize(1200, 820);
    d
}

#[test]
fn the_filter_starts_with_the_apps_choice_and_counts_what_it_hides() {
    let d = sample(false);
    assert_eq!(d.browser.filter, Some(0));
    assert_eq!(d.browser.visible.len(), 5);
    assert_eq!(d.texts.filter, "PDF-Dokumente");
    assert_eq!(
        d.texts.note,
        "1 Datei ist durch den Filter „PDF-Dokumente“ ausgeblendet."
    );
    assert_eq!(d.texts.files_caps, "DATEIEN · 3");
}

#[test]
fn the_current_filter_of_the_app_is_kept_even_if_not_listed() {
    let options = Options {
        filters: vec![Filter::new("Bilder", [(1, "image/*".into())])],
        current_filter: Some(Filter::new("PNG", [(0, "*.png".into())])),
        ..Options::default()
    };
    let d = Dialog::new("x".into(), &options, "/".into());
    assert_eq!(d.browser.filters.len(), 2);
    assert_eq!(d.browser.filter, Some(0));
    assert_eq!(d.browser.filters[0].name, "PNG");
}

#[test]
fn clicks_choose_and_the_button_counts() {
    let mut d = sample(true);
    let row = |d: &Dialog, v: usize| {
        let r = d.content.items[v];
        let vp = d.content.viewport;
        (
            (vp.x + r.x + 200.0) as f64,
            (vp.y + r.y + 10.0 - d.scroll) as f64,
        )
    };
    let (x, y) = row(&d, 2);
    assert_eq!(d.hit(x, y), Target::Item(2));
    assert_eq!(d.press(x, y, 1000, false, false), Action::Redraw);
    let (x, y) = row(&d, 3);
    d.press(x, y, 1100, true, false);
    assert_eq!(d.texts.accept, "2 öffnen");
    assert!(d.texts.summary.starts_with("2 ausgewählt"));
    let f = d.footer.accept;
    let (ax, ay) = ((f.x + 5.0) as f64, (f.y + 5.0) as f64);
    assert_eq!(d.press(ax, ay, 2000, false, false), Action::Redraw);
    match d.release(ax, ay) {
        Action::Answer(Answer::Files { uris }) => {
            assert_eq!(uris.len(), 2);
            assert!(uris[0].starts_with("file:///home/ed/Dokumente/Anleitungen/Fahrrad"));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_double_click_on_a_folder_goes_in() {
    let mut d = sample(false);
    let r = d.content.items[0];
    let vp = d.content.viewport;
    let (x, y) = ((vp.x + r.x + 200.0) as f64, (vp.y + r.y + 10.0) as f64);
    d.press(x, y, 5000, false, false);
    assert!(matches!(d.press(x, y, 5200, false, false), Action::List(_)));
    assert_eq!(
        d.browser.dir,
        Path::new("/home/ed/Dokumente/Anleitungen/Archiv")
    );
    assert!(d.browser.can_go_back());
}

#[test]
fn keys_move_open_and_type_a_place() {
    let mut d = sample(false);
    let none = Mods::default();
    d.key(Key::Down, none, "");
    d.key(Key::Down, none, "");
    d.key(Key::Down, none, "");
    assert_eq!(
        d.browser.focused().map(|e| &*e.name),
        Some("Fahrrad – Wartungsplan.pdf")
    );
    match d.key(Key::Enter, none, "") {
        Action::Answer(Answer::Files { uris }) => assert_eq!(uris.len(), 1),
        other => panic!("{other:?}"),
    }
    let ctrl = Mods {
        ctrl: true,
        ..Mods::default()
    };
    d.key(Key::Char('l'), ctrl, "");
    assert_eq!(
        d.location.as_ref().map(|f| f.text.as_str()),
        Some("/home/ed/Dokumente/Anleitungen/")
    );
    d.key(Key::Other, none, "");
    d.key(Key::Char('/'), none, "/");
    assert_eq!(
        d.location.as_ref().map(|f| f.text.as_str()),
        Some("/"),
        "typing replaces the place"
    );
    d.key(Key::Char('u'), none, "u");
    d.key(Key::BackSpace, none, "");
    d.key(Key::Char('x'), none, "x");
    assert_eq!(d.location.as_ref().map(|f| f.text.as_str()), Some("/x"));
    d.key(Key::Escape, none, "");
    assert_eq!(
        d.location, None,
        "Escape leaves the place field, not the dialog"
    );
    d.key(Key::Char('~'), none, "~");
    assert_eq!(d.typed_path(), Path::new("/home/ed"));
    d.location = None;
    assert!(matches!(d.key(Key::Char('h'), ctrl, ""), Action::Redraw));
    assert!(d.browser.show_hidden);
    d.key(Key::Char('2'), ctrl, "");
    assert_eq!(d.mode, Mode::Grid);
    assert!(matches!(d.key(Key::BackSpace, none, ""), Action::List(_)));
    assert_eq!(d.browser.dir, Path::new("/home/ed/Dokumente"));
    assert_eq!(
        d.key(Key::Escape, none, ""),
        Action::Answer(Answer::Cancelled)
    );
}

#[test]
fn the_filter_menu_picks_a_filter() {
    let mut d = sample(false);
    let f = d.footer.filter;
    let (x, y) = ((f.x + 5.0) as f64, (f.y + 5.0) as f64);
    d.press(x, y, 0, false, false);
    d.release(x, y);
    let rows = d.menu.clone().expect("menu open");
    assert_eq!(rows.len(), 2);
    let (mx, my) = ((rows[1].x + 5.0) as f64, (rows[1].y + 5.0) as f64);
    assert_eq!(d.hit(mx, my), Target::Menu(1));
    d.press(mx, my, 10, false, false);
    d.release(mx, my);
    assert!(d.menu.is_none());
    assert_eq!(d.browser.filter, Some(1));
    assert_eq!(d.browser.visible.len(), 6);
}

#[test]
fn crumbs_start_at_home_and_give_way_when_narrow() {
    let bar = Rect::new(0.0, 0.0, 600.0, 44.0);
    let c = crumbs(
        Path::new("/home/ed/Dokumente/Anleitungen"),
        Path::new("/home/ed"),
        bar,
    );
    let labels: Vec<&str> = c.iter().map(|c| &*c.label).collect();
    assert_eq!(labels, ["Persönlicher Ordner", "Dokumente", "Anleitungen"]);
    assert_eq!(c[1].path, Path::new("/home/ed/Dokumente"));
    let c = crumbs(Path::new("/usr/share/icons"), Path::new("/home/ed"), bar);
    assert_eq!(&*c[0].label, "/");
    let narrow = Rect::new(0.0, 0.0, 220.0, 44.0);
    let c = crumbs(
        Path::new("/home/ed/Dokumente/Anleitungen/Haushalt"),
        Path::new("/home/ed"),
        narrow,
    );
    assert_eq!(&*c[0].label, "…");
    assert_eq!(&*c.last().unwrap().label, "Haushalt");
    assert!(c.last().unwrap().rect.right() <= narrow.right());
}

/// `NIWOE_PORTAL_PREVIEW=dir cargo test -p niwoe-portal preview`: the
/// dialog made by `make` in both modes as `{name}-dark.png` and
/// `{name}-light.png`.
pub(crate) fn previews(name: &str, make: impl Fn() -> Dialog) {
    let Some(dir) = std::env::var_os("NIWOE_PORTAL_PREVIEW") else {
        return;
    };
    let dir = PathBuf::from(dir);
    std::fs::create_dir_all(&dir).unwrap();
    for theme_name in ["dark", "light"] {
        let mut manager = niwoe_config::ThemeManager::new();
        manager.set_theme(theme_name).unwrap();
        let theme = &manager.current().config;
        niwoe_scene::fonts::load(&theme.fonts.ui);
        let style = niwoe_scene::Style::from_theme(theme);
        let d = make();
        let icons = crate::files::icons::Icons::default();
        let frame = super::super::render::Frame {
            style: &style,
            icons: &icons,
            ground: niwoe_tokens::WindowBar::ground(style.palette, true),
        };
        let (w, h) = (d.layout.width as u32, d.layout.height as u32);
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        let (mut scratch, mut names) = (None, Default::default());
        super::super::render::render(&mut pixels, w, h, &d, &frame, &mut scratch, &mut names);
        let mut pic = tiny_skia::Pixmap::new(w, h).unwrap();
        let back = if style.light { 235 } else { 20 };
        // guard:allow: preview backdrop in a test, not drawing code
        pic.fill(tiny_skia::Color::from_rgba8(back, back, back, 255));
        for px in pixels.as_chunks_mut::<4>().0.iter_mut() {
            px.swap(0, 2);
        }
        let size = tiny_skia::IntSize::from_wh(w, h).unwrap();
        let layer = tiny_skia::Pixmap::from_vec(pixels, size).unwrap();
        let paint = Default::default();
        let at = tiny_skia::Transform::identity();
        pic.draw_pixmap(0, 0, layer.as_ref(), &paint, at, None);
        pic.save_png(dir.join(format!("{name}-{theme_name}.png")))
            .unwrap();
    }
}

#[test]
fn preview() {
    for mode in [Mode::List, Mode::Grid] {
        previews(&format!("oeffnen-{mode:?}"), || {
            let mut d = sample(true);
            d.set_mode(mode);
            d.browser.click(2, false, false);
            d.browser.click(3, true, false);
            d.after_choice();
            d
        });
    }
}

#[test]
fn a_place_is_pasted_copied_and_cut() {
    let mut d = sample(false);
    let ctrl = Mods {
        ctrl: true,
        ..Mods::default()
    };
    let place = |d: &Dialog| d.location.as_ref().map(|f| f.text.clone());
    // Outside of a field a pasted place opens the place field.
    assert_eq!(d.key(Key::Char('v'), ctrl, "\u{16}"), Action::Paste);
    d.paste("\n file:///home/ed/Mein%20Ordner \r\n/zwei\n");
    assert_eq!(place(&d), Some("/home/ed/Mein Ordner".into()));
    // Selected text is replaced, and goes into the clipboard.
    d.key(Key::Char('a'), ctrl, "");
    let Action::Copy(copied, _) = d.key(Key::Char('x'), ctrl, "") else {
        panic!("nothing cut");
    };
    assert_eq!(copied.text, "/home/ed/Mein Ordner");
    assert_eq!(place(&d), Some(String::new()));
    d.paste("/srv");
    d.key(Key::Left, Mods::default(), "");
    d.paste("xx");
    assert_eq!(place(&d), Some("/srxxv".into()));
    assert_eq!(d.key(Key::Char('c'), ctrl, ""), Action::None);
    // Without a field the chosen file is copied, also as an address.
    d.location = None;
    d.key(Key::Down, Mods::default(), "");
    d.key(Key::Down, Mods::default(), "");
    d.key(Key::Down, Mods::default(), "");
    let Action::Copy(copied, _) = d.key(Key::Char('c'), ctrl, "") else {
        panic!("no file copied");
    };
    assert!(copied.text.ends_with("/Fahrrad – Wartungsplan.pdf"));
    assert!(copied.uris.starts_with("file:///home/ed/") && copied.uris.ends_with("\r\n"));
    // Any other text is searched for.
    d.paste("Fahrrad");
    let field = d.search.as_ref().map(|s| s.field.text.as_str());
    assert_eq!(field, Some("Fahrrad"));
}

//! The window without Wayland, and pictures of it for looking at:
//! `NIWOE_PASSWORDS_PREVIEW=<folder> cargo test -p niwoe-passwords preview`.
//! Without the variable they are only drawn. Everything in them is made up.

use std::path::PathBuf;

use niwoe_i18n::{with_language, Language};
use niwoe_scene::keys::{Key, Mods};
use niwoe_tokens::FileDialog;
use niwoe_vault::{cipher, fields, Database, Unlock, Vault};

use super::app::{Action, App, State, Target, View, M};
use super::render::{render, Frame, Scratch};
use crate::settings::Settings;
use crate::tree::{Item, Kind};

const DAY: std::time::Duration = std::time::Duration::from_secs(86_400);
const TOTP: &str = "otpauth://totp/x?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ&period=30&digits=6";

type Made = (
    &'static str,
    &'static [(&'static str, &'static str, bool)],
    u32,
);

/// Folders with entries: name, fields (name, value, protected), and since
/// how many days they are unchanged.
fn made() -> [(&'static str, &'static [Made]); 4] {
    [
        (
            "Privat",
            &[
                (
                    "Google",
                    &[
                        (fields::USERNAME, "mara.beispiel@gmail.com", false),
                        (fields::PASSWORD, "vT9#rLq2!mXe7Wz&Kd", true),
                        (fields::OTP, TOTP, true),
                        (fields::URL, "https://accounts.google.com/", false),
                        (fields::NOTES, "Ersatzcodes liegen im Anhang.\n\nDie Telefonnummer für die Wiederherstellung ist die vom Festnetz.", false),
                        ("Thunderbird", "abkd wqmz rtuv plox", true),
                        ("Kalender am Handy", "hjqe nnba zyoc wrdt", true),
                        ("Kundennummer", "4711", false),
                    ],
                    425,
                ),
                (
                    "Apple iCloud",
                    &[
                        (fields::USERNAME, "mara.beispiel@icloud.com", false),
                        (fields::PASSWORD, "Q4w!nBz8@tYp1LsV", true),
                    ],
                    26,
                ),
            ],
        ),
        (
            "Finanzen",
            &[(
                "Musterbank",
                &[
                    (fields::USERNAME, "40028817", false),
                    (fields::PASSWORD, "z8Kf-22pL-qqX7", true),
                    (fields::URL, "musterbank.example", false),
                ],
                400,
            )],
        ),
        (
            "Zuhause",
            &[("Router", &[(fields::PASSWORD, "Fjord-Lampe-Kreide-81", true)], 40)],
        ),
        ("Papierkorb", &[("Altes Konto", &[(fields::PASSWORD, "alt", true)], 900)]),
    ]
}

pub fn sample() -> Database {
    let mut db = Database::new();
    fill(&mut db);
    db
}

fn fill(db: &mut Database) {
    for (folder, entries) in made() {
        let mut root = db.root_mut();
        let mut group = root.add_group();
        group.name = folder.into();
        group.is_expanded = true;
        let id = group.as_ref().id();
        for (title, all, ago) in entries {
            let mut entry = group.add_entry();
            entry.set_unprotected(fields::TITLE, *title);
            for (name, value, protected) in *all {
                match protected {
                    true => entry.set_protected(*name, *value),
                    false => entry.set_unprotected(*name, *value),
                }
            }
            if *title == "Google" {
                let data = niwoe_vault::Value::protected(b"1234".to_vec());
                entry.add_attachment("ersatzcodes.txt", data);
            }
            let changed = entry.times.last_modification;
            entry.times.last_modification = changed.map(|t| t - DAY * *ago);
        }
        if folder == "Papierkorb" {
            db.meta.recyclebin_uuid = Some(id.uuid());
        }
    }
}

struct Place(PathBuf);

impl Drop for Place {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn settings() -> Settings {
    Settings {
        database: Some("/nas/Passwörter.kdbx".into()),
        key_file: None,
    }
}

/// An open window. The database is written once, with little work for its
/// key, as that is not what is tested here.
fn open(name: &str) -> App {
    let dir = std::env::temp_dir().join(format!("niwoe-passwords-{name}-{}", std::process::id()));
    let place = Place(dir);
    let _ = std::fs::remove_dir_all(&place.0);
    std::fs::create_dir_all(&place.0).unwrap();
    let unlock = Unlock {
        password: "only a test",
        key_file: None,
    };
    let file = place.0.join("test.kdbx");
    let config = cipher::least();
    let mut vault = Vault::create(&file, &unlock, &place.0, config).unwrap();
    fill(vault.db_mut());
    let mut app = App::new(settings());
    app.now = 59;
    app.open(vault);
    app
}

fn rows(app: &App) -> Vec<Item> {
    match &app.state {
        State::Open(o) => o.rows.iter().map(|r| r.item).collect(),
        State::Locked(_) => Vec::new(),
    }
}

fn row(app: &App, name: &str) -> usize {
    let State::Open(o) = &app.state else {
        panic!("locked")
    };
    o.rows.iter().position(|r| &*r.name == name).unwrap()
}

fn click(app: &mut App, target: Target) -> Action {
    app.hover = target;
    let (x, y) = middle(app, target);
    app.press(x, y, Mods::default());
    assert_eq!(app.hover, target, "is where it is drawn");
    app.release(x, y)
}

fn middle(app: &App, target: Target) -> (f64, f64) {
    let r = match (&app.state, target) {
        (State::Open(o), Target::Row(i)) => app.row(i, o.side_scroll),
        (State::Open(o), Target::Item(i)) => app.item(i, o.scroll),
        (State::Open(o), Target::Copy(i)) => super::page::button(o.page.lines[i].1, 0),
        (State::Open(o), Target::Show(i) | Target::Web(i)) => {
            super::page::button(o.page.lines[i].1, 1)
        }
        (_, Target::Lock) => app.lock_row(),
        (_, Target::Unlock) => app.card().unlock,
        (_, Target::Other) => app.card().other,
        (_, Target::KeyFile) => app.card().key_file,
        _ => panic!("{target:?}"),
    };
    let x = r.x + r.w / 2.0;
    (f64::from(x), f64::from(r.middle()))
}

fn copied(action: Action) -> Option<(String, String)> {
    match action {
        Action::Copy(text, name) => Some((text.to_string(), name.into())),
        _ => None,
    }
}

fn german(body: impl FnOnce()) {
    with_language(Language::German, body);
}

#[test]
fn a_password_is_copied_without_ever_being_shown() {
    german(|| {
        let mut app = open("copy");
        let google = row(&app, "Google");
        click(&mut app, Target::Row(google));
        let State::Open(o) = &app.state else { panic!() };
        let kinds: Vec<_> = o.page.lines.iter().map(|(l, _)| l.kind).collect();
        assert_eq!(kinds[..3], [Kind::Plain, Kind::Secret, Kind::Code]);
        assert!(o.shown.is_empty());
        let got = copied(click(&mut app, Target::Copy(1)));
        assert_eq!(got, Some(("vT9#rLq2!mXe7Wz&Kd".into(), "Passwort".into())));
        assert!(
            matches!(click(&mut app, Target::Web(3)), Action::Web(a) if a.starts_with("https://accounts"))
        );
        let mods = Mods {
            ctrl: true,
            ..Mods::default()
        };
        let user = copied(app.key(Key::Char('b'), mods, ""));
        assert_eq!(user.unwrap().0, "mara.beispiel@gmail.com");
        let code = copied(app.key(Key::Char('t'), mods, "")).unwrap().0;
        assert_eq!(code.len(), 6, "digits, not the secret behind them");
    });
}

#[test]
fn what_was_shown_hides_again_with_the_next_entry() {
    german(|| {
        let mut app = open("show");
        let (google, router) = (row(&app, "Google"), row(&app, "Router"));
        let shown = |app: &App| match &app.state {
            State::Open(o) => o.shown.len(),
            State::Locked(_) => 0,
        };
        click(&mut app, Target::Row(google));
        click(&mut app, Target::Show(1));
        assert_eq!(shown(&app), 1);
        click(&mut app, Target::Row(router));
        assert_eq!(shown(&app), 0);
    });
}

#[test]
fn locking_leaves_nothing_behind() {
    german(|| {
        let mut app = open("lock");
        app.key(Key::Char('g'), Mods::default(), "g");
        assert!(matches!(click(&mut app, Target::Lock), Action::Lock));
        assert!(app.lock());
        assert!(rows(&app).is_empty() && app.search.text.is_empty());
        assert!(app.value(fields::PASSWORD).is_none() && !app.counts());
        assert!(!app.lock(), "was locked already");
    });
}

#[test]
fn typing_searches_and_enter_opens_what_was_found() {
    german(|| {
        let mut app = open("search");
        for ch in ["r", "o", "u"] {
            app.key(Key::Other, Mods::default(), ch);
        }
        assert_eq!(rows(&app).len(), 2);
        app.key(Key::Enter, Mods::default(), "\r");
        let State::Open(o) = &app.state else { panic!() };
        assert!(matches!(o.view, View::Entry(_)));
        app.key(Key::Escape, Mods::default(), "");
        assert!(rows(&app).len() > 5);
    });
}

#[test]
fn arrows_go_from_entry_to_entry_and_stop_at_the_ends() {
    german(|| {
        let mut app = open("arrows");
        let view = |app: &App| match &app.state {
            State::Open(o) => o.view,
            State::Locked(_) => panic!("locked"),
        };
        assert!(matches!(
            app.key(Key::Up, Mods::default(), ""),
            Action::None
        ));
        let mut seen = vec![view(&app)];
        while matches!(app.key(Key::Down, Mods::default(), ""), Action::Redraw) {
            seen.push(view(&app));
        }
        // All, due, and the four entries; the closed bin is passed over.
        assert_eq!(seen.len(), 6);
    });
}

#[test]
fn the_master_password_is_taken_and_not_twice() {
    german(|| {
        let mut app = App::new(settings());
        for ch in ["a", "ß", "\u{8}"] {
            app.key(Key::Other, Mods::default(), ch);
        }
        app.pasted("bc\nnot this");
        let State::Locked(l) = &app.state else {
            panic!()
        };
        assert_eq!(&**l.password, "aßbc");
        assert!(matches!(click(&mut app, Target::Unlock), Action::Unlock));
        assert!(matches!(
            app.key(Key::Enter, Mods::default(), "\r"),
            Action::None
        ));
        app.failed(&niwoe_vault::Error::WrongKey);
        let State::Locked(l) = &app.state else {
            panic!()
        };
        assert_eq!(l.error.as_deref(), Some("Das Passwort ist falsch"));
        let mut none = App::new(Settings::default());
        assert!(matches!(
            click(&mut none, Target::Other),
            Action::PickDatabase
        ));
        assert!(matches!(
            none.key(Key::Enter, Mods::default(), "\r"),
            Action::PickDatabase
        ));
    });
}

#[test]
fn preview() {
    let dir = std::env::var_os("NIWOE_PASSWORDS_PREVIEW").map(PathBuf::from);
    let mut scratch = Scratch::default();
    type Setup = fn(&mut App);
    let show = |name: &'static str| {
        move |app: &mut App| {
            let i = row(app, name);
            click(app, Target::Row(i));
        }
    };
    let pages: [(&str, Option<&str>, Setup); 7] = [
        ("eintrag", Some("Google"), |a| {
            a.told = Some("Passwort kopiert · wird in 20 s gelöscht".into());
            a.hover = Target::Copy(1);
        }),
        ("gezeigt", Some("Musterbank"), |a| {
            click(a, Target::Show(1));
        }),
        ("alle", Some("Alle Einträge"), |a| {
            a.hover = Target::Item(1)
        }),
        ("suche", None, |a| {
            a.key(Key::Other, Mods::default(), "goo");
        }),
        ("entsperren", None, |a| {
            a.lock();
            a.pasted("beispiel-text");
        }),
        ("falsch", None, |a| {
            a.lock();
            a.settings.key_file = Some("/home/mara/schluessel.keyx".into());
            a.failed(&niwoe_vault::Error::WrongKey);
        }),
        ("erste", None, |a| {
            a.lock();
            a.settings = Settings::default();
        }),
    ];
    german(|| {
        for theme in ["dark", "light"] {
            let style = niwoe_scene::Style::load(theme);
            for (name, entry, setup) in &pages {
                for (w, h) in [(M.min_width, M.min_height), (M.width, M.height)] {
                    if dir.is_none() && w == M.width {
                        continue; // Nobody looks: the small one is enough.
                    }
                    let scale = niwoe_ui::Scale::from_steps(180);
                    let _scale = niwoe_ui::scale::enter(scale);
                    let mut app = open("preview");
                    app.frame.minimize = true;
                    app.frame.fill = true;
                    app.resize(w, h);
                    if let Some(entry) = entry {
                        show(entry)(&mut app);
                    }
                    setup(&mut app);
                    app.now = 71;
                    let (w, h) = (w as u32, h as u32);
                    let mut bytes = vec![0u8; niwoe_ui::scale::canvas_bytes(w, h)];
                    let mut frame = Frame {
                        style: &style,
                        cover: FileDialog::cover(style.palette, true),
                        scratch: &mut scratch,
                    };
                    render(&mut bytes, w, h, &mut app, &mut frame);
                    assert!(bytes.iter().any(|&b| b > 0));
                    let Some(dir) = &dir else { continue };
                    for px in bytes.as_chunks_mut::<4>().0 {
                        px.swap(0, 2);
                        px[3] = 255;
                    }
                    let (pw, ph) = (scale.len(w), scale.len(h));
                    let picture = image::RgbaImage::from_raw(pw, ph, bytes).unwrap();
                    let file = dir.join(format!("{name}-{theme}-{w}.png"));
                    picture.save(file).unwrap();
                }
            }
        }
    });
}

/// Writes the made-up database, to open it in a window:
/// `NIWOE_PASSWORDS_SAMPLE=<new file> cargo test -p niwoe-passwords a_sample
/// -- --ignored`. Its password is "only a test".
#[test]
#[ignore = "writes a file for looking at"]
fn a_sample() {
    let file = PathBuf::from(std::env::var_os("NIWOE_PASSWORDS_SAMPLE").unwrap());
    let kept = Place(file.with_extension("kept"));
    let unlock = Unlock {
        password: "only a test",
        key_file: None,
    };
    let config = cipher::recommended(cipher::measured_rounds());
    let mut vault = Vault::create(&file, &unlock, &kept.0, config).unwrap();
    fill(vault.db_mut());
    vault.save().unwrap();
}

//! The window without Wayland. Everything in its database is made up.

use std::path::PathBuf;

use niwoe_i18n::{with_language, Language};
use niwoe_scene::keys::{Key, Mods};
use niwoe_scene::kit::Rect;
use niwoe_vault::{cipher, fields, Database, Unlock, Vault};

use super::app::{Action, App, State, Target, View};
use super::edit::{Job, Saved};
use super::form::{Form, Spot};
use super::sheet::Sheet;
use crate::settings::Settings;
use crate::tree::{Item, Kind};

const CTRL: Mods = Mods {
    ctrl: true,
    shift: false,
    alt: false,
};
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
        ..Settings::default()
    }
}

/// An open window. The database is written once, with little work for its
/// key, as that is not what is tested here.
pub fn open(name: &str) -> App {
    let dir = std::env::temp_dir().join(format!("niwoe-passwords-{name}-{}", std::process::id()));
    let place = Place(dir);
    let _ = std::fs::remove_dir_all(&place.0);
    std::fs::create_dir_all(&place.0).unwrap();
    let unlock = Unlock {
        password: "only a test",
        key_file: None,
        stick: None,
    };
    let file = place.0.join("test.kdbx");
    let config = cipher::least();
    let mut vault = Vault::create(&file, &unlock, &place.0, config).unwrap();
    fill(vault.db_mut());
    let mut app = App::new(settings());
    app.now = 59;
    app.open(vault);
    // It is, for the speed of the tests; only some are about that.
    weak(&mut app, false);
    app
}

pub fn weak(app: &mut App, weak: bool) {
    if let State::Open(o) = &mut app.state {
        o.weak = weak;
    }
    app.refresh();
}

fn rows(app: &App) -> Vec<Item> {
    match &app.state {
        State::Open(o) => o.rows.iter().map(|r| r.item).collect(),
        State::Locked(_) => Vec::new(),
    }
}

pub fn row(app: &App, name: &str) -> usize {
    let State::Open(o) = &app.state else {
        panic!("locked")
    };
    o.rows.iter().position(|r| &*r.name == name).unwrap()
}

pub fn click(app: &mut App, target: Target) -> Action {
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
        (_, Target::New) => app.card().new,
        (_, Target::KeyFile) => app.card().key_file,
        (_, Target::Stick) => app.card().stick,
        (_, Target::Reopen) => app.card().reopen,
        _ => panic!("{target:?}"),
    };
    let x = r.x + r.w / 2.0;
    (f64::from(x), f64::from(r.middle()))
}

/// Press and release a part of the form or the sheet, where it is drawn.
pub fn spot(app: &mut App, spot: Spot) -> Action {
    let (width, height) = (app.width, app.height);
    let State::Open(o) = &app.state else {
        panic!("locked")
    };
    let head = app.tools().into_iter().find(|t| t.0 == Target::Form(spot));
    let r = match (&o.sheet, &o.form) {
        _ if head.is_some() => head.unwrap().1,
        (Some(sheet), _) => {
            let places = sheet.places(width, height).spots;
            places.iter().find(|p| p.0 == spot).unwrap().1
        }
        (None, Some(form)) => {
            let r = match spot {
                Spot::Choice(i) => Form::list_row(form.list().unwrap(), i),
                _ => form.place(spot).unwrap(),
            };
            Rect::new(r.x, r.y - o.scroll, r.w, r.h)
        }
        _ => panic!("{spot:?}"),
    };
    let (x, y) = (f64::from(r.x + r.w / 2.0), f64::from(r.middle()));
    app.press(x, y, Mods::default());
    assert_eq!(app.hover, Target::Form(spot), "is where it is drawn");
    app.release(x, y)
}

pub fn write(app: &mut App, text: &str) {
    for ch in text.chars() {
        app.key(Key::Other, Mods::default(), &ch.to_string());
    }
}

fn copied(action: Action) -> Option<(String, String)> {
    match action {
        Action::Copy(text, name) => Some((text.to_string(), name.into())),
        _ => None,
    }
}

pub fn german(body: impl FnOnce()) {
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
        // All, due, three folders and four entries; the closed bin is
        // passed over.
        assert_eq!(seen.len(), 9);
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

/// As the thread does it, but for the file.
pub fn done(app: &mut App, action: Action) {
    let Action::Save(job) = action else {
        panic!("nothing to save")
    };
    let State::Open(o) = &app.state else { panic!() };
    let mut vault = Box::new(o.vault.clone());
    let mut at = None;
    let id = match job {
        Job::Renew => {
            vault.strengthen(4);
            None
        }
        Job::Put(change) => vault.put(&change),
        Job::Delete(id) => {
            vault.delete(id, "Papierkorb");
            None
        }
        Job::Rename(folder, name) => {
            assert!(vault.rename(folder, &name));
            at = Some(folder);
            None
        }
        Job::DeleteFolder(folder) => {
            assert!(vault.delete_folder(folder, "Papierkorb"));
            None
        }
        Job::Restore(folder) => {
            assert!(vault.restore_folder(folder));
            at = Some(folder);
            None
        }
        Job::Key(_) => panic!("see tests_rekey"),
    };
    app.set_busy(true);
    app.saved(Saved {
        vault,
        id,
        folder: at,
        taken: false,
        key: None,
    });
}

pub fn form(app: &App) -> &Form {
    let State::Open(o) = &app.state else { panic!() };
    o.form.as_ref().expect("a form")
}

#[test]
fn an_entry_is_changed_with_a_password_made_for_it() {
    german(|| {
        let mut app = open("change");
        let google = row(&app, "Google");
        click(&mut app, Target::Row(google));
        app.key(Key::Char('e'), CTRL, "");
        assert!(matches!(form(&app).focus, Spot::Value(0)));
        spot(&mut app, Spot::Make);
        spot(&mut app, Spot::Letters(3));
        let State::Open(o) = &app.state else { panic!() };
        let Some(Sheet::Make(recipe)) = &o.sheet else {
            panic!()
        };
        let made = recipe.made.to_string();
        spot(&mut app, Spot::Take);
        assert_eq!(app.taste.length, 20);
        let action = spot(&mut app, Spot::Save);
        done(&mut app, action);
        assert_eq!(app.value(fields::PASSWORD).as_deref(), Some(&made));
        assert_eq!(app.value("Thunderbird").unwrap().len(), 19, "stays");
        let State::Open(o) = &app.state else { panic!() };
        assert!(o.form.is_none());
        assert_eq!(o.page.facts.list[1].1, "1", "the state before");
        // Not to be reminded of any more.
        assert!(o
            .rows
            .iter()
            .any(|r| r.item == Item::Due && r.count == Some(1)));
    });
}

#[test]
fn a_new_entry_goes_into_a_new_folder() {
    german(|| {
        let mut app = open("new");
        app.key(Key::Char('n'), CTRL, "");
        write(&mut app, "Bahn");
        app.key(Key::Tab, Mods::default(), "\t");
        assert_eq!(form(&app).focus, Spot::Folder);
        write(&mut app, "Reisen");
        assert_eq!(form(&app).choices(), [("Reisen".to_owned(), None)]);
        spot(&mut app, Spot::Choice(0));
        spot(&mut app, Spot::More(true));
        write(&mut app, "PIN");
        app.key(Key::Tab, Mods::default(), "\t");
        app.pasted(" 1234\nmore");
        let otp = 3;
        spot(&mut app, Spot::Value(otp));
        write(&mut app, "nonsense!");
        assert!(matches!(spot(&mut app, Spot::Save), Action::Redraw));
        assert!(form(&app).error.is_some());
        app.key(Key::Char('a'), CTRL, "");
        app.pasted("gezd gnbv gy3t qojq");
        let action = app.key(Key::Char('s'), CTRL, "");
        done(&mut app, action);
        assert_eq!(app.value("PIN").unwrap().as_str(), "1234");
        assert_eq!(app.value(fields::OTP).unwrap().len(), 6);
        assert!(app.counts());
        let folder = row(&app, "Reisen");
        assert_eq!(rows(&app)[folder + 1], rows(&app)[row(&app, "Bahn")]);
    });
}

#[test]
fn what_was_typed_is_not_lost_by_a_click_beside_it() {
    german(|| {
        let mut app = open("stay");
        app.key(Key::Char('n'), CTRL, "");
        let google = row(&app, "Google");
        click(&mut app, Target::Row(google));
        let State::Open(o) = &app.state else { panic!() };
        assert!(o.form.is_none(), "nothing typed, nothing lost");
        app.key(Key::Char('e'), CTRL, "");
        write(&mut app, "x");
        assert!(matches!(click(&mut app, Target::Row(0)), Action::Tell(_)));
        let left = app.key(Key::Escape, Mods::default(), "");
        assert!(matches!(left, Action::Tell(_)));
        assert!(matches!(app.unsaved(), Some(Job::Put(_))), "for locking");
        spot(&mut app, Spot::Discard);
        assert!(app.unsaved().is_none());
        // A failed attempt leaves the form as it was.
        app.key(Key::Char('e'), CTRL, "");
        write(&mut app, "y");
        app.set_busy(true);
        assert!(app.tools().iter().all(|t| matches!(t.0, Target::Form(_))));
        assert!(app.not_saved(&niwoe_vault::Error::Conflict));
        assert!(form(&app).touched && form(&app).error.is_some());
    });
}

#[test]
fn hidden_values_are_not_copied_and_the_note_has_lines() {
    german(|| {
        let mut app = open("note");
        let google = row(&app, "Google");
        click(&mut app, Target::Row(google));
        app.key(Key::Char('e'), CTRL, "");
        spot(&mut app, Spot::Value(2));
        app.key(Key::Char('a'), CTRL, "");
        assert!(matches!(app.key(Key::Char('c'), CTRL, ""), Action::None));
        let last = form(&app).slots.len() - 1;
        app.key(
            Key::Tab,
            Mods {
                shift: true,
                ..Mods::default()
            },
            "",
        );
        for _ in 0..40 {
            if form(&app).focus == Spot::Value(last) {
                break;
            }
            app.key(Key::Tab, Mods::default(), "\t");
        }
        app.pasted("eins\r\nzwei");
        app.key(Key::Enter, Mods::default(), "\r");
        write(&mut app, "drei");
        assert_eq!(form(&app).slots[last].value.text, "eins\nzwei\ndrei");
        let place = form(&app).place(Spot::Value(last)).unwrap();
        let State::Open(o) = &app.state else { panic!() };
        assert!(place.y - o.scroll < app.height as f32, "is in sight");
    });
}

#[test]
fn the_bin_comes_first_and_going_for_ever_is_asked() {
    german(|| {
        let mut app = open("delete");
        let router = row(&app, "Router");
        click(&mut app, Target::Row(router));
        let action = app.delete();
        done(&mut app, action);
        let bin = row(&app, "Papierkorb");
        click(&mut app, Target::Row(bin));
        let router = row(&app, "Router");
        assert!(router > row(&app, "Papierkorb"));
        click(&mut app, Target::Row(router));
        assert!(matches!(app.delete(), Action::Redraw));
        assert!(matches!(
            app.key(Key::Enter, Mods::default(), "\r"),
            Action::None
        ));
        spot(&mut app, Spot::Back);
        app.delete();
        let action = spot(&mut app, Spot::Do);
        done(&mut app, action);
        let State::Open(o) = &app.state else { panic!() };
        assert!(!o.rows.iter().any(|r| &*r.name == "Router"));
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
        stick: None,
    };
    let config = cipher::recommended(cipher::measured_rounds());
    let mut vault = Vault::create(&file, &unlock, &kept.0, config).unwrap();
    fill(vault.db_mut());
    vault.save().unwrap();
}

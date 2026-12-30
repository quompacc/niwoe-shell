//! Another master password or key file.

use niwoe_scene::keys::{Key, Mods};
use niwoe_vault::Error;

use super::app::{Action, App, State, Target};
use super::edit::{Job, Saved};
use super::form::Spot;
use super::rekey::{NewKey, Rekey};
use super::sheet::Sheet;
use super::tests::{german, open, spot, write};
use crate::settings::Yubikey;

const PLAIN: Mods = Mods {
    ctrl: false,
    shift: false,
    alt: false,
};

fn sheet(app: &App) -> Option<&Rekey> {
    match &app.state {
        State::Open(o) => match &o.sheet {
            Some(Sheet::Key(rekey)) => Some(rekey),
            _ => None,
        },
        State::Locked(_) => None,
    }
}

/// The button in the head, where it is drawn.
fn start(app: &mut App) {
    let tools = app.tools();
    let (_, r) = tools.iter().find(|t| t.0 == Target::Rekey).unwrap();
    let (x, y) = (f64::from(r.x + r.w / 2.0), f64::from(r.middle()));
    app.press(x, y, PLAIN);
    app.release(x, y);
}

fn typed(app: &mut App) -> NewKey {
    write(app, "only a test");
    app.key(Key::Tab, PLAIN, "\t");
    write(app, "vier Worte sind lang");
    app.key(Key::Tab, PLAIN, "\t");
    app.pasted("vier Worte sind lang\n");
    match app.key(Key::Enter, PLAIN, "\r") {
        Action::Save(Job::Key(new)) => new,
        _ => panic!("ready to be changed"),
    }
}

#[test]
fn the_new_password_is_typed_twice_and_the_old_one_is_asked() {
    german(|| {
        let mut app = open("rekey");
        for width in [super::app::M.min_width, super::app::M.width] {
            app.resize(width, app.height);
            start(&mut app);
            assert!(sheet(&app).is_some());
            app.key(Key::Escape, PLAIN, "");
            assert!(sheet(&app).is_none());
        }
        start(&mut app);
        assert!(matches!(spot(&mut app, Spot::Do), Action::Redraw));
        assert!(sheet(&app).unwrap().error.is_some());
        spot(&mut app, Spot::Secret(1));
        write(&mut app, "kurz");
        assert!(sheet(&app).unwrap().hint().0.starts_with("Kurz"));
        app.key(Key::Enter, PLAIN, "\r");
        let said = sheet(&app).unwrap().error.as_deref();
        assert_eq!(said, Some("Die beiden Passwörter sind verschieden"));
        app.key(
            Key::BackSpace,
            Mods {
                ctrl: true,
                ..PLAIN
            },
            "",
        );
        spot(&mut app, Spot::Secret(0));
        let new = typed(&mut app);
        assert_eq!(new.current.as_str(), "only a test");
        assert_eq!(new.password.as_str(), "vier Worte sind lang");
        assert!(new.key_file.is_none());
        assert!(app.search.text.is_empty(), "nothing went elsewhere");
    });
}

#[test]
fn it_stays_until_it_is_done_and_says_what_was_wrong() {
    german(|| {
        let mut app = open("rekey-wrong");
        start(&mut app);
        typed(&mut app);
        app.set_busy(true);
        for key in [Key::Enter, Key::Escape, Key::Other] {
            assert!(matches!(app.key(key, PLAIN, "x"), Action::None));
        }
        assert!(matches!(spot(&mut app, Spot::Back), Action::Redraw));
        assert_eq!(sheet(&app).unwrap().typed[0].as_str(), "only a test");
        assert!(app.not_saved(&Error::WrongKey));
        let said = sheet(&app).unwrap().error.as_deref();
        assert_eq!(said, Some("Das bisherige Passwort ist falsch"));
        spot(&mut app, Spot::Back);
        assert!(sheet(&app).is_none());
    });
}

#[test]
fn a_key_file_is_made_chosen_or_left_and_remembered_even_when_locked() {
    german(|| {
        let mut app = open("rekey-file");
        start(&mut app);
        assert!(matches!(spot(&mut app, Spot::KeyPick), Action::PickKey));
        assert!(matches!(spot(&mut app, Spot::KeyNew), Action::MakeKey));
        app.file_trouble("Es gibt sie schon".into());
        assert!(sheet(&app).unwrap().error.is_some());
        app.new_key(None);
        assert!(sheet(&app).unwrap().key_file.is_none());
        app.new_key(Some("/a/b.keyx".into()));
        assert!(sheet(&app).unwrap().error.is_none());
        spot(&mut app, Spot::KeyNone);
        app.new_key(Some("/a/b.keyx".into()));
        assert!(app.settings.key_file.is_none(), "not before it is done");
        let new = typed(&mut app);
        let State::Open(o) = &app.state else { panic!() };
        let vault = Box::new(o.vault.clone());
        let database = vault.path().to_owned();
        let yubikey = Some(Yubikey { serial: 7, slot: 2 });
        let saved = |key_file| Saved {
            vault: vault.clone(),
            id: None,
            folder: None,
            taken: false,
            key: Some((key_file, yubikey)),
        };
        assert!(!app.rekeyed(&saved(new.key_file.clone())), "another one");
        app.settings.database = Some(database);
        app.lock();
        assert!(app.rekeyed(&saved(new.key_file)));
        assert_eq!(app.settings.key_file, Some("/a/b.keyx".into()));
        assert_eq!(app.settings.yubikey, yubikey);
        assert!(app.rekeyed(&saved(None)));
        assert!(app.settings.key_file.is_none());
    });
}

#[test]
fn afterwards_the_sheet_is_gone() {
    german(|| {
        let mut app = open("rekey-done");
        start(&mut app);
        let State::Open(o) = &app.state else { panic!() };
        let vault = Box::new(o.vault.clone());
        app.set_busy(true);
        app.saved(Saved {
            vault,
            id: None,
            folder: None,
            taken: false,
            key: Some((None, None)),
        });
        assert!(sheet(&app).is_none());
    });
}

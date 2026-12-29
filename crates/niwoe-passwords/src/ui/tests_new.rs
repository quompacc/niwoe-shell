//! A new database, and a better encryption for an old one.

use niwoe_scene::keys::{Key, Mods};

use super::app::{Action, App, State, Target};
use super::edit::Job;
use super::form::Spot;
use super::new::{Draft, Part};
use super::sheet::Sheet;
use super::tests::{click, done, german, open, row, spot, weak};
use crate::settings::Settings;

const PLAIN: Mods = Mods {
    ctrl: false,
    shift: false,
    alt: false,
};

fn new(app: &App) -> &Draft {
    let State::Locked(l) = &app.state else {
        panic!()
    };
    l.new.as_ref().expect("the card for a new one")
}

fn error(app: &App) -> Option<&str> {
    let State::Locked(l) = &app.state else {
        panic!()
    };
    l.error.as_deref()
}

fn press(app: &mut App, part: Part) -> Action {
    let places = new(app).places(app.width, app.height);
    let r = places
        .parts
        .iter()
        .find(|(p, _)| *p == part)
        .expect("is there")
        .1;
    let (x, y) = (f64::from(r.x + r.w / 2.0), f64::from(r.middle()));
    app.moved(x, y);
    app.press(x, y, PLAIN);
    app.release(x, y)
}

#[test]
fn a_new_database_needs_the_same_password_twice() {
    german(|| {
        let mut app = App::new(Settings::default());
        click(&mut app, Target::New);
        press(&mut app, Part::Make);
        assert!(error(&app).is_some(), "without a password there is none");
        app.key(Key::Other, PLAIN, "abc");
        app.key(Key::Tab, PLAIN, "\t");
        app.key(Key::Other, PLAIN, "abd");
        assert!(matches!(app.key(Key::Enter, PLAIN, "\r"), Action::Redraw));
        assert_eq!(error(&app), Some("Die beiden Passwörter sind verschieden"));
        app.key(Key::BackSpace, PLAIN, "");
        app.key(Key::Other, PLAIN, "c");
        assert!(error(&app).is_none());
        assert!(matches!(
            app.key(Key::Enter, PLAIN, "\r"),
            Action::PickPlace
        ));
        // While it is made nothing changes it.
        if let State::Locked(l) = &mut app.state {
            l.busy = true;
        }
        for key in [Key::Enter, Key::Escape, Key::Other] {
            assert!(matches!(app.key(key, PLAIN, "x"), Action::None));
        }
        assert!(matches!(press(&mut app, Part::Make), Action::Redraw));
        assert_eq!(new(&app).passwords[1].as_str(), "abc");
        if let State::Locked(l) = &mut app.state {
            l.busy = false;
        }
        app.key(Key::Escape, PLAIN, "");
        assert!(matches!(&app.state, State::Locked(l) if l.new.is_none()));
    });
}

#[test]
fn every_value_can_be_chosen_and_taken_back() {
    german(|| {
        let mut app = App::new(Settings::default());
        app.start_new();
        press(&mut app, Part::Manual);
        let usual = new(&app).rows();
        for (i, before) in usual.iter().enumerate().take(5) {
            press(&mut app, Part::More(i));
            assert_ne!(new(&app).rows()[i].1, before.1);
        }
        for i in 0..5 {
            press(&mut app, Part::Less(i));
        }
        assert_eq!(new(&app).rows(), usual);
        assert!(matches!(press(&mut app, Part::More(5)), Action::PickKey));
        app.new_key(Some("/a/b.keyx".into()));
        assert_eq!(new(&app).rows()[5].1, "b.keyx");
        press(&mut app, Part::Less(5));
        assert!(new(&app).key_file.is_none());
        press(&mut app, Part::Recommended);
        assert!(new(&app).manual.is_none());
        press(&mut app, Part::Back);
        app.new_key(Some("/a/b.keyx".into()));
        assert!(app.settings.key_file.is_none(), "not for another database");
    });
}

#[test]
fn an_old_encryption_is_renewed_only_when_wanted() {
    german(|| {
        let mut app = open("renew");
        weak(&mut app, true);
        let i = row(&app, "Verschlüsselung erneuern");
        click(&mut app, Target::Row(i));
        assert!(matches!(&app.state, State::Open(o) if matches!(o.sheet, Some(Sheet::Renew))));
        app.key(Key::Escape, PLAIN, "");
        assert!(matches!(&app.state, State::Open(o) if o.sheet.is_none() && o.weak));
        click(&mut app, Target::Row(i));
        let action = app.key(Key::Enter, PLAIN, "\r");
        assert!(matches!(action, Action::Save(Job::Renew)));
        click(&mut app, Target::Row(i));
        let action = spot(&mut app, Spot::Do);
        done(&mut app, action);
        let State::Open(o) = &app.state else { panic!() };
        assert!(!o.weak);
        assert!(o
            .rows
            .iter()
            .all(|r| &*r.name != "Verschlüsselung erneuern"));
    });
}

/// Without the rule niri paints the colour of the edge behind the glass.
#[test]
fn niri_knows_the_window_as_glass() {
    let config = include_str!("../../../../system/niri/config.kdl");
    let name = super::APP_ID.rsplit('.').next().unwrap();
    let rules = config.split("window-rule {").filter(|r| r.contains(name));
    assert!(rules
        .clone()
        .any(|r| r.contains("block-out-from \"screen-capture\"")));
    assert!(rules
        .clone()
        .any(|r| r.contains("draw-border-with-background false")));
    assert!(rules.clone().any(|r| r.contains("xray false")));
}

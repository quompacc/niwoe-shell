//! Folders and expiry dates in the window.

use niwoe_scene::keys::{Key, Mods};
use niwoe_vault::change::expires;
use niwoe_vault::fields;

use super::app::{Action, App, Open, State, Target, View};
use super::edit::Job;
use super::form::Spot;
use super::sheet::Sheet;
use super::tests::{click, done, form, german, open, row, spot, write};
use crate::tree::Item;

const PLAIN: Mods = Mods {
    ctrl: false,
    shift: false,
    alt: false,
};
const CTRL: Mods = Mods {
    ctrl: true,
    ..PLAIN
};

fn opened(app: &App) -> &Open {
    match &app.state {
        State::Open(o) => o,
        State::Locked(_) => panic!("locked"),
    }
}

fn names(app: &App) -> Vec<&str> {
    opened(app).rows.iter().map(|r| &*r.name).collect()
}

fn tools(app: &App) -> Vec<Target> {
    app.tools().into_iter().map(|t| t.0).collect()
}

/// A button of the head, pressed where it is drawn.
fn tool(app: &mut App, target: Target) -> Action {
    let tools = app.tools();
    let r = tools.iter().find(|t| t.0 == target).unwrap().1;
    let (x, y) = (f64::from(r.x + r.w / 2.0), f64::from(r.middle()));
    app.press(x, y, PLAIN);
    app.release(x, y)
}

#[test]
fn a_folder_shows_what_is_in_it_and_its_arrow_only_opens() {
    german(|| {
        let mut app = open("folder");
        let private = row(&app, "Privat");
        click(&mut app, Target::Row(private));
        let o = opened(&app);
        assert!(matches!(o.view, View::Folder(_)) && o.rows[private].open);
        assert_eq!(o.items.len(), 2);
        assert_eq!(tools(&app), [Target::Delete, Target::Edit, Target::New]);
        // Again: it closes, and still shows.
        click(&mut app, Target::Row(private));
        assert!(!opened(&app).rows[private].open);
        assert_eq!(opened(&app).items.len(), 2);
        // The arrow of another one.
        let home = row(&app, "Zuhause");
        let view = opened(&app).view;
        let r = app.row(home, 0.0);
        let (x, y) = (f64::from(r.x) + 12.0, f64::from(r.middle()));
        app.press(x, y, PLAIN);
        app.release(x, y);
        assert!(!names(&app).contains(&"Router"));
        assert_eq!(opened(&app).view, view);
        // A new entry goes into the folder that shows.
        app.key(Key::Char('n'), CTRL, "");
        assert_eq!(form(&app).folder.text, "Privat");
    });
}

#[test]
fn a_folder_gets_another_name() {
    german(|| {
        let mut app = open("rename");
        let private = row(&app, "Privat");
        click(&mut app, Target::Row(private));
        app.key(Key::Char('e'), CTRL, "");
        // All of it is selected.
        write(&mut app, "zuhause");
        assert!(matches!(spot(&mut app, Spot::Do), Action::Redraw));
        let error = |app: &App| match &opened(app).sheet {
            Some(Sheet::Name(n)) => n.error.is_some(),
            _ => panic!("no sheet"),
        };
        assert!(error(&app), "another one has it");
        app.key(Key::Char('a'), CTRL, "");
        app.key(Key::BackSpace, PLAIN, "");
        assert!(!error(&app));
        assert!(matches!(app.key(Key::Enter, PLAIN, ""), Action::Redraw));
        assert!(error(&app), "none");
        app.pasted(" Mara\nmore");
        spot(&mut app, Spot::NewName);
        let action = app.key(Key::Enter, PLAIN, "");
        assert!(matches!(&action, Action::Save(Job::Rename(_, n)) if n == "Mara"));
        done(&mut app, action);
        assert!(names(&app).contains(&"Mara") && !names(&app).contains(&"Privat"));
        assert!(matches!(opened(&app).view, View::Folder(_)));
        // The same name again is no change.
        app.key(Key::Char('e'), CTRL, "");
        assert!(matches!(app.key(Key::Enter, PLAIN, ""), Action::Redraw));
        assert!(opened(&app).sheet.is_none());
        app.key(Key::Char('e'), CTRL, "");
        app.key(Key::Escape, PLAIN, "");
        assert!(opened(&app).sheet.is_none());
    });
}

#[test]
fn a_folder_goes_into_the_bin_and_comes_back_or_goes_for_ever() {
    german(|| {
        let mut app = open("away");
        let private = row(&app, "Privat");
        click(&mut app, Target::Row(private));
        let action = tool(&mut app, Target::Delete);
        done(&mut app, action);
        assert_eq!(opened(&app).items.len(), 2, "of all entries");
        let bin = row(&app, "Papierkorb");
        click(&mut app, Target::Row(bin));
        let private = row(&app, "Privat");
        assert!(private > bin);
        click(&mut app, Target::Row(private));
        let action = tool(&mut app, Target::Restore);
        done(&mut app, action);
        assert!(row(&app, "Privat") < row(&app, "Papierkorb"));
        assert!(!tools(&app).contains(&Target::Restore));

        let action = app.delete();
        done(&mut app, action);
        let private = row(&app, "Privat");
        click(&mut app, Target::Row(private));
        assert!(matches!(app.delete(), Action::Redraw), "is asked");
        assert!(matches!(app.key(Key::Enter, PLAIN, ""), Action::None));
        let action = spot(&mut app, Spot::Do);
        done(&mut app, action);
        assert!(!names(&app).contains(&"Privat"));
    });
}

#[test]
fn an_expiry_is_chosen_typed_and_taken_away() {
    german(|| {
        let mut app = open("expiry");
        let router = row(&app, "Router");
        click(&mut app, Target::Row(router));
        let entry = |app: &App| {
            let View::Entry(id) = opened(app).view else {
                panic!("no entry")
            };
            let entry = opened(app).vault.db().entry(id).unwrap();
            (expires(&entry), entry.get(fields::TITLE).map(str::to_owned))
        };
        app.edit(false);
        spot(&mut app, Spot::Expires);
        // Without a choice Enter leaves it as it is.
        app.key(Key::Enter, PLAIN, "");
        assert!(!form(&app).touched);
        spot(&mut app, Spot::Expires);
        spot(&mut app, Spot::Choice(3));
        assert!(!form(&app).expiry.field.text.is_empty());
        let action = spot(&mut app, Spot::Save);
        done(&mut app, action);
        let year = entry(&app).0.unwrap() - niwoe_sys::local_time::unix_now();
        assert!((364 * 86_400..368 * 86_400).contains(&year));
        let list = &opened(&app).page.facts.list;
        assert!(list.iter().any(|(name, _)| *name == "Läuft ab"));

        app.edit(false);
        spot(&mut app, Spot::Expires);
        app.key(Key::Char('a'), CTRL, "");
        write(&mut app, "31.2.27");
        assert!(form(&app).list().is_none(), "nothing in the way");
        assert!(matches!(spot(&mut app, Spot::Save), Action::Redraw));
        assert!(form(&app).error.is_some());
        // For locking it stays what it was.
        assert!(matches!(app.unsaved(), Some(Job::Put(c)) if c.expires.is_some()));
        app.key(Key::Char('a'), CTRL, "");
        write(&mut app, "1.1.26");
        let action = spot(&mut app, Spot::Save);
        done(&mut app, action);
        let due = opened(&app).rows.iter().find(|r| r.item == Item::Due);
        assert_eq!(due.unwrap().count, Some(3), "has expired");

        app.edit(false);
        spot(&mut app, Spot::Expires);
        spot(&mut app, Spot::Choice(0));
        let action = spot(&mut app, Spot::Save);
        done(&mut app, action);
        assert_eq!(entry(&app), (None, Some("Router".into())));
    });
}

#[test]
fn enter_in_the_list_of_folders_does_not_move_an_entry() {
    german(|| {
        let mut app = open("stays");
        let google = row(&app, "Google");
        click(&mut app, Target::Row(google));
        app.edit(false);
        app.key(Key::Tab, PLAIN, "");
        assert_eq!(form(&app).focus, Spot::Folder);
        app.key(Key::Enter, PLAIN, "");
        assert_eq!(form(&app).folder.text, "Privat");
        assert!(!form(&app).touched);
    });
}

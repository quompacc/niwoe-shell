//! The steps in the head lead where they say.

use niwoe_scene::keys::{Key, Mods};

use super::app::{Action, App, State, Target, View};
use super::form::Spot;
use super::tests::{click, german, open, row, spot, write};

fn labels(app: &App) -> Vec<String> {
    app.crumbs().iter().map(|s| s.label.to_string()).collect()
}

/// Press step `i` where it is drawn.
fn step(app: &mut App, i: usize) -> Action {
    let r = app.crumbs()[i].rect;
    let (x, y) = (f64::from(r.x + r.w / 2.0), f64::from(r.middle()));
    app.press(x, y, Mods::default());
    assert_eq!(app.pressed, Target::Step(i));
    app.release(x, y)
}

fn view(app: &App) -> View {
    match &app.state {
        State::Open(o) => o.view,
        State::Locked(_) => panic!("locked"),
    }
}

#[test]
fn from_an_entry_every_step_leads_up() {
    german(|| {
        let mut app = open("crumbs");
        assert_eq!(labels(&app), ["Alle Einträge"]);
        let google = row(&app, "Google");
        click(&mut app, Target::Row(google));
        assert_eq!(labels(&app), ["Alle Einträge", "Privat", "Google"]);
        step(&mut app, 1);
        assert!(matches!(view(&app), View::Folder(_)));
        assert_eq!(labels(&app), ["Alle Einträge", "Privat"]);
        step(&mut app, 0);
        assert!(matches!(view(&app), View::All));
        // The last one is what is shown: the window is moved by it.
        let r = app.crumbs()[0].rect;
        let at = (f64::from(r.x + 2.0), f64::from(r.middle()));
        let pressed = app.press(at.0, at.1, Mods::default());
        assert!(matches!(pressed, Action::Move));
    });
}

#[test]
fn the_mouse_goes_back_one_step_at_a_time() {
    german(|| {
        let mut app = open("crumbs-back");
        assert!(matches!(app.go_back(), Action::None));
        let google = row(&app, "Google");
        click(&mut app, Target::Row(google));
        app.go_back();
        assert_eq!(labels(&app), ["Alle Einträge", "Privat"]);
        app.go_back();
        assert!(matches!(view(&app), View::All));
        // What was typed stays.
        let google = row(&app, "Google");
        click(&mut app, Target::Row(google));
        let ctrl = Mods {
            ctrl: true,
            ..Mods::default()
        };
        app.key(Key::Char('e'), ctrl, "");
        spot(&mut app, Spot::Value(0));
        write(&mut app, "x");
        assert!(matches!(app.go_back(), Action::Tell(_)));
        assert!(matches!(view(&app), View::Entry(_)));
    });
}

#[test]
fn a_step_does_not_throw_away_what_was_typed() {
    german(|| {
        let mut app = open("crumbs-typed");
        let google = row(&app, "Google");
        click(&mut app, Target::Row(google));
        let ctrl = Mods {
            ctrl: true,
            ..Mods::default()
        };
        app.key(Key::Char('e'), ctrl, "");
        spot(&mut app, Spot::Value(0));
        write(&mut app, "x");
        assert!(matches!(step(&mut app, 0), Action::Tell(_)));
        assert!(matches!(view(&app), View::Entry(_)));
    });
}

#[test]
fn in_a_narrow_window_the_first_steps_are_behind_dots() {
    german(|| {
        let mut app = open("crumbs-narrow");
        let google = row(&app, "Google");
        click(&mut app, Target::Row(google));
        let wide = app.crumbs();
        let end = wide.last().unwrap().rect.right();
        let less = app.tools().last().unwrap().1.x - end;
        app.resize(app.width - less as i32 - 20, app.height);
        assert_eq!(labels(&app), ["…", "Privat", "Google"]);
        step(&mut app, 0);
        assert!(matches!(view(&app), View::All));
    });
}

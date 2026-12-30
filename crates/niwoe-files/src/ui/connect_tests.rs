use std::path::{Path, PathBuf};

use niwoe_folder::Entry;
use tokio::sync::oneshot;

use super::app::{Action, App};
use super::app_tests::app;
use super::card::Button;
use super::connect::{entry, SERVER};
use super::context::Do;
use super::layout::{Row, Target};
use super::work::Errand;
use crate::net::devices::Device;
use crate::net::gvfs::{Ask, Login};
use crate::net::known::Known;
use crate::net::{self, device, parse};
use crate::ops::Secret;
use crate::settings::Settings;

/// A phone, its apps, a stick and a share nobody has opened yet.
pub fn plugged(app: &mut App) {
    let named = |name: &str, root| Device {
        name: name.into(),
        address: device(root).unwrap(),
    };
    app.near.devices = vec![
        named("iPhone von Mara", "afc://00-1F"),
        named("Dateien der Apps", "afc://00-1F:3"),
    ];
    app.near.known = vec![Known {
        label: "fotos (heimserver)".into(),
        address: parse("heimserver/fotos").unwrap(),
        folder: None,
        own: true,
    }];
    app.join_places();
}

pub fn found() -> Vec<Entry> {
    [
        ("Heimserver", "smb://192.0.2.10"),
        ("Werkstatt", "smb://192.0.2.17"),
    ]
    .map(|(name, at)| entry(name, "Server", SERVER, &parse(at).unwrap()))
    .to_vec()
}

fn row(app: &App, wanted: impl Fn(&Row) -> bool) -> (f64, f64) {
    let r = app.rows.iter().find(|r| wanted(r)).unwrap().rect();
    (f64::from(r.x + 9.0), f64::from(r.middle()))
}

fn click(app: &mut App, (x, y): (f64, f64)) -> Action {
    app.moved(x, y);
    app.press(x, y, Default::default());
    app.release(x, y, Default::default())
}

#[test]
fn a_share_at_the_left_connects_with_a_click_and_the_folder_stays() {
    let mut app = app(Settings::default());
    app.resize(1200, 1400);
    plugged(&mut app);
    let before = app.browser.dir.clone();
    let i = app.places.iter().position(|p| p.label.starts_with("fotos"));
    let at = row(&app, |r| matches!(r, Row::Place(n, _) if Some(*n) == i));
    let expected = parse("heimserver/fotos").unwrap();
    let action = click(&mut app, at);
    assert_eq!(action, Action::Do(Errand::Connect(expected.clone(), false)));
    assert_eq!(app.browser.dir, before);
    // It is no folder: nothing can be dropped on it.
    assert_eq!(app.onto(at.0, at.1, &["/a".into()]), None);
    assert_eq!(app.middle(at.0, at.1), Action::None);
    app.right(at.0, at.1);
    let entries = app.work.context.as_ref().unwrap().menu.entries();
    assert_eq!(entries, [Do::Connect, Do::Forget]);
    let forget = app.act(Do::Forget);
    assert_eq!(forget, Action::Do(Errand::Keep(expected, false)));
}

#[test]
fn servers_are_listed_and_lead_to_their_shares_and_back() {
    let mut app = app(Settings::default());
    app.resize(1200, 1400);
    let browse = row(&app, |r| matches!(r, Row::Browse(_)));
    assert_eq!(click(&mut app, browse), Action::Read);
    assert!(app.in_net());
    let g = app.browser.generation;
    app.browser.receive(g, found(), true, None);
    app.near.names = vec![("smb://192.0.2.10".into(), "Heimserver".into())];
    app.arrange();
    // They are no files: nothing to copy, move or throw away.
    app.browser.click(0, false, false);
    assert!(app.picked_paths().is_empty());
    assert!(!app.takes_files());
    assert_eq!(app.remove(false), Action::None);
    assert_eq!(app.open(0), Action::Read);
    assert_eq!(app.browser.dir, Path::new("smb://192.0.2.10"));
    assert_eq!(app.window_title(), "Heimserver");
    assert_eq!(app.crumbs.len(), 1);
    app.arrange();
    let names: Vec<&str> = app.crumbs.iter().map(|c| &*c.label).collect();
    assert_eq!(names, ["Netzwerk", "Heimserver"]);
    let share = parse("192.0.2.10/Meine Fotos").unwrap();
    let g = app.browser.generation;
    let list = vec![entry("Meine Fotos", "Freigabe", SERVER, &share)];
    app.browser.receive(g, list, true, None);
    let open = app.open(0);
    assert_eq!(open, Action::Do(Errand::Connect(share, false)));
    assert_eq!(app.back(), Action::Read);
    assert_eq!(app.browser.dir, Path::new(net::AROUND));
}

#[test]
fn the_card_gives_name_and_password_once_or_nothing() {
    let ask = |app: &mut App| {
        let (reply, answer) = oneshot::channel();
        let ask = Ask::Login {
            user: "mara".into(),
            wrong: true,
            can_keep: true,
            guest: false,
            reply,
        };
        app.ask_near("NAS", ask);
        answer
    };
    let mut app = app(Settings::default());
    let mut answer = ask(&mut app);
    let card = app.card().unwrap();
    assert!(!card.problem.is_empty() && card.on == 1);
    card.inputs[1].field.insert("geheim");
    app.answer(Button::Go);
    let login = answer.try_recv().unwrap().unwrap();
    assert!(!format!("{login:?}").contains("geheim"));
    let expected = Login {
        user: "mara".into(),
        password: Secret("geheim".into()),
        guest: false,
        keep: true,
    };
    assert_eq!(login, expected);
    let mut answer = ask(&mut app);
    app.answer(Button::Cancel);
    assert_eq!(answer.try_recv().unwrap(), None);
}

#[test]
fn an_address_is_typed_and_a_wrong_one_can_be_put_right() {
    let mut app = app(Settings::default());
    app.ask_server();
    app.card().unwrap().inputs[0].field.insert("http://nichts");
    app.answer(Button::Go);
    assert!(!app.card().unwrap().problem.is_empty());
    let field = &mut app.card().unwrap().inputs[0].field;
    field.select_all();
    field.insert(r"\\nas\fotos");
    let expected = parse("smb://nas/fotos").unwrap();
    let action = app.answer(Button::Go);
    assert_eq!(action, Action::Do(Errand::Connect(expected, true)));
    assert!(app.card().is_none());
}

#[test]
fn a_connection_shows_while_it_is_made_and_can_be_stopped() {
    let mut app = app(Settings::default());
    let stop = app.reaching(7, "NAS");
    assert_eq!(app.work.jobs.len(), 1);
    app.stop(0);
    assert!(stop.load(std::sync::atomic::Ordering::Relaxed));
    app.reached(7);
    assert!(app.work.jobs.is_empty());
    assert_eq!(app.hover, Target::None);
    let _: Vec<PathBuf> = app.picked_paths();
}

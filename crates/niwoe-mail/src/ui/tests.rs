use niwoe_i18n::{with_language, Language};
use niwoe_mail::accounts::Accounts;
use niwoe_mail::address::Address;
use niwoe_mail::net::Trouble;
use niwoe_mail::post::{News, Shut, State};
use niwoe_mail::providers::known;
use niwoe_mail::server::{Kind, Security};
use niwoe_mail::sync::Connection;
use niwoe_scene::keys::{Key, Mods};
use niwoe_scene::kit::Rect;

use super::app::{Action, App, Target, M};
use super::setup::{account, Part, Stage};

pub fn german(body: impl FnOnce()) {
    with_language(Language::German, body);
}

pub fn write(app: &mut App, text: &str) {
    for ch in text.chars() {
        app.key(Key::Other, Mods::default(), &ch.to_string());
    }
}

pub fn enter(app: &mut App) -> Action {
    app.key(Key::Enter, Mods::default(), "\r")
}

pub fn click(app: &mut App, target: Target) -> Action {
    let r = match target {
        Target::Setup(part) => {
            let places = app.places().unwrap().parts;
            places.into_iter().find(|(p, _)| *p == part).unwrap().1
        }
        Target::Add => app.add_row(),
        Target::Search => app.mails.search_place(app.width, app.height).unwrap(),
        Target::Further => {
            let pane = app.mails.panes(app.width, app.height).list.unwrap();
            app.mails.further_place(pane).unwrap()
        }
        Target::Name => app.name_place(),
        Target::Write(spot) => {
            let head = app.letter_tools().into_iter().find(|t| t.0 == spot);
            let pane = app.writing_pane();
            let writing = app.desk.writing.as_ref().unwrap();
            let r = writing.place(spot).unwrap_or_default();
            let y = r.y + pane.y - writing.scroll.0;
            head.map_or(Rect::new(r.x + pane.x, y, r.w, r.h), |t| t.1)
        }
        Target::Account(_) | Target::Shelf(_) | Target::All | Target::New | Target::Letter(_) => {
            let at = app.side().iter().position(|t| *t == target).unwrap();
            app.row(at)
        }
        _ => app.buttons().into_iter().find(|b| b.0 == target).unwrap().2,
    };
    let (x, y) = (f64::from(r.x + r.w / 2.0), f64::from(r.middle()));
    app.press(x, y, Mods::default());
    app.release(x, y)
}

/// The address typed and its servers found, as far as they are known.
pub fn searched(address: &str) -> App {
    let mut app = App::new(Ok(Accounts::default()));
    write(&mut app, address);
    let Action::Find(address) = enter(&mut app) else {
        panic!("not searched for");
    };
    app.setup.as_mut().unwrap().searched(known(&address));
    app
}

pub fn with_accounts(addresses: &[&str]) -> App {
    let mut accounts = Accounts::default();
    for address in addresses {
        let address = Address::parse(address).unwrap();
        let setup = known(&address).unwrap();
        let mut account = account(accounts.next_id(), &address, setup);
        account.name = "Erika Muster".into();
        accounts.add(account);
    }
    let mut app = App::new(Ok(accounts));
    app.heard(News::Open);
    app
}

#[test]
fn a_known_provider_needs_address_and_password_only() {
    let mut app = searched("erika@gmx.de");
    write(&mut app, "geheim");
    let Action::Try(setup, address) = enter(&mut app) else {
        panic!("not tried");
    };
    assert_eq!(setup.imap.host, "imap.gmx.net");
    assert_eq!(address.whole(), "erika@gmx.de");
    let draft = app.setup.as_mut().unwrap();
    assert_eq!(draft.stage, Stage::Trying(Kind::Imap));
    // Wrong: the servers and the password stay, to be put right.
    draft.failed(Kind::Imap, Trouble::Rejected);
    assert!(draft.error.is_some() && draft.password.len() == 6);
    app.added(account(0, &address, *setup));
    assert!(app.setup.is_none() && app.accounts.has("erika@gmx.de"));
}

#[test]
fn no_password_is_asked_for_before_the_servers_are_in_sight() {
    let mut app = App::new(Ok(Accounts::default()));
    let parts = app.places().unwrap().parts;
    assert!(parts.iter().all(|(part, _)| *part != Part::Password));
    write(&mut app, "kein Konto");
    assert_eq!(enter(&mut app), Action::Redraw);
    assert!(app.setup.as_ref().unwrap().error.is_some());
}

#[test]
fn an_unknown_provider_is_written_down_by_hand() {
    let mut app = searched("ich@verein.example");
    assert!(app.setup.as_ref().unwrap().by_hand);
    write(&mut app, "mail.verein.example");
    click(&mut app, Target::Setup(Part::Security(Kind::Smtp)));
    app.key(Key::Tab, Mods::default(), "\t");
    app.key(Key::Tab, Mods::default(), "\t");
    assert_eq!(app.setup.as_ref().unwrap().focus, Part::User(Kind::Imap));
    // The other server is missing: it says so, there.
    click(&mut app, Target::Setup(Part::Go));
    let draft = app.setup.as_ref().unwrap();
    assert_eq!(draft.focus, Part::Host(Kind::Smtp));
    write(&mut app, "smtp.verein.example");
    click(&mut app, Target::Setup(Part::Password));
    app.setup.as_mut().unwrap().pasted("geheim\n");
    let Action::Try(setup, _) = enter(&mut app) else {
        panic!("not tried");
    };
    assert_eq!((setup.imap.port, setup.smtp.port), (993, 587));
    assert_eq!(setup.smtp.security, Security::StartTls);
    assert_eq!(setup.imap.user, "ich@verein.example");
}

#[test]
fn a_port_of_ones_own_stays_with_other_encryption() {
    let mut app = searched("ich@verein.example");
    let draft = app.setup.as_mut().unwrap();
    draft.field(Part::Port(Kind::Imap)).unwrap().set("1143");
    click(&mut app, Target::Setup(Part::Security(Kind::Imap)));
    let draft = app.setup.as_ref().unwrap();
    assert_eq!(draft.written(Kind::Imap).port.text, "1143");
}

#[test]
fn where_only_the_browser_leads_in_no_password_is_taken() {
    let mut app = searched("erika@outlook.com");
    let parts = app.places().unwrap().parts;
    assert!(parts.iter().all(|(part, _)| *part != Part::Password));
    write(&mut app, "geheim");
    assert!(app.setup.as_ref().unwrap().password.is_empty());
    assert_eq!(enter(&mut app), Action::None);
}

#[test]
fn going_back_forgets_the_password_and_a_late_answer_changes_nothing() {
    let mut app = searched("erika@gmx.de");
    write(&mut app, "geheim");
    enter(&mut app);
    app.key(Key::Escape, Mods::default(), "");
    assert_eq!(app.setup.as_ref().unwrap().stage, Stage::Servers);
    app.key(Key::Escape, Mods::default(), "");
    let draft = app.setup.as_mut().unwrap();
    assert!(draft.password.is_empty());
    draft.searched(None);
    assert_eq!(draft.stage, Stage::Address);
}

#[test]
fn an_account_is_there_once_and_removed_only_when_asked_twice() {
    let mut app = with_accounts(&["erika@gmx.de", "erika@ik.me"]);
    click(&mut app, Target::Add);
    write(&mut app, "ERIKA@gmx.de");
    assert_eq!(enter(&mut app), Action::Redraw);
    assert!(app.setup.as_ref().unwrap().error.is_some());
    app.key(Key::Escape, Mods::default(), "");
    assert!(app.setup.is_none());
    click(&mut app, Target::Account(1));
    assert_eq!(click(&mut app, Target::Remove), Action::Redraw);
    assert_eq!(app.accounts.all.len(), 2);
    assert_eq!(click(&mut app, Target::Remove), Action::Removed(1));
    assert!(!app.accounts.has("erika@ik.me"));
}

#[test]
fn a_file_that_cannot_be_read_is_not_written_over() {
    let mut app = App::new(Err("line 3".into()));
    assert!(app.setup.is_none());
    let r = app.add_row();
    app.press(f64::from(r.x), f64::from(r.y), Mods::default());
    app.release(f64::from(r.x), f64::from(r.y));
    assert!(app.setup.is_none());
}

#[test]
fn every_card_fits_the_smallest_window() {
    for language in [Language::German, Language::English] {
        with_language(language, || {
            for address in [
                "erika@gmx.de",
                "a@gmail.com",
                "a@outlook.com",
                "a@x.example",
            ] {
                for by_hand in [false, true] {
                    let mut app = searched(address);
                    app.resize(M.min_width, M.min_height);
                    let draft = app.setup.as_mut().unwrap();
                    draft.by_hand |= by_hand;
                    let places = app.places().unwrap();
                    for (i, (part, r)) in places.parts.iter().enumerate() {
                        assert!(r.bottom() <= app.height as f32 - 8.0, "{address} {part:?}");
                        for (other, o) in &places.parts[i + 1..] {
                            let apart = r.right() <= o.x
                                || o.right() <= r.x
                                || r.bottom() <= o.y
                                || o.bottom() <= r.y;
                            assert!(apart, "{address}: {part:?} on {other:?}");
                        }
                    }
                }
            }
        });
    }
}

#[test]
fn what_is_stuck_can_be_tried_again() {
    let mut app = with_accounts(&["erika@gmx.de"]);
    let shown = |app: &App| -> Vec<Target> { app.buttons().iter().map(|b| b.0).collect() };
    let alone = [Target::Remove];
    assert_eq!(shown(&app), alone);
    app.heard(News::Shut(Shut::Keyring));
    assert_eq!(click(&mut app, Target::Again), Action::Again);
    app.heard(News::Shut(Shut::Key));
    assert_eq!(click(&mut app, Target::Anew), Action::Anew);
    app.heard(News::Open);
    assert_eq!(shown(&app), alone);
    let state = |connection| State {
        connection,
        first: false,
        kept: 0,
        why: None,
    };
    app.heard(News::Account(0, state(Connection::Rejected)));
    assert_eq!(shown(&app), [Target::Remove, Target::Again]);
    app.heard(News::Account(0, state(Connection::Connected)));
    assert_eq!(shown(&app), alone);
}

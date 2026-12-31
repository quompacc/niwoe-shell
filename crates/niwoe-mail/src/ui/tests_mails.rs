//! The folders, the list and the open mail, with made-up mails.

use niwoe_mail::desk::{Attachment, Line, Lines, Reading, Shelf};
use niwoe_mail::net::Role;
use niwoe_mail::post::{News, Taken};
use niwoe_mail::store::{Change, ListScope};
use niwoe_mail::sync::{Changes, FetchError};
use niwoe_scene::keys::{Key, Mods};

use super::app::{App, Target, M};
use super::mails::{Open, Want};
use super::tests::{click, with_accounts};
use super::tools::{Do, Tool};

const NOW: i64 = 1_798_640_000;

pub fn shelves(first: i64, unread: u32) -> Vec<Shelf> {
    let shelf = |i, role, name: &str, depth, unread| Shelf {
        id: first + i,
        role,
        name: name.into(),
        depth,
        unread,
    };
    vec![
        shelf(0, Some(Role::Inbox), "INBOX", 0, unread),
        shelf(1, Some(Role::Drafts), "Entwürfe", 0, 0),
        shelf(2, Some(Role::Sent), "Gesendet", 0, 0),
        shelf(3, Some(Role::Spam), "Spam", 0, 0),
        shelf(4, Some(Role::Trash), "Papierkorb", 0, 0),
        shelf(5, None, "Belege", 0, 2),
        shelf(6, None, "2026", 1, 0),
    ]
}

pub fn lines(scope: ListScope, ids: std::ops::Range<i64>, more: bool) -> Lines {
    const WHO: [(&str, &str, &str); 5] = [
        (
            "Anna Berger",
            "Treffen am Samstag",
            "Hallo zusammen, wir treffen uns um 14 Uhr am Bootshaus.",
        ),
        (
            "Stadtwerke Muster",
            "Ihre Rechnung für Dezember",
            "Guten Tag, im Anhang finden Sie Ihre Rechnung.",
        ),
        (
            "Verein der Freunde langer Vereinsnamen e. V.",
            "Einladung zur Mitgliederversammlung im neuen Jahr mit sehr langem Betreff",
            "Liebe Mitglieder,",
        ),
        (
            "Paketdienst",
            "Ihr Paket kommt heute",
            "Zwischen 14 und 16 Uhr.",
        ),
        ("service@bank.example", "", "Bitte bestätigen Sie Ihr Konto"),
    ];
    let line = |id: i64| {
        let i = id as usize % WHO.len();
        let (who, subject, snippet) = WHO[i];
        Line {
            id,
            folder: 1,
            who: who.into(),
            subject: subject.into(),
            snippet: snippet.into(),
            date: NOW - id * 20_000,
            unread: id % 4 == 0,
            flagged: i == 0,
            attachment: i == 1,
            doubtful: i == 4,
        }
    };
    Lines {
        scope,
        lines: ids.map(line).collect(),
        more,
        older: true,
    }
}

pub fn mail(id: i64) -> Reading {
    Reading {
        web: None,
        design: None,
        undrawn: false,
        loaded: false,
        id,
        subject: "Ihre Rechnung für Dezember und eine Frage zum neuen Vertrag im Januar".into(),
        from: ("Stadtwerke Muster".into(), "rechnung@stadtwerke.example".into()),
        to: "erika@gmx.de".into(),
        date: NOW - 20_000,
        warnings: Vec::new(),
        forged: false,
        text: "Guten Tag Erika Muster,\n\nim Anhang finden Sie Ihre Rechnung für Dezember. Der Betrag \
               wird am 5. Januar von Ihrem Konto abgebucht, Sie müssen nichts weiter tun.\n\n\
               Mit freundlichen Grüßen\nIhre Stadtwerke\n\n> Am 28. Dezember schrieb Erika Muster:\n\
               > Wann kommt denn die Rechnung?"
            .into(),
        links: Vec::new(),
        cut: false,
        attachments: vec![Attachment {
            part: 2,
            name: "Rechnung-12-2026.pdf".into(),
            size: 184_000,
        }],
    }
}

/// An inbox with mails, the second one open.
pub fn reading(accounts: &[&str]) -> App {
    let mut app = with_accounts(accounts);
    app.resize(M.width, M.height);
    for i in 0..accounts.len() as u32 {
        app.heard(News::Shelves(i, shelves(i64::from(i) * 10 + 1, 3)));
    }
    let scope = app.mails.scope.unwrap();
    app.wants();
    app.heard(News::Lines(lines(scope, 0..30, false)));
    app.mails.choose(1);
    app.heard(News::Read(1, Ok(Box::new(mail(1)))));
    app
}

#[test]
fn the_inbox_comes_by_itself_but_not_over_what_was_chosen() {
    let mut app = with_accounts(&["erika@gmx.de"]);
    assert!(!app.shows_mails());
    app.heard(News::Shelves(0, shelves(1, 0)));
    assert_eq!(app.wants(), [Want::List(ListScope::Folder(1), 100)]);
    click(&mut app, Target::Account(0));
    assert!(!app.shows_mails());
    app.heard(News::Shelves(0, shelves(1, 1)));
    assert!(!app.shows_mails());
    click(&mut app, Target::Shelf(6));
    assert_eq!(app.wants(), [Want::List(ListScope::Folder(6), 100)]);
    // The folder is gone at the provider: back to the inbox.
    app.heard(News::Shelves(0, shelves(1, 1)[..3].to_vec()));
    assert_eq!(app.mails.scope, Some(ListScope::Folder(1)));

    let mut two = with_accounts(&["erika@gmx.de", "erika@ik.me"]);
    two.heard(News::Shelves(0, shelves(1, 0)));
    assert_eq!(two.mails.scope, Some(ListScope::Unified));
}

#[test]
fn a_long_list_is_asked_for_in_parts() {
    let scope = ListScope::Folder(1);
    let mut app = with_accounts(&["erika@gmx.de"]);
    app.heard(News::Shelves(0, shelves(1, 0)));
    app.wants();
    app.heard(News::Lines(lines(scope, 0..100, true)));
    let over = (f64::from(M.side + 50), 300.0);
    app.wheel(10.0, over.0, over.1);
    assert_eq!(app.wants(), []);
    app.wheel(1000.0, over.0, over.1);
    assert_eq!(app.wants(), [Want::List(scope, 200)]);
    // All that is here: then the provider is asked, once.
    app.heard(News::Lines(lines(scope, 0..150, false)));
    app.wheel(1000.0, over.0, over.1);
    app.wheel(1000.0, over.0, over.1);
    assert_eq!(app.wants(), [Want::Older(scope)]);
    app.heard(News::Older(scope, true));
    assert_eq!(app.wants(), [Want::List(scope, 300)]);
}

#[test]
fn new_mail_does_not_move_what_is_read() {
    let scope = ListScope::Folder(1);
    let mut app = with_accounts(&["erika@gmx.de"]);
    app.heard(News::Shelves(0, shelves(1, 0)));
    app.heard(News::Lines(lines(scope, 5..60, false)));
    app.wheel(5.0, f64::from(M.side + 50), 300.0);
    let before = app.mails.list.0;
    app.heard(News::Lines(lines(scope, 2..60, false)));
    assert_eq!(app.mails.list.0, before + 3.0 * M.mail as f32);
    app.wants();
    let changes = |folders| Changes {
        folders,
        inbox: false,
        bodies: Vec::new(),
    };
    app.heard(News::Changed(changes(vec![7])));
    assert_eq!(app.wants(), []);
    app.heard(News::Changed(changes(vec![1])));
    assert_eq!(app.wants().len(), 1);
}

#[test]
fn a_mail_opens_and_a_late_answer_does_not_replace_it() {
    let mut app = reading(&["erika@gmx.de"]);
    app.wants();
    let key = |app: &mut App, key| app.key(key, Mods::default(), "");
    key(&mut app, Key::Down);
    assert_eq!(app.wants(), [Want::Read(2)]);
    app.heard(News::Read(1, Ok(Box::new(mail(1)))));
    assert!(matches!(app.mails.open, Some(Open::Waits)));
    app.heard(News::Read(2, Err(FetchError::Offline)));
    assert!(matches!(app.mails.open, Some(Open::Failed(_))));
    // What failed can be tried again.
    app.mails.choose(2);
    assert_eq!(app.wants(), [Want::Read(2)]);
    key(&mut app, Key::Escape);
    assert_eq!(app.mails.chosen, None);
}

#[test]
fn a_narrow_window_shows_the_list_or_the_mail() {
    let mut app = reading(&["erika@gmx.de"]);
    app.resize(M.min_width, M.min_height);
    let panes = app.mails.panes(app.width, app.height);
    assert!(panes.list.is_none() && panes.read.is_some());
    let r = app.back();
    let (x, y) = (f64::from(r.x + 5.0), f64::from(r.y + 5.0));
    app.press(x, y, Mods::default());
    app.release(x, y);
    let panes = app.mails.panes(app.width, app.height);
    assert!(panes.list.is_some() && panes.read.is_none());
}

#[test]
fn another_scale_breaks_the_lines_anew() {
    let mut app = reading(&["erika@gmx.de"]);
    let _scale = niwoe_ui::scale::enter(niwoe_ui::Scale::from_steps(180));
    app.arrange();
    let Some(Open::Here(_, page)) = &app.mails.open else {
        panic!("the mail is open");
    };
    assert_eq!(page.scale, niwoe_ui::Scale::from_steps(180));
}

#[test]
fn every_line_of_a_mail_stays_in_its_room() {
    let mut long = mail(1);
    long.text = format!(
        "{}\n{}",
        "x".repeat(5000),
        "wort und noch eines ".repeat(300)
    );
    let wide = [380.0, 583.0, 700.0, 2000.0];
    let all = [120, 150, 180, 210].map(|steps| wide.map(|width| (steps, width)));
    for (steps, width) in all.into_iter().flatten() {
        let _scale = niwoe_ui::scale::enter(niwoe_ui::Scale::from_steps(steps));
        let page = super::page::Page::new(&long, width, None);
        for piece in &page.pieces {
            assert!(piece.at.right() <= width);
            let w = niwoe_ui::measure_text(&piece.text, M.text).0 as f32;
            assert!(w <= piece.at.w, "{w} {} at {steps}", piece.text);
        }
        assert!(page.pieces.last().unwrap().at.bottom() <= page.height);
    }
}

fn changes(app: &mut App) -> Vec<(i64, Change)> {
    let wants = app.wants().into_iter();
    let changes = wants.filter_map(|w| match w {
        Want::Change(id, change) => Some((id, change)),
        _ => None,
    });
    changes.collect()
}

#[test]
fn a_mail_that_was_read_counts_as_read_once() {
    let mut app = reading(&["erika@gmx.de"]);
    // The first one was read before.
    assert_eq!(changes(&mut app), []);
    app.mails.choose(4);
    assert_eq!(changes(&mut app), []);
    app.heard(News::Read(4, Ok(Box::new(mail(4)))));
    assert_eq!(changes(&mut app), [(4, Change::Seen(true))]);
    // Marked as unread it stays that way while it is open.
    app.use_tool(Tool::Unread);
    assert_eq!(changes(&mut app), [(4, Change::Seen(false))]);
    assert!(app.mails.known(4).unwrap().unread);
}

#[test]
fn deleting_goes_to_the_trash_and_on_to_the_next() {
    let mut app = reading(&["erika@gmx.de"]);
    let key = |app: &mut App, key| app.key(key, Mods::default(), "");
    app.wants();
    key(&mut app, Key::Delete);
    assert_eq!(changes(&mut app), [(1, Change::Move(5))]);
    assert!(app.mails.known(1).is_none());
    assert_eq!(app.mails.chosen, Some(2));

    // In the trash it asks first, and a click beside it means no.
    for line in &mut app.mails.lines {
        line.folder = 5;
    }
    key(&mut app, Key::Delete);
    assert!(app.doing.is_some() && changes(&mut app).is_empty());
    app.press(5.0, 700.0, Mods::default());
    app.release(5.0, 700.0);
    assert!(app.doing.is_none() && changes(&mut app).is_empty());
    key(&mut app, Key::Delete);
    key(&mut app, Key::Down);
    key(&mut app, Key::Enter);
    assert_eq!(changes(&mut app), [(2, Change::Erase)]);

    // In a narrow window it goes back to the list.
    app.resize(M.min_width, M.min_height);
    app.use_tool(Tool::Flag);
    app.change(3, Change::Move(7));
    assert_eq!(app.mails.chosen, None);
}

#[test]
fn the_menu_moves_the_mail_it_was_opened_on() {
    let mut app = reading(&["erika@gmx.de"]);
    app.resize(M.width, M.height);
    let pane = app.mails.panes(app.width, app.height).list.unwrap();
    let r = app.mails.line(2, pane);
    app.right(f64::from(r.x + 40.0), f64::from(r.middle()));
    let doing = app.doing.as_ref().unwrap();
    assert_eq!(doing.mail, 2);
    let hover = |app: &mut App, r: niwoe_scene::kit::Rect| {
        let (x, y) = (f64::from(r.x + 30.0), f64::from(r.middle()));
        app.moved(x, y);
        (x, y)
    };
    let to = doing.menu.rect_of(Do::Folders).unwrap();
    hover(&mut app, to);
    let folders = app.doing.as_ref().unwrap().folders.as_ref().unwrap();
    // Not the one it lies in.
    assert_eq!(folders.entries().len(), 6);
    let to = folders.rect_of(Do::To(7)).unwrap();
    let (x, y) = hover(&mut app, to);
    assert!(app.doing.as_ref().unwrap().folders.is_some());
    app.wants();
    app.press(x, y, Mods::default());
    app.release(x, y);
    assert_eq!(changes(&mut app), [(2, Change::Move(7))]);
    // What was open stays open.
    assert_eq!(app.mails.chosen, Some(1));
    app.heard(News::Undone(Change::Move(7)));
    assert!(app.note.is_some());
}

#[test]
fn a_file_opens_by_its_row_and_is_kept_by_its_button() {
    let mut app = reading(&["erika@gmx.de"]);
    app.wants();
    let poke = |app: &mut App, target| {
        let all = (0..M.height).flat_map(|y| (0..M.width).step_by(5).map(move |x| (x, y)));
        let mut all = all.map(|(x, y)| (f64::from(x), f64::from(y)));
        let (x, y) = all.find(|(x, y)| app.at(*x, *y) == target).unwrap();
        app.press(x, y + 2.0, Mods::default());
        app.release(x, y + 2.0);
    };
    poke(&mut app, Target::File(0));
    assert_eq!(app.wants(), [Want::Show(1, 2)]);
    app.heard(News::Taken(Taken::Shown("/run/x/a.pdf".into())));
    assert_eq!(app.wants(), [Want::Start("/run/x/a.pdf".into())]);
    let name = "Rechnung-12-2026.pdf".to_owned();
    poke(&mut app, Target::KeepFile(0));
    assert_eq!(app.wants(), [Want::Keep(1, 2, name.clone())]);
    // One that is not opened out of a mail can still be kept.
    app.heard(News::Taken(Taken::OnlyKept(1, 2, name.clone())));
    assert_eq!(app.wants(), [Want::Keep(1, 2, name)]);
    app.heard(News::Taken(Taken::NoRoom));
    assert!(app.note.is_some());
}

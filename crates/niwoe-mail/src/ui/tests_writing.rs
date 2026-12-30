//! Writing, answering and sending, as far as the window goes.

use niwoe_mail::letter::{Answer, Attached, Flaw, Letter};
use niwoe_mail::post::News;
use niwoe_mail::store::{LetterLine, Stage};
use niwoe_scene::keys::{Key, Mods};
use niwoe_scene::window::{self, Button};

use super::app::{Action, App, Target, M};
use super::mails::Want;
use super::tests::{click, with_accounts, write};
use super::tests_mails::reading;
use super::tools::{Do, Tool};
use super::writing::Spot;

const CTRL: Mods = Mods {
    ctrl: true,
    shift: false,
    alt: false,
};

fn line(id: i64, stage: Stage, why: &str) -> LetterLine {
    LetterLine {
        id,
        account: 0,
        to: "anna@example.org".into(),
        subject: "Re: Treffen am Samstag".into(),
        stage,
        why: why.into(),
    }
}

fn letter(id: i64) -> Letter {
    Letter {
        id,
        account: 0,
        to: "Anna Berger <anna@example.org>".into(),
        cc: "Max <max@example.org>".into(),
        subject: "Re: Treffen am Samstag".into(),
        text: "\n\nAm 29.12.2026, 14:03 schrieb Anna Berger <anna@example.org>:\n\
               > Hallo zusammen, wir treffen uns um 14 Uhr am Bootshaus. Bringt bitte warme \
               Sachen mit, es soll windig werden.\n>\n> Anna\n"
            .into(),
        answers: vec!["1@example.org".into()],
        files: vec![Attached {
            id: 3,
            name: "Wegbeschreibung.pdf".into(),
            size: 184_000,
        }],
        ..Letter::default()
    }
}

/// An answer that was begun, with something written into it.
pub fn answering() -> App {
    let mut app = reading(&["erika@gmx.de", "erika@ik.me"]);
    app.use_tool(Tool::Answer(Answer::ReplyAll));
    let id = asked(&mut app);
    app.heard(News::Letter(Box::new(letter(id))));
    app.heard(News::Letters(vec![line(id, Stage::Written, "")]));
    write(
        &mut app,
        "Hallo Anna, ich komme gern und bringe Kaffee mit.",
    );
    app
}

/// One that did not go out, opened again.
pub fn failed() -> App {
    let mut app = reading(&["erika@gmx.de"]);
    let lines = vec![
        line(7, Stage::Failed, "receiver"),
        line(8, Stage::Waits, ""),
    ];
    app.heard(News::Letters(lines));
    click(&mut app, Target::Letter(7));
    app.heard(News::Letter(Box::new(letter(7))));
    app
}

/// The number of the answer that is asked for.
fn asked(app: &mut App) -> i64 {
    let wants = app.wants();
    let id = wants.iter().find_map(|w| match w {
        Want::Answer(_, _, id, _) => Some(*id),
        _ => None,
    });
    id.unwrap()
}

fn saved(wants: &[Want]) -> Option<&Letter> {
    wants.iter().find_map(|w| match w {
        Want::Save(letter) => Some(letter),
        _ => None,
    })
}

#[test]
fn a_new_mail_is_written_and_sent() {
    let mut app = with_accounts(&["erika@gmx.de"]);
    app.accounts.all[0].name = "Erika Muster".into();
    click(&mut app, Target::New);
    write(&mut app, "max@example.org");
    app.key(Key::Tab, Mods::default(), "\t");
    write(&mut app, "Hallo");
    app.key(Key::Enter, Mods::default(), "\r");
    write(&mut app, "Bis morgen");
    app.key(Key::Enter, Mods::default(), "\r");
    app.key(Key::Enter, CTRL, "\r");
    let wants = app.wants();
    let Some(Want::Send(letter, from)) = wants.last() else {
        panic!("not sent: {wants:?}");
    };
    assert_eq!(
        (letter.to.as_str(), letter.subject.as_str()),
        ("max@example.org", "Hallo")
    );
    assert_eq!(letter.text, "Bis morgen\n");
    assert_eq!(
        (from.name.as_str(), from.address.as_str()),
        ("Erika Muster", "erika@gmx.de")
    );
    assert!(app.desk.writing.is_none() && app.sends());
    app.heard(News::Letters(vec![line(letter.id, Stage::Leaves, "")]));
    assert!(app.sends());
    app.heard(News::Letters(Vec::new()));
    assert!(!app.sends());
}

#[test]
fn without_a_right_address_it_stays_and_says_so() {
    let mut app = with_accounts(&["erika@gmx.de"]);
    click(&mut app, Target::New);
    click(&mut app, Target::Write(Spot::Send));
    assert!(app.desk.writing.as_ref().unwrap().said.is_some());
    write(&mut app, "max@");
    click(&mut app, Target::Write(Spot::Send));
    let writing = app.desk.writing.as_ref().unwrap();
    assert!(writing.said.as_ref().unwrap().contains("max@"));
    assert!(!app.wants().iter().any(|w| matches!(w, Want::Send(..))));
}

#[test]
fn what_was_written_is_kept_and_nothing_else() {
    let mut app = reading(&["erika@gmx.de"]);
    app.wants();
    click(&mut app, Target::New);
    app.key(Key::Escape, Mods::default(), "");
    assert_eq!(app.wants(), []);
    click(&mut app, Target::New);
    write(&mut app, "max");
    app.key(Key::Escape, Mods::default(), "");
    assert_eq!(saved(&app.wants()).unwrap().to, "max");
    // The mail that was open is there again.
    assert!(app.desk.writing.is_none() && app.mails.chosen.is_some());

    // An answer nobody wrote anything into goes away again.
    app.use_tool(Tool::Answer(Answer::Reply));
    let id = asked(&mut app);
    app.heard(News::Letter(Box::new(letter(id))));
    app.key(Key::Escape, Mods::default(), "");
    assert_eq!(app.wants(), [Want::DropLetter(id)]);
}

#[test]
fn an_answer_begins_above_what_it_answers() {
    let mut app = answering();
    let writing = app.desk.writing.as_ref().unwrap();
    assert!(writing.text.text.starts_with("Hallo Anna"));
    assert!(writing.letter().answers == ["1@example.org"] && writing.copies);
    app.keep_letter();
    let wants = app.wants();
    assert!(saved(&wants).unwrap().text.contains("> Anna"));
    app.keep_letter();
    assert_eq!(app.wants(), []);
}

#[test]
fn one_that_is_not_waited_for_does_not_open() {
    let mut app = reading(&["erika@gmx.de"]);
    app.use_tool(Tool::Answer(Answer::Forward));
    let id = asked(&mut app);
    click(&mut app, Target::New);
    write(&mut app, "x");
    app.heard(News::Letter(Box::new(letter(id))));
    assert_eq!(app.desk.writing.as_ref().unwrap().to.text, "x");
}

#[test]
fn what_did_not_go_out_says_why() {
    let app = failed();
    assert!(app.desk.writing.as_ref().unwrap().said.is_some());
    // One that may not even be kept is there again as a whole.
    let mut app = with_accounts(&["erika@gmx.de"]);
    app.heard(News::NotSent(Box::new(letter(7)), Flaw::TooLarge));
    let writing = app.desk.writing.as_ref().unwrap();
    assert!(writing.said.is_some() && writing.dirty);
    assert_eq!(writing.letter(), letter(7));
}

#[test]
fn nothing_is_written_that_cannot_be_kept() {
    let mut app = App::new(Ok(with_accounts(&["erika@gmx.de"]).accounts));
    assert!(!app.side().contains(&Target::New));
    app.key(Key::Char('n'), CTRL, "");
    assert!(app.desk.writing.is_none());
    app.heard(News::Open);
    click(&mut app, Target::New);
    write(&mut app, "max");
    app.keep_letter();
    let id = saved(&app.wants()).unwrap().id;
    app.heard(News::NotKept(id));
    let writing = app.desk.writing.as_ref().unwrap();
    assert!(writing.dirty && writing.said.is_some());
}

#[test]
fn one_that_did_not_go_out_is_noticed_once() {
    let mut app = with_accounts(&["erika@gmx.de"]);
    app.heard(News::Letters(vec![line(7, Stage::Leaves, "")]));
    assert!(app.note.is_none());
    app.heard(News::Letters(vec![line(7, Stage::Failed, "later")]));
    assert!(app.note.take().is_some());
    app.heard(News::Letters(vec![line(7, Stage::Failed, "later")]));
    assert!(app.note.is_none());
}

#[test]
fn the_button_of_the_window_closes_it() {
    let mut app = with_accounts(&["erika@gmx.de"]);
    let place = window::places(app.frame, app.width as f32).find(|b| b.0 == Button::Close);
    let r = place.unwrap().1;
    let (x, y) = (f64::from(r.x + r.w / 2.0), f64::from(r.middle()));
    app.press(x, y, Mods::default());
    assert_eq!(app.release(x, y), Action::Close);
}

#[test]
fn throwing_away_asks_once_more() {
    let mut app = answering();
    let id = app.desk.writing.as_ref().unwrap().id;
    app.wants();
    click(&mut app, Target::Write(Spot::Discard));
    assert!(app.desk.writing.is_some() && app.doing.is_some());
    app.act(Do::Discard);
    assert!(app.desk.writing.is_none());
    assert_eq!(app.wants(), [Want::DropLetter(id)]);
}

#[test]
fn a_file_goes_along_only_with_what_is_kept() {
    let mut app = with_accounts(&["erika@gmx.de"]);
    click(&mut app, Target::New);
    click(&mut app, Target::Write(Spot::Attach));
    let wants = app.wants();
    assert!(
        matches!(wants[..], [Want::Save(_), Want::Attach(_)]),
        "{wants:?}"
    );
}

#[test]
fn text_is_selected_with_the_pointer_and_copied() {
    let mut app = with_accounts(&["erika@gmx.de"]);
    click(&mut app, Target::New);
    write(&mut app, "max@example.org");
    let pane = app.writing_pane();
    let r = app.desk.writing.as_ref().unwrap().place(Spot::To).unwrap();
    let y = f64::from(pane.y + r.middle());
    let x = f64::from(pane.x + r.x);
    app.press(x + 1.0, y, Mods::default());
    app.moved(x + 300.0, y);
    app.release(x + 300.0, y);
    let copied = app.key(Key::Char('c'), CTRL, "");
    assert_eq!(copied, Action::Copy("max@example.org".into()));
}

#[test]
fn the_page_fits_at_every_size() {
    for (w, h) in [(M.min_width, M.min_height), (M.width, M.height)] {
        for mut app in [answering(), failed()] {
            (app.frame.minimize, app.frame.fill) = (true, true);
            app.resize(w, h);
            let pane = app.writing_pane();
            let writing = app.desk.writing.as_ref().unwrap();
            for (spot, r) in &writing.places {
                assert!(
                    r.x >= 0.0 && r.right() <= pane.w && r.w > 20.0,
                    "{spot:?} {r:?}"
                );
            }
            let mut head: Vec<_> = app.letter_tools().iter().map(|t| t.1).collect();
            head.sort_by(|a, b| a.x.total_cmp(&b.x));
            assert!(head.windows(2).all(|w| w[0].right() <= w[1].x));
        }
    }
}

#[test]
fn a_mail_address_in_a_mail_begins_a_letter() {
    let mut app = reading(&["erika@gmx.de"]);
    app.write_new(niwoe_mail::letter::from_link("mailto:max@example.org?subject=Hallo").unwrap());
    let writing = app.desk.writing.as_ref().unwrap();
    assert_eq!(
        (writing.to.text.as_str(), writing.focus),
        ("max@example.org", Spot::Text)
    );
}

#[test]
fn the_name_others_see_can_be_changed() {
    let mut app = with_accounts(&["erika@gmx.de"]);
    app.accounts.all[0].name = String::new();
    app.wants();
    click(&mut app, Target::Name);
    write(&mut app, "Erika M.");
    app.key(Key::Enter, Mods::default(), "\r");
    assert_eq!(app.accounts.all[0].name, "Erika M.");
    assert_eq!(app.wants(), [Want::Accounts]);
}

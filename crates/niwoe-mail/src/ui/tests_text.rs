//! Marking and copying the text of a mail, and the links in it.

use niwoe_mail::clean::links_in_text;
use niwoe_mail::post::News;
use niwoe_scene::keys::{Key, Mods};
use niwoe_scene::kit::Rect;

use super::app::{Action, App, Target, M};
use super::mails::{Open, Want};
use super::tests_art::designed;
use super::tests_mails::{mail, reading};
use super::tools::Do;

const TEXT: &str = "Hallo Erika,\n\nmehr steht auf www.verein.example/plan, und das hier:\n\
                    http://192.168.1.1/x\n\n> Wann treffen wir uns?";

/// A plain mail with two links, one of them odd.
pub fn plain() -> App {
    let mut app = reading(&["erika@gmx.de"]);
    app.resize(M.width, M.height);
    let mut mail = mail(4);
    mail.text = TEXT.into();
    mail.links = links_in_text(TEXT);
    app.mails.choose(4);
    app.heard(News::Read(4, Ok(Box::new(mail))));
    app.wants();
    app
}

/// The middle of the first letter of `word`, as a point of the window.
fn at(app: &App, word: &str) -> (f64, f64) {
    let Some(Open::Here(mail, page)) = &app.mails.open else {
        panic!("not open");
    };
    let i = mail.text.find(word).unwrap();
    let holds = |p: &&super::page::Piece| p.range.contains(&i);
    let line = page.pieces.iter().find(holds).unwrap();
    let from = niwoe_ui::measure_text(&mail.text[line.range.start..i], M.text).0;
    let pane = pane(app);
    let y = pane.y + line.at.middle() - app.mails.read.0;
    (f64::from(pane.x + line.at.x + from as f32 + 1.0), y.into())
}

fn pane(app: &App) -> Rect {
    app.mails.panes(app.width, app.height).read.unwrap()
}

fn drag(app: &mut App, from: (f64, f64), to: (f64, f64)) {
    app.press(from.0, from.1, Mods::default());
    app.moved(to.0, to.1);
    app.release(to.0, to.1);
}

fn ctrl(app: &mut App, c: char) -> Action {
    let mods = Mods {
        ctrl: true,
        ..Mods::default()
    };
    app.key(Key::Char(c), mods, "")
}

fn copied(app: &mut App) -> String {
    match &app.wants()[..] {
        [Want::Copy(text)] => text.clone(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn what_is_marked_is_copied() {
    let mut app = plain();
    ctrl(&mut app, 'c');
    assert_eq!(app.wants(), []);
    let (from, to) = (at(&app, "Erika"), at(&app, "steht"));
    drag(&mut app, from, to);
    ctrl(&mut app, 'c');
    assert_eq!(copied(&mut app), "Erika,\n\nmehr ");
    // Backwards, too, and shift goes on from where it began.
    drag(&mut app, to, from);
    ctrl(&mut app, 'c');
    assert_eq!(copied(&mut app), "Erika,\n\nmehr ");
    let mods = Mods {
        shift: true,
        ..Mods::default()
    };
    let end = at(&app, "auf");
    app.press(end.0, end.1, mods);
    app.release(end.0, end.1);
    ctrl(&mut app, 'c');
    assert_eq!(copied(&mut app), "steht ");
    ctrl(&mut app, 'a');
    ctrl(&mut app, 'c');
    assert_eq!(copied(&mut app), TEXT);
    // A click marks nothing, and another mail begins anew.
    drag(&mut app, from, from);
    ctrl(&mut app, 'c');
    ctrl(&mut app, 'a');
    app.mails.choose(5);
    ctrl(&mut app, 'c');
    assert_eq!(app.wants(), [Want::Read(5)]);
}

#[test]
fn beyond_the_edge_the_text_comes_along() {
    let mut app = plain();
    let mut long = mail(4);
    long.text = "Zeile\n".repeat(200);
    app.heard(News::Read(4, Ok(Box::new(long))));
    let from = at(&app, "Zeile");
    app.press(from.0, from.1, Mods::default());
    for _ in 0..5 {
        app.moved(from.0, f64::from(app.height) + 5.0);
    }
    assert_eq!(app.mails.read.0, 5.0 * M.row as f32);
    app.release(from.0, from.1);
}

#[test]
fn links_in_the_text_open_and_odd_ones_ask_first() {
    let mut app = plain();
    let good = at(&app, "www.");
    app.press(good.0, good.1, Mods::default());
    app.release(good.0, good.1);
    let open = "https://www.verein.example/plan";
    assert_eq!(app.wants(), [Want::Open(open.into())]);
    let odd = at(&app, "192");
    app.press(odd.0, odd.1, Mods::default());
    app.release(odd.0, odd.1);
    assert_eq!(app.wants(), []);
    assert!(app.doing.is_some());
    app.act(Do::Follow(1));
    assert_eq!(app.wants(), [Want::Open("http://192.168.1.1/x".into())]);
    // The comma behind it is none of it.
    let comma = at(&app, ", und");
    app.moved(comma.0, comma.1);
    assert_eq!(app.touch.over, Target::Text);
}

#[test]
fn the_right_button_offers_what_can_be_copied() {
    let mut app = plain();
    let link = at(&app, "www.");
    app.right(link.0, link.1);
    app.act(Do::CopyLink(0));
    assert_eq!(copied(&mut app), "https://www.verein.example/plan");
    // Of a mail with a design there is a text, too.
    let mut app = designed();
    let pane = pane(&app);
    app.right(f64::from(pane.x) + 60.0, f64::from(pane.bottom()) - 40.0);
    app.act(Do::CopyAll);
    assert!(copied(&mut app).starts_with("Guten Tag"));
}

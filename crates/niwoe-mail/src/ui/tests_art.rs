use niwoe_mail::clean::Html;
use niwoe_mail::post::News;
use niwoe_mail::web::{Colors, Drawn, MOST_WIDTH};
use niwoe_scene::keys::Mods;
use niwoe_ui::Scale;

use super::app::{App, Target, M};
use super::mails::{Open, Want};
use super::page::Look;
use super::tests::german;
use super::tests_mails::{mail, reading};
use super::tools::Do;

const COLORS: Colors = Colors {
    text: [1, 1, 1],
    dim: [2, 2, 2],
    link: [3, 3, 3],
};

/// A mail with an honest link and one that is not.
pub fn designed() -> App {
    let mut web = Html::default();
    assert!(web.add(
        "<a href=https://a.example/x>a</a> <a href=https://evil.example>www.bank.de</a>\
         <img src=https://a.example/1.png>",
        &|_| None
    ));
    let mut app = reading(&["erika@gmx.de"]);
    app.resize(M.width, M.height);
    let mut mail = mail(4);
    mail.web = Some(web);
    app.mails.choose(4);
    app.heard(News::Read(4, Ok(Box::new(mail))));
    app.arrange();
    app.wants();
    // The text comes first; the button shows the design.
    assert!(app.mails.picture(COLORS).is_none() && has(&app, "Guten Tag"));
    press(&mut app, Look::Turn, Target::Design);
    app
}

/// Press a button of the open mail, where it is drawn. Its place.
fn press(app: &mut App, look: Look, target: Target) -> (f64, f64) {
    let pane = app.mails.panes(app.width, app.height).read.unwrap();
    let Some(Open::Here(_, page)) = &app.mails.open else {
        panic!("not open");
    };
    let r = page.button(look).unwrap();
    let (x, y) = (
        f64::from(pane.x + r.x + 9.0),
        f64::from(pane.y + r.middle()),
    );
    app.press(x, y, Mods::default());
    assert_eq!(app.touch.over, target);
    app.release(x, y);
    (x, y)
}

fn drawn(height: u32) -> Drawn {
    let links = vec![
        ([10.0, 20.0, 60.0, 30.0], 0),
        ([100.0, 20.0, 60.0, 30.0], 1),
        // More than there are: the sandbox may say anything.
        ([200.0, 20.0, 60.0, 30.0], 7),
    ];
    Drawn {
        picture: tiny_skia::Pixmap::new(600, height).unwrap(),
        links,
        cut: false,
    }
}

/// A point of the picture, as one of the window.
fn at(app: &App, x: f32, y: f32) -> (f64, f64) {
    let pane = app.mails.panes(app.width, app.height).read.unwrap();
    let Some(Open::Here(_, page)) = &app.mails.open else {
        panic!("not open");
    };
    let factor = niwoe_ui::scale::current().factor();
    let x = pane.x + M.pad as f32 + x / factor;
    let y = pane.y + page.web.unwrap() - app.mails.read.0 + y / factor;
    (f64::from(x), f64::from(y))
}

fn has(app: &App, words: &str) -> bool {
    let Some(Open::Here(_, page)) = &app.mails.open else {
        panic!("not open");
    };
    page.pieces.iter().any(|p| p.text.contains(words))
}

#[test]
fn it_is_drawn_once_for_each_size() {
    german(|| {
        let _scale = niwoe_ui::scale::enter(Scale::from_steps(180));
        let mut app = designed();
        let (key, order) = app.mails.picture(COLORS).unwrap();
        assert_eq!(order.zoom, 1.5);
        app.mails.asked(key, 1, None);
        assert!(app.mails.picture(COLORS).is_none());
        // Nothing of its text shows meanwhile, but what is left out does.
        assert!(!has(&app, "Guten Tag") && has(&app, "Beim Laden sieht"));
        let before = app.mails.page_height();
        app.mails.drew(1, Some(drawn(900)));
        assert!((app.mails.page_height() - before - 600.0).abs() < 20.0);
        assert!(app.mails.picture(COLORS).is_none());
        // Another width or other colours: once more, the old one stays so long.
        app.resize(M.width - 100, M.height);
        app.arrange();
        let (key, _) = app.mails.picture(COLORS).unwrap();
        app.mails.asked(key, 2, None);
        assert!(app.mails.art.drawn.is_some());
        // One for a mail that was left does not count.
        app.mails.choose(1);
        app.heard(News::Read(1, Ok(Box::new(mail(1)))));
        app.mails.drew(2, Some(drawn(900)));
        assert!(app.mails.art.drawn.is_none() && app.mails.picture(COLORS).is_none());
    });
}

/// A design grows with the window; written lines stay readable.
#[test]
fn a_design_grows_with_the_window() {
    german(|| {
        let mut app = designed();
        app.resize(2 * M.width, M.height);
        app.arrange();
        let pane = app.mails.panes(app.width, app.height).read.unwrap();
        let (_, order) = app.mails.picture(COLORS).unwrap();
        assert_eq!(order.width as i32, pane.w as i32 - 2 * M.pad);
        assert!(order.width as i32 > M.page_max);
        let grown = order.width as f32 / M.page_max as f32;
        assert!((order.zoom - grown.min(1.5)).abs() < 0.01 && order.zoom > 1.2);
        press(&mut app, Look::Turn, Target::Design);
        let Some(Open::Here(_, page)) = &app.mails.open else {
            panic!("not open");
        };
        assert_eq!(page.room as i32, M.page_max);
        // Wider than any drawing may be: it stops there instead of failing.
        press(&mut app, Look::Turn, Target::Design);
        app.resize(3 * MOST_WIDTH as i32, M.height);
        app.arrange();
        let (_, order) = app.mails.picture(COLORS).unwrap();
        assert_eq!((order.width, order.zoom), (MOST_WIDTH, 1.5));
    });
}

#[test]
fn what_cannot_be_drawn_shows_as_text() {
    german(|| {
        let mut app = designed();
        let (key, _) = app.mails.picture(COLORS).unwrap();
        app.mails.asked(key, 1, None);
        app.mails.drew(1, None);
        assert!(has(&app, "nicht zeichnen") && has(&app, "Guten Tag"));
        assert!(app.mails.picture(COLORS).is_none());
    });
}

#[test]
fn a_link_opens_and_a_trap_asks_first() {
    let _scale = niwoe_ui::scale::enter(Scale::from_steps(180));
    let mut app = designed();
    let (key, _) = app.mails.picture(COLORS).unwrap();
    app.mails.asked(key, 1, None);
    app.mails.drew(1, Some(drawn(900)));
    let click = |app: &mut App, (x, y)| {
        app.press(x, y, Mods::default());
        app.release(x, y);
        app.wants()
    };
    let there = at(&app, 40.0, 35.0);
    let open = |to: &str| vec![Want::Open(to.to_owned())];
    assert_eq!(click(&mut app, there), open("https://a.example/x"));
    let beside = at(&app, 230.0, 35.0);
    assert!(click(&mut app, beside).is_empty());

    let trap = at(&app, 130.0, 35.0);
    assert!(click(&mut app, trap).is_empty());
    let menu = &app.doing.as_ref().unwrap().menu;
    let r = menu.rect_of(Do::Follow(1)).unwrap();
    let sure = (f64::from(r.x + 5.0), f64::from(r.middle()));
    assert_eq!(click(&mut app, sure), open("https://evil.example/"));
    assert!(app.doing.is_none());

    // It goes along when the page is scrolled.
    app.mails.read.0 = 15.0;
    app.moved(there.0, there.1 - 15.0);
    assert_eq!(app.touch.over, Target::Link(0));
}

#[test]
fn pictures_are_loaded_only_by_the_button_and_once() {
    let mut app = designed();
    let pane = app.mails.panes(app.width, app.height).read.unwrap();
    press(&mut app, Look::Load, Target::Pictures);
    let (x, y) = press(&mut app, Look::Load, Target::Pictures);
    assert_eq!(app.wants(), [Want::Pictures(4)]);
    // What did not come is said; there is nothing to press any more.
    let Some(Open::Here(mail, _)) = &app.mails.open else {
        panic!()
    };
    let mut mail = mail.clone();
    mail.loaded = true;
    app.heard(News::Read(4, Ok(mail)));
    assert!(!app.mails.loading && !app.mails.button_at(Look::Load, x, y, pane));
}

#[test]
fn text_and_design_change_places() {
    german(|| {
        let mut app = designed();
        assert!(app.mails.picture(COLORS).is_some() && !has(&app, "Guten Tag"));
        press(&mut app, Look::Turn, Target::Design);
        assert!(app.mails.picture(COLORS).is_none() && has(&app, "Guten Tag"));
        // Without a text the design is all there is.
        let mut only = mail(4);
        let Some(Open::Here(open, _)) = &app.mails.open else {
            panic!()
        };
        only.web = open.design.clone();
        only.text.clear();
        app.heard(News::Read(4, Ok(Box::new(only))));
        assert!(app.mails.picture(COLORS).is_some());
    });
}

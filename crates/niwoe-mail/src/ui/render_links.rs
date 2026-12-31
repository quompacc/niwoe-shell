//! Drawing the page that connects the calendars or the contacts.

use niwoe_i18n::t;
use niwoe_mail::cal::place::Place;
use niwoe_mail::cal::{Kind, State};
use niwoe_mail::net::Trouble;
use niwoe_scene::draw::{line_height, symbol, text};
use niwoe_scene::input::{button, strong};
use niwoe_scene::kit::{round_fill, text_fit, Rect};
use niwoe_tokens::{FileDialog, Palette};
use niwoe_ui::effect::Symbol;
use tiny_skia::PixmapMut;

use super::app::{App, Target, M};
use super::links::Join;

pub fn links(out: &mut PixmapMut, app: &App, p: Palette) {
    let body = app.body();
    let (at, kind) = ((body.x, body.y), app.kind());
    let (title, sign) = match kind {
        Kind::Dates => (t!("Connect calendars"), Symbol::Calendar),
        Kind::People => (t!("Connect contacts"), Symbol::User),
    };
    strong(out, title, M.title, at, body.w, p.text);
    let (r, lines) = app.links_note();
    for (i, line) in lines.iter().enumerate() {
        let y = r.y + i as f32 * line_height(M.text);
        text(out, line, M.text, r.x, y, p.text_dim);
    }
    let first = app.links_account(0);
    let all = app.accounts.all.len();
    let card = Rect::new(first.x, first.y, first.w, first.h * all as f32);
    round_fill(out, card, M.card_radius as f32, FileDialog::fill(p));
    let pad = M.card_pad as f32;
    for (i, account) in app.accounts.all.iter().enumerate() {
        let r = app.links_account(i);
        if i > 0 {
            let line = Rect::new(r.x + pad, r.y, r.w - 2.0 * pad, 1.0);
            round_fill(out, line, 0.0, FileDialog::selected(p));
        }
        let state = app.links.states.get(&(account.id, kind));
        let connected = account.place(kind).is_some();
        let (said, wrong) = doing(
            kind,
            connected,
            state,
            app.links.places.get(&(account.id, kind)),
        );
        let (sign, ink) = match (wrong, connected) {
            (true, _) => (Symbol::Warning, p.warning),
            (false, true) => (sign, p.accent),
            (false, false) => (sign, p.text_dim),
        };
        symbol(out, sign, ink, M.icon, r.x + pad, r.middle());
        let x = r.x + 2.0 * pad + M.icon as f32;
        let mut room = r.right() - pad - x;
        if let Some((what, word, at)) = app.link_button(i) {
            let main = matches!(what, Join::Connect(_));
            let touch = app.touch.on(Target::Join(what));
            button(out, at, word, (main, true), touch, p);
            room = at.x - pad - x;
        }
        let (a, b) = (line_height(M.text), line_height(M.small));
        let top = (r.middle() - (a + b) / 2.0).round();
        text_fit(out, &account.address, M.text, x, top, room, p.text);
        text_fit(out, &said, M.small, x, top + a, room, p.text_dim);
    }
    if let Some(r) = app.links_again() {
        let touch = app.touch.on(Target::Join(Join::Again));
        button(out, r, t!("Try again"), (false, true), touch, p);
    }
}

/// How it stands with an account, and whether that is wrong.
fn doing(
    kind: Kind,
    connected: bool,
    state: Option<&State>,
    place: Option<&Option<Place>>,
) -> (String, bool) {
    let said = match (connected, state, place) {
        (true, Some(State::Fresh), _) => t!("Up to date"),
        (true, Some(State::Stuck(why)), _) => {
            let why = match why {
                Trouble::Rejected => t!("The server refuses the password"),
                Trouble::Unsafe => t!("No safe connection to the server"),
                Trouble::Network | Trouble::Timeout => t!("Not connected"),
                _ => t!("The server gives no answer that makes sense"),
            };
            return (why.into(), true);
        }
        (true, _, _) => match kind {
            Kind::Dates => t!("Fetching the appointments …"),
            Kind::People => t!("Fetching the contacts …"),
        },
        (false, _, Some(Some(Place::At(url)))) => {
            return (url.host_str().unwrap_or_default().into(), false);
        }
        (false, _, Some(Some(Place::Browser))) => {
            t!("Only with the login in the browser, which NIWOE cannot do yet")
        }
        (false, _, Some(Some(Place::Nowhere))) => t!("The provider names no server for it"),
        (false, _, _) => t!("Looking for the server …"),
    };
    (said.into(), false)
}

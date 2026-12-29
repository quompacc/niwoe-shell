//! Drawing an entry: its lines with what can be done with each, and the
//! facts beside them.

use niwoe_i18n::t;
use niwoe_scene::draw::{line_height, symbol, text};
use niwoe_scene::kit::{round_fill, state_fill, text_fit, Rect};
use niwoe_tokens::{FileDialog, Palette};
use niwoe_ui::effect::Symbol;
use niwoe_vault::{fields, otp, EntryRef};
use tiny_skia::PixmapMut;

use super::app::{App, Open, Target, M};
use super::page::{button, Facts};
use super::render::{ring, sign, strong, top_in, touched};
use crate::tree::{self, Kind, Line};

/// As many for every password: how long it is stays hidden too.
const DOTS: &str = "••••••••••••";

pub fn page(out: &mut PixmapMut, app: &App, o: &Open, entry: &EntryRef<'_>, p: Palette) {
    let body = app.body();
    let at = |r: Rect| Rect {
        x: r.x - body.x,
        y: r.y - body.y - o.scroll,
        ..r
    };
    let page = &o.page;
    let r = at(page.head);
    let name = tree::title(entry);
    let badge = Rect::new(r.x, r.y, r.h, r.h);
    sign(out, name, badge, M.sign_radius as f32, M.title);
    let x = badge.right() + M.card_pad as f32;
    let room = r.right() - x;
    let below = entry.get(fields::URL).map(server).unwrap_or_default();
    let (a, b) = (line_height(M.title), line_height(M.text));
    let high = if below.is_empty() { a } else { a + b };
    let top = (r.middle() - high / 2.0).round();
    strong(out, name, M.title, (x, top), room, p.text);
    text_fit(out, below, M.text, x, top + a, room, p.text_dim);

    for (caption, label, card) in &page.cards {
        let label = at(*label);
        text(out, caption, M.small, label.x, label.y, p.text_dim);
        round_fill(out, at(*card), M.card_radius as f32, FileDialog::fill(p));
    }
    for (i, (l, r)) in page.lines.iter().enumerate() {
        let r = at(*r);
        if r.bottom() < 0.0 || r.y > body.h {
            continue;
        }
        let first = page.cards.iter().any(|(_, _, c)| at(*c).y == r.y);
        if !first {
            hairline(
                out,
                Rect::new(r.x + M.card_pad as f32, r.y, r.w - M.card_pad as f32, 1.0),
                p,
            );
        }
        line(out, app, o, entry, (i, l), r, p);
    }
    facts(out, &page.facts, at, p);
}

/// The name of the server in an address.
fn server(address: &str) -> &str {
    let rest = address.split_once("://").map_or(address, |(_, rest)| rest);
    let rest = rest.split(['/', '?', '#']).next().unwrap_or_default();
    // A name and password before the server are nobody's business.
    rest.rsplit('@').next().unwrap_or_default()
}

fn hairline(out: &mut PixmapMut, r: Rect, p: Palette) {
    round_fill(out, r, 0.0, FileDialog::selected(p));
}

fn line(
    out: &mut PixmapMut,
    app: &App,
    o: &Open,
    entry: &EntryRef<'_>,
    (i, line): (usize, &Line),
    r: Rect,
    p: Palette,
) {
    let pad = M.card_pad as f32;
    let top = top_in(r, M.text);
    let label = match r.w < M.lines_min as f32 {
        true => M.label_small,
        false => M.label,
    } as f32;
    text_fit(
        out,
        &line.name,
        M.text,
        r.x + pad,
        top,
        label - M.row_pad as f32,
        p.text_dim,
    );
    let x = r.x + pad + label;
    let mut end = button(r, 0).x;
    let mut key = |nth, target, sign, on: bool| {
        let b = button(r, nth);
        let (hover, pressed) = touched(app, target);
        if let Some(color) = state_fill(p, false, hover, pressed) {
            round_fill(out, b, M.radius as f32, color);
        }
        let x = b.x + (b.w - M.button_icon as f32) / 2.0;
        let ink = if on { p.accent } else { p.text };
        symbol(out, sign, ink, M.button_icon, x, b.middle());
        end = end.min(b.x);
    };
    key(0, Target::Copy(i), Symbol::Copy, false);
    let shown = o.shown.contains(&line.field);
    let value = entry.get(&line.field).unwrap_or_default();
    match line.kind {
        Kind::Secret => key(1, Target::Show(i), Symbol::Eye, shown),
        Kind::Link if tree::web(value).is_some() => {
            key(1, Target::Web(i), Symbol::Globe, false);
        }
        _ => {}
    }
    let room = end - M.row_pad as f32 - x;
    match line.kind {
        Kind::Code => code(out, app, entry, (x, end), r, p),
        Kind::Secret if !shown => text_fit(out, DOTS, M.text, x, top, room, p.text),
        _ => {
            // One line: a break shows as a space, and is copied as it is.
            let one = match value.contains(char::is_control) {
                true => value.replace(char::is_control, " "),
                false => value.to_owned(),
            };
            let one = zeroize::Zeroizing::new(one);
            text_fit(out, &one, M.text, x, top, room, p.text);
        }
    }
}

/// The digits in two halves, and how long they are good for.
fn code(
    out: &mut PixmapMut,
    app: &App,
    entry: &EntryRef<'_>,
    (x, end): (f32, f32),
    r: Rect,
    p: Palette,
) {
    let Some(code) = otp::code(entry, app.now) else {
        return;
    };
    let ink = if code.left <= M.last {
        p.warning
    } else {
        p.accent
    };
    let seconds = end - M.seconds as f32;
    let left = format!("{} s", code.left);
    text(out, &left, M.text, seconds, top_in(r, M.text), ink);
    let centre = seconds - M.row_pad as f32 - M.ring / 2.0;
    let part = code.left as f32 / code.period as f32;
    let rest = FileDialog::selected(p);
    ring(out, (centre, r.middle()), part, ink, rest);
    let half = code.digits.len().div_ceil(2);
    let (a, b) = code.digits.split_at(half);
    let digits = zeroize::Zeroizing::new(format!("{a} {b}"));
    let room = centre - M.ring - x;
    strong(out, &digits, M.code, (x, top_in(r, M.code)), room, p.text);
}

fn facts(out: &mut PixmapMut, f: &Facts, at: impl Fn(Rect) -> Rect, p: Palette) {
    round_fill(out, at(f.card), M.card_radius as f32, FileDialog::fill(p));
    let line = line_height(M.text);
    let pad = M.row_pad as f32;
    if let Some((word, r)) = &f.due {
        let r = at(*r);
        round_fill(out, r, M.radius as f32, FileDialog::selected(p));
        let icon = M.button_icon;
        let y = r.y + pad;
        symbol(
            out,
            Symbol::Clock,
            p.warning,
            icon,
            r.x + pad,
            y + line / 2.0,
        );
        let x = r.x + 2.0 * pad + icon as f32;
        let room = r.right() - pad - x;
        strong(out, t!("Change password"), M.text, (x, y), room, p.text);
        text_fit(out, word, M.text, x, y + line, room, p.text_dim);
    }
    let below = M.caption as f32;
    if !f.note.is_empty() {
        let r = at(f.note_at);
        text(out, t!("NOTE"), M.small, r.x, r.y, p.text_dim);
        for (i, s) in f.note.iter().enumerate() {
            let y = r.y + below + i as f32 * line;
            text_fit(out, s, M.text, r.x, y, r.w, p.text);
        }
    }
    if !f.files.is_empty() {
        let r = at(f.files_at);
        text(out, t!("ATTACHMENTS"), M.small, r.x, r.y, p.text_dim);
        for (i, name) in f.files.iter().enumerate() {
            let y = r.y + below + (i as i32 * M.row) as f32;
            let one = Rect::new(r.x, y, r.w, M.row as f32);
            symbol(out, Symbol::Document, p.text_dim, M.icon, r.x, one.middle());
            let x = r.x + M.icon as f32 + pad;
            text_fit(
                out,
                name,
                M.text,
                x,
                top_in(one, M.text),
                r.right() - x,
                p.text,
            );
        }
    }
    let list = at(f.list_at);
    for (i, (name, value)) in f.list.iter().enumerate() {
        let y = list.y + (i as i32 * M.fact) as f32;
        let r = Rect::new(list.x, y, list.w, M.fact as f32);
        hairline(out, Rect { h: 1.0, ..r }, p);
        let top = top_in(r, M.text);
        text(out, name, M.text, r.x, top, p.text_dim);
        let w = niwoe_ui::measure_text(value, M.text).0 as f32;
        text(out, value, M.text, r.right() - w, top, p.text);
    }
}

#[cfg(test)]
mod tests {
    use super::server;

    #[test]
    fn under_the_name_stands_the_server_alone() {
        assert_eq!(
            server("https://accounts.google.com/x?y"),
            "accounts.google.com"
        );
        assert_eq!(server("musterbank.example"), "musterbank.example");
        assert_eq!(server("http://me:secret@nas:80/a"), "nas:80");
    }
}

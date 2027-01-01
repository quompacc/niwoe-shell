//! Drawing the contacts.

use std::collections::HashMap;
use std::sync::Arc;

use niwoe_i18n::t;
use niwoe_mail::cal::people::{By, Contact};
use niwoe_mail::cal::{Kind, State};
use niwoe_scene::draw::{line_height, symbol, text, text_centered};
use niwoe_scene::input::{search, strong, top_in};
use niwoe_scene::kit::{
    capsule_fill, clipped, hairline, round_fill, scroll_handle, sign_in, state_fill, text_fit, Rect,
};
use niwoe_scene::{picture, scroll};
use niwoe_tokens::{FileDialog, Palette};
use niwoe_ui::effect::Symbol;
use tiny_skia::{Pixmap, PixmapMut};

use super::app::{App, Target, M};
use super::people::{columns, initials, name_of, Row, Who};
use super::render_links;
use super::render_mails::Scratch;

/// The pictures drawn last, made for the size they have there.
#[derive(Default)]
pub struct Faces(HashMap<(i64, u32), Made>);

/// What it was made from; `None` if nobody can read it.
type Made = (Arc<[u8]>, Option<Pixmap>);

impl Faces {
    /// Several screens full; what is more goes.
    const MOST: usize = 200;

    fn get(&mut self, contact: &Contact, side: u32) -> Option<&Pixmap> {
        let face = contact.face.as_ref()?;
        let key = (contact.id, side);
        let held = |f: &Made| Arc::ptr_eq(&f.0, face) || f.0 == *face;
        if !self.0.get(&key).is_some_and(held) {
            if self.0.len() >= Self::MOST {
                self.0.clear();
            }
            let made = picture::decode(face).and_then(|i| picture::pixmap(&i, side));
            self.0.insert(key, (face.clone(), made));
        }
        self.0.get(&key)?.1.as_ref()
    }
}

pub fn people(out: &mut PixmapMut, app: &App, p: Palette, scratch: &mut Scratch) {
    if app.links.on {
        return render_links::links(out, app, p);
    }
    let all = app.people_panes();
    if let Some(r) = all.list {
        list(out, app, r, p, scratch);
        if all.read.is_some() {
            let edge = Rect::new(r.right(), 0.0, 1.0, app.height as f32);
            hairline(out, p, edge);
        }
    } else {
        let r = app.back();
        let touch = app.touch.on(Target::Who(Who::Back));
        if let Some(color) = state_fill(p, false, touch.0, touch.1) {
            round_fill(out, r, M.radius as f32, color);
        }
        sign_in(out, Symbol::ChevronLeft, p.text, M.icon, r);
    }
    if let Some(contact) = app.people.contact() {
        card(out, app, contact, p, scratch);
    }
}

fn list(out: &mut PixmapMut, app: &App, r: Rect, p: Palette, scratch: &mut Scratch) {
    let people = &app.people;
    let count = people.shown().count();
    let head = Rect::new(r.x, 0.0, r.w, M.head as f32);
    let x = r.x + (M.side_pad + M.row_pad) as f32;
    let title = match count {
        1 => t!("1 contact").to_owned(),
        n => t!("{n} contacts", n = n),
    };
    let at = (x, top_in(head, M.text));
    strong(out, &title, M.text, at, r.w, p.text);
    if let Some(place) = app.people_search() {
        let look = (place, M.radius as f32);
        search(out, &people.field, look, true, t!("Search##field"), p);
    }
    if count == 0 {
        let asks = |s: (&(u32, Kind), &State)| s.0 .1 == Kind::People && *s.1 == State::Asking;
        let said = match people.field.text.trim().is_empty() {
            true if app.links.states.iter().any(asks) => t!("Fetching the contacts …"),
            true => t!("No contacts"),
            false => t!("Nothing found"),
        };
        let y = r.y + M.gap_small as f32;
        return text_fit(out, said, M.text, x, y, r.w, p.text_dim);
    }
    clipped(out, &mut scratch.list, r, |out| {
        for (i, contact) in people.shown().enumerate() {
            let mut line = app.person(i, r);
            (line.x, line.y) = (line.x - r.x, line.y - r.y);
            if line.bottom() > 0.0 && line.y < r.h {
                person(out, app, contact, line, p, &mut scratch.faces);
            }
        }
    });
    let pad = M.side_pad as f32;
    let lane = Rect::new(r.right() - pad, r.y, pad, r.h);
    let height = (count as i32 * M.contact + M.side_pad) as f32;
    if let Some(r) = scroll::handle(lane, r.h, height, people.list.0) {
        scroll_handle(out, p, r, false);
    }
}

fn person(
    out: &mut PixmapMut,
    app: &App,
    contact: &Contact,
    r: Rect,
    p: Palette,
    faces: &mut Faces,
) {
    let touch = app.touch.on(Target::Who(Who::Contact(contact.id)));
    let here = app.people.open == Some(contact.id);
    if let Some(color) = state_fill(p, here, touch.0, touch.1) {
        round_fill(out, r, M.radius as f32, color);
    }
    let (pad, side) = (M.row_pad as f32, M.initials as f32);
    let sign = Rect::new(r.x + pad, r.middle() - side / 2.0, side, side);
    round(out, contact, sign, M.small, p, faces);
    let x = sign.right() + pad;
    let room = r.right() - pad - x;
    let mail = contact.mails().next();
    let below = match (contact.company.as_str(), mail) {
        (company, _) if !company.is_empty() && company != contact.name => company,
        (_, Some(mail)) if mail != contact.name => mail,
        _ => "",
    };
    let (a, b) = (line_height(M.text), line_height(M.small));
    if below.is_empty() {
        return text_fit(
            out,
            name_of(contact),
            M.text,
            x,
            top_in(r, M.text),
            room,
            p.text,
        );
    }
    let y = (r.middle() - (a + b) / 2.0).round();
    text_fit(out, name_of(contact), M.text, x, y, room, p.text);
    text_fit(out, below, M.small, x, y + a, room, p.text_dim);
}

/// The picture, or the initials on a round ground; a sign for somebody
/// without either.
fn round(
    out: &mut PixmapMut,
    contact: &Contact,
    r: Rect,
    size: f32,
    p: Palette,
    faces: &mut Faces,
) {
    if let Some(face) = faces.get(contact, picture::side(r.w)) {
        return picture::paint(out, face, r, r.w / 2.0);
    }
    capsule_fill(out, r, FileDialog::selected(p));
    let word = initials(&contact.name);
    match word.is_empty() {
        true => sign_in(out, Symbol::User, p.text_dim, M.icon, r),
        false => text_centered(out, &word, size, r.x + r.w / 2.0, top_in(r, size), p.text),
    }
}

fn card(out: &mut PixmapMut, app: &App, contact: &Contact, p: Palette, scratch: &mut Scratch) {
    let (Some(head), Some(list)) = (app.card_head(), app.card_list()) else {
        return;
    };
    let sign = Rect::new(head.x, head.y, head.h, head.h);
    round(out, contact, sign, M.title, p, &mut scratch.faces);
    let x = sign.right() + M.gap as f32;
    let room = head.right() - x;
    let also = [&contact.role, &contact.company].into_iter();
    let also = also.map(String::as_str);
    let mut also: Vec<&str> = also
        .filter(|s| !s.is_empty() && *s != contact.name)
        .collect();
    also.dedup();
    let (a, b) = (line_height(M.title), line_height(M.text));
    let height = if also.is_empty() { a } else { a + b };
    let y = (head.middle() - height / 2.0).round();
    strong(out, name_of(contact), M.title, (x, y), room, p.text);
    text_fit(out, &also.join(" · "), M.text, x, y + a, room, p.text_dim);

    let people = &app.people;
    if people.rows.is_empty() {
        return;
    }
    clipped(out, &mut scratch.read, list, |out| {
        for kind in people.rows.chunk_by(|_, next| next.sign.is_none()) {
            let (top, end) = (kind[0].top, &kind[kind.len() - 1]);
            let height = end.top + end.height - top;
            let ground = Rect::new(0.0, top - people.card.0, list.w, height);
            round_fill(out, ground, M.card_radius as f32, FileDialog::fill(p));
        }
        for (i, row) in people.rows.iter().enumerate() {
            let r = Rect::new(0.0, row.top - people.card.0, list.w, row.height);
            if r.bottom() > 0.0 && r.y < list.h {
                line(out, app, contact, (i, row), r, p);
            }
        }
    });
    let pad = M.side_pad as f32;
    let lane = Rect::new(list.right(), list.y, pad, list.h);
    if let Some(r) = scroll::handle(lane, list.h, people.height, people.card.0) {
        scroll_handle(out, p, r, false);
    }
}

fn line(
    out: &mut PixmapMut,
    app: &App,
    contact: &Contact,
    (i, row): (usize, &Row),
    r: Rect,
    p: Palette,
) {
    let (pad, icon) = (M.card_pad as f32, M.icon as f32);
    let [(word, wide), (said, _)] = columns(r.w);
    if row.sign.is_none() {
        let line = Rect::new(r.x + word, r.y, r.w - word - pad, 1.0);
        round_fill(out, line, 0.0, FileDialog::selected(p));
    }
    let touch = app.touch.on(Target::Who(Who::Row(i)));
    if let Some(color) = state_fill(p, false, touch.0, touch.1) {
        round_fill(out, r, M.card_radius as f32, color);
    }
    let mut y = r.y + M.card_line as f32;
    let middle = y + line_height(M.text) / 2.0;
    if let Some(sign) = row.sign {
        symbol(out, sign, p.accent, M.icon, r.x + pad, middle);
    }
    text_fit(out, &row.label, M.text, r.x + word, y, wide, p.text_dim);
    for line in &row.lines {
        text(out, line, M.text, r.x + said, y, p.text);
        y += line_height(M.text);
    }
    // What a press does, and that it did.
    let copied = app.people.copied == Some(i);
    let way = row.way.and_then(|w| contact.ways.get(w));
    let sign = match way.map(|w| w.by) {
        _ if copied => Symbol::Check,
        Some(By::Mail) => Symbol::Pencil,
        Some(By::Web) => Symbol::ArrowRight,
        Some(_) => Symbol::Copy,
        None => return,
    };
    if copied || touch.0 {
        let ink = if copied { p.accent } else { p.text_dim };
        symbol(out, sign, ink, M.icon, r.right() - pad - icon, r.middle());
    }
}

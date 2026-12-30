//! Drawing the window: the glass, the rows at the left, the head with the
//! window's buttons, the card that opens a database. An entry is drawn in
//! `render_page.rs`.

use niwoe_i18n::t;
use niwoe_scene::draw::{line_height, stroke, symbol, text};
use niwoe_scene::kit::{
    capsule_fill, clipped, focus_ring, rim, round_fill, shadow, state_fill, switch, text_fit,
    text_in, Rect,
};
use niwoe_scene::{window, Style};
use niwoe_tokens::{Color, Elevation, FileDialog, Palette};
use niwoe_ui::effect::Symbol;
use niwoe_vault::due::due;
use niwoe_vault::fields;
use tiny_skia::{Pixmap, PixmapMut};

use super::app::{App, Locked, Open, State, Target, View, M};
use super::card::{card_words, file_name};
use super::render_form::{contents, word};
use crate::tree::{self, Item};

/// What a picture is drawn with.
pub struct Frame<'a> {
    pub style: &'a Style,
    /// The ground of every window ([`niwoe_tokens::WindowBar::ground`]).
    pub ground: niwoe_tokens::Color,
    pub scratch: &'a mut Scratch,
}

/// Canvases kept for the next picture.
#[derive(Default)]
pub struct Scratch {
    side: Option<Pixmap>,
    body: Option<Pixmap>,
}

impl Scratch {
    /// Pictures of passwords go with the database.
    pub fn forget(&mut self) {
        *self = Scratch::default();
    }
}

pub fn render(bytes: &mut [u8], width: u32, height: u32, app: &mut App, f: &mut Frame) {
    bytes.fill(0);
    let Some(mut out) = niwoe_ui::scale::canvas(bytes, width, height) else {
        return;
    };
    let out = &mut out;
    let p = f.style.palette;
    let all = Rect::new(0.0, 0.0, width as f32, height as f32);
    round_fill(out, all, 0.0, f.ground);
    match &app.state {
        State::Locked(locked) => match &locked.new {
            Some(new) => super::render_new::card(out, app, locked, new, p),
            None => card(out, app, locked, p),
        },
        State::Open(open) => {
            side(out, app, open, p, &mut f.scratch.side);
            head(out, app, open, p);
            super::render_form::tools(out, app, open, p);
            clipped(out, &mut f.scratch.body, app.body(), |out| {
                if let Some(form) = &open.form {
                    return super::render_form::form(out, app, open, form, p);
                }
                match open.view {
                    View::Entry(id) => {
                        if let Some(entry) = open.vault.db().entry(id) {
                            super::render_page::page(out, app, open, &entry, p);
                        }
                    }
                    _ => list(out, app, open, p),
                }
            });
            scrollbar(out, app, open, p);
        }
    }
    if let State::Open(open) = &app.state {
        if let Some(sheet) = &open.sheet {
            super::render_form::sheet(out, app, sheet, f.style, &mut f.scratch.body);
        }
    }
    for (button, r) in window::places(app.frame, app.width as f32) {
        let touch = touched(app, Target::Frame(button));
        window::paint(out, p, (button, r), app.frame.filled, touch);
    }
    let touch = app.touch && matches!(app.state, State::Open(_));
    let touch = touch.then(|| t!("Touch the YubiKey now"));
    if let Some(told) = touch.or(app.told.as_deref()) {
        toast(out, app, told, f.style);
    }
    niwoe_scene::kit::swap_channels(bytes);
}

/// How a control at `target` looks: under the pointer, pressed.
pub fn touched(app: &App, target: Target) -> (bool, bool) {
    let hover = app.hover == target;
    (hover, hover && app.pressed == target)
}

pub fn top_in(r: Rect, size: f32) -> f32 {
    r.middle() - line_height(size) / 2.0
}

/// A line in the heavier face, cut to its room.
pub fn strong(
    out: &mut PixmapMut,
    s: &str,
    size: f32,
    (x, top): (f32, f32),
    room: f32,
    ink: Color,
) {
    let (ascent, _) = niwoe_ui::ui_line_metrics(size);
    let baseline = (top + ascent).round() as i32;
    let x = x.round() as i32;
    if niwoe_ui::measure_strong(s, size).0 as f32 <= room {
        niwoe_ui::paint_strong(out, s, x, baseline, size, ink);
    } else {
        let cut = niwoe_ui::truncate_to_fit(s, room as i32, size);
        niwoe_ui::paint_strong(out, &cut, x, baseline, size, ink);
    }
}

/// The letter that stands for an entry, on a ground of its own.
pub fn sign(out: &mut PixmapMut, name: &str, r: Rect, radius: f32, size: f32) {
    let sum: usize = name.bytes().map(usize::from).sum();
    let grounds = niwoe_tokens::Passwords::SIGNS;
    round_fill(out, r, radius, grounds[sum % grounds.len()]);
    let letter = name.chars().find(|c| c.is_alphanumeric()).unwrap_or('?');
    let letter: String = letter.to_uppercase().collect();
    let x = r.x + (r.w - niwoe_ui::measure_strong(&letter, size).0 as f32) / 2.0;
    let ink = Palette::TEXT_ON_DARK;
    strong(out, &letter, size, (x, top_in(r, size)), r.w, ink);
}

// ---- the left column ----

fn side(out: &mut PixmapMut, app: &App, o: &Open, p: Palette, scratch: &mut Option<Pixmap>) {
    let area = Rect::new(0.0, 0.0, M.side as f32, app.height as f32);
    round_fill(out, area, 0.0, FileDialog::sidebar(p));
    let edge = Rect::new(area.right() - 1.0, 0.0, 1.0, area.h);
    round_fill(out, edge, 0.0, FileDialog::selected(p));
    search(out, app, p);
    let rows = app.side_rows();
    clipped(out, scratch, rows, |out| {
        for i in 0..o.rows.len() {
            let mut r = app.row(i, o.side_scroll);
            if r.bottom() < rows.y || r.y > rows.bottom() {
                continue;
            }
            r.x -= rows.x;
            r.y -= rows.y;
            row(out, app, o, i, r, p);
        }
    });
    if o.rows.is_empty() {
        let first = app.row(0, 0.0);
        text_in(
            out,
            t!("Nothing found"),
            M.text,
            first,
            M.row_pad as f32,
            p.text_dim,
        );
    }
    let r = app.lock_row();
    let (hover, pressed) = touched(app, Target::Lock);
    if let Some(color) = state_fill(p, false, hover, pressed) {
        round_fill(out, r, M.radius as f32, color);
    }
    let pad = M.row_pad as f32;
    symbol(out, Symbol::Lock, p.text, M.icon, r.x + pad, r.middle());
    text_in(
        out,
        t!("Lock"),
        M.text,
        r,
        2.0 * pad + M.icon as f32,
        p.text,
    );
    let keys = t!("Ctrl+L");
    let x = r.right() - pad - niwoe_ui::measure_text(keys, M.small).0 as f32;
    text(out, keys, M.small, x, top_in(r, M.small), p.text_dim);
}

fn row(out: &mut PixmapMut, app: &App, o: &Open, i: usize, r: Rect, p: Palette) {
    let row = &o.rows[i];
    let here = match row.item {
        Item::All => o.view == View::All,
        Item::Due => o.view == View::Due,
        Item::Entry(id) => o.view == View::Entry(id),
        Item::Group(id) => o.view == View::Folder(id),
        Item::Renew | Item::Trash(_) => false,
    };
    let (hover, pressed) = touched(app, Target::Row(i));
    if let Some(color) = state_fill(p, here, hover, pressed) {
        round_fill(out, r, M.radius as f32, color);
    }
    let (sign, ink) = match row.item {
        Item::All => (Symbol::List, p.text_dim),
        Item::Due => (Symbol::Clock, p.warning),
        Item::Renew => (Symbol::Shield, p.warning),
        Item::Entry(_) if here => (Symbol::Key, p.accent),
        Item::Entry(_) => (Symbol::Key, p.text_dim),
        Item::Trash(_) => (Symbol::Trash, p.text_dim),
        Item::Group(_) if row.open => (Symbol::ChevronDown, p.text_dim),
        Item::Group(_) => (Symbol::ChevronRight, p.text_dim),
    };
    let pad = M.row_pad as f32;
    let x = r.x + super::folders::sign_at(row.depth);
    symbol(out, sign, ink, M.icon, x, r.middle());
    let mut end = r.right() - pad;
    if let Some(count) = row.count {
        let count = count.to_string();
        end -= niwoe_ui::measure_text(&count, M.small).0 as f32;
        let ink = if row.item == Item::Due {
            p.warning
        } else {
            p.text_dim
        };
        text(out, &count, M.small, end, top_in(r, M.small), ink);
        end -= pad;
    }
    let x = x + M.icon as f32 + pad;
    text_fit(
        out,
        &row.name,
        M.text,
        x,
        top_in(r, M.text),
        end - x,
        p.text,
    );
}

fn search(out: &mut PixmapMut, app: &App, p: Palette) {
    let area = app.search_field();
    capsule_fill(out, area, FileDialog::fill(p));
    if app.typing {
        focus_ring(out, p, area, area.h / 2.0);
    }
    let x = area.x + M.row_pad as f32;
    symbol(out, Symbol::Search, p.text_dim, M.icon, x, area.middle());
    let r = App::field_text(area);
    contents(out, &app.search, r, app.typing, t!("Search##field"), p);
}

// ---- the head and the list ----

fn head(out: &mut PixmapMut, app: &App, o: &Open, p: Palette) {
    let x = (M.side + M.pad) as f32;
    let end = match app.tools().last() {
        Some((_, r)) => r.x,
        None => app.frame.start(app.width) as f32,
    };
    let r = Rect::new(x, 0.0, end - M.row_pad as f32 - x, M.head as f32);
    if o.form.as_ref().is_some_and(|f| f.id.is_none()) {
        return crumbs(out, p, r, "", t!("New entry"));
    }
    let (folder, name) = match o.view {
        View::All => (String::new(), t!("All entries")),
        View::Due => (String::new(), t!("Change password")),
        View::Folder(id) => match o.vault.db().group(id) {
            Some(g) => {
                let outer = g.parent().filter(|outer| outer.parent().is_some());
                let outer = outer.map_or(String::new(), |outer| outer.name.clone());
                return crumbs(out, p, r, &outer, &g.name);
            }
            None => (String::new(), ""),
        },
        View::Entry(id) => match o.vault.db().entry(id) {
            Some(e) => {
                let group = e.parent();
                // The outermost folder has no name anybody gave it.
                let named = group.parent().is_some();
                let folder = if named {
                    group.name.clone()
                } else {
                    String::new()
                };
                let name = tree::title(&e).to_owned();
                return crumbs(out, p, r, &folder, &name);
            }
            None => (String::new(), ""),
        },
    };
    crumbs(out, p, r, &folder, name);
}

fn crumbs(out: &mut PixmapMut, p: Palette, r: Rect, folder: &str, name: &str) {
    if r.w < M.label_small as f32 {
        return; // The buttons need the room, and the entry names itself.
    }
    let top = top_in(r, M.text);
    let mut x = r.x;
    if !folder.is_empty() {
        let w = (niwoe_ui::measure_text(folder, M.text).0 as f32).min(r.w / 2.0);
        text_fit(out, folder, M.text, x, top, w, p.text_dim);
        x += w + M.row_pad as f32;
        let icon = FileDialog::DEFAULT.crumb_icon;
        symbol(out, Symbol::ChevronRight, p.text_dim, icon, x, r.middle());
        x += (icon as i32 + M.row_pad) as f32;
    }
    strong(out, name, M.text, (x, top), r.right() - x, p.text);
}

fn list(out: &mut PixmapMut, app: &App, o: &Open, p: Palette) {
    let body = app.body();
    let pad = M.row_pad as f32;
    for (i, id) in o.items.iter().enumerate() {
        let mut r = app.item(i, o.scroll);
        if r.bottom() < body.y || r.y > body.bottom() {
            continue;
        }
        r.x -= body.x;
        r.y -= body.y;
        let Some(entry) = o.vault.db().entry(*id) else {
            continue;
        };
        let (hover, pressed) = touched(app, Target::Item(i));
        if let Some(color) = state_fill(p, false, hover, pressed) {
            round_fill(out, r, M.radius as f32, color);
        }
        let side = M.item_sign as f32;
        let at = Rect::new(r.x + pad, r.middle() - side / 2.0, side, side);
        let name = tree::title(&entry);
        sign(out, name, at, M.radius as f32, M.text);
        let mut end = r.right() - pad;
        if let Some(due) = due(&entry) {
            let word = tree::due_text(due);
            end -= niwoe_ui::measure_text(&word, M.small).0 as f32;
            text(out, &word, M.small, end, top_in(r, M.small), p.warning);
            end -= pad;
        }
        let x = at.right() + pad;
        let user = entry.get(fields::USERNAME).unwrap_or_default();
        let (a, b) = (line_height(M.text), line_height(M.small));
        if user.is_empty() {
            text_fit(out, name, M.text, x, top_in(r, M.text), end - x, p.text);
        } else {
            let top = (r.middle() - (a + b) / 2.0).round();
            text_fit(out, name, M.text, x, top, end - x, p.text);
            text_fit(out, user, M.small, x, top + a, end - x, p.text_dim);
        }
    }
    if o.items.is_empty() {
        let word = match o.view {
            View::Due => t!("No password has to be changed"),
            View::Folder(_) => t!("This folder is empty"),
            _ => t!("There are no entries yet"),
        };
        let r = Rect::new(M.pad as f32, 0.0, body.w, M.item as f32);
        text_in(out, word, M.text, r, 0.0, p.text_dim);
    }
}

fn scrollbar(out: &mut PixmapMut, app: &App, o: &Open, p: Palette) {
    let body = app.body();
    let height = match (&o.form, o.view) {
        (Some(form), _) => form.height,
        (None, View::Entry(_)) => o.page.height,
        _ => (o.items.len() as i32 * M.item + M.pad) as f32,
    };
    if height <= body.h {
        return;
    }
    let track = body.h - M.pad as f32;
    let h = (track * body.h / height).max(M.scrollbar_min as f32);
    let y = body.y + (track - h) * o.scroll / (height - body.h);
    let w = M.scrollbar as f32;
    let x = body.right() - (M.pad as f32 + w) / 2.0;
    capsule_fill(out, Rect::new(x, y, w, h), p.control().groove);
    capsule_fill(out, Rect::new(x, y, w, h), FileDialog::selected(p));
}

/// A word at the lower edge that goes by itself.
fn toast(out: &mut PixmapMut, app: &App, told: &str, style: &Style) {
    let p = style.palette;
    let pad = M.card_pad as f32;
    let w = niwoe_ui::measure_text(told, M.text).0 as f32 + 3.0 * pad + M.icon as f32;
    let body = app.body();
    let x = (body.x + (body.w - w) / 2.0).round();
    let y = app.height as f32 - (M.pad + M.toast) as f32;
    let r = Rect::new(x, y, w, M.toast as f32);
    let radius = M.card_radius as f32;
    shadow(out, r, radius, Elevation::ISLAND, style.light);
    round_fill(out, r, radius, p.surface_alt);
    rim(out, r, radius, FileDialog::selected(p));
    symbol(out, Symbol::Info, p.accent, M.icon, r.x + pad, r.middle());
    text_in(out, told, M.text, r, 2.0 * pad + M.icon as f32, p.text);
}

// ---- the card that opens a database ----

fn card(out: &mut PixmapMut, app: &App, locked: &Locked, p: Palette) {
    let c = app.card();
    let database = app.settings.database.as_ref();
    let line = line_height(M.title);
    let below = c.title.y + line + M.row_pad as f32;
    let (title, about) = match database {
        Some(path) => (t!("Unlock passwords"), file_name(path)),
        None => (
            t!("Passwords"),
            t!("Choose the file your passwords are in.").to_owned(),
        ),
    };
    strong(
        out,
        title,
        M.title,
        (c.title.x, c.title.y),
        c.title.w,
        p.text,
    );
    text_fit(out, &about, M.text, c.title.x, below, c.title.w, p.text_dim);
    if database.is_some() {
        let on = (!locked.busy, locked.busy);
        let label = t!("Master password");
        password(out, label, &locked.password, on, c.password, p);
        let settings = &app.settings;
        let below = match &settings.key_file {
            Some(path) => file_name(path),
            None => t!("Only if the database needs one").to_owned(),
        };
        let words = (Symbol::Document, t!("Key file"), below.as_str());
        let touch = touched(app, Target::KeyFile);
        extra(
            out,
            c.key_file,
            words,
            settings.key_file.is_some(),
            touch,
            p,
        );
        let below = app.stick_words(settings.yubikey);
        let words = (Symbol::Shield, "YubiKey", below.as_str());
        let touch = touched(app, Target::Stick);
        extra(out, c.stick, words, settings.yubikey.is_some(), touch, p);
    }
    let said = match &locked.error {
        _ if app.touch => Some((t!("Touch the YubiKey now"), p.text)),
        error => error.as_deref().map(|e| (e, p.error)),
    };
    if let Some((said, ink)) = said {
        let r = c.error;
        let top = r.bottom() - line_height(M.text);
        text_fit(out, said, M.text, r.x, top, r.w, ink);
    }
    let (other, open) = card_words(database, locked.busy);
    let on = !locked.busy;
    let touch = touched(app, Target::New);
    word(out, c.new, t!("New database"), false, true, touch, p);
    let touch = touched(app, Target::Other);
    match database {
        None => word(out, c.other, open, true, on, touch, p),
        Some(_) => {
            word(out, c.other, other, false, true, touch, p);
            let touch = touched(app, Target::Unlock);
            word(out, c.unlock, open, true, on, touch, p);
        }
    }
}

/// The master password: dots, at most as many as fit. Its length is told
/// to nobody who could not count the strokes.
pub fn password(
    out: &mut PixmapMut,
    label: &str,
    typed: &str,
    (on, busy): (bool, bool),
    r: Rect,
    p: Palette,
) {
    text(out, label, M.text, r.x, r.y - M.caption as f32, p.text_dim);
    let radius = M.radius as f32;
    round_fill(out, r, radius, FileDialog::fill(p));
    if on {
        focus_ring(out, p, r, radius);
    }
    let pad = M.row_pad as f32;
    let size = M.icon as f32 / 2.0;
    let step = size * 1.5;
    let fit = ((r.w - 3.0 * pad) / step) as usize;
    let count = typed.chars().count().min(fit);
    let ink = if busy { p.text_dim } else { p.text };
    for i in 0..count {
        let x = r.x + pad + i as f32 * step;
        capsule_fill(out, Rect::new(x, r.middle() - size / 2.0, size, size), ink);
    }
    if on {
        let x = r.x + pad + count as f32 * step;
        let h = line_height(M.text);
        let caret = Rect::new(x.round(), r.middle() - h / 2.0, 1.0, h);
        round_fill(out, caret, 0.0, p.text);
    }
}

/// Something that belongs to the key or not: its name, more about it, and
/// a switch.
pub fn extra(
    out: &mut PixmapMut,
    r: Rect,
    (sign, name, below): (Symbol, &str, &str),
    on: bool,
    (hover, pressed): (bool, bool),
    p: Palette,
) {
    let radius = M.card_radius as f32;
    round_fill(out, r, radius, FileDialog::fill(p));
    if let Some(color) = state_fill(p, false, hover, pressed) {
        round_fill(out, r, radius, color);
    }
    let pad = M.card_pad as f32;
    symbol(out, sign, p.text_dim, M.icon, r.x + pad, r.middle());
    let x = r.x + 2.0 * pad + M.icon as f32;
    let track = FileDialog::DEFAULT.toggle_width as f32;
    let end = r.right() - pad - track;
    let (a, b) = (line_height(M.text), line_height(M.small));
    let top = (r.middle() - (a + b) / 2.0).round();
    let room = end - pad - x;
    text_fit(out, name, M.text, x, top, room, p.text);
    text_fit(out, below, M.small, x, top + a, room, p.text_dim);
    switch(out, p, end, r.middle(), on);
}

/// The rest of the time as a part of a ring round (`x`, `y`).
pub fn ring(out: &mut PixmapMut, (x, y): (f32, f32), left: f32, ink: Color, rest: Color) {
    const STEPS: usize = 60;
    let radius = M.ring / 2.0;
    let mut part = |to: f32, color: Color| {
        let mut path = tiny_skia::PathBuilder::new();
        let last = (STEPS as f32 * to).round() as usize;
        for i in 0..=last {
            let turn = i as f32 / STEPS as f32 * std::f32::consts::TAU;
            let (px, py) = (x + radius * turn.sin(), y - radius * turn.cos());
            match i {
                0 => path.move_to(px, py),
                _ => path.line_to(px, py),
            }
        }
        if let Some(path) = path.finish() {
            stroke(out, &path, color, M.ring_width);
        }
    };
    part(1.0, rest);
    part(left.clamp(0.0, 1.0), ink);
}

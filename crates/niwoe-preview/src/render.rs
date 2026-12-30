//! Drawing the window: the text or the page, over it the bar.

use niwoe_scene::draw::{fill, line_height, rounded, stroke, symbol, text_centered};
use niwoe_scene::kit::{
    capsule_fill, focus_ring, rim, round_fill, shadow, state_fill, text_fit, text_in, Rect,
};
use niwoe_scene::window;
use niwoe_scene::Style;
use niwoe_tokens::{Color, Elevation, FileDialog, Palette, Preview};
use niwoe_ui::effect::Symbol;
use tiny_skia::PixmapMut;

use crate::app::{App, State, M};
use crate::bar::{self, label, Bar, Item};
use crate::cells;
use crate::edit::Pos;
use crate::faces::{Face, Faces};
use crate::render_page::page;
use crate::render_sheets::{offer, sheets};
use crate::syntax::{Ink, Inks};

/// Where the text of the search field begins.
pub const FIELD_LEFT: f32 = (2 * M.field_pad + M.small_icon as i32) as f32;

pub fn render(bytes: &mut [u8], app: &mut App, style: &Style) {
    let (width, height) = (app.width as u32, app.height as u32);
    bytes.fill(0);
    let Some(mut out) = niwoe_ui::scale::canvas(bytes, width, height) else {
        return;
    };
    let out = &mut out;
    let p = style.palette;
    let all = Rect::new(0.0, 0.0, app.width, app.height);
    round_fill(out, all, 0.0, niwoe_tokens::WindowBar::solid(p));
    match &app.state {
        State::Loading => {}
        State::Failed(why) => failed(out, app, why, p),
        State::Ready if app.model.is_some() => crate::model::solid(out, app),
        State::Ready if app.sheets.is_some() => sheets(out, app, p),
        State::Ready if app.book.is_some() => crate::render_book::book(out, app, p),
        State::Ready if app.shown => page(out, app, p),
        State::Ready => text(out, app, p),
    }
    offer(out, app, style);
    if app.bar_shown() {
        thumb(out, app, p);
        head(out, app, style);
    }
    below(out, app, style);
    if app.card.is_some() {
        round_fill(out, all, 0.0, FileDialog::veil(p));
        card(out, app, style);
    }
    niwoe_scene::kit::swap_channels(bytes);
}

fn failed(out: &mut PixmapMut, app: &App, why: &str, p: Palette) {
    let icon = 2 * M.icon;
    let middle = app.height / 2.0;
    let x = (app.width - icon as f32) / 2.0;
    symbol(
        out,
        Symbol::Document,
        p.text_dim,
        icon,
        x,
        middle - icon as f32,
    );
    let room = app.width - 2.0 * M.text_side as f32;
    let why = niwoe_ui::truncate_to_fit(why, room as i32, M.body);
    text_centered(out, &why, M.body, app.width / 2.0, middle, p.text_dim);
}

// ---- the text ----

fn ink_of(ink: Ink, p: Palette) -> Color {
    match ink {
        Ink::Plain => p.text,
        Ink::Dim => p.text_dim,
        Ink::Accent => p.accent,
        Ink::Value => p.success,
    }
}

fn text(out: &mut PixmapMut, app: &mut App, p: Palette) {
    let line_h = app.line_height();
    let (left, right) = (app.text_left(), app.scroll.0);
    let origin = M.top as f32 - app.scroll.1;
    let first = (-origin / line_h).max(0.0) as usize;
    let last = ((app.height - origin) / line_h).ceil().max(0.0) as usize;
    let last = last.min(app.wrap.rows());
    let (ascent, descent) = app.faces.line(Face::Fixed, M.code);
    let rise = ((line_h - ascent - descent) / 2.0 + ascent).round();
    let lang = app.lang();
    let (from, to) = app.editor.selection();
    let caret = app.editor.caret;
    let writing = !app.search.as_ref().is_some_and(|s| s.on) && app.card.is_none();
    let mut inks = Inks::new();
    let mut inked = usize::MAX;
    for row in first..last {
        let y = origin + row as f32 * line_h;
        let (line, part) = app.wrap.line(row);
        if app.numbered() && line == caret.line && from == to {
            let area = Rect::new(0.0, y, app.width, line_h);
            round_fill(out, area, 0.0, FileDialog::fill(p));
        }
        let len = app.editor.lines[line].len();
        let (a, b) = app.wrap.span(line, part, len);
        let full = &app.editor.lines[line];
        let x_of = |at: usize| left - right + cells::width(&full[a..at]) as f32 * app.cell;
        let span = |out: &mut PixmapMut, from: Pos, to: Pos, color: Color| {
            let here = |at| Pos { line, at };
            if to <= here(a) || from > here(b) || from == to {
                return;
            }
            let start = if from <= here(a) { a } else { from.at };
            let end = if to > here(b) { b } else { to.at };
            // A line end that is selected shows as a small blank.
            let more = if to.line > line && b == len {
                app.cell / 2.0
            } else {
                0.0
            };
            let x = x_of(start);
            let mark = Rect::new(x, y + 1.0, x_of(end) + more - x, line_h - 2.0);
            round_fill(out, mark, 3.0, color);
        };
        if let Some(search) = &app.search {
            let here = |p: &(Pos, Pos)| p.0.line < line;
            let start = search.found.partition_point(here);
            for (from, to) in search.found[start..]
                .iter()
                .take_while(|f| f.0.line == line)
            {
                span(out, *from, *to, Preview::mark(p));
            }
        }
        span(out, from, to, Preview::mark(p));
        if let Some(lang) = lang {
            if inked != line {
                let state = app.states.at(lang, &app.editor.lines, line);
                lang.line(state, full, &mut inks);
                inked = line;
            }
        } else {
            inks.clear();
            inks.push((len, Ink::Plain));
        }
        let mut pen = Pen {
            x: left - right,
            cell: 0,
            size: app.cell,
            y: y + rise,
        };
        let mut start = a;
        for (end, ink) in &inks {
            let end = (*end).min(b);
            if end > start {
                let strong = *ink == Ink::Accent;
                let face = if strong {
                    Face::FixedStrong
                } else {
                    Face::Fixed
                };
                pen.put(
                    out,
                    app.width,
                    &mut app.faces,
                    face,
                    &full[start..end],
                    ink_of(*ink, p),
                );
                start = end;
            }
        }
        let here = caret.line == line && caret.at >= a && (caret.at < b || b == len);
        if here && writing {
            let x = left - right + cells::width(&full[a..caret.at]) as f32 * app.cell;
            let area = Rect::new(x.round() - 1.0, y + 2.0, 2.0, line_h - 4.0);
            round_fill(out, area, 0.0, p.accent);
        }
        if app.numbered() {
            // Text that is scrolled sideways goes on beneath the numbers.
            if right > 0.0 {
                let column = Rect::new(0.0, y, left - 6.0, line_h);
                round_fill(out, column, 0.0, p.surface);
            }
            if part == 0 {
                let number = (line + 1).to_string();
                let w = app.faces.width(Face::Fixed, &number, M.number);
                let x = left - M.numbers_gap as f32 - w;
                let ink = if line == caret.line {
                    p.text
                } else {
                    p.text_dim
                };
                app.faces
                    .draw(out, Face::Fixed, &number, M.number, x, y + rise, ink);
            }
        }
    }
}

/// Puts text on the grid: a character that is wider or comes from another
/// face does not move the ones after it.
struct Pen {
    x: f32,
    /// The cell it stands at.
    cell: u32,
    size: f32,
    y: f32,
}

impl Pen {
    fn put(
        &mut self,
        out: &mut PixmapMut,
        width: f32,
        faces: &mut crate::faces::Faces,
        face: Face,
        s: &str,
        color: Color,
    ) {
        let mut run = (0, self.cell);
        let mut draw = |part: &str, cell: u32| {
            let x = self.x + cell as f32 * self.size;

            let seen = x < width && x + (part.len() + 2) as f32 * 2.0 * self.size > 0.0;
            if seen && !part.trim().is_empty() {
                faces.draw(out, face, part, M.code, x, self.y, color);
            }
        };
        for (i, c) in s.char_indices() {
            let wide = cells::of(c, self.cell);
            if !(' '..='~').contains(&c) {
                draw(&s[run.0..i], run.1);
                let end = i + c.len_utf8();
                if c.is_control() {
                    if c != '\t' {
                        draw("·", self.cell);
                    }
                } else {
                    let back = if wide == 0 { 1 } else { 0 };
                    draw(&s[i..end], self.cell.saturating_sub(back));
                }
                run = (end, self.cell + wide);
            }
            self.cell += wide;
        }
        draw(&s[run.0..], run.1);
    }
}

// ---- over it ----

fn thumb(out: &mut PixmapMut, app: &App, p: Palette) {
    if let Some(r) = app.thumb() {
        capsule_fill(out, r, FileDialog::selected(p));
    }
}

/// The bar of the window. The line sets it off from what scrolls below it.
pub fn bar_ground(out: &mut PixmapMut, r: Rect, p: Palette) {
    round_fill(out, r, 0.0, p.surface);
    let line = Rect::new(r.x, r.bottom() - 1.0, r.w, 1.0);
    round_fill(out, line, 0.0, p.border);
}

pub fn raised(out: &mut PixmapMut, r: Rect, radius: f32, style: &Style) {
    let p = style.palette;
    shadow(out, r, radius, Elevation::ISLAND, style.light);
    round_fill(out, r, radius, p.surface_alt);
    if let Some(edge) = rounded(r.x + 0.5, r.y + 0.5, r.w - 1.0, r.h - 1.0, radius) {
        stroke(out, &edge, p.border, 1.0);
    }
}

pub fn sign(item: Item) -> Option<Symbol> {
    Some(match item {
        Item::List => Symbol::List,
        Item::Search => Symbol::Search,
        Item::Before => Symbol::ChevronUp,
        Item::Next => Symbol::ChevronDown,
        Item::Wrap => Symbol::LineWrap,
        Item::View => Symbol::Eye,
        Item::Edit => Symbol::Pencil,
        Item::Again => Symbol::Home,
        Item::Smaller => Symbol::Minus,
        Item::Larger => Symbol::Plus,
        Item::Print => Symbol::Printer,
        Item::Copy => Symbol::Copy,
        Item::Find => Symbol::Search,
        _ => return None,
    })
}

fn head(out: &mut PixmapMut, app: &mut App, style: &Style) {
    let p = style.palette;
    let bar = bar::layout(app);
    bar_ground(out, bar.area, p);
    name(out, app, &bar, p);
    for x in &bar.dividers {
        let h = M.divider as f32;
        let line = Rect::new(*x, bar.area.middle() - h / 2.0, 1.0, h);
        round_fill(out, line, 0.0, p.border);
    }
    if let Some(ground) = bar.switch {
        let radius = (M.button_radius + 1) as f32;
        round_fill(out, ground, radius, FileDialog::fill(p));
    }
    for (item, r) in &bar.items {
        let hover = app.hover == Some(*item);
        let pressed = hover && app.pressed == Some(*item);
        let chosen = match item {
            Item::View => app.shown,
            Item::Edit => !app.shown,
            Item::Wrap => app.wrapped,
            _ => false,
        };
        if *item == Item::Field {
            field(out, app, *r, p);
            continue;
        }
        if let Item::Frame(button) = *item {
            let touch = (hover, pressed);
            window::paint(out, p, (button, *r), app.frame.filled, touch);
            continue;
        }
        if *item == Item::Office {
            if let Some(color) = state_fill(p, false, hover, pressed) {
                round_fill(out, *r, M.button_radius as f32, color);
            }
            let text = bar::office_label(app, bar.level);
            text_in(out, text, M.label, *r, M.field_pad as f32, p.accent);
            continue;
        }
        if *item == Item::Pages {
            text_in(out, &bar::pages(app), M.label, *r, 0.0, p.text);
            continue;
        }
        if let Some(color) = state_fill(p, chosen, hover, pressed) {
            round_fill(out, *r, M.button_radius as f32, color);
        }
        let switch = matches!(item, Item::View | Item::Edit);
        let size = if switch { M.small_icon } else { M.icon };
        let text = label(*item);
        let said = !text.is_empty() && !(switch && bar.signs);
        let mut x = r.x + (r.w - size as f32) / 2.0;
        if said && switch {
            x = r.x + M.switch_side as f32;
            let dx = x - r.x + size as f32 + M.item_gap as f32;
            text_in(out, text, M.label, *r, dx, p.text);
        } else if said {
            let face = match item {
                Item::Slanted => Face::Slanted,
                Item::Save => Face::Body,
                _ => Face::Strong,
            };
            let size = if *item == Item::Save {
                M.label
            } else {
                M.label + 1.0
            };
            let w = app.faces.width(face, text, size);
            let y = baseline(app, r.middle(), size);
            let ink = if *item == Item::Save {
                p.accent
            } else {
                p.text
            };
            app.faces
                .draw(out, face, text, size, r.x + (r.w - w) / 2.0, y, ink);
        }
        if let Some(sign) = sign(*item) {
            symbol(out, sign, p.text, size, x, r.middle());
        }
    }
}

/// The baseline of a text whose middle is at `middle`.
fn baseline(app: &App, middle: f32, size: f32) -> f32 {
    let (ascent, descent) = app.faces.line(Face::Body, size);
    (middle + (ascent - descent) / 2.0).round()
}

/// `name` as far as it fits in `room`. Its end stays: it says what kind of
/// file this is.
pub fn shortened(faces: &mut Faces, name: &str, room: f32) -> Option<String> {
    if room <= 0.0 {
        return None;
    }
    if faces.width(Face::Strong, name, M.label) <= room {
        return Some(name.to_owned());
    }
    let chars: Vec<char> = name.chars().collect();
    let end = chars.len().saturating_sub(5);
    let tail: String = chars[end..].iter().collect();
    (0..end).rev().find_map(|keep| {
        let s = chars[..keep].iter().collect::<String>() + "…" + &tail;
        (faces.width(Face::Strong, &s, M.label) <= room).then_some(s)
    })
}

fn name(out: &mut PixmapMut, app: &mut App, bar: &Bar, p: Palette) {
    let dot = if app.dirty() { M.dot as f32 + 1.0 } else { 0.0 };
    let gap = if dot > 0.0 { M.item_gap as f32 } else { 0.0 };
    let room = bar.name.w - dot - gap;
    let Some(s) = shortened(&mut app.faces, &app.name, room) else {
        return;
    };
    let y = baseline(app, bar.name.middle(), M.label);
    let end = app
        .faces
        .draw(out, Face::Strong, &s, M.label, bar.name.x, y, p.text);
    if dot > 0.0 {
        let r = Rect::new((end + gap).round(), bar.name.middle() - dot / 2.0, dot, dot);
        capsule_fill(out, r, p.accent);
    }
}

fn field(out: &mut PixmapMut, app: &App, r: Rect, p: Palette) {
    let Some(search) = &app.search else { return };
    let h = M.field_height as f32;
    let r = Rect::new(r.x, r.middle() - h / 2.0, r.w, h);
    let radius = M.button_radius as f32;
    round_fill(out, r, radius, FileDialog::fill(p));
    if search.on {
        focus_ring(out, p, r, radius);
    }
    let pad = M.field_pad as f32;
    symbol(
        out,
        Symbol::Search,
        p.text_dim,
        M.small_icon,
        r.x + pad,
        r.middle(),
    );
    let field = &search.field;
    let mut end = r.right() - pad;
    let count = search.count(app.on_page());
    if !field.text.is_empty() {
        let at = if count == 0 { 0 } else { search.at + 1 };
        let more = if count >= crate::find::MOST { "+" } else { "" };
        let said = format!("{at}/{count}{more}");
        let w = niwoe_ui::measure_text(&said, M.small).0 as f32;
        let ink = if count == 0 { p.error } else { p.text_dim };
        text_in(out, &said, M.small, r, r.w - pad - w, ink);
        end -= w + pad / 2.0;
    }
    let x = r.x + FIELD_LEFT;
    let room = end - x;
    let from = field.first(room, M.label);
    let line = line_height(M.label);
    let top = r.middle() - line / 2.0;
    let width = |to: usize| {
        let s = &field.text[from..to.max(from)];
        (niwoe_ui::measure_text(s, M.label).0 as f32).min(room)
    };
    let (a, b) = field.selection();
    if search.on && a != b {
        let mark = Rect::new(x + width(a), top, width(b) - width(a), line);
        round_fill(out, mark, 0.0, Preview::mark(p));
    }
    text_fit(out, &field.text[from..], M.label, x, top, room, p.text);
    if search.on {
        let caret = Rect::new((x + width(field.caret)).round(), top, 1.0, line);
        round_fill(out, caret, 0.0, p.text);
    }
}

/// A word at the lower edge: what happened, or where a link leads.
fn below(out: &mut PixmapMut, app: &App, style: &Style) {
    let Some(said) = app.told.as_deref().or(app.link.as_deref()) else {
        return;
    };
    let pad = M.bar_start as f32;
    let margin = M.margin as f32;
    let most = app.width - 2.0 * (margin + pad);
    // An address may hide signs that turn it around.
    let clean =
        |c: char| c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
    let said = said.replace(clean, "");
    let w = (niwoe_ui::measure_text(&said, M.small).0 as f32).min(most);
    let h = (M.card_button - 4) as f32;
    let r = Rect::new(margin, app.height - margin - h, w + 2.0 * pad, h);
    raised(out, r, M.button_radius as f32, style);
    let top = r.middle() - line_height(M.small) / 2.0;
    text_fit(out, &said, M.small, r.x + pad, top, w, style.palette.text);
}

fn card(out: &mut PixmapMut, app: &mut App, style: &Style) {
    let p = style.palette;
    let (width, height) = (app.width, app.height);
    let Some(card) = &mut app.card else { return };
    card.arrange(width, height);
    let r = card.rect;
    raised(out, r, M.radius as f32, style);
    let pad = M.card_pad as f32;
    let line = line_height(M.label);
    let title = niwoe_ui::truncate_to_fit(&card.title, (r.w - 2.0 * pad) as i32, M.label);
    let (ascent, _) = app.faces.line(Face::Strong, M.label);
    let y = (r.y + pad + ascent).round();
    app.faces
        .draw(out, Face::Strong, &title, M.label, r.x + pad, y, p.text);
    let mut top = r.y + pad + line + M.item_gap as f32;
    for s in &card.lines {
        text_fit(out, s, M.label, r.x + pad, top, r.w - 2.0 * pad, p.text_dim);
        top += line;
    }
    let radius = M.button_radius as f32;
    let main = card.buttons.len() - 1;
    for (i, (_, label, r)) in card.buttons.iter().enumerate() {
        let hover = card.hover == Some(i);
        let ink = if i == main {
            if let Some(path) = rounded(r.x, r.y, r.w, r.h, radius) {
                fill(out, &path, p.accent);
            }
            p.on_accent()
        } else {
            round_fill(out, *r, radius, p.control().rest);
            if hover {
                round_fill(out, *r, radius, FileDialog::fill(p));
            }
            rim(out, *r, radius, p.control().rim);
            p.text
        };
        if card.on == i {
            let around = Rect::new(r.x - 3.0, r.y - 3.0, r.w + 6.0, r.h + 6.0);
            focus_ring(out, p, around, radius + 3.0);
        }
        let top = r.middle() - line / 2.0;
        text_centered(out, label, M.label, r.x + r.w / 2.0, top, ink);
    }
}

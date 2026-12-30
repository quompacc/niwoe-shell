//! Fields and buttons as every program shows them: what is typed with
//! caret and selection, a password as dots, a button with a word.

use std::ops::Range;

use niwoe_tokens::{Color, FileDialog, Hub, Input, Palette};
use niwoe_ui::effect::Symbol;
use tiny_skia::PixmapMut;

use crate::draw::{line_height, symbol, text, text_centered, with_alpha};
use crate::field::Field;
use crate::kit::{button_ground, capsule_fill, focus_ring, round_fill, state_fill, text_fit, Rect};

const I: Input = Input::DEFAULT;

/// Where a line has to begin to stand in the middle of `r`.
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

/// The text of a field in `r`, with caret and selection if it has the
/// keyboard; `empty` while there is none.
pub fn typed(out: &mut PixmapMut, field: &Field, r: Rect, on: bool, empty: &str, p: Palette) {
    let line = line_height(I.text);
    let top = top_in(r, I.text);
    // Without the keyboard it shows from the start.
    let from = match on {
        true => field.first(r.w, I.text),
        false => {
            field.hidden.set(0.0);
            0
        }
    };
    let width = |s: &str| niwoe_ui::measure_text(s, I.text).0 as f32;
    if field.text.is_empty() {
        text_fit(out, empty, I.text, r.x, top, r.w, p.text_dim);
    }
    let (a, b) = field.selection();
    if on && a != b {
        let start = r.x + width(&field.text[from..a.max(from)]);
        let end = (r.x + width(&field.text[from..b.max(from)])).min(r.right());
        let mark = with_alpha(p.accent, Hub::DEFAULT.accent_alpha);
        round_fill(out, Rect::new(start, top, end - start, line), 0.0, mark);
    }
    text_fit(out, &field.text[from..], I.text, r.x, top, r.w, p.text);
    if on {
        let x = r.x + width(&field.text[from..field.caret.max(from)]);
        round_fill(out, Rect::new(x.round(), top, 1.0, line), 0.0, p.text);
    }
}

/// Where the text in a field's `r` is.
pub fn inner(r: Rect) -> Rect {
    let pad = I.pad as f32;
    Rect::new(r.x + pad, r.y, r.w - 2.0 * pad, r.h)
}

/// Where the text is in a field to search with.
pub fn search_text(r: Rect) -> Rect {
    let (r, sign) = (inner(r), (I.icon as i32 + I.pad) as f32);
    Rect::new(r.x + sign, r.y, r.w - sign, r.h)
}

/// A field to search with; `hint` while nothing is in it.
pub fn search(
    out: &mut PixmapMut,
    field: &Field,
    (r, radius): (Rect, f32),
    on: bool,
    hint: &str,
    p: Palette,
) {
    round_fill(out, r, radius, FileDialog::fill(p));
    if on {
        focus_ring(out, p, r, radius);
    }
    let x = r.x + I.pad as f32;
    symbol(out, Symbol::Search, p.text_dim, I.icon, x, r.middle());
    typed(out, field, search_text(r), on, hint, p);
}

/// The name of a field over it, and its ground.
pub fn ground(out: &mut PixmapMut, label: &str, r: Rect, on: bool, p: Palette) {
    let radius = I.radius as f32;
    text(out, label, I.text, r.x, r.y - I.caption as f32, p.text_dim);
    round_fill(out, r, radius, FileDialog::fill(p));
    if on {
        focus_ring(out, p, r, radius);
    }
}

/// A password: dots, at most as many as fit. Its length is told to nobody
/// who could not count the strokes.
pub fn password(
    out: &mut PixmapMut,
    label: &str,
    typed: &str,
    (on, busy): (bool, bool),
    r: Rect,
    p: Palette,
) {
    ground(out, label, r, on, p);
    let pad = I.pad as f32;
    let step = I.dot * 1.5;
    let fit = ((r.w - 3.0 * pad) / step) as usize;
    let count = typed.chars().count().min(fit);
    let ink = if busy { p.text_dim } else { p.text };
    for i in 0..count {
        let x = r.x + pad + i as f32 * step;
        capsule_fill(
            out,
            Rect::new(x, r.middle() - I.dot / 2.0, I.dot, I.dot),
            ink,
        );
    }
    if on {
        let x = r.x + pad + count as f32 * step;
        let caret = Rect::new(x.round(), top_in(r, I.text), 1.0, line_height(I.text));
        round_fill(out, caret, 0.0, p.text);
    }
}

/// So many letters are measured at once: a line can be as long as a book.
const AT_ONCE: usize = 600;

/// The lines of `text` as they show in `room` pixels, broken between words
/// where there are any. Together they are the whole text but for its line
/// breaks.
pub fn lines(text: &str, size: f32, room: f32) -> Vec<Range<usize>> {
    let width = |s: &str| niwoe_ui::measure_text(s, size).0 as f32;
    let mut out = Vec::new();
    let mut from = 0;
    for line in text.split('\n') {
        let end = from + line.len();
        let mut at = from;
        while at < end {
            let ends = text[at..end].char_indices().map(|(i, c)| i + c.len_utf8());
            let ends: Vec<usize> = ends.take(AT_ONCE).collect();
            let seen = ends.last().copied().unwrap_or(0);
            let rest = &text[at..at + seen];
            if width(rest) <= room && at + seen == end {
                break;
            }
            // At least one letter, however little room there is.
            let fit = ends.partition_point(|&e| width(&rest[..e]) <= room);
            let fit = ends[fit.max(1) - 1];
            let space = rest[..fit].rfind(' ').map(|i| i + 1);
            let cut = at + space.unwrap_or(fit);
            out.push(at..cut);
            at = cut;
        }
        out.push(at..end);
        from = end + 1;
    }
    out
}

/// `text` in lines of at most `room`; a word that is longer is cut.
pub fn wrap(text: &str, size: f32, room: f32) -> Vec<String> {
    let fits = |s: &str| niwoe_ui::measure_text(s, size).0 as f32 <= room;
    let mut out = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let before = line.len();
        if before > 0 {
            line.push(' ');
        }
        line.push_str(word);
        if before > 0 && !fits(&line) {
            line.truncate(before);
            out.push(std::mem::replace(&mut line, word.to_owned()));
        }
    }
    if !line.is_empty() {
        out.push(line);
    }
    for line in &mut out {
        if !fits(line) {
            *line = niwoe_ui::truncate_to_fit(line, room as i32, size).to_string();
        }
    }
    out
}

/// How wide a button with `word` is.
pub fn button_width(word: &str) -> f32 {
    niwoe_ui::measure_text(word, I.text).0 as f32 + 2.0 * I.button_pad as f32
}

/// A button with a word: the one that does it is in the accent.
pub fn button(
    out: &mut PixmapMut,
    r: Rect,
    word: &str,
    (main, on): (bool, bool),
    touch: (bool, bool),
    p: Palette,
) {
    let radius = r.h / 2.0;
    let ink = match (main, on) {
        (true, true) => {
            round_fill(out, r, radius, p.accent);
            if let Some(over) = state_fill(p, false, touch.0, touch.1) {
                round_fill(out, r, radius, over);
            }
            p.on_accent()
        }
        (_, false) => {
            round_fill(out, r, radius, FileDialog::fill(p));
            p.text_dim
        }
        _ => {
            button_ground(out, p, r, radius, touch);
            p.text
        }
    };
    text_centered(out, word, I.text, r.x + r.w / 2.0, top_in(r, I.text), ink);
}

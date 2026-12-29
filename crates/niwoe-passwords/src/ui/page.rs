//! Where the parts of an entry are, as if nothing were scrolled.

use niwoe_i18n::t;
use niwoe_scene::draw::line_height;
use niwoe_scene::kit::Rect;
use niwoe_sys::local_time;
use niwoe_vault::{change, due, fields, EntryRef};
use zeroize::Zeroizing;

use super::app::{Target, M};
use super::expiry;
use crate::tree::{self, Kind, Line};

/// The card with what is no line: a reminder, the note, attachments, dates.
#[derive(Debug, Default)]
pub struct Facts {
    pub card: Rect,
    pub due: Option<(String, Rect)>,
    pub note: Vec<Zeroizing<String>>,
    pub note_at: Rect,
    pub files: Vec<String>,
    pub files_at: Rect,
    /// A name and its value, from `list` downwards.
    pub list: Vec<(&'static str, String)>,
    pub list_at: Rect,
}

#[derive(Debug, Default)]
pub struct Page {
    pub head: Rect,
    /// A caption and the card below it.
    pub cards: Vec<(&'static str, Rect, Rect)>,
    pub lines: Vec<(Line, Rect)>,
    pub facts: Facts,
    pub height: f32,
}

/// The buttons at the end of a line, from the right.
pub fn button(line: Rect, nth: usize) -> Rect {
    let size = M.button as f32;
    let x = line.right() - M.side_pad as f32 - size * (nth + 1) as f32;
    Rect::new(x, line.middle() - size / 2.0, size, size)
}

impl Page {
    /// `entry` in `body`.
    pub fn new(entry: &EntryRef<'_>, body: Rect) -> Page {
        let f = |v: i32| v as f32;
        let (pad, gap) = (f(M.pad), f(M.gap));
        let room = body.w - 2.0 * pad;
        let beside = room - pad - f(M.facts) >= f(M.lines_min);
        let w = if beside {
            room - pad - f(M.facts)
        } else {
            room
        };
        let (x, top) = (body.x + pad, body.y + f(M.side_pad));
        let mut page = Page {
            head: Rect::new(x, top, w, f(M.sign)),
            ..Page::default()
        };
        let mut y = page.head.bottom() + gap;
        let [first, more] = tree::lines(entry);
        // Named after what is mostly in it.
        let caption = match more.iter().any(|l| l.kind == Kind::Secret) {
            true => t!("MORE PASSWORDS"),
            false => t!("MORE FIELDS"),
        };
        for (caption, lines) in [(t!("LOGIN"), first), (caption, more)] {
            if lines.is_empty() {
                continue;
            }
            let label = Rect::new(x, y, w, f(M.caption));
            let card = Rect::new(x, label.bottom(), w, lines.len() as f32 * f(M.line));
            for (i, line) in lines.into_iter().enumerate() {
                let at = card.y + i as f32 * f(M.line);
                page.lines.push((line, Rect::new(x, at, w, f(M.line))));
            }
            y = card.bottom() + gap;
            page.cards.push((caption, label, card));
        }
        let end = body.bottom() - pad;
        page.facts = match beside {
            true => {
                let x = body.right() - pad - f(M.facts);
                Facts::new(entry, x, top, f(M.facts), Some(end - top))
            }
            false => Facts::new(entry, x, y, w, None),
        };
        let bottom = page.facts.card.bottom().max(y - gap);
        page.height = bottom + pad - body.y;
        page
    }

    /// What is at a place, given as if nothing were scrolled.
    pub fn at(&self, x: f64, y: f64) -> Target {
        let Some(i) = self.lines.iter().position(|(_, r)| r.contains(x, y)) else {
            return Target::Ground;
        };
        let (line, r) = &self.lines[i];
        if button(*r, 0).contains(x, y) {
            return Target::Copy(i);
        }
        match line.kind {
            Kind::Secret if button(*r, 1).contains(x, y) => Target::Show(i),
            Kind::Link if button(*r, 1).contains(x, y) => Target::Web(i),
            _ => Target::Ground,
        }
    }
}

impl Facts {
    /// `fill`: at least this high, the dates at the lower end.
    fn new(entry: &EntryRef<'_>, x: f32, top: f32, w: f32, fill: Option<f32>) -> Facts {
        let f = |v: i32| v as f32;
        let (pad, gap) = (f(M.card_pad), f(M.gap));
        let (inner, line) = (w - 2.0 * pad, line_height(M.text));
        let mut facts = Facts::default();
        let mut y = top + pad;
        if let Some(due) = due::due(entry) {
            let h = 2.0 * line + 2.0 * f(M.row_pad);
            facts.due = Some((tree::due_text(due), Rect::new(x + pad, y, inner, h)));
            y += h + gap;
        }
        let note = entry.get(fields::NOTES).unwrap_or_default().trim();
        if !note.is_empty() {
            facts.note = wrapped(note, inner);
            let h = f(M.caption) + facts.note.len() as f32 * line;
            facts.note_at = Rect::new(x + pad, y, inner, h);
            y += h + gap;
        }
        facts.files = entry.attachments_named().map(|(n, _)| n.into()).collect();
        facts.files.sort();
        if !facts.files.is_empty() {
            let h = f(M.caption) + facts.files.len() as f32 * f(M.row);
            facts.files_at = Rect::new(x + pad, y, inner, h);
            y += h + gap;
        }
        if let Some((year, month, day)) = due::changed(entry).and_then(local_time::date) {
            let date = niwoe_i18n::date(year, month, day);
            facts.list.push((t!("Password since"), date));
        }
        let expires = expiry::written(change::expires(entry));
        if !expires.is_empty() {
            facts.list.push((t!("Expires##password"), expires));
        }
        let past = entry.history.iter().flat_map(|h| h.get_entries()).count();
        facts.list.push((t!("Earlier versions"), past.to_string()));
        let h = facts.list.len() as f32 * f(M.fact);
        let bottom = (y + h + pad / 2.0).max(top + fill.unwrap_or_default());
        facts.list_at = Rect::new(x + pad, bottom - pad / 2.0 - h, inner, h);
        facts.card = Rect::new(x, top, w, bottom - top);
        facts
    }
}

/// `text` in lines of at most `room` pixels, broken between words, and in
/// a word that is longer than a line.
fn wrapped(text: &str, room: f32) -> Vec<Zeroizing<String>> {
    let fits = |s: &str| niwoe_ui::measure_text(s, M.text).0 as f32 <= room;
    let mut out = Vec::new();
    for line in text.lines() {
        let mut rest = line.trim_end();
        while !fits(rest) {
            let ends = rest.char_indices().map(|(i, c)| i + c.len_utf8());
            let ends: Vec<usize> = ends.collect();
            // At least one letter, however little room there is.
            let most = ends.partition_point(|&end| fits(&rest[..end])).max(1);
            let most = ends[most - 1];
            let space = rest[..most].rfind(' ').filter(|&i| i > 0);
            let cut = space.unwrap_or(most);
            out.push(Zeroizing::new(rest[..cut].to_owned()));
            rest = rest[cut..].trim_start();
        }
        out.push(Zeroizing::new(rest.to_owned()));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_break_between_words_and_long_words_anywhere() {
        let all = |text: &str| {
            let lines = wrapped(text, 80.0);
            for line in &lines {
                assert!(niwoe_ui::measure_text(line, M.text).0 <= 80);
            }
            lines.iter().map(|l| l.to_string()).collect::<Vec<_>>()
        };
        assert_eq!(all("kurz\n\nzwei"), ["kurz", "", "zwei"]);
        let words = all("eins zwei drei vier fünf sechs sieben");
        assert!(words.len() > 1);
        assert_eq!(words.join(" "), "eins zwei drei vier fünf sechs sieben");
        let long = "https://example.org/ein/sehr/langer/weg/üöä";
        assert_eq!(all(long).concat(), long);
        assert!(!wrapped("abc", 0.0).is_empty());
    }
}

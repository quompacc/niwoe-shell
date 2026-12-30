//! Text of many lines in a field: how it breaks, where the caret goes, and
//! how it looks.

use std::ops::Range;

use niwoe_tokens::{FileDialog, Hub, Input, Palette};
use tiny_skia::PixmapMut;

use crate::draw::{line_height, text, with_alpha};
use crate::field::{Edit, Field};
use crate::input::inner;
use crate::keys::{Key, Mods};
use crate::kit::{focus_ring, round_fill, Rect};

const I: Input = Input::DEFAULT;

fn width(s: &str) -> f32 {
    niwoe_ui::measure_text(s, I.text).0 as f32
}

/// The lines of a field ([`crate::input::lines`]).
pub fn lines(text: &str, room: f32) -> Vec<Range<usize>> {
    crate::input::lines(text, I.text, room)
}

/// The lines of `text`, which was `old` with the lines `known` until a
/// moment ago. Only what is new is measured: a letter in a long text costs
/// one paragraph.
pub fn again(text: &str, room: f32, (old, known): (&str, &[Range<usize>])) -> Vec<Range<usize>> {
    let (a, b) = (old.as_bytes(), text.as_bytes());
    let head = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    // Whole paragraphs before and behind the change.
    let from = b[..head]
        .iter()
        .rposition(|c| *c == b'\n')
        .map_or(0, |i| i + 1);
    let most = a.len().min(b.len()) - from;
    let same = a.iter().rev().zip(b.iter().rev()).take(most);
    let tail = same.take_while(|(x, y)| x == y).count();
    let end = b[b.len() - tail..].iter().position(|c| *c == b'\n');
    let end = end.map_or(b.len(), |i| b.len() - tail + i);
    let old_end = end + a.len() - b.len();
    let mut out: Vec<_> = known
        .iter()
        .take_while(|l| l.start < from)
        .cloned()
        .collect();
    let new = lines(&text[from..end], room);
    out.extend(new.into_iter().map(|l| l.start + from..l.end + from));
    let rest = known.iter().filter(|l| l.start > old_end);
    let moved = |at: usize| at + b.len() - a.len();
    out.extend(rest.map(|l| moved(l.start)..moved(l.end)));
    out
}

/// Where `range` shows in a line of the text: from the line's start, and how
/// wide.
pub fn part(text: &str, line: &Range<usize>, range: &Range<usize>) -> Option<(f32, f32)> {
    let (from, to) = (range.start.max(line.start), range.end.min(line.end));
    (from < to).then(|| (width(&text[line.start..from]), width(&text[from..to])))
}

/// The ground of what is marked in a line that begins at `x` and `y`.
pub fn mark(
    out: &mut PixmapMut,
    text: &str,
    line: &Range<usize>,
    marked: &Range<usize>,
    (x, y): (f32, f32),
    p: Palette,
) {
    if let Some((from, w)) = part(text, line, marked) {
        let ink = with_alpha(p.accent, Hub::DEFAULT.accent_alpha);
        let r = Rect::new(x + from, y, w, line_height(I.text));
        round_fill(out, r, 0.0, ink);
    }
}

/// The line the caret is in, and how far to the right.
pub fn caret(text: &str, lines: &[Range<usize>], at: usize) -> (usize, f32) {
    // At a break without a line break it stands at the next line's start.
    let i = lines.iter().rposition(|l| l.start <= at).unwrap_or(0);
    let line = lines.get(i).cloned().unwrap_or(0..0);
    (i, width(&text[line.start..at.min(line.end)]))
}

/// The place in the text nearest to a point.
pub fn nearest(text: &str, lines: &[Range<usize>], x: f32, y: f32) -> usize {
    let i = (y / line_height(I.text)).max(0.0) as usize;
    let last = lines.len().saturating_sub(1);
    let Some(line) = lines.get(i.min(last)) else {
        return 0;
    };
    let mut best = (line.start, x.abs());
    let begins = lines.get(i.min(last) + 1).map(|l| l.start);
    for (i, c) in text[line.clone()].char_indices() {
        let end = line.start + i + c.len_utf8();
        let far = (width(&text[line.start..end]) - x).abs();
        // Behind the last letter of a broken line the next one begins.
        if far < best.1 && begins != Some(end) {
            best = (end, far);
        }
    }
    best.0
}

/// A key for a field that is broken into `lines` in `room` pixels.
pub fn key(
    field: &mut Field,
    (lines, room): (&[Range<usize>], f32),
    key: Key,
    mods: Mods,
    typed: &str,
) -> Edit {
    let by = match key {
        Key::Enter => {
            field.insert("\n");
            return Edit::Changed;
        }
        Key::Up => -1.0,
        Key::Down => 1.0,
        Key::Home | Key::End if !mods.ctrl => 0.0,
        _ => return field.key(key, mods, typed),
    };
    let (i, x) = caret(&field.text, lines, field.caret);
    let to = match key {
        Key::Home => lines[i].start,
        Key::End => nearest(&field.text, lines, room * 2.0, line_top(i)),
        Key::Up if i == 0 => 0,
        Key::Down if i + 1 == lines.len() => field.text.len(),
        _ => nearest(
            &field.text,
            lines,
            x,
            line_top(i) + by * line_height(I.text),
        ),
    };
    field.caret = to;
    if !mods.shift {
        field.anchor = to;
    }
    Edit::Moved
}

/// The middle of a line, so that rounding cannot miss it.
fn line_top(i: usize) -> f32 {
    (i as f32 + 0.5) * line_height(I.text)
}

/// How high the field is with so many lines.
pub fn height(lines: usize) -> f32 {
    lines as f32 * line_height(I.text) + 2.0 * I.pad as f32
}

/// Its ground, text, selection and caret; what is not in `0..view` is left
/// out.
pub fn paint(
    out: &mut PixmapMut,
    field: &Field,
    lines: &[Range<usize>],
    r: Rect,
    (on, view): (bool, f32),
    p: Palette,
) {
    let radius = I.area_radius as f32;
    round_fill(out, r, radius, FileDialog::fill(p));
    if on {
        focus_ring(out, p, r, radius);
    }
    let inner = inner(r);
    let line = line_height(I.text);
    let top = r.y + I.pad as f32;
    let (a, b) = field.selection();
    for (i, l) in lines.iter().enumerate() {
        let y = top + i as f32 * line;
        if y + line < 0.0 || y > view {
            continue;
        }
        if on {
            mark(out, &field.text, l, &(a..b), (inner.x, y), p);
        }
        let s = &field.text[l.clone()];
        // A space at the break may hang over the edge.
        text(out, s.trim_end(), I.text, inner.x, y, p.text);
    }
    if on {
        let (i, x) = caret(&field.text, lines, field.caret);
        let x = (inner.x + x.min(inner.w)).round();
        let y = top + i as f32 * line;
        round_fill(out, Rect::new(x, y, 1.0, line), 0.0, p.text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_breaks_the_same_lines_as_starting_anew() {
        let texts = [
            "",
            "eins zwei drei vier\n\nfünf-sechs-sieben ü\nneun",
            "eins zwei drei\n\nfünf-sechs-sieben ü\nneun",
            "eins zwei drei\n\n\nfünf-sechs-sieben ü\nneun",
            "a\neins zwei drei\n\n\nfünf-sechs-sieben ü\nneun",
            "a\neins zwei drei\n\n\nfünf-sechs-sieben ü\nneun\n",
            "a\nneun\n",
            "ä\nneun\n\n\n",
            "ä\n\nneun\n\n\n",
            "neun",
        ];
        for old in texts {
            for new in texts {
                let got = again(new, 70.0, (old, &lines(old, 70.0)));
                assert_eq!(got, lines(new, 70.0), "{old:?} -> {new:?}");
            }
        }
    }

    #[test]
    fn nothing_of_the_text_is_lost_between_the_lines() {
        let text = "eins zwei drei vier\n\nfünf-sechs-sieben-acht-neun ü";
        let got = lines(text, 70.0);
        assert!(got.len() > 5);
        assert!(got
            .iter()
            .all(|l| width(text[l.clone()].trim_end()) <= 70.0));
        let all: String = got.iter().map(|l| &text[l.clone()]).collect();
        assert_eq!(all, text.replace('\n', ""));
        assert_eq!(lines("", 70.0).len(), 1);
        assert_eq!(lines("a\n", 70.0), [0..1, 2..2]);
    }

    #[test]
    fn the_caret_goes_up_and_down_and_enter_breaks_the_line() {
        let none = Mods::default();
        let key = |f: &mut Field, room, k, mods, typed: &str| {
            let lines = lines(&f.text, room);
            super::key(f, (&lines, room), k, mods, typed)
        };
        let mut f = Field::new("abc\nab\nabcd");
        assert_eq!(key(&mut f, 200.0, Key::Up, none, ""), Edit::Moved);
        assert_eq!(f.caret, 6);
        key(&mut f, 200.0, Key::Home, none, "");
        assert_eq!(f.caret, 4);
        key(&mut f, 200.0, Key::Enter, none, "\r");
        assert_eq!(f.text, "abc\n\nab\nabcd");
        key(&mut f, 200.0, Key::Down, none, "");
        key(&mut f, 200.0, Key::Down, none, "");
        assert_eq!(f.caret, f.text.len());
        key(&mut f, 200.0, Key::Home, none, "");
        key(&mut f, 200.0, Key::End, none, "");
        assert_eq!(f.caret, f.text.len());
    }
}

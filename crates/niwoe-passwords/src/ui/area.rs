//! Text of many lines in a field: how it breaks, and where the caret goes.

use std::ops::Range;

use niwoe_scene::draw::line_height;
use niwoe_scene::field::{Edit, Field};
use niwoe_scene::keys::{Key, Mods};

use super::app::M;

fn width(s: &str) -> f32 {
    niwoe_ui::measure_text(s, M.text).0 as f32
}

/// The lines of `text` as they show in `room` pixels. Together they are
/// the whole text but for its line breaks.
pub fn lines(text: &str, room: f32) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut from = 0;
    for line in text.split('\n') {
        let end = from + line.len();
        let mut at = from;
        while width(&text[at..end]) > room {
            let rest = &text[at..end];
            let ends = rest.char_indices().map(|(i, c)| i + c.len_utf8());
            let ends: Vec<usize> = ends.collect();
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

/// The line the caret is in, and how far to the right.
pub fn caret(text: &str, lines: &[Range<usize>], at: usize) -> (usize, f32) {
    // At a break without a line break it stands at the next line's start.
    let i = lines.iter().rposition(|l| l.start <= at).unwrap_or(0);
    let line = lines.get(i).cloned().unwrap_or(0..0);
    (i, width(&text[line.start..at.min(line.end)]))
}

/// The place in the text nearest to a point.
pub fn nearest(text: &str, lines: &[Range<usize>], x: f32, y: f32) -> usize {
    let i = (y / line_height(M.text)).max(0.0) as usize;
    let last = lines.len().saturating_sub(1);
    let Some(line) = lines.get(i.min(last)) else {
        return 0;
    };
    let mut best = (line.start, x.abs());
    for (i, c) in text[line.clone()].char_indices() {
        let end = line.start + i + c.len_utf8();
        let far = (width(&text[line.start..end]) - x).abs();
        // Behind the last letter of a broken line the next one begins.
        let next = lines.iter().any(|l| l.start == end);
        if far < best.1 && !next {
            best = (end, far);
        }
    }
    best.0
}

pub fn key(field: &mut Field, room: f32, key: Key, mods: Mods, typed: &str) -> Edit {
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
    let lines = lines(&field.text, room);
    let (i, x) = caret(&field.text, &lines, field.caret);
    let to = match key {
        Key::Home => lines[i].start,
        Key::End => nearest(&field.text, &lines, room * 2.0, line_top(i)),
        Key::Up if i == 0 => 0,
        Key::Down if i + 1 == lines.len() => field.text.len(),
        _ => nearest(
            &field.text,
            &lines,
            x,
            line_top(i) + by * line_height(M.text),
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
    (i as f32 + 0.5) * line_height(M.text)
}

#[cfg(test)]
mod tests {
    use super::*;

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

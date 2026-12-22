//! The question before overwriting (board 05): mark!("Replace") in the error
//! colour on the left, mark!("Cancel") and the preselected mark!("Keep both")
//! on the right. Arrows and Tab move between them, Enter takes one,
//! Escape closes the question.

use niwoe_i18n::{mark, t, tr};
use std::path::{Path, PathBuf};

use niwoe_tokens::FileDialog;

use super::dialog::{Action, Dialog, Purpose};
use super::dialog_keys::{Key, Mods};
use super::hold::wrap;
use super::layout::Rect;
use super::save::{answer, taken};
use crate::files::name;

const D: FileDialog = FileDialog::DEFAULT;

pub const REPLACE: usize = 0;
pub const CANCEL: usize = 1;
pub const KEEP: usize = 2;
pub const LABELS: [&str; 3] = [mark!("Replace"), mark!("Cancel"), mark!("Keep both")];

#[derive(Debug, Clone, PartialEq)]
pub struct Confirm {
    pub title: String,
    pub head: String,
    pub text: String,
    /// The answer for mark!("Replace") and for mark!("Keep both").
    pub replace: Vec<PathBuf>,
    pub keep: Vec<PathBuf>,
    /// The button with the keyboard.
    pub focus: usize,
    /// Laid out by [`Confirm::place`].
    pub card: Rect,
    pub icon: Rect,
    pub title_y: f32,
    pub head_lines: Vec<String>,
    pub head_y: f32,
    pub lines: Vec<String>,
    pub lines_y: f32,
    pub buttons: [Rect; 3],
}

impl Confirm {
    fn new(title: String, head: String, text: String, replace: Vec<PathBuf>) -> Confirm {
        Confirm {
            title,
            head,
            text,
            keep: replace.clone(),
            replace,
            focus: KEEP,
            card: Rect::default(),
            icon: Rect::default(),
            title_y: 0.0,
            head_lines: Vec::new(),
            head_y: 0.0,
            lines: Vec::new(),
            lines_y: 0.0,
            buttons: [Rect::default(); 3],
        }
    }

    /// One file `typed` exists in `dir` ("Downloads" as `place`); `facts`
    /// are its size and date; `keep` the free name.
    pub fn single(
        typed: &str,
        place: &str,
        facts: Option<(String, String)>,
        dir: &Path,
        keep: &str,
    ) -> Confirm {
        let had = match facts {
            Some((size, date)) => t!(
                "Existing: {size}, changed {date}. ",
                size = size,
                date = on_date(&date)
            ),
            None => String::new(),
        };
        let mut c = Confirm::new(
            t!("Replace file?").into(),
            t!(
                "“{name}” already exists in “{place}”.",
                name = typed,
                place = place
            ),
            t!(
                "{had}Replace overwrites it; “Keep both” saves as “{name}”.",
                had = had,
                name = keep
            ),
            vec![dir.join(typed)],
        );
        c.keep = vec![dir.join(keep)];
        c
    }

    /// `clash` of `names` exist in `dir`.
    pub fn many(names: &[String], clash: usize, place: &str, dir: &Path) -> Confirm {
        let replace: Vec<PathBuf> = names.iter().map(|n| dir.join(n)).collect();
        let mut keep = Vec::with_capacity(names.len());
        for n in names {
            let path = dir.join(n);
            if taken(&path) {
                // Free also against the names given before.
                let free = name::keep_both(n, |c| {
                    taken(&dir.join(c)) || keep.iter().any(|k: &PathBuf| k.ends_with(c))
                });
                keep.push(dir.join(free));
            } else {
                keep.push(path);
            }
        }
        let title = if clash == 1 {
            t!("Replace file?").to_owned()
        } else {
            t!("Replace {count} files?", count = clash)
        };
        let mut c = Confirm::new(
            title,
            match names.iter().find(|n| taken(&dir.join(n))) {
                Some(one) if clash == 1 => t!(
                    "“{name}” already exists in “{place}”.",
                    name = one,
                    place = place
                ),
                _ => t!(
                    "{count} of {total} already exist in “{place}”.",
                    count = clash,
                    total = names.len(),
                    place = place
                ),
            },
            t!("Replace overwrites them; “Keep both” saves them with a number in the name.").into(),
            replace,
        );
        c.keep = keep;
        c
    }

    /// Lay the question out over `area` (the files card).
    pub fn place(&mut self, area: Rect) {
        let pad = D.confirm_pad as f32;
        let w = (D.confirm_width as f32).min(area.w - 2.0 * pad);
        let room = w - 2.0 * pad;
        self.head_lines = wrap(&self.head, D.body_size, room);
        self.lines = wrap(&self.text, D.small_size, room);
        let lh = |size| niwoe_scene::draw::line_height(size);
        let icon = D.icon_slot as f32 + D.card_pad as f32;
        let gap = D.content_gap as f32;
        let button_h = D.button_height as f32;
        let h = pad
            + icon
            + gap
            + lh(D.body_size) * self.head_lines.len() as f32
            + gap / 2.0
            + lh(D.small_size) * self.lines.len() as f32
            + gap
            + button_h
            + pad;
        let x = area.x + (area.w - w) / 2.0;
        let y = area.y + ((area.h - h) / 2.0).max(0.0);
        self.card = Rect::new(x, y, w, h);
        self.icon = Rect::new(x + pad, y + pad, icon, icon);
        self.title_y = self.icon.y + (icon - lh(D.title_size)) / 2.0;
        self.head_y = self.icon.bottom() + gap;
        self.lines_y = self.head_y + lh(D.body_size) * self.head_lines.len() as f32 + gap / 2.0;
        let by = self.card.bottom() - pad - button_h;
        let width = |i: usize| {
            niwoe_ui::measure_text(tr(LABELS[i]), D.body_size).0 as f32 + 2.0 * D.button_pad as f32
        };
        let bgap = D.button_gap as f32;
        let keep = Rect::new(x + w - pad - width(KEEP), by, width(KEEP), button_h);
        let cancel = Rect::new(keep.x - bgap - width(CANCEL), by, width(CANCEL), button_h);
        let replace = Rect::new(x + pad, by, width(REPLACE), button_h);
        self.buttons = [replace, cancel, keep];
    }
}

/// "geändert am 03.12.2026" or "geändert heute, 10:02".
fn on_date(date: &str) -> String {
    match date.split_once(", ") {
        Some((day, time)) => format!("{}, {time}", day.to_lowercase()),
        None => t!("on {date}", date = date),
    }
}

impl Dialog {
    pub fn confirm_key(&mut self, key: Key, mods: Mods) -> Action {
        let Some(c) = self.confirm.as_mut() else {
            return Action::None;
        };
        match key {
            Key::Escape => self.confirm_choose(CANCEL),
            Key::Enter | Key::Space => {
                let focus = c.focus;
                self.confirm_choose(focus)
            }
            Key::Left => {
                c.focus = c.focus.saturating_sub(1);
                Action::Redraw
            }
            Key::Tab if mods.shift => {
                c.focus = (c.focus + 2) % 3;
                Action::Redraw
            }
            Key::Right | Key::Tab => {
                c.focus = if key == Key::Tab {
                    (c.focus + 1) % 3
                } else {
                    (c.focus + 1).min(KEEP)
                };
                Action::Redraw
            }
            _ => Action::None,
        }
    }

    /// One of the three buttons.
    pub fn confirm_choose(&mut self, i: usize) -> Action {
        let Some(c) = self.confirm.take() else {
            return Action::None;
        };
        match i {
            REPLACE => answer(&c.replace),
            KEEP => answer(&c.keep),
            _ => {
                if self.purpose == Purpose::Save {
                    self.name_focus = true;
                }
                Action::Redraw
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_question_offers_a_free_name() {
        let dir = Path::new("/tmp/x");
        let mut c = Confirm::single(
            "a.pdf",
            "x",
            Some(("2,1 MB".into(), "03.12.2026".into())),
            dir,
            "a (2).pdf",
        );
        assert_eq!(c.focus, KEEP);
        assert!(c.text.contains("geändert am 03.12.2026"));
        assert_eq!(c.keep, [dir.join("a (2).pdf")]);
        c.place(Rect::new(0.0, 0.0, 700.0, 500.0));
        assert!(c.buttons[REPLACE].right() < c.buttons[CANCEL].x);
        assert!(c.buttons[CANCEL].right() < c.buttons[KEEP].x);
        assert!(c.buttons[KEEP].right() <= c.card.right());
        assert_eq!(on_date("Heute, 10:02"), "heute, 10:02");
    }
}

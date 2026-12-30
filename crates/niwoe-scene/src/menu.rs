//! The menu of the right button: where its lines are, what is under the
//! pointer, how the keys go through it, and how it looks. What the entries
//! do (`W`) is the program's.

use niwoe_tokens::FileDialog;
use niwoe_ui::effect::Symbol;
use tiny_skia::PixmapMut;

use crate::draw::{symbol, text};
use crate::input::top_in;
use crate::kit::{raised, round_fill, scroll_handle, state_fill, text_fit, Rect};
use crate::{scroll, Style};

const M: niwoe_tokens::Menu = niwoe_tokens::Menu::DEFAULT;

#[derive(Debug, Clone, PartialEq)]
pub struct Entry<W> {
    pub what: W,
    pub sign: Symbol,
    pub label: String,
    /// The key that does the same.
    pub key: &'static str,
    /// It opens another menu: an arrow at its end.
    pub more: bool,
}

/// An entry, or a line between two groups.
pub type Item<W> = Option<Entry<W>>;

pub fn item<W>(what: W, sign: Symbol, label: impl Into<String>) -> Item<W> {
    Some(Entry {
        what,
        sign,
        label: label.into(),
        key: "",
        more: false,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct Menu<W> {
    pub rect: Rect,
    items: Vec<Item<W>>,
    /// The first line that shows, where not all have room.
    first: usize,
}

fn height_of<W>(item: &Item<W>) -> f32 {
    match item {
        Some(_) => M.row as f32,
        None => (2 * M.pad + 1) as f32,
    }
}

impl<W: Copy + PartialEq> Menu<W> {
    /// The menu at the pointer, kept within a window of `size`.
    pub fn new(items: Vec<Item<W>>, at: (f32, f32), size: (f32, f32)) -> Menu<W> {
        Menu::lay(items, at, size, M.width as f32)
    }

    /// One beside the entry `from` of this menu.
    pub fn beside(&self, from: W, items: Vec<Item<W>>, size: (f32, f32)) -> Option<Menu<W>> {
        let from = self.rect_of(from)?;
        let (pad, width) = (M.pad as f32, M.beside as f32);
        let x = match self.rect.right() + width + pad <= size.0 {
            true => self.rect.right() - pad,
            false => (self.rect.x - width + pad).max(0.0),
        };
        // Its place is settled: `size` only bounds the height.
        let size = (f32::MAX, size.1);
        Some(Menu::lay(items, (x, from.y - pad), size, width))
    }

    fn lay(mut items: Vec<Item<W>>, at: (f32, f32), size: (f32, f32), width: f32) -> Menu<W> {
        // No line at the ends, none twice.
        while items.last().is_some_and(Option::is_none) {
            items.pop();
        }
        let mut before = true;
        items.retain(|item| !std::mem::replace(&mut before, item.is_none()) || item.is_some());
        let pad = M.pad as f32;
        let height: f32 = items.iter().map(height_of).sum::<f32>() + 2.0 * pad;
        let height = height.min(size.1 - 2.0 * pad);
        // Down and to the right, else up and to the left; never outside.
        let left = match at.0 + width + pad <= size.0 {
            true => at.0,
            false => at.0 - width,
        };
        let x = left.min(size.0 - width - pad).max(pad).round();
        let y = at.1.min(size.1 - height - pad).max(pad).round();
        Menu {
            rect: Rect::new(x, y, width, height),
            items,
            first: 0,
        }
    }

    /// The lines that show, and where.
    fn lines(&self) -> impl Iterator<Item = (Rect, &Item<W>)> {
        let pad = M.pad as f32;
        let inner = Rect::new(
            self.rect.x + pad,
            self.rect.y + pad,
            self.rect.w - 2.0 * pad,
            self.rect.h - 2.0 * pad,
        );
        let mut y = inner.y;
        self.items[self.first..].iter().map_while(move |item| {
            let r = Rect::new(inner.x, y, inner.w, height_of(item));
            y = r.bottom();
            // Half a pixel: heights are sums of fractions at some scales.
            (y <= inner.bottom() + 0.5).then_some((r, item))
        })
    }

    pub fn rect_of(&self, wanted: W) -> Option<Rect> {
        let mut lines = self.lines();
        let hit = lines.find(|(_, i)| i.as_ref().is_some_and(|e| e.what == wanted));
        hit.map(|(r, _)| r)
    }

    /// Whether (x, y) is on the menu, and the entry there.
    pub fn at(&self, x: f64, y: f64) -> Option<Option<W>> {
        self.rect.contains(x, y).then(|| {
            let hit = self.lines().find(|(r, _)| r.contains(x, y));
            hit.and_then(|(_, item)| item.as_ref()).map(|e| e.what)
        })
    }

    pub fn entries(&self) -> Vec<W> {
        self.items.iter().flatten().map(|e| e.what).collect()
    }

    /// The entry after `on`, or before it, all around; it shows then.
    pub fn step(&mut self, on: Option<W>, down: bool) -> Option<W> {
        let entries = self.entries();
        let n = entries.len().max(1);
        let on = entries.iter().position(|e| Some(*e) == on);
        let next = match (on, down) {
            (Some(i), true) => (i + 1) % n,
            (Some(i), false) => (i + n - 1) % n,
            (None, true) => 0,
            (None, false) => n - 1,
        };
        let next = *entries.get(next)?;
        let is = |i: &Item<W>| i.as_ref().is_some_and(|e| e.what == next);
        let at = self.items.iter().position(is)?;
        self.first = self.first.min(at);
        while self.first < at && self.rect_of(next).is_none() {
            self.first += 1;
        }
        Some(next)
    }

    /// Up or down where not all lines have room; whether it moved.
    pub fn wheel(&mut self, steps: f64) -> bool {
        let before = self.first;
        for _ in 0..(steps.abs().ceil() as usize).min(self.items.len()) {
            if steps < 0.0 {
                self.first = self.first.saturating_sub(1);
            } else if self.first + self.lines().count() < self.items.len() {
                self.first += 1;
            }
        }
        self.first != before
    }

    /// `state`: whether an entry is the open one, under the pointer, held.
    pub fn paint(
        &self,
        out: &mut PixmapMut,
        style: &Style,
        state: impl Fn(W) -> (bool, bool, bool),
    ) {
        let p = style.palette;
        raised(out, self.rect, style);
        let pad = M.row_pad as f32;
        for (r, item) in self.lines() {
            let Some(entry) = item else {
                let (edge, gap) = (M.rule as f32, M.pad as f32);
                let rule = Rect::new(r.x + edge, r.y + gap, r.w - 2.0 * edge, 1.0);
                round_fill(out, rule, 0.0, FileDialog::selected(p));
                continue;
            };
            let (open, hover, pressed) = state(entry.what);
            if let Some(color) = state_fill(p, open, hover, pressed) {
                round_fill(out, r, M.radius as f32, color);
            }
            symbol(out, entry.sign, p.text_dim, M.icon, r.x + pad, r.middle());
            let x = r.x + 2.0 * pad + M.icon as f32;
            let mut end = r.right() - pad;
            if entry.more {
                end -= M.icon as f32;
                symbol(
                    out,
                    Symbol::ChevronRight,
                    p.text_dim,
                    M.icon,
                    end,
                    r.middle(),
                );
            } else if !entry.key.is_empty() {
                let w = niwoe_ui::measure_text(entry.key, M.small).0 as f32;
                text(
                    out,
                    entry.key,
                    M.small,
                    end - w,
                    top_in(r, M.small),
                    p.text_dim,
                );
                end -= w + pad;
            }
            text_fit(
                out,
                &entry.label,
                M.text,
                x,
                top_in(r, M.text),
                end - x,
                p.text,
            );
        }
        let count = self.lines().count();
        let lane = Rect::new(self.rect.right() - pad, self.rect.y, pad, self.rect.h);
        let (view, all) = (count as f32, self.items.len() as f32);
        if let Some(r) = scroll::handle(lane, view, all, self.first as f32) {
            scroll_handle(out, p, r, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn many(n: usize) -> Vec<Item<usize>> {
        (0..n).map(|i| item(i, Symbol::Folder, "x")).collect()
    }

    #[test]
    fn it_stays_in_the_window_and_every_entry_can_be_hit() {
        let size = (644.0, 560.0);
        let mut items = many(6);
        items.insert(0, None);
        items.insert(3, None);
        items.insert(3, None);
        items.push(None);
        for at in [(5.0, 5.0), (640.0, 550.0)] {
            let menu = Menu::new(items.clone(), at, size);
            assert_eq!(menu.items.len(), 7);
            let beside = menu.beside(5, many(9), size).unwrap();
            for m in [&menu, &beside] {
                let r = m.rect;
                assert!(r.x >= 0.0 && r.y >= 0.0, "{r:?}");
                assert!(r.right() <= size.0 && r.bottom() <= size.1, "{r:?}");
                for what in m.entries() {
                    let r = m.rect_of(what).unwrap();
                    let (x, y) = (f64::from(r.x + 9.0), f64::from(r.middle()));
                    assert_eq!(m.at(x, y), Some(Some(what)));
                }
            }
            assert_eq!(menu.at(0.5, 0.5), None);
        }
    }

    #[test]
    fn a_long_one_is_scrolled_by_wheel_and_keys() {
        let mut menu = Menu::new(many(100), (10.0, 10.0), (644.0, 560.0));
        assert!(menu.rect.bottom() <= 560.0);
        assert!(menu.rect_of(99).is_none());
        assert_eq!(menu.step(None, false), Some(99));
        assert!(menu.rect_of(99).is_some());
        assert!(!menu.wheel(3.0) && menu.wheel(-3.0));
        assert!(menu.rect_of(99).is_none());
        assert_eq!(menu.step(Some(99), true), Some(0));
        assert!(menu.rect_of(0).is_some());
        let mut short = Menu::new(many(3), (10.0, 10.0), (644.0, 560.0));
        assert!(!short.wheel(1.0) && !short.wheel(-1.0));
    }
}

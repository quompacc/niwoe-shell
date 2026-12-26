//! The pages of a PDF in the window: where they lie, what is selected,
//! which are drawn. A place is a [`Pos`]: the page and a byte of its text.

use std::collections::HashMap;
use std::sync::Arc;

use niwoe_scene::kit::Rect;
use tiny_skia::Pixmap;

use crate::app::{Action, App, Kind, State, M};
use crate::edit::Pos;
use crate::pdf::{Opened, Text, Word, MOST_PIXELS};

/// Pages kept drawn before and after those in sight.
const NEAR: usize = 1;

pub struct Drawn {
    /// `None`: it could not be drawn.
    pub image: Option<Arc<Pixmap>>,
    /// Dots to a point it was asked with.
    dots: f32,
}

#[derive(Default)]
pub struct Sheets {
    /// In points.
    pub sizes: Vec<(f32, f32)>,
    /// Upper edges, and the end of the last page.
    tops: Vec<f32>,
    pub height: f32,
    width: f32,
    /// Logical pixels to a point of each page.
    scales: Vec<f32>,
    /// What the user made of it.
    pub zoom: f32,
    pub scroll: (f32, f32),
    pub plain: Vec<String>,
    words: Vec<Vec<Word>>,
    /// Where selecting began, and where it is now.
    pub picked: (Pos, Pos),
    /// What can be done with the selection is offered.
    pub offered: bool,
    drawn: HashMap<usize, Drawn>,
    asked: bool,
    /// Which reading of the file answers belong to.
    pub turn: u32,
}

/// A page to be drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wanted {
    pub turn: u32,
    pub page: usize,
    pub dots: f32,
}

impl Sheets {
    /// The width most pages have: it decides how large all are.
    fn usual(&self) -> f32 {
        let mut counts: HashMap<i32, usize> = HashMap::new();
        for (w, _) in &self.sizes {
            *counts.entry(w.round() as i32).or_default() += 1;
        }
        // Of several the narrowest.
        let most = counts.into_iter().max_by_key(|(w, n)| (*n, -w));
        most.map_or(1.0, |(w, _)| w.max(1) as f32)
    }

    fn lay(&mut self, width: f32) {
        let before = self.height;
        self.width = width;
        let (room, usual) = (width.min(M.sheet_most as f32), self.usual());
        // A wider one is made to fit, a narrower one stays narrower.
        let scale = |(w, _): &(f32, f32)| room / w.max(usual) * self.zoom;
        self.scales = self.sizes.iter().map(scale).collect();
        let mut y = 0.0;
        self.tops = self
            .sizes
            .iter()
            .zip(&self.scales)
            .map(|((_, h), scale)| {
                let top = y;
                y = (y + h * scale).round() + M.sheet_gap as f32;
                top
            })
            .collect();
        self.height = y - M.sheet_gap as f32;
        // The same place stays at the top.
        if before > 0.0 {
            self.scroll.1 = (self.scroll.1 * self.height / before).round();
        }
        self.scroll.0 = self.scroll.0.clamp(0.0, self.reach());
    }

    /// How far one can scroll to the right.
    pub fn reach(&self) -> f32 {
        let widths = self.sizes.iter().zip(&self.scales).map(|(s, by)| s.0 * by);
        (widths.fold(0.0, f32::max) - self.width).max(0.0).round()
    }

    /// Where a page lies in the window.
    pub fn area(&self, page: usize) -> Rect {
        let (w, h) = self.sizes[page];
        let scale = self.scales[page];
        let (w, h) = ((w * scale).round(), (h * scale).round());
        let room = self.width + self.reach();
        let x = ((room - w) / 2.0).round() - self.scroll.0;
        Rect::new(x, self.tops[page] - self.scroll.1, w, h)
    }

    /// The page at a height of the window; the nearest one between two.
    pub fn page_at(&self, y: f32) -> usize {
        let y = y + self.scroll.1 + M.sheet_gap as f32 / 2.0;
        self.tops.partition_point(|t| *t <= y).max(1) - 1
    }

    /// Pages in sight of a window this high.
    pub fn seen(&self, height: f32) -> std::ops::Range<usize> {
        self.page_at(0.0)..(self.page_at(height) + 1).min(self.sizes.len())
    }

    pub fn image(&self, page: usize) -> Option<&Arc<Pixmap>> {
        self.drawn.get(&page)?.image.as_ref()
    }

    /// Dots to a point a page is drawn with at this scale of the screen.
    fn dots(&self, page: usize, screen: f32) -> f32 {
        let (w, h) = self.sizes[page];
        let most = (MOST_PIXELS / (w * h).max(1.0)).sqrt();
        (self.scales[page] * screen).min(most)
    }

    /// Where a word stands in the window.
    fn on(&self, page: usize, w: &Word) -> Rect {
        let (area, s) = (self.area(page), self.scales[page]);
        let (x, y) = (area.x + w.x * s, area.y + w.y * s);
        Rect::new(x, y, (w.right - w.x) * s, (w.low - w.y) * s)
    }

    /// The word nearest to a point of the window.
    fn near(&self, x: f32, y: f32) -> Option<(usize, &Word, Rect)> {
        let page = self.page_at(y);
        let far = |r: &Rect| {
            let dx = (r.x - x).max(x - r.right()).max(0.0);
            let dy = (r.y - y).max(y - r.bottom()).max(0.0);
            // The line first, then the word in it.
            dy * 16.0 + dx
        };
        let words = self.words.get(page)?.iter();
        let placed = words.map(|w| (page, w, self.on(page, w)));
        placed.min_by(|a, b| far(&a.2).total_cmp(&far(&b.2)))
    }

    /// The place in the texts nearest to a point.
    pub fn place(&self, x: f32, y: f32) -> Pos {
        let page = self.page_at(y);
        let Some((line, word, r)) = self.near(x, y) else {
            return Pos { line: page, at: 0 };
        };
        let said = &self.plain[line][word.from..word.to];
        let count = said.chars().count();
        let share = ((x - r.x) / r.w.max(1.0)).clamp(0.0, 1.0);
        let nth = (share * count as f32).round() as usize;
        let at = said.char_indices().nth(nth).map_or(said.len(), |(i, _)| i);
        Pos {
            line,
            at: word.from + at,
        }
    }

    /// The pointer is on a word.
    pub fn on_text(&self, x: f32, y: f32) -> bool {
        self.near(x, y).is_some_and(|(_, _, r)| {
            let around = Rect::new(r.x - 4.0, r.y - 2.0, r.w + 8.0, r.h + 4.0);
            around.contains(f64::from(x), f64::from(y))
        })
    }

    /// The word at a point, or its whole line.
    pub fn around(&self, x: f32, y: f32, line: bool) -> (Pos, Pos) {
        let Some((page, word, _)) = self.near(x, y) else {
            let at = self.place(x, y);
            return (at, at);
        };
        let place = |at| Pos { line: page, at };
        if !line {
            return (place(word.from), place(word.to));
        }
        let words = &self.words[page];
        let at = words.partition_point(|w| w.from < word.from);
        let first = words[..at]
            .iter()
            .rposition(|w| w.last)
            .map_or(0, |i| i + 1);
        let last = words[at..].iter().position(|w| w.last);
        let last = last.map_or(words.len() - 1, |i| at + i);
        (place(words[first].from), place(words[last].to))
    }

    pub fn selection(&self) -> (Pos, Pos) {
        let (a, b) = self.picked;
        (a.min(b), a.max(b))
    }

    /// The part of `from..to` on `page`, as rectangles of the window.
    pub fn marks(&self, page: usize, from: Pos, to: Pos) -> Vec<Rect> {
        let mut out: Vec<Rect> = Vec::new();
        let Some(words) = self.words.get(page) else {
            return out;
        };
        if from >= to || page < from.line || page > to.line {
            return out;
        }
        let a = if page == from.line { from.at } else { 0 };
        let b = if page == to.line { to.at } else { usize::MAX };
        let start = words.partition_point(|w| w.to <= a);
        let mut joined = false;
        for w in words[start..].iter().take_while(|w| w.from < b) {
            let mut r = self.on(page, w);
            let said = &self.plain[page][w.from..w.to];
            let count = said.chars().count().max(1) as f32;
            let share = |at: usize| {
                let at = at.clamp(w.from, w.to) - w.from;
                said.char_indices().take_while(|(i, _)| *i < at).count() as f32 / count
            };
            let (left, right) = (share(a), share(b));
            r = Rect::new(r.x + r.w * left, r.y, r.w * (right - left), r.h);
            // The blank between two words of a line belongs to it.
            match out.last_mut().filter(|l| joined && l.right() <= r.x) {
                Some(l) => {
                    let (top, low) = (l.y.min(r.y), l.bottom().max(r.bottom()));
                    *l = Rect::new(l.x, top, r.right() - l.x, low - top);
                }
                None => out.push(r),
            }
            joined = !w.last;
        }
        out
    }

    /// The selected text, with the lines as they are on the page.
    pub fn copied(&self) -> String {
        let (from, to) = self.selection();
        let mut out = String::new();
        for page in from.line..=to.line {
            let (Some(words), Some(plain)) = (self.words.get(page), self.plain.get(page)) else {
                break;
            };
            let a = if page == from.line { from.at } else { 0 };
            let b = if page == to.line { to.at } else { plain.len() };
            for w in words.iter().filter(|w| w.to > a && w.from < b) {
                out.push_str(&plain[w.from.max(a)..w.to.min(b)]);
                out.push(if w.last { '\n' } else { ' ' });
            }
        }
        out.pop();
        out
    }
}

impl App {
    pub fn opened(&mut self, opened: Result<Opened, String>) {
        let opened = match opened {
            Ok(opened) => opened,
            Err(e) if self.ready() => {
                self.told = Some(e);
                return;
            }
            Err(e) => {
                self.state = State::Failed(e);
                return;
            }
        };
        // Read again: the same place stays in sight.
        let old = self.sheets.take().unwrap_or(Sheets {
            zoom: 1.0,
            ..Sheets::default()
        });
        self.sheets = Some(Sheets {
            sizes: opened.sizes,
            zoom: old.zoom,
            scroll: old.scroll,
            turn: old.turn + 1,
            ..Sheets::default()
        });
        self.model = None;
        self.paper = None;
        self.book = None;
        self.stamp = opened.stamp;
        self.kind = Kind::Pdf;
        self.shown = true;
        self.state = State::Ready;
        self.sync();
        self.look_up();
    }

    pub fn lay_sheets(&mut self) {
        let width = self.width;
        if let Some(sheets) = &mut self.sheets {
            sheets.lay(width);
        }
    }

    pub fn told_texts(&mut self, turn: u32, first: usize, texts: Vec<Text>) {
        let Some(sheets) = self.sheets.as_mut().filter(|s| s.turn == turn) else {
            return;
        };
        if first == sheets.plain.len() {
            let room = sheets.sizes.len() - first.min(sheets.sizes.len());
            for text in texts.into_iter().take(room) {
                sheets.plain.push(text.plain);
                sheets.words.push(text.words);
            }
            let none = |a: &App| a.search.as_ref().is_some_and(|s| s.found.is_empty());
            let waited = none(self);
            self.look_up();
            if waited && !none(self) {
                self.nearest();
            }
        }
    }

    /// The next page to draw: first those in sight, then their neighbours.
    pub fn wanted_sheet(&mut self) -> Option<Wanted> {
        let (height, screen) = (self.height, self.factor());
        let sheets = self.sheets.as_mut().filter(|s| !s.tops.is_empty())?;
        let seen = sheets.seen(height);
        let keep = seen.start.saturating_sub(NEAR)..(seen.end + NEAR).min(sheets.sizes.len());
        sheets.drawn.retain(|page, _| keep.contains(page));
        if sheets.asked {
            return None;
        }
        let missing = |page: &usize| {
            let dots = sheets.dots(*page, screen);
            let there = sheets.drawn.get(page);
            !there.is_some_and(|d| (d.dots - dots).abs() < 1e-4)
        };
        let page = seen.clone().chain(keep).find(missing)?;
        sheets.asked = true;
        Some(Wanted {
            turn: sheets.turn,
            page,
            dots: sheets.dots(page, screen),
        })
    }

    /// The answer to it; whether something looks different.
    pub fn drawn(&mut self, wanted: Wanted, image: Option<Pixmap>) {
        let Some(sheets) = self.sheets.as_mut().filter(|s| s.turn == wanted.turn) else {
            return;
        };
        sheets.asked = false;
        let image = image.map(Arc::new);
        // A blurred page is better than none.
        let old = sheets.drawn.remove(&wanted.page).and_then(|d| d.image);
        let drawn = Drawn {
            image: image.or(old),
            dots: wanted.dots,
        };
        sheets.drawn.insert(wanted.page, drawn);
    }

    /// Larger or smaller; what is at the height `y` stays there. `None`:
    /// as wide as the window again.
    pub fn zoomed(&mut self, by: Option<f32>, y: f32) -> Action {
        let width = self.width;
        let Some(sheets) = &mut self.sheets else {
            return Action::None;
        };
        let page = sheets.page_at(y);
        let share = (y - sheets.area(page).y) / sheets.area(page).h;
        let wide = |s: &Sheets| (s.scroll.0 + width / 2.0) / (width + s.reach());
        let middle = wide(sheets);
        sheets.zoom = match by {
            Some(by) => (sheets.zoom * by).clamp(M.zoom_least, M.zoom_most),
            None => 1.0,
        };
        // Steps there and back end where they began.
        if (sheets.zoom - 1.0).abs() < 0.01 {
            sheets.zoom = 1.0;
        }
        sheets.lay(width);
        let x = middle * (width + sheets.reach()) - width / 2.0;
        sheets.scroll.0 = x.clamp(0.0, sheets.reach()).round();
        let area = sheets.area(page);
        let to = sheets.scroll.1 + area.y + share * area.h - y;
        self.scroll_to(to);
        Action::Redraw
    }

    /// To the page `by` pages on.
    pub fn leaf(&mut self, by: isize) -> Action {
        let Some(sheets) = &self.sheets else {
            return Action::None;
        };
        let page = sheets.page_at(M.sheet_gap as f32);
        let to = page.saturating_add_signed(by).min(sheets.sizes.len() - 1);
        self.scroll_to(sheets.tops[to]);
        Action::Redraw
    }

    /// Brings a place into sight, not under the bar.
    pub fn show_place(&mut self, from: Pos, to: Pos) {
        let height = self.height;
        let Some(sheets) = &mut self.sheets else {
            return;
        };
        let Some(r) = sheets.marks(from.line, from, to).first().copied() else {
            return;
        };
        let reach = sheets.reach();
        if r.x < 0.0 || r.right() > sheets.width {
            let x = sheets.scroll.0 + r.x - sheets.width / 3.0;
            sheets.scroll.0 = x.clamp(0.0, reach).round();
        }
        if r.y < M.top as f32 || r.bottom() > height - M.bottom as f32 {
            let y = sheets.scroll.1 + r.y - height / 3.0;
            self.scroll_to(y);
        }
    }

    /// The page the reader is on, and how many there are.
    pub fn leaves(&self) -> Option<(usize, usize)> {
        let sheets = self.sheets.as_ref()?;
        Some((sheets.page_at(self.height / 2.0) + 1, sheets.sizes.len()))
    }
}

#[cfg(test)]
#[path = "sheets_tests.rs"]
mod tests;

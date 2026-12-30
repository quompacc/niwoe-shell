//! The text of the open mail under the pointer: marking it, copying it, and
//! the links in it.

use niwoe_i18n::t;
use niwoe_mail::desk::Reading;
use niwoe_scene::area;
use niwoe_scene::keys::Key;
use niwoe_scene::kit::Rect;
use niwoe_scene::menu::{item, Item};
use niwoe_ui::effect::Symbol;

use super::app::{Action, App, M};
use super::mails::{Mails, Open, Want};
use super::page::{Look, Page, Piece};
use super::tools::Do;

impl Page {
    /// The lines of the mail's own text.
    fn written(&self) -> impl DoubleEndedIterator<Item = &Piece> {
        let own = |p: &&Piece| matches!(p.look, Look::Text | Look::Quoted);
        self.pieces.iter().filter(own)
    }

    /// The place in the text nearest to a point of the page.
    fn nearest(&self, text: &str, x: f32, y: f32) -> Option<usize> {
        let above = self.written().rfind(|p| p.at.y <= y);
        let Some(line) = above else {
            return self.written().next().map(|p| p.range.start);
        };
        // Between two paragraphs the first one is over.
        if y > line.at.bottom() + M.line_gap as f32 {
            return Some(line.range.end);
        }
        let lines = std::slice::from_ref(&line.range);
        Some(area::nearest(text, lines, x - line.at.x, 0.0))
    }
}

impl Mails {
    /// The open mail, when it shows as text.
    fn written(&self) -> Option<(&Reading, &Page)> {
        match &self.open {
            Some(Open::Here(mail, page)) if mail.web.is_none() => Some((mail, page)),
            _ => None,
        }
    }

    /// Whether a point of the window is on the text.
    pub fn text_at(&self, x: f64, y: f64, pane: Rect) -> bool {
        let Some((_, page)) = self.written().filter(|_| pane.contains(x, y)) else {
            return false;
        };
        let (Some(first), Some(last)) = (page.written().next(), page.written().next_back()) else {
            return false;
        };
        let (x, y) = (x as f32 - pane.x, y as f32 - pane.y + self.read.0);
        // A little beside it still means it.
        let around = M.gap_small as f32;
        let (left, right) = (first.at.x - around, first.at.right() + around);
        (left..right).contains(&x) && (page.edge..last.at.bottom() + around).contains(&y)
    }

    /// The number of the link in the text under a point of the window.
    pub fn text_link_at(&self, x: f64, y: f64, pane: Rect) -> Option<usize> {
        let (mail, page) = self.written().filter(|_| pane.contains(x, y))?;
        let (x, y) = (x as f32 - pane.x, y as f32 - pane.y + self.read.0);
        let on = |p: &&Piece| (p.at.y..p.at.bottom()).contains(&y);
        let line = page.written().find(on)?;
        mail.links.iter().position(|(range, _)| {
            let part = area::part(&mail.text, &line.range, range);
            part.is_some_and(|(from, w)| (from..from + w).contains(&(x - line.at.x)))
        })
    }

    /// Begin to mark at a point of the window, or mark up to it.
    pub fn mark(&mut self, x: f64, y: f64, pane: Rect, extend: bool) {
        if extend {
            // Beyond the edge the text comes along.
            let step = M.row as f32;
            let by = match y as f32 {
                y if y < pane.y => -step,
                y if y > pane.bottom() => step,
                _ => 0.0,
            };
            let height = self.page_height();
            self.read.by(by, pane.h, height);
        }
        let (x, y) = (x as f32 - pane.x, y as f32 - pane.y + self.read.0);
        let at = self.written();
        let at = at.and_then(|(mail, page)| page.nearest(&mail.text, x, y));
        self.marked = at.map(|at| match self.marked {
            Some((from, _)) if extend => (from, at),
            _ => (at, at),
        });
    }

    /// What is marked, in order.
    pub fn marked(&self) -> (usize, usize) {
        let (a, b) = self.marked.unwrap_or_default();
        (a.min(b), a.max(b))
    }

    fn copy(&mut self, text: String) {
        if !text.is_empty() {
            self.wants.push(Want::Copy(text));
        }
    }

    fn marked_text(&self) -> String {
        let (from, to) = self.marked();
        let text = self.written().and_then(|(m, _)| m.text.get(from..to));
        text.unwrap_or_default().to_owned()
    }

    /// Copy what is marked, or all marks everything.
    pub fn text_key(&mut self, key: Key) -> Action {
        match key {
            Key::Char('c') => self.copy(self.marked_text()),
            Key::Char('a') => {
                let end = self.written().map(|(mail, _)| mail.text.len());
                self.marked = end.map(|end| (0, end));
            }
            _ => return Action::None,
        }
        Action::Redraw
    }

    pub fn copy_marked(&mut self) {
        self.copy(self.marked_text());
    }

    /// The whole text; a mail with a design has one, too.
    pub fn copy_all(&mut self) {
        if let Some(Open::Here(mail, _)) = &self.open {
            self.copy(mail.text.clone());
        }
    }

    pub fn copy_link(&mut self, link: usize) {
        let Some(link) = self.link(link) else { return };
        // Of an address to write to only the address is wanted.
        let address = link.href.strip_prefix("mailto:");
        let address = address.map(|a| a.split('?').next().unwrap_or_default());
        self.copy(address.unwrap_or(&link.href).to_owned());
    }
}

impl App {
    pub fn mark(&mut self, x: f64, y: f64, extend: bool) {
        if let Some(pane) = self.mails.panes(self.width, self.height).read {
            self.mails.mark(x, y, pane, extend);
        }
    }

    /// The menu over the open mail.
    pub fn text_menu(&self, x: f64, y: f64, link: Option<usize>) -> Option<Vec<Item<Do>>> {
        let pane = self.mails.panes(self.width, self.height).read?;
        let Some(Open::Here(mail, _)) = &self.mails.open else {
            return None;
        };
        if !pane.contains(x, y) || self.desk.writing.is_some() {
            return None;
        }
        let copy = |what, word| item(what, Symbol::Copy, word);
        let mut items = Vec::new();
        items.extend(link.map(|n| copy(Do::CopyLink(n), t!("Copy the link"))));
        let (from, to) = self.mails.marked();
        items.extend((from < to).then(|| copy(Do::Copy, t!("Copy"))));
        items.extend((!mail.text.is_empty()).then(|| copy(Do::CopyAll, t!("Copy the whole text"))));
        (!items.is_empty()).then_some(items)
    }
}

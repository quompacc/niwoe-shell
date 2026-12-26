//! Searching: the field in the bar, the places found, going from one to
//! the next.

use niwoe_scene::field::Field;

use crate::app::{Action, App, M};
use crate::book::Book;
use crate::edit::Pos;
use crate::find;

#[derive(Default)]
pub struct Search {
    pub field: Field,
    /// It has the keyboard.
    pub on: bool,
    pub at: usize,
    pub found: Vec<(Pos, Pos)>,
    /// On a page: bytes of its text.
    pub shown: Vec<(usize, usize)>,
}

impl Search {
    /// `page`: of a page of Markdown.
    pub fn count(&self, page: bool) -> usize {
        if page {
            self.shown.len()
        } else {
            self.found.len()
        }
    }
}

impl App {
    /// Markdown is shown as a page: places are bytes of its text.
    pub fn on_page(&self) -> bool {
        self.shown && self.sheets.is_none()
    }

    pub fn find(&mut self) -> Action {
        if self.model.is_some() {
            return Action::None;
        }
        if !self.ready() {
            return Action::None;
        }
        let picked = match &mut self.sheets {
            // Cells side by side are no word to look for.
            None if self.book.is_some() => String::new(),
            Some(sheets) => {
                sheets.offered = false;
                self.picked_text().replace('\n', " ")
            }
            None => self.picked_text(),
        };
        let search = self.search.get_or_insert_with(Search::default);
        search.on = true;
        if !picked.is_empty() && !picked.contains('\n') && picked.len() < 200 {
            search.field.set(&picked);
        }
        search.field.select_all();
        self.look_up();
        self.nearest();
        Action::Redraw
    }

    /// Collect the places again.
    pub fn look_up(&mut self) {
        let page = self.on_page();
        let Some(search) = &self.search else {
            return;
        };
        let cells = match self.book.is_some() {
            true => self.book_places(&search.field.text),
            false => Vec::new(),
        };
        let Some(search) = &mut self.search else {
            return;
        };
        let needle = &search.field.text;
        search.shown = match &self.page {
            Some(page) if self.shown => {
                find::places(&page.plain, needle).take(find::MOST).collect()
            }
            _ => Vec::new(),
        };
        search.found = match &self.sheets {
            Some(sheets) => find::all(&sheets.plain, needle),
            None if self.book.is_some() => cells,
            None if page => Vec::new(),
            None => find::all(&self.editor.lines, needle),
        };
        let last = search.count(page).saturating_sub(1);
        search.at = search.at.min(last);
    }

    /// Go to the first place from the selection on.
    pub fn nearest(&mut self) {
        let from = match &self.sheets {
            Some(s) if s.picked.0 != s.picked.1 => s.selection().0,
            Some(s) => Pos {
                line: s.page_at(M.top as f32),
                at: 0,
            },
            None => match self.book.as_ref().and_then(Book::sheet) {
                Some(sheet) => Pos {
                    line: sheet.first_row(),
                    at: 0,
                },
                None => self.editor.selection().0,
            },
        };
        let Some(search) = &mut self.search else {
            return;
        };
        let at = match (&self.page, self.shown) {
            (Some(page), true) => {
                let top = self.page_scroll;
                let seen = |p: &(usize, usize)| page.top_of(p.0).is_some_and(|y| y >= top);
                search.shown.iter().position(seen)
            }
            _ => search.found.iter().position(|p| p.0 >= from),
        };
        search.at = at.unwrap_or(0);
        self.go_to_found();
    }

    pub fn step(&mut self, on: bool) -> Action {
        let page = self.on_page();
        let count = self.search.as_ref().map_or(0, |s| s.count(page));
        if let Some(search) = self.search.as_mut().filter(|_| count > 0) {
            let by = if on { 1 } else { count - 1 };
            search.at = (search.at + by) % count;
            self.go_to_found();
        }
        Action::Redraw
    }

    fn go_to_found(&mut self) {
        let Some(search) = &self.search else {
            return;
        };
        if self.book.is_some() {
            if let Some((a, _)) = search.found.get(search.at).copied() {
                self.show_found_cell(a);
            }
        } else if self.sheets.is_some() {
            if let Some((a, b)) = search.found.get(search.at).copied() {
                self.show_place(a, b);
            }
        } else if self.shown {
            let place = search.shown.get(search.at).copied();
            let top = place.and_then(|p| self.page.as_ref()?.top_of(p.0));
            if let Some(top) = top {
                let seen = top - self.page_scroll;
                if seen < 0.0 || seen > self.height - (M.top + M.bottom) as f32 {
                    self.scroll_to(top - self.height / 3.0);
                }
            }
        } else if let Some((a, b)) = search.found.get(search.at).copied() {
            self.editor.select(a, b);
            self.reveal();
        }
    }

    /// What is selected, on the page or in the text.
    pub fn picked_text(&self) -> String {
        if let Some(sheets) = &self.sheets {
            return sheets.copied();
        }
        if self.book.is_some() {
            return self.copied_cells();
        }
        match &self.page {
            Some(page) if self.shown => {
                let (a, b) = self.picked;
                page.plain[a.min(b)..a.max(b)].to_owned()
            }
            _ => self.editor.selected_text(),
        }
    }
}

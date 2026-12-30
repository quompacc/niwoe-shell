//! Looking for mails: the field over the list, and what it finds instead of
//! the folder that was open.

use niwoe_i18n::t;
use niwoe_mail::desk::Lines;
use niwoe_mail::post::Query;
use niwoe_scene::field::{Edit, Field};
use niwoe_scene::input::search_text;
use niwoe_scene::keys::{Key, Mods};
use niwoe_scene::kit::Rect;
use niwoe_scene::scroll::Scroll;
use niwoe_tokens::Input;

use super::app::{Action, App, M};
use super::mails::{Mails, Want, PAGE};

const I: Input = Input::DEFAULT;

/// Whether the providers were asked, too.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Further {
    #[default]
    No,
    Waits,
    /// `false`: not everywhere.
    Done(bool),
}

#[derive(Default)]
pub struct Search {
    pub field: Field,
    /// It has the keyboard.
    pub on: bool,
    pub further: Further,
    /// What the providers found.
    ids: Vec<i64>,
}

impl Search {
    /// The room the field takes over the list.
    pub const HEIGHT: i32 = I.small_field + M.gap_small;

    /// The list shows what was found, not a folder.
    pub fn finds(&self) -> bool {
        !self.field.text.trim().is_empty()
    }
}

impl Mails {
    fn query(&self) -> Option<Query> {
        let text = self.search.field.text.trim();
        let scope = self.scope.filter(|_| !text.is_empty())?;
        Some(Query {
            text: text.into(),
            scope,
        })
    }

    /// Have the list come, as far as it is needed.
    pub fn ask_list(&mut self) {
        let want = match (self.query(), self.scope) {
            (Some(query), _) => Want::Find(query, self.search.ids.clone(), self.count),
            (None, Some(scope)) => Want::List(scope, self.count),
            (None, None) => return,
        };
        if !self.wants.contains(&want) {
            self.wants.push(want);
        }
    }

    /// Something else is looked for.
    pub fn typed(&mut self) {
        self.search.further = Further::No;
        self.search.ids.clear();
        self.stop_older();
        self.count = PAGE;
        self.list = Scroll::default();
        self.listed = false;
        self.ask_list();
    }

    pub fn found(&mut self, query: &Query, got: Lines) {
        if self.query().as_ref() == Some(query) {
            self.take_lines(got);
        }
    }

    pub fn look_further(&mut self) {
        let Some(query) = self.query() else { return };
        if matches!(self.search.further, Further::No | Further::Done(false)) {
            self.search.further = Further::Waits;
            self.wants.push(Want::Further(query));
        }
    }

    pub fn found_further(&mut self, query: &Query, ids: Vec<i64>, whole: bool) {
        if self.query().as_ref() == Some(query) {
            self.search.further = Further::Done(whole);
            self.search.ids = ids;
            self.ask_list();
        }
    }

    // ---- where things are ----

    pub fn search_place(&self, width: i32, height: i32) -> Option<Rect> {
        let list = self.panes(width, height).list?;
        let pad = M.side_pad as f32;
        let y = list.y - Search::HEIGHT as f32;
        let w = list.w - 2.0 * pad;
        Some(Rect::new(list.x + pad, y, w, I.small_field as f32))
    }

    /// Under what was found: at the providers there may be more.
    pub fn further_place(&self, pane: Rect) -> Option<Rect> {
        if !self.search.finds() || !self.listed || self.more() {
            return None;
        }
        let last = self.line(self.lines.len(), pane);
        // An empty list says so in a line of its own.
        let said = if self.lines.is_empty() { M.row } else { 0 };
        Some(Rect::new(
            last.x,
            last.y + said as f32,
            last.w,
            M.row as f32,
        ))
    }

    pub fn further_word(&self) -> &'static str {
        match self.search.further {
            Further::No => t!("Search at the provider, too"),
            Further::Waits => t!("Searching at the provider …"),
            Further::Done(true) => t!("That is all, at the provider, too."),
            Further::Done(false) => t!("Not everything could be searched. Try again"),
        }
    }

    /// It is a button, not only a word.
    pub fn goes_further(&self) -> bool {
        matches!(self.search.further, Further::No | Further::Done(false))
    }
}

impl App {
    pub fn press_search(&mut self, x: f64, extend: bool) {
        let Some(place) = self.mails.search_place(self.width, self.height) else {
            return;
        };
        self.leave_letter();
        let search = &mut self.mails.search;
        search.on = true;
        let from = search_text(place).x;
        search.field.click(x as f32 - from, I.text, extend);
    }

    /// Ctrl+F: into the field, with what stands there ready to go.
    pub fn go_search(&mut self) {
        self.leave_letter();
        if self.mails.panes(self.width, self.height).list.is_none() {
            self.mails.close();
        }
        self.mails.search.on = true;
        self.mails.search.field.select_all();
        self.arrange();
    }

    pub fn search_key(&mut self, key: Key, mods: Mods, text: &str) -> Action {
        if mods.ctrl && key == Key::Char('v') {
            return Action::Paste;
        }
        let search = &mut self.mails.search;
        match key {
            Key::Escape if search.field.text.is_empty() => search.on = false,
            Key::Escape => {
                search.field = Field::default();
                self.mails.typed();
            }
            Key::Tab => search.on = false,
            Key::Enter => self.mails.look_further(),
            Key::Down | Key::Up => {
                search.on = false;
                self.mails.key(key, self.width, self.height);
            }
            _ => match search.field.key(key, mods, text) {
                Edit::Changed => self.mails.typed(),
                Edit::Moved => {}
                _ => return Action::None,
            },
        }
        self.arrange();
        Action::Redraw
    }

    pub fn search_pasted(&mut self, line: &str) {
        self.mails.search.field.insert(line);
        self.mails.typed();
        self.arrange();
    }
}

//! The folders, the list of mails and the open one: what shows, where it
//! is, and what has to be asked for.

use std::collections::HashMap;
use std::path::PathBuf;

use chrono::NaiveDate;
use niwoe_i18n::t;
use niwoe_mail::cal::change::Job;
use niwoe_mail::cal::Kind;
use niwoe_mail::desk::{Line, Lines, Reading, Shelf};
use niwoe_mail::letter::{Answer, Letter, Person};
use niwoe_mail::net::Role;
use niwoe_mail::post::Query;
use niwoe_mail::store::{Change, ListScope};
use niwoe_mail::sync::{Changes, FetchError};
use niwoe_scene::keys::Key;
use niwoe_scene::kit::Rect;
use niwoe_scene::scroll::Scroll;
use niwoe_ui::effect::Symbol;

use super::app::M;
use super::art::Art;
use super::page::Page;
use super::search::Search;

/// So many lines are asked for at once.
pub const PAGE: u32 = 100;

/// What the mail service is asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Want {
    List(ListScope, u32),
    Older(ListScope),
    /// Look for this, with what the providers found; then at them, too.
    Find(Query, Vec<i64>, u32),
    Further(Query),
    Read(i64),
    /// Once more, with the pictures from the network.
    Pictures(i64),
    Change(i64, Change),
    /// Keep, go on with, throw away a letter.
    Save(Letter),
    OpenLetter(i64),
    DropLetter(i64),
    /// Begin an answer to a mail, as the letter with this number.
    Answer(i64, Answer, i64, Vec<String>),
    Send(Letter, Person),
    /// The user chooses a file to go along with this letter.
    Attach(i64),
    Detach(i64, i64),
    /// A file of a mail is to be opened.
    Show(i64, u32),
    /// It lies here now, for its program.
    Start(PathBuf),
    /// The user chooses where it is kept; its name to begin with.
    Keep(i64, u32, String),
    /// The accounts are to be written down.
    Accounts,
    /// The calendars: where an account has them, what is on these days, which
    /// show, and ask the providers now.
    FindPlace(u32, Kind),
    /// Everybody in the address books.
    People,
    Days(NaiveDate, NaiveDate),
    ShowCalendar(i64, bool),
    DatesAgain,
    /// Make, change or take away an appointment, under this number.
    Write(u64, Job),
    /// The accounts are others now.
    Staff,
    /// Into the clipboard.
    Copy(String),
    /// A page or an address, with the program for it.
    Open(String),
}

/// The mail that is open.
pub enum Open {
    Waits,
    Failed(FetchError),
    Here(Box<Reading>, Page),
}

#[derive(Default)]
pub struct Mails {
    /// The folders of the accounts, by their number.
    pub shelves: HashMap<u32, Vec<Shelf>>,
    pub scope: Option<ListScope>,
    pub lines: Vec<Line>,
    /// The first answer for this list is there.
    pub listed: bool,
    more: bool,
    older: bool,
    pub count: u32,
    waits_older: bool,
    pub list: Scroll,
    pub search: Search,
    pub chosen: Option<i64>,
    pub open: Option<Open>,
    pub read: Scroll,
    /// What is marked of its text: from where the pointer went down.
    pub marked: Option<(usize, usize)>,
    /// The pictures of the open mail are on their way.
    pub loading: bool,
    pub art: Art,
    pub wants: Vec<Want>,
    /// The place in the list where one just went.
    pub gone: Option<usize>,
}

/// Where the list and the open mail are. A narrow window has one of them.
pub struct Panes {
    pub list: Option<Rect>,
    pub read: Option<Rect>,
}

/// What a folder is called and its sign.
pub fn shelf_word(shelf: &Shelf) -> (&str, Symbol) {
    match shelf.role {
        Some(Role::Inbox) => (t!("Inbox"), Symbol::Mail),
        Some(Role::Drafts) => (t!("Drafts"), Symbol::Pencil),
        Some(Role::Sent) => (t!("Sent"), Symbol::ArrowRight),
        Some(Role::Archive) => (t!("Archives"), Symbol::Archive),
        Some(Role::Spam) => (t!("Spam"), Symbol::Shield),
        Some(Role::Trash) => (t!("Trash"), Symbol::Trash),
        _ => (&shelf.name, Symbol::Folder),
    }
}

/// A list and what is open of it; where only one of them has room, `open`
/// says which.
pub fn panes(open: bool, width: i32, height: i32) -> Panes {
    let (side, top) = (M.side as f32, M.head as f32);
    let (w, h) = (width as f32 - side, height as f32 - top);
    let whole = Rect::new(side, top, w, h);
    // Over the list is the field to search with.
    let under = |r: Rect| {
        let field = Search::HEIGHT as f32;
        Rect::new(r.x, r.y + field, r.w, r.h - field)
    };
    if width >= M.side + M.list + M.read_min {
        let list = under(Rect::new(side, top, M.list as f32, h));
        let read = Rect::new(list.right(), top, w - list.w, h);
        return Panes {
            list: Some(list),
            read: Some(read),
        };
    }
    match open {
        true => Panes {
            list: None,
            read: Some(whole),
        },
        false => Panes {
            list: Some(under(whole)),
            read: None,
        },
    }
}

impl Mails {
    pub fn shelf(&self, id: i64) -> Option<&Shelf> {
        self.shelves.values().flatten().find(|s| s.id == id)
    }

    pub fn inbox(&self, account: u32) -> Option<i64> {
        let shelves = self.shelves.get(&account)?;
        let inbox = shelves.iter().find(|s| s.role == Some(Role::Inbox))?;
        Some(inbox.id)
    }

    /// How many are unread in all inboxes.
    pub fn unread(&self) -> u32 {
        let all = self.shelves.values().flatten();
        let inboxes = all.filter(|s| s.role == Some(Role::Inbox));
        inboxes.map(|s| s.unread).sum()
    }

    /// The name of the list that shows.
    pub fn title(&self) -> &str {
        match self.scope {
            _ if self.search.finds() => t!("Search results"),
            Some(ListScope::Folder(id)) => self.shelf(id).map_or("", |s| shelf_word(s).0),
            Some(ListScope::Unified) => t!("All inboxes"),
            None => "",
        }
    }

    // ---- where things are ----

    pub fn panes(&self, width: i32, height: i32) -> Panes {
        panes(self.chosen.is_some(), width, height)
    }

    pub fn line(&self, i: usize, pane: Rect) -> Rect {
        let pad = M.side_pad as f32;
        let y = pane.y + i as f32 * M.mail as f32 - self.list.0;
        Rect::new(pane.x + pad, y, pane.w - 2.0 * pad, M.mail as f32)
    }

    pub fn line_at(&self, x: f64, y: f64, pane: Rect) -> Option<i64> {
        let i = ((y as f32 - pane.y + self.list.0) / M.mail as f32) as usize;
        let hit = pane.contains(x, y) && self.line(i, pane).contains(x, y);
        self.lines.get(i).filter(|_| hit).map(|l| l.id)
    }

    pub fn list_height(&self) -> f32 {
        let end = match (self.waits_older, self.search.finds()) {
            (true, _) => M.row,
            (_, true) => 2 * M.row,
            _ => 0,
        };
        (self.lines.len() as i32 * M.mail + M.side_pad + end) as f32
    }

    pub fn page_height(&self) -> f32 {
        match &self.open {
            Some(Open::Here(_, page)) => page.height,
            _ => 0.0,
        }
    }

    /// The window has another size: lines break elsewhere.
    pub fn arrange(&mut self, width: i32, height: i32) {
        let panes = self.panes(width, height);
        if let (Some(Open::Here(reading, page)), Some(pane)) = (&mut self.open, panes.read) {
            if page.width != pane.w || page.scale != niwoe_ui::scale::current() {
                *page = Page::new(reading, pane.w, self.art.drawn.as_ref());
            }
        }
        if let Some(pane) = panes.list {
            let height = self.list_height();
            self.list.by(0.0, pane.h, height);
        }
        if let Some(pane) = panes.read {
            let height = self.page_height();
            self.read.by(0.0, pane.h, height);
        }
    }

    // ---- what comes ----

    pub fn show(&mut self, scope: ListScope) {
        if self.scope == Some(scope) && !self.search.finds() {
            // Once more on the folder: up to the newest.
            self.list = Scroll::default();
            return;
        }
        *self = Mails {
            shelves: std::mem::take(&mut self.shelves),
            wants: std::mem::take(&mut self.wants),
            scope: Some(scope),
            count: PAGE,
            ..Mails::default()
        };
        self.ask_list();
    }

    /// Back to no list at all.
    pub fn leave(&mut self) {
        *self = Mails {
            shelves: std::mem::take(&mut self.shelves),
            wants: std::mem::take(&mut self.wants),
            ..Mails::default()
        };
    }

    pub fn changed(&mut self, changes: &Changes) {
        let touched = match self.scope {
            // They can come from everywhere.
            _ if self.search.finds() => !changes.folders.is_empty(),
            Some(ListScope::Folder(id)) => changes.folders.contains(&id),
            Some(ListScope::Unified) => changes.inbox,
            None => false,
        };
        if touched {
            self.ask_list();
        }
    }

    pub fn listed(&mut self, got: Lines) {
        if self.scope == Some(got.scope) && !self.search.finds() {
            self.take_lines(got);
        }
    }

    /// There are more of them on this computer.
    pub fn more(&self) -> bool {
        self.more
    }

    /// Nothing more is to come at the end of the list.
    pub fn stop_older(&mut self) {
        (self.more, self.older, self.waits_older) = (false, false, false);
    }

    pub fn take_lines(&mut self, got: Lines) {
        // What was at the top stays there when mail comes in above it.
        let top = (self.list.0 / M.mail as f32) as usize;
        let anchor = self
            .lines
            .get(top)
            .map(|l| l.id)
            .filter(|_| self.list.0 > 0.0);
        let now = anchor.and_then(|id| got.lines.iter().position(|l| l.id == id));
        if let Some(now) = now {
            self.list.0 += (now as i32 - top as i32) as f32 * M.mail as f32;
        }
        (self.lines, self.more, self.older) = (got.lines, got.more, got.older);
        self.listed = true;
    }

    /// Asked for older mail, and that is the answer.
    pub fn older(&mut self, scope: ListScope, came: bool) {
        if self.scope == Some(scope) {
            // Without a connection it is asked for at the next turn of the
            // wheel, not at once again.
            self.waits_older = false;
            self.older &= came;
        }
    }

    /// Older ones are on the way; the list ends with a word about it.
    pub fn waits_older(&self) -> bool {
        self.waits_older
    }

    /// Near the end of the list the next part is asked for.
    pub fn go_on(&mut self, view: f32) {
        let left = self.list_height() - view - self.list.0;
        let Some(scope) = self.scope.filter(|_| self.listed && left < 2.0 * view) else {
            return;
        };
        if self.more {
            self.more = false;
            self.count += PAGE;
            self.ask_list();
        } else if self.older && !self.waits_older {
            self.waits_older = true;
            self.count += PAGE;
            self.wants.push(Want::Older(scope));
        }
    }

    pub fn choose(&mut self, id: i64) {
        if self.chosen == Some(id) && !matches!(self.open, Some(Open::Failed(_))) {
            return;
        }
        self.chosen = Some(id);
        self.open = Some(Open::Waits);
        self.art = Art::default();
        self.loading = false;
        self.marked = None;
        self.read = Scroll::default();
        self.wants.push(Want::Read(id));
    }

    pub fn close(&mut self) {
        self.chosen = None;
        self.open = None;
        self.marked = None;
        self.art = Art::default();
    }

    /// The user wants the pictures from the network.
    pub fn load_pictures(&mut self) {
        if let (Some(id), false) = (self.chosen, self.loading) {
            self.loading = true;
            self.wants.push(Want::Pictures(id));
        }
    }

    /// The text instead of the design, or the other way round.
    pub fn turn_design(&mut self) {
        let Some(Open::Here(mail, page)) = &mut self.open else {
            return;
        };
        let mail = &mut **mail;
        std::mem::swap(&mut mail.web, &mut mail.design);
        self.marked = None;
        self.read = Default::default();
        self.art = Art::default();
        *page = Page::new(mail, page.width, None);
    }

    pub fn came(&mut self, id: i64, got: Result<Box<Reading>, FetchError>, width: f32) {
        if self.chosen != Some(id) {
            return;
        }
        self.open = Some(match got {
            Ok(mut reading) => {
                // Its text first, if it has one: the design is a click away.
                // Who asked for its pictures has made that click.
                if !reading.loaded && !reading.text.trim().is_empty() {
                    reading.design = reading.web.take();
                }
                if self.known(id).is_some_and(|l| l.unread) {
                    self.change(id, Change::Seen(true));
                }
                // It may be the same one, with its pictures.
                (self.art, self.loading) = (Art::default(), false);
                let page = Page::new(&reading, width, None);
                Open::Here(reading, page)
            }
            Err(why) => Open::Failed(why),
        });
    }

    // ---- keys ----

    /// Whether the key meant something here.
    pub fn key(&mut self, key: Key, width: i32, height: i32) -> bool {
        let panes = self.panes(width, height);
        let at = self.lines.iter().position(|l| Some(l.id) == self.chosen);
        let last = self.lines.len().saturating_sub(1);
        let to = match (key, at) {
            (Key::Escape, Some(_)) => {
                self.close();
                return true;
            }
            (Key::Down, None) | (Key::Home, _) => 0,
            (Key::Down, Some(i)) => (i + 1).min(last),
            (Key::Up, i) => i.unwrap_or(0).saturating_sub(1),
            (Key::End, _) => last,
            (Key::Space | Key::PageDown | Key::PageUp, _) => {
                let Some(pane) = panes.read else { return false };
                let way = pane.h - 2.0 * M.mail as f32;
                let way = if key == Key::PageUp { -way } else { way };
                let height = self.page_height();
                return self.read.by(way, pane.h, height);
            }
            _ => return false,
        };
        let Some(id) = self.lines.get(to).map(|l| l.id) else {
            return false;
        };
        self.choose(id);
        if let Some(pane) = panes.list {
            let top = (to as i32 * M.mail) as f32;
            self.list.show(top, top + M.mail as f32, pane.h);
            self.go_on(pane.h);
        }
        true
    }
}

//! What the window shows and what a press does, without Wayland.

use std::collections::HashMap;

use niwoe_i18n::t;
use niwoe_mail::accounts::{Account, Accounts};
use niwoe_mail::address::Address;
use niwoe_mail::post::{News, Shut, State};
use niwoe_mail::server::Setup;
use niwoe_mail::store::ListScope;
use niwoe_mail::sync::Connection;
use niwoe_scene::field::Field;
use niwoe_scene::input::button_width;
use niwoe_scene::kit::Rect;
use niwoe_scene::scroll::Scroll;
use niwoe_scene::touch::Touch;
use niwoe_scene::window::{self, Button, Buttons};
use niwoe_tokens::{Input, Mail};

use super::area::Area;
use super::dates::{self, Dates, When};
use super::desk::Desk;
use super::links::{Join, Links};
use super::mails::{Mails, Want};
use super::page::Look;
use super::people::{People, Who};
use super::place::{places, Places};
use super::setup::{Draft, Part};
use super::tools::{Do, Doing, Tool};
use super::writing::Spot;

pub const M: Mail = Mail::DEFAULT;

/// A part of the window the pointer can be on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Target {
    #[default]
    None,
    /// Free ground: moves the window.
    Ground,
    Frame(Button),
    /// The inboxes of all accounts.
    All,
    Account(usize),
    Shelf(i64),
    /// Write a new mail.
    New,
    /// One that is written or did not go out.
    Letter(i64),
    /// A part of the page to write on.
    Write(Spot),
    /// The name others see.
    Name,
    /// A mail in the list.
    Mail(i64),
    /// The field over the list, and the way to the providers under it.
    Search,
    Further,
    /// The text of the open mail.
    Text,
    /// A link in the open mail.
    Link(usize),
    /// A file of the open mail: opens it, or keeps it.
    File(usize),
    KeepFile(usize),
    /// Loads the pictures from the network.
    Pictures,
    /// Changes between the text and the design of the mail.
    Design,
    /// A button over the open mail.
    Tool(Tool),
    /// An entry of the open menu.
    Do(Do),
    /// Back to the list, where only one of them has room.
    Back,
    Add,
    /// Take the account away; asked once more, then done.
    Remove,
    Keep,
    /// Try once more what does not work.
    Again,
    /// Fetch all mail anew: what is here cannot be opened.
    Anew,
    Setup(Part),
    /// A part of the calendar.
    Date(When),
    /// A part of the contacts, and of the page that connects.
    Who(Who),
    Join(Join),
    /// Mail, calendar or contacts, in the strip at the edge.
    Area(Area),
}

#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    None,
    Redraw,
    Close,
    Move,
    Frame(Button),
    Paste,
    Copy(String),
    Find(Address),
    Try(Box<Setup>, Address),
    Again,
    Anew,
    /// Its password is to be forgotten.
    Removed(u32),
}

pub struct App {
    pub width: i32,
    pub height: i32,
    pub frame: Buttons,
    pub accounts: Accounts,
    /// Why the file of the accounts cannot be read: then nothing is
    /// written over it.
    pub broken: Option<String>,
    /// How the accounts are doing, by their number.
    pub states: HashMap<u32, State>,
    /// Why no mail is fetched at all.
    pub shut: Option<Shut>,
    /// The account whose page shows, when no list does.
    pub chosen: usize,
    pub mails: Mails,
    pub desk: Desk,
    pub area: Area,
    pub dates: Dates,
    pub people: People,
    pub links: Links,
    /// The field for the name of an account, while it is written in.
    pub naming: Option<(u32, Field)>,
    /// The part the pointer selects text in.
    pub draws: Option<Target>,
    /// The menu of a mail.
    pub doing: Option<Doing>,
    /// What the provider refused, until the next click.
    pub note: Option<&'static str>,
    pub side_scroll: Scroll,
    /// Nobody chose what shows: the inbox comes by itself.
    pub by_itself: bool,
    pub removing: bool,
    pub setup: Option<Draft>,
    pub touch: Touch<Target>,
}

impl App {
    pub fn new(accounts: Result<Accounts, String>) -> App {
        let (accounts, broken) = match accounts {
            Ok(accounts) => (accounts, None),
            Err(e) => (Accounts::default(), Some(e)),
        };
        let view = accounts.view;
        let first = accounts.all.is_empty() && broken.is_none();
        App {
            width: M.width,
            height: M.height,
            frame: Buttons::default(),
            accounts,
            broken,
            states: HashMap::new(),
            shut: None,
            chosen: 0,
            mails: Mails::default(),
            desk: Desk::default(),
            area: Area::default(),
            dates: Dates::new(dates::now(), view),
            people: People::default(),
            links: Links::default(),
            naming: None,
            draws: None,
            doing: None,
            note: None,
            side_scroll: Scroll::default(),
            by_itself: true,
            removing: false,
            setup: first.then(Draft::new),
            touch: Touch::default(),
        }
    }

    pub fn resize(&mut self, width: i32, height: i32) {
        if (width, height) != (self.width, self.height) {
            self.doing = None;
        }
        (self.width, self.height) = (width, height);
        self.arrange();
    }

    pub fn account(&self) -> Option<&Account> {
        self.accounts.all.get(self.chosen)
    }

    /// The account that was set up.
    pub fn added(&mut self, account: Account) {
        self.accounts.add(account);
        self.chosen = self.accounts.all.len() - 1;
        self.mails.leave();
        self.by_itself = true;
        self.setup = None;
        self.removing = false;
    }

    /// The file could not be written: the card is there again and says so.
    pub fn unsaved(&mut self) {
        self.chosen = 0;
        let mut draft = Draft::new();
        draft.error = Some(t!("The account could not be saved").into());
        self.setup = Some(draft);
    }

    pub fn heard(&mut self, news: News) {
        match news {
            News::Open => (self.shut, self.desk.ready) = (None, true),
            News::Shut(why) => self.shut = Some(why),
            News::Account(id, state) => {
                self.states.insert(id, state);
            }
            News::Shelves(id, shelves) => {
                self.mails.shelves.insert(id, shelves);
                self.settle();
            }
            News::Undone(change) => self.undone(change),
            News::Letters(letters) => self.letters_are(letters),
            News::Letter(letter) => self.letter_came(*letter),
            News::NoAnswer => self.no_answer(),
            News::Files(id, files, why) => self.files_are(id, files, why),
            News::NotSent(letter, flaw) => self.not_sent(*letter, &flaw),
            News::NotKept(id) => self.not_kept(id),
            News::Changed(changes) => self.mails.changed(&changes),
            // The sign in the bar tells.
            News::Arrived(_) => return,
            News::Lines(lines) => self.mails.listed(lines),
            News::Found(query, lines) => self.mails.found(&query, lines),
            News::Further(query, ids, whole) => self.mails.found_further(&query, ids, whole),
            News::Older(scope, came) => {
                self.mails.older(scope, came);
                if came {
                    let changes = niwoe_mail::sync::Changes {
                        folders: match scope {
                            ListScope::Folder(id) => vec![id],
                            ListScope::Unified => Vec::new(),
                        },
                        inbox: true,
                        bodies: Vec::new(),
                    };
                    self.mails.changed(&changes);
                }
            }
            News::Taken(taken) => self.taken(taken),
            News::Calendars(all) => self.calendars_are(all),
            News::Dates(id, kind, state) => drop(self.links.states.insert((id, kind), state)),
            News::Days(days, all) if days == self.dates.span() => self.dates.all = all,
            News::Days(..) => return,
            News::Written(job, done) => self.written(job, done),
            News::People(all) => self.people_are(all),
            News::Read(id, got) => {
                let pane = self.mails.panes(self.width, self.height).read;
                self.mails.came(id, got, pane.map_or(0.0, |r| r.w));
            }
        }
        self.arrange();
    }

    /// The folders are others now: the inbox shows when nobody chose
    /// anything, or when what was chosen is gone.
    fn settle(&mut self) {
        if let Some(ListScope::Folder(id)) = self.mails.scope {
            if self.mails.shelf(id).is_none() {
                self.mails.leave();
                self.by_itself = true;
            }
        }
        if !self.by_itself || self.mails.scope.is_some() {
            return;
        }
        let scope = match self.accounts.all.len() {
            0 | 1 => self.account().and_then(|a| self.mails.inbox(a.id)),
            _ => return self.mails.show(ListScope::Unified),
        };
        if let Some(inbox) = scope {
            self.mails.show(ListScope::Folder(inbox));
        }
    }

    /// For the size and the scale the window has now.
    pub fn arrange(&mut self) {
        self.mails.arrange(self.width, self.height);
        self.arrange_letter();
        self.arrange_dates();
        self.arrange_people();
        let area = self.side_rows();
        let height = (self.side().len() as i32 * M.row) as f32;
        self.side_scroll.by(0.0, area.h, height);
    }

    /// A list shows, no page of an account and no card.
    pub fn shows_mails(&self) -> bool {
        let page = self.setup.is_some() || self.broken.is_some();
        !page && self.area == Area::Mail && self.mails.scope.is_some()
    }

    /// What the service is to be asked for.
    pub fn wants(&mut self) -> Vec<Want> {
        std::mem::take(&mut self.mails.wants)
    }

    /// How far the first visit of the accounts is, while it lasts.
    pub fn fetching(&self) -> Option<String> {
        let mut first = self.states.values().filter(|s| s.first).peekable();
        first.peek()?;
        let kept: u32 = first.map(|s| s.kept).sum();
        Some(t!("Fetching, {n} so far …", n = kept))
    }

    pub fn state(&self) -> Option<&State> {
        self.states.get(&self.account()?.id)
    }

    /// Something about the account does not work, and only the user can
    /// change that.
    pub fn needs_help(&self, i: usize) -> bool {
        let state = self
            .accounts
            .all
            .get(i)
            .and_then(|a| self.states.get(&a.id));
        let refused = |s: &State| {
            s.connection == Connection::Rejected || s.why == Some(niwoe_mail::net::Trouble::Unsafe)
        };
        self.shut.is_some() || state.is_some_and(refused)
    }

    // ---- where things are ----

    /// Of the account that is being set up.
    pub fn places(&self) -> Option<Places> {
        let draft = self.setup.as_ref()?;
        let first = self.accounts.all.is_empty();
        Some(places(draft, first, self.width, self.height))
    }

    /// The rows of the left column.
    pub fn side(&self) -> Vec<Target> {
        match self.area {
            Area::Mail => {}
            Area::Dates => return self.dates_rows(),
            Area::People => return self.people_rows(),
        }
        let accounts = &self.accounts.all;
        let mut rows = Vec::new();
        if !accounts.is_empty() && self.desk.ready {
            rows.push(Target::New);
        }
        rows.extend(self.desk.letters.iter().map(|l| Target::Letter(l.id)));
        if accounts.len() > 1 {
            rows.push(Target::All);
        }
        for (i, account) in accounts.iter().enumerate() {
            rows.push(Target::Account(i));
            let shelves = self.mails.shelves.get(&account.id);
            rows.extend(shelves.into_iter().flatten().map(|s| Target::Shelf(s.id)));
        }
        rows
    }

    /// Between the head and "Add account".
    pub fn side_rows(&self) -> Rect {
        let y = match self.area {
            Area::Mail | Area::People => M.head as f32,
            Area::Dates => self.dates_top(),
        };
        let add = self.add_row();
        Rect {
            y,
            h: add.y - M.side_pad as f32 - y,
            ..add
        }
    }

    pub fn row(&self, i: usize) -> Rect {
        let area = self.side_rows();
        let h = M.row as f32;
        let y = area.y + i as f32 * h - self.side_scroll.0;
        Rect { y, h, ..area }
    }

    pub fn back(&self) -> Rect {
        let side = M.row as f32;
        let y = (M.head as f32 - side) / 2.0;
        Rect::new((M.side + M.side_pad) as f32, y, side, side)
    }

    pub fn add_row(&self) -> Rect {
        let (pad, h) = (M.side_pad as f32, M.row as f32);
        let w = (M.side - M.rail) as f32 - 2.0 * pad;
        Rect::new(M.rail as f32 + pad, self.height as f32 - pad - h, w, h)
    }

    /// The row at the foot of the left column.
    pub fn add_target(&self) -> Target {
        match self.area {
            Area::Mail => Target::Add,
            Area::Dates | Area::People => Target::Join(Join::Page),
        }
    }

    /// Beside the accounts, below the window's buttons.
    pub fn body(&self) -> Rect {
        let pad = M.pad as f32;
        let (x, y) = (M.side as f32 + pad, M.head as f32);
        Rect::new(
            x,
            y,
            self.width as f32 - x - pad,
            self.height as f32 - y - pad,
        )
    }

    pub fn servers(&self) -> Rect {
        let body = self.body();
        let y = body.y + self.title_height();
        let w = body.w.min(M.card as f32);
        Rect::new(body.x, y, w, 2.0 * M.server as f32)
    }

    fn title_height(&self) -> f32 {
        let line = niwoe_scene::draw::line_height;
        line(M.title) + line(M.text) + (M.gap + M.gap_small) as f32
    }

    /// Where it says what removing means.
    pub fn removing_note(&self) -> Rect {
        let r = self.name_place();
        let h = niwoe_scene::draw::line_height(M.text);
        Rect::new(r.x, r.bottom() + M.gap as f32, r.w, h)
    }

    /// The buttons under an account.
    pub fn buttons(&self) -> Vec<(Target, &'static str, Rect)> {
        let r = self.removing_note();
        let away = [Connection::Offline, Connection::Rejected];
        let stuck = match self.shut {
            Some(Shut::Key) => Some((Target::Anew, t!("Fetch everything again"))),
            Some(Shut::Newer) => None,
            Some(_) => Some((Target::Again, t!("Try again"))),
            None => (self.state().is_some_and(|s| away.contains(&s.connection)))
                .then(|| (Target::Again, t!("Try again"))),
        };
        let words = match self.removing {
            // Removing keeps its place: the other one goes away by itself,
            // and a second click must not land on what moved up.
            false => std::iter::once((Target::Remove, t!("Remove account")))
                .chain(stuck)
                .collect(),
            true => vec![(Target::Remove, t!("Remove")), (Target::Keep, t!("Cancel"))],
        };
        let mut x = r.x;
        let y = match self.removing {
            true => r.bottom() + M.gap as f32,
            false => r.y,
        };
        let place = |(target, word)| {
            let w = button_width(word);
            let at = Rect::new(x, y, w, Input::DEFAULT.button as f32);
            x += w + M.gap_small as f32;
            (target, word, at)
        };
        words.into_iter().map(place).collect()
    }

    pub fn at(&self, x: f64, y: f64) -> Target {
        if let Some(doing) = &self.doing {
            // Beside it nothing is lit: a click there only closes it.
            let hit = doing.at(x, y).flatten();
            return hit.map_or(Target::None, Target::Do);
        }
        if let Some(button) = window::at(self.frame, self.width as f32, x, y) {
            return Target::Frame(button);
        }
        if let Some(places) = self.places() {
            let hit = places.parts.iter().find(|(_, r)| r.contains(x, y));
            return hit.map_or(Target::Ground, |(part, _)| Target::Setup(*part));
        }
        if self.broken.is_some() {
            return Target::Ground;
        }
        if let Some(area) = self.area_at(x, y) {
            return Target::Area(area);
        }
        if self.add_row().contains(x, y) {
            return self.add_target();
        }
        if self.side_rows().contains(x, y) {
            let mut rows = self.side().into_iter().enumerate();
            let hit = rows.find(|(i, _)| self.row(*i).contains(x, y));
            return hit.map_or(Target::Ground, |(_, target)| target);
        }
        match self.area {
            Area::Mail => {}
            Area::Dates => return self.dates_at(x, y),
            Area::People => return self.people_at(x, y),
        }
        match self.spot_at(x, y) {
            Some(Some(spot)) => return Target::Write(spot),
            Some(None) => return Target::Ground,
            // Only what stands beside the page.
            None if self.desk.writing.is_some() && x >= f64::from(self.writing_pane().x) => {
                return Target::Ground;
            }
            None => {}
        }
        if self.shows_mails() {
            let panes = self.mails.panes(self.width, self.height);
            if panes.list.is_none() && self.back().contains(x, y) {
                return Target::Back;
            }
            let tools = self.tools();
            if let Some((tool, _)) = tools.iter().find(|(_, r)| r.contains(x, y)) {
                return Target::Tool(*tool);
            }
            let link = panes.read.and_then(|r| self.mails.link_at(x, y, r));
            if let Some(link) = link {
                return Target::Link(link);
            }
            if panes
                .read
                .is_some_and(|r| self.mails.button_at(Look::Load, x, y, r))
            {
                return Target::Pictures;
            }
            if panes
                .read
                .is_some_and(|r| self.mails.button_at(Look::Turn, x, y, r))
            {
                return Target::Design;
            }
            let file = panes.read.and_then(|r| self.mails.file_at(x, y, r));
            if let Some((i, keeps)) = file {
                return match keeps {
                    true => Target::KeepFile(i),
                    false => Target::File(i),
                };
            }
            if panes.read.is_some_and(|r| self.mails.text_at(x, y, r)) {
                return Target::Text;
            }
            let search = self.mails.search_place(self.width, self.height);
            if search.is_some_and(|r| r.contains(x, y)) {
                return Target::Search;
            }
            let further = panes.list.filter(|r| r.contains(x, y));
            let further = further.and_then(|r| self.mails.further_place(r));
            if self.mails.goes_further() && further.is_some_and(|r| r.contains(x, y)) {
                return Target::Further;
            }
            let mail = panes.list.and_then(|r| self.mails.line_at(x, y, r));
            return mail.map_or(Target::Ground, Target::Mail);
        }
        if self.account().is_some() && self.name_place().contains(x, y) {
            return Target::Name;
        }
        let buttons = self.account().map(|_| self.buttons()).unwrap_or_default();
        let hit = buttons.iter().find(|(_, _, r)| r.contains(x, y));
        hit.map_or(Target::Ground, |(target, _, _)| *target)
    }

    /// Whether the pointer is over something to write in.
    pub fn over_text(&self) -> bool {
        let writes = |part| {
            matches!(
                part,
                Part::Address | Part::Host(_) | Part::Port(_) | Part::User(_) | Part::Password
            )
        };
        let fields = [Spot::To, Spot::Cc, Spot::Bcc, Spot::Subject, Spot::Text];
        match self.touch.over {
            Target::Setup(part) => writes(part),
            Target::Who(Who::Search) => true,
            Target::Write(spot) => fields.contains(&spot),
            Target::Date(When::Bit(bit)) => bit.writes(),
            Target::Name | Target::Search | Target::Text => true,
            _ => false,
        }
    }
}

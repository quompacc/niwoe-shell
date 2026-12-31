//! The calendar: which month and day show, what takes place then, and where
//! it all is. Drawn in `render_dates.rs`.

use std::collections::HashMap;

use chrono::{Datelike, Days, Months, NaiveDate, NaiveDateTime};
use niwoe_i18n::t;
use niwoe_mail::accounts::Account;
use niwoe_mail::cal::place::Place;
use niwoe_mail::cal::{Calendar, Happening, State};
use niwoe_scene::draw::line_height;
use niwoe_scene::input::{button_width, wrap};
use niwoe_scene::keys::Key;
use niwoe_scene::kit::Rect;
use niwoe_scene::scroll::Scroll;
use niwoe_scene::{clock, scroll, window};
use niwoe_sys::local_time;
use niwoe_tokens::{Dates as Sizes, Input};

use super::app::{Action, App, Target, M};
use super::mails::Want;

pub const D: Sizes = Sizes::DEFAULT;
/// Six weeks hold every month.
pub const CELLS: usize = 42;

/// A part of the calendar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    /// The row in the left column that opens it.
    Sheet,
    /// A calendar in the left column: shows it, or not.
    Calendar(i64),
    /// The page with the accounts.
    Accounts,
    Connect(usize),
    Disconnect(usize),
    Again,
    Previous,
    Next,
    Today,
    /// A day of the sheet.
    Day(usize),
    /// An appointment of the day that is chosen.
    Event(usize),
}

/// An appointment on the page of the day.
pub struct Entry {
    /// Which one in [`Dates::all`].
    pub which: usize,
    pub top: f32,
    pub height: f32,
    pub title: Vec<String>,
    /// Notes and where it belongs, when it is open.
    pub more: Vec<String>,
}

pub struct Dates {
    pub on: bool,
    /// The page with the accounts shows.
    pub accounts: bool,
    pub today: NaiveDate,
    /// The first day of the month that shows.
    pub month: NaiveDate,
    pub day: NaiveDate,
    pub calendars: Vec<Calendar>,
    /// Everything on the days of the sheet.
    pub all: Vec<Happening>,
    pub states: HashMap<u32, State>,
    /// Where an account's calendars could be; `None` while it is looked for.
    pub places: HashMap<u32, Option<Place>>,
    pub open: Option<(i64, NaiveDateTime)>,
    pub entries: Vec<Entry>,
    pub height: f32,
    pub scroll: Scroll,
}

pub fn today() -> NaiveDate {
    let now = local_time::now();
    now.and_then(|(y, m, d, _, _)| NaiveDate::from_ymd_opt(y, m, d))
        .unwrap_or_default()
}

fn first(day: NaiveDate) -> NaiveDate {
    day.with_day(1).unwrap_or(day)
}

impl Dates {
    pub fn new(today: NaiveDate) -> Dates {
        Dates {
            on: false,
            accounts: false,
            today,
            month: first(today),
            day: today,
            calendars: Vec::new(),
            all: Vec::new(),
            states: HashMap::new(),
            places: HashMap::new(),
            open: None,
            entries: Vec::new(),
            height: 0.0,
            scroll: Scroll::default(),
        }
    }

    /// The day in this cell of the sheet; weeks begin on Monday.
    pub fn cell_day(&self, i: usize) -> NaiveDate {
        let before = self.month.weekday().num_days_from_monday();
        let start = self.month - Days::new(before.into());
        start + Days::new(i as u64)
    }

    pub fn span(&self) -> (NaiveDate, NaiveDate) {
        (self.cell_day(0), self.cell_day(CELLS - 1))
    }

    /// What is on a day.
    pub fn on_day(&self, day: NaiveDate) -> impl Iterator<Item = (usize, &Happening)> {
        let all = self.all.iter().enumerate();
        all.filter(move |(_, h)| h.is_on(day))
    }

    pub fn calendar(&self, id: i64) -> Option<&Calendar> {
        self.calendars.iter().find(|c| c.id == id)
    }

    /// "Januar 2027".
    pub fn title(&self) -> String {
        let month = clock::month_word(self.month.month0() as usize);
        format!("{month} {}", self.month.year())
    }

    /// "Freitag, 1. Januar".
    pub fn day_title(&self) -> String {
        let weekday = self.day.weekday().num_days_from_sunday() as usize;
        clock::day_words(weekday, self.day.day(), self.day.month0() as usize)
    }

    fn arrange(&mut self, width: f32) {
        let room = width - 2.0 * M.card_pad as f32 - D.stripe as f32;
        let (line, small) = (line_height(M.text), line_height(M.small));
        let mut top = 0.0;
        let mut entries = Vec::new();
        for (which, h) in self.on_day(self.day) {
            let title = match h.title.is_empty() {
                true => t!("(no title)"),
                false => &h.title,
            };
            let title = wrap(title, M.text, room);
            let mut more = Vec::new();
            if self.open == Some((h.event, h.start)) {
                if h.repeats {
                    more.push(t!("Repeats").to_owned());
                }
                if let Some(calendar) = self.calendar(h.calendar) {
                    more.extend(wrap(&calendar.name, M.small, room));
                }
                for line in h.notes.lines() {
                    match line.trim().is_empty() {
                        true => more.push(String::new()),
                        false => more.extend(wrap(line, M.small, room)),
                    }
                }
            }
            let lines = 1 + usize::from(!h.place.is_empty()) + more.len();
            let height = title.len() as f32 * line
                + lines as f32 * small
                + 2.0 * M.gap_small as f32
                + if more.is_empty() {
                    0.0
                } else {
                    M.gap_small as f32
                };
            entries.push(Entry {
                which,
                top,
                height,
                title,
                more,
            });
            top += height + M.gap_small as f32;
        }
        self.entries = entries;
        self.height = top;
    }
}

/// When something is, on the page of a day.
pub fn hours(h: &Happening) -> String {
    let clock = |at: NaiveDateTime| {
        use chrono::Timelike;
        local_time::clock(at.hour(), at.minute())
    };
    let date = |at: NaiveDateTime| niwoe_i18n::date(at.year(), at.month(), at.day());
    let last = match h.whole_day && h.end > h.start {
        true => h.end - Days::new(1),
        false => h.end,
    };
    let several = h.start.date() != last.date();
    let when = match (h.whole_day, several) {
        (true, false) => t!("All day").to_owned(),
        (true, true) => format!("{} – {}", date(h.start), date(last)),
        (false, _) if h.start == h.end => clock(h.start),
        (false, false) => format!("{} – {}", clock(h.start), clock(h.end)),
        (false, true) => format!(
            "{}, {} – {}, {}",
            date(h.start),
            clock(h.start),
            date(h.end),
            clock(h.end)
        ),
    };
    match h.cancelled {
        true => format!("{} · {when}", t!("Cancelled##event")),
        false => when,
    }
}

/// The month, and the day beside or below it.
pub struct Sheet {
    pub month: Rect,
    pub day: Rect,
    pub beside: bool,
}

impl App {
    /// An account's row in the left column opens this.
    pub fn open_dates(&mut self) {
        self.leave_letter();
        (self.setup, self.removing) = (None, false);
        self.dates.on = true;
        let none = self.accounts.all.iter().all(|a| a.calendar.is_none());
        self.show_accounts(none);
        self.turn_to(self.dates.today);
    }

    fn show_accounts(&mut self, on: bool) {
        self.dates.accounts = on;
        if !on {
            return;
        }
        for account in self.accounts.all.iter().filter(|a| a.calendar.is_none()) {
            if self.dates.places.contains_key(&account.id) {
                continue;
            }
            self.dates.places.insert(account.id, None);
            self.mails.wants.push(Want::FindDates(account.id));
        }
    }

    pub fn dates_found(&mut self, id: u32, place: Place) {
        self.dates.places.insert(id, Some(place));
    }

    pub fn dates_heard(&mut self, calendars: Vec<Calendar>) {
        self.dates.calendars = calendars;
        self.ask_days();
    }

    fn ask_days(&mut self) {
        if self.dates.on {
            let (from, to) = self.dates.span();
            self.mails.wants.push(Want::Days(from, to));
        }
    }

    /// Show this day, and its month.
    fn turn_to(&mut self, day: NaiveDate) {
        let dates = &mut self.dates;
        (dates.day, dates.open, dates.scroll) = (day, None, Scroll::default());
        dates.month = first(day);
        self.ask_days();
    }

    fn turn_month(&mut self, on: bool) {
        let (day, one) = (self.dates.day, Months::new(1));
        let to = match on {
            true => day.checked_add_months(one),
            false => day.checked_sub_months(one),
        };
        // Of another month the day is today, or the first.
        let to = first(to.unwrap_or(day));
        match first(self.dates.today) == to {
            true => self.turn_to(self.dates.today),
            false => self.turn_to(to),
        }
    }

    pub fn arrange_dates(&mut self) {
        if self.dates.on {
            let sheet = self.sheet();
            self.dates.arrange(sheet.day.w - 2.0 * M.pad as f32);
            let (area, height) = (self.day_list(), self.dates.height);
            self.dates.scroll.by(0.0, area.h, height);
        }
    }

    /// The calendars in the left column.
    pub fn dates_rows(&self) -> Vec<Target> {
        if self.accounts.all.is_empty() || !self.desk.ready {
            return Vec::new();
        }
        let mut rows = vec![Target::Date(When::Sheet)];
        if self.dates.on {
            let all = self.dates.calendars.iter();
            rows.extend(all.map(|c| Target::Date(When::Calendar(c.id))));
            rows.push(Target::Date(When::Accounts));
        }
        rows
    }

    // ---- where things are ----

    pub fn sheet(&self) -> Sheet {
        let (x, y) = (M.side as f32, M.head as f32);
        let (w, h) = (self.width as f32 - x, self.height as f32 - y);
        let day = D.day as f32;
        if w >= day + D.month_min as f32 {
            return Sheet {
                month: Rect::new(x, y, w - day, h),
                day: Rect::new(x + w - day, y, day, h),
                beside: true,
            };
        }
        let month = (D.names + CELLS as i32 / 7 * D.low) as f32;
        Sheet {
            month: Rect::new(x, y, w, month),
            day: Rect::new(x, y + month, w, h - month),
            beside: false,
        }
    }

    /// The names of the days, then the days.
    pub fn names(&self) -> Rect {
        let pad = M.side_pad as f32;
        let r = self.sheet().month;
        Rect::new(r.x + pad, r.y, r.w - 2.0 * pad, D.names as f32)
    }

    pub fn cell(&self, i: usize) -> Rect {
        let (names, month) = (self.names(), self.sheet().month);
        let rows = (CELLS / 7) as f32;
        let below = match self.sheet().beside {
            true => M.side_pad as f32,
            false => 0.0,
        };
        let (w, h) = (names.w / 7.0, (month.h - names.h - below) / rows);
        let (column, row) = ((i % 7) as f32, (i / 7) as f32);
        // Whole pixels, or the lines between them blur.
        let edge = |n: f32, size: f32| (n * size).round();
        let (x, y) = (edge(column, w), edge(row, h));
        Rect::new(
            names.x + x,
            names.bottom() + y,
            edge(column + 1.0, w) - x,
            edge(row + 1.0, h) - y,
        )
    }

    /// Over the month: back, on, and to today where the window's own buttons
    /// leave room for that.
    pub fn turners(&self) -> Vec<(When, Rect)> {
        let side = M.row as f32;
        let y = (M.head as f32 - side) / 2.0;
        let x = (M.side + M.side_pad) as f32;
        let gap = M.line_gap as f32;
        let title = niwoe_ui::measure_text(&self.dates.title(), M.text).0 as f32;
        let after = self.dates_title().x + title * 1.1 + M.gap as f32;
        let word = button_width(t!("Today"));
        let h = Input::DEFAULT.button as f32;
        let own = window::places(self.frame, self.width as f32);
        let own = own.map(|(_, r)| r.x).fold(self.width as f32, f32::min);
        let mut all = vec![
            (When::Previous, Rect::new(x, y, side, side)),
            (When::Next, Rect::new(x + side + gap, y, side, side)),
        ];
        let today = Rect::new(after, (M.head as f32 - h) / 2.0, word, h);
        if today.right() + M.gap_small as f32 <= own {
            all.push((When::Today, today));
        }
        all
    }

    pub fn dates_title(&self) -> Rect {
        let x = (M.side + M.side_pad + 2 * M.row + M.line_gap + M.row_pad) as f32;
        Rect::new(x, 0.0, self.width as f32 - x, M.head as f32)
    }

    /// The appointments of the day, below its name.
    pub fn day_list(&self) -> Rect {
        let r = self.sheet().day;
        let pad = M.pad as f32;
        let head = line_height(M.text) + (M.gap_small + M.gap) as f32;
        Rect::new(r.x + pad, r.y + head, r.w - 2.0 * pad, r.h - head)
    }

    fn entry_place(&self, entry: &Entry) -> Rect {
        let list = self.day_list();
        let y = list.y + entry.top - self.dates.scroll.0;
        Rect::new(list.x, y, list.w, entry.height)
    }

    /// What connecting means, and below it the accounts.
    pub fn dates_note(&self) -> (Rect, Vec<String>) {
        let body = self.body();
        let w = body.w.min(M.card as f32);
        let said = t!("NIWOE shows the appointments of your mail accounts. It asks the calendar server of the same provider, with the password of the account, and changes nothing there.");
        let lines = wrap(said, M.text, w);
        let y = body.y + line_height(M.title) + M.gap_small as f32;
        let h = lines.len() as f32 * line_height(M.text);
        (Rect::new(body.x, y, w, h), lines)
    }

    pub fn dates_account(&self, i: usize) -> Rect {
        let note = self.dates_note().0;
        let (h, gap) = (M.server as f32, M.gap as f32);
        Rect::new(note.x, note.bottom() + gap + i as f32 * h, note.w, h)
    }

    /// The button of an account's row.
    pub fn dates_button(&self, i: usize) -> Option<(When, &'static str, Rect)> {
        let account = self.accounts.all.get(i)?;
        let (what, word) = match (&account.calendar, self.dates.places.get(&account.id)) {
            (Some(_), _) => (When::Disconnect(i), t!("Disconnect")),
            (None, Some(Some(Place::At(_)))) => (When::Connect(i), t!("Connect")),
            _ => return None,
        };
        let r = self.dates_account(i);
        let (w, h) = (button_width(word), Input::DEFAULT.button as f32);
        let x = r.right() - M.card_pad as f32 - w;
        Some((what, word, Rect::new(x, r.middle() - h / 2.0, w, h)))
    }

    /// Asks once more, when a provider did not answer.
    pub fn dates_again(&self) -> Option<Rect> {
        let stuck = |s: &State| matches!(s, State::Stuck(_));
        self.dates.states.values().any(stuck).then(|| {
            let r = self.dates_account(self.accounts.all.len());
            let (w, h) = (button_width(t!("Try again")), Input::DEFAULT.button as f32);
            Rect::new(r.x, r.y + M.gap as f32, w, h)
        })
    }

    pub fn dates_at(&self, x: f64, y: f64) -> Target {
        let hit = |r: Rect| r.contains(x, y);
        if self.dates.accounts {
            let mut buttons = (0..self.accounts.all.len()).filter_map(|i| self.dates_button(i));
            let button = buttons.find(|b| hit(b.2)).map(|b| b.0);
            let again = || self.dates_again().filter(|r| hit(*r)).map(|_| When::Again);
            return button.or_else(again).map_or(Target::Ground, Target::Date);
        }
        if let Some((what, _)) = self.turners().into_iter().find(|(_, r)| hit(*r)) {
            return Target::Date(what);
        }
        if let Some(i) = (0..CELLS).find(|i| hit(self.cell(*i))) {
            return Target::Date(When::Day(i));
        }
        let entry = self.dates.entries.iter().enumerate();
        let entry = entry
            .filter(|_| hit(self.day_list()))
            .find(|(_, e)| hit(self.entry_place(e)));
        entry.map_or(Target::Ground, |(i, _)| Target::Date(When::Event(i)))
    }

    // ---- what a press does ----

    pub fn use_date(&mut self, what: When) {
        match what {
            When::Sheet if self.dates.on && self.dates.accounts => self.show_accounts(false),
            When::Sheet if self.dates.on => self.turn_to(self.dates.today),
            When::Sheet => self.open_dates(),
            When::Accounts => self.show_accounts(true),
            When::Again => self.mails.wants.push(Want::DatesAgain),
            When::Calendar(id) => {
                let known = self.dates.calendars.iter_mut().find(|c| c.id == id);
                if let Some(calendar) = known {
                    calendar.shown = !calendar.shown;
                    let shown = calendar.shown;
                    self.mails.wants.push(Want::ShowCalendar(id, shown));
                }
            }
            When::Connect(i) => {
                let place = |a: &Account| match self.dates.places.get(&a.id) {
                    Some(Some(Place::At(url))) => Some(url.to_string()),
                    _ => None,
                };
                let at = self.accounts.all.get(i).and_then(place);
                if let (Some(at), Some(account)) = (at, self.accounts.all.get_mut(i)) {
                    account.calendar = Some(at);
                    self.dates.states.insert(account.id, State::Asking);
                    self.mails.wants.push(Want::Staff);
                }
            }
            When::Disconnect(i) => {
                if let Some(account) = self.accounts.all.get_mut(i) {
                    account.calendar = None;
                    self.dates.states.remove(&account.id);
                    self.dates.places.remove(&account.id);
                    self.mails.wants.push(Want::Staff);
                    self.show_accounts(true);
                }
            }
            When::Previous => self.turn_month(false),
            When::Next => self.turn_month(true),
            When::Today => self.turn_to(self.dates.today),
            When::Day(i) => self.turn_day(self.dates.cell_day(i)),
            When::Event(i) => {
                let entry = self.dates.entries.get(i);
                let which = entry.and_then(|e| self.dates.all.get(e.which));
                let which = which.map(|h| (h.event, h.start));
                self.dates.open = which.filter(|_| which != self.dates.open);
            }
        }
        self.arrange();
    }

    /// Within the month nothing new has to be asked for.
    fn turn_day(&mut self, day: NaiveDate) {
        if first(day) != self.dates.month {
            return self.turn_to(day);
        }
        let dates = &mut self.dates;
        (dates.day, dates.open, dates.scroll) = (day, None, Scroll::default());
    }

    pub fn dates_wheel(&mut self, steps: f64, x: f64, y: f64) -> bool {
        if self.dates.accounts {
            return false;
        }
        if self.sheet().month.contains(x, y) {
            // A touchpad sends parts of a step.
            if steps.abs() >= 1.0 {
                self.turn_month(steps > 0.0);
                self.arrange();
            }
            return steps.abs() >= 1.0;
        }
        let (area, height) = (self.day_list(), self.dates.height);
        self.dates.scroll.by(scroll::way(steps), area.h, height)
    }

    pub fn dates_key(&mut self, key: Key) -> Action {
        if key == Key::F5 {
            self.mails.wants.push(Want::DatesAgain);
            return Action::Redraw;
        }
        if self.dates.accounts {
            return match key {
                Key::Escape => {
                    self.show_accounts(false);
                    Action::Redraw
                }
                _ => Action::None,
            };
        }
        let day = self.dates.day;
        let to = match key {
            Key::Left => day.checked_sub_days(Days::new(1)),
            Key::Right => day.checked_add_days(Days::new(1)),
            Key::Up => day.checked_sub_days(Days::new(7)),
            Key::Down => day.checked_add_days(Days::new(7)),
            Key::PageUp | Key::PageDown => {
                self.turn_month(key == Key::PageDown);
                self.arrange();
                return Action::Redraw;
            }
            Key::Home => Some(self.dates.today),
            Key::Escape => {
                self.dates.on = false;
                return Action::Redraw;
            }
            _ => return Action::None,
        };
        if let Some(to) = to {
            self.turn_day(to);
        }
        self.arrange();
        Action::Redraw
    }
}

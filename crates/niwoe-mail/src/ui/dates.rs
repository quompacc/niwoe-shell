//! The calendar: what of it shows, what takes place then, and what a press
//! does. Where it all is: `dates_place.rs`, the hours `hours.rs`.

use std::collections::{HashMap, HashSet};

use chrono::{Datelike, Days, Months, NaiveDate, NaiveDateTime};
use niwoe_i18n::t;
use niwoe_mail::cal::place::Place;
use niwoe_mail::cal::{Calendar, Happening, State, View};
use niwoe_scene::draw::line_height;
use niwoe_scene::input::wrap;
use niwoe_scene::keys::Key;
use niwoe_scene::scroll::Scroll;
use niwoe_scene::{clock, scroll};
use niwoe_sys::local_time;
use niwoe_tokens::Dates as Sizes;

use super::app::{Action, App, M};
use super::area::Area;
use super::hours::Block;
use super::mails::Want;

pub const D: Sizes = Sizes::DEFAULT;
/// Six weeks hold every month.
pub const CELLS: usize = 42;
/// In the order of the switch.
pub const VIEWS: [View; 4] = [View::Day, View::Week, View::Month, View::Year];
/// The hours begin here, until the user scrolls.
const MORNING: i32 = 7;

/// A part of the calendar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    /// A day, a week, a month or a year.
    View(View),
    /// The small month in the left column: one back, one on, a day.
    SmallBack,
    SmallOn,
    Small(usize),
    /// Whose calendars follow in the left column.
    Owner(u32),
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
    /// A day of the month, and a row of it.
    Day(usize),
    Week(usize),
    /// A day over its hours, and something on it.
    Column(usize),
    Block(usize),
    /// A month of the year, and a day in it.
    Month(usize),
    Inside(usize, usize),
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
    /// The page with the accounts shows.
    pub accounts: bool,
    pub now: NaiveDateTime,
    pub view: View,
    pub day: NaiveDate,
    /// The month in the left column.
    pub small: NaiveDate,
    pub calendars: Vec<Calendar>,
    /// Everything on the days that show.
    pub all: Vec<Happening>,
    pub states: HashMap<u32, State>,
    /// Where an account's calendars could be; `None` while it is looked for.
    pub places: HashMap<u32, Option<Place>>,
    pub open: Option<(i64, NaiveDateTime)>,
    pub entries: Vec<Entry>,
    pub height: f32,
    pub scroll: Scroll,
    /// What lies over the hours, and how far they or the year are scrolled.
    pub blocks: Vec<Block>,
    pub grid: Scroll,
}

pub fn now() -> NaiveDateTime {
    let now = local_time::now();
    now.and_then(|(y, m, d, h, min)| NaiveDate::from_ymd_opt(y, m, d)?.and_hms_opt(h, min, 0))
        .unwrap_or_default()
}

pub fn first(day: NaiveDate) -> NaiveDate {
    day.with_day(1).unwrap_or(day)
}

fn monday(day: NaiveDate) -> NaiveDate {
    day - Days::new(day.weekday().num_days_from_monday().into())
}

/// The day in a cell of a month's sheet; weeks begin on Monday.
pub fn cell_day(month: NaiveDate, i: usize) -> NaiveDate {
    monday(first(month)) + Days::new(i as u64)
}

/// "Januar 2027".
pub fn month_title(month: NaiveDate) -> String {
    let word = clock::month_word(month.month0() as usize);
    format!("{word} {}", month.year())
}

impl Dates {
    pub fn new(now: NaiveDateTime, view: View) -> Dates {
        Dates {
            accounts: false,
            now,
            view,
            day: now.date(),
            small: first(now.date()),
            calendars: Vec::new(),
            all: Vec::new(),
            states: HashMap::new(),
            places: HashMap::new(),
            open: None,
            entries: Vec::new(),
            height: 0.0,
            scroll: Scroll::default(),
            blocks: Vec::new(),
            grid: Scroll::default(),
        }
    }

    pub fn today(&self) -> NaiveDate {
        self.now.date()
    }

    pub fn cell_day(&self, i: usize) -> NaiveDate {
        cell_day(self.day, i)
    }

    /// One of the months of the year.
    pub fn month(&self, i: usize) -> NaiveDate {
        let day = NaiveDate::from_ymd_opt(self.day.year(), i as u32 + 1, 1);
        day.unwrap_or(self.day)
    }

    /// The first and the last day that show.
    pub fn span(&self) -> (NaiveDate, NaiveDate) {
        let day = self.day;
        match self.view {
            View::Day => (day, day),
            View::Week => (monday(day), monday(day) + Days::new(6)),
            View::Month => (self.cell_day(0), self.cell_day(CELLS - 1)),
            View::Year => {
                let last = NaiveDate::from_ymd_opt(day.year(), 12, 31);
                (self.month(0), last.unwrap_or(day))
            }
        }
    }

    /// The days whose hours show.
    pub fn columns(&self) -> Vec<NaiveDate> {
        let (from, to) = self.span();
        match self.view {
            View::Day | View::Week => from.iter_days().take_while(|d| *d <= to).collect(),
            View::Month | View::Year => Vec::new(),
        }
    }

    /// What is on a day.
    pub fn on_day(&self, day: NaiveDate) -> impl Iterator<Item = (usize, &Happening)> {
        let all = self.all.iter().enumerate();
        all.filter(move |(_, h)| h.is_on(day))
    }

    /// The days that show and have something on them.
    pub fn busy(&self) -> HashSet<NaiveDate> {
        let (from, to) = self.span();
        let days = |h: &Happening| {
            let (h, days) = (h.clone(), h.start.date().max(from).iter_days());
            days.take_while(move |d| *d <= to && h.is_on(*d))
        };
        self.all.iter().flat_map(days).collect()
    }

    pub fn calendar(&self, id: i64) -> Option<&Calendar> {
        self.calendars.iter().find(|c| c.id == id)
    }

    /// "KW 2 · Januar 2027": the month most days of the week are in.
    pub fn title(&self) -> String {
        match self.view {
            View::Day => format!("{} {}", self.day_title(), self.day.year()),
            View::Week => {
                let week = t!("Week {n}", n = self.day.iso_week().week());
                let middle = monday(self.day) + Days::new(3);
                format!("{week} · {}", month_title(middle))
            }
            View::Month => month_title(self.day),
            View::Year => self.day.year().to_string(),
        }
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
            let title = wrap(title_of(h), M.text, room);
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
            let gap = M.gap_small as f32;
            let apart = if more.is_empty() { 2.0 } else { 3.0 };
            let height = title.len() as f32 * line + lines as f32 * small + apart * gap;
            entries.push(Entry {
                which,
                top,
                height,
                title,
                more,
            });
            top += height + gap;
        }
        self.entries = entries;
        self.height = top;
    }
}

pub fn title_of(h: &Happening) -> &str {
    match h.title.is_empty() {
        true => t!("(no title)"),
        false => &h.title,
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

impl App {
    /// The strip at the edge opens this.
    pub fn open_dates(&mut self) {
        self.area = Area::Dates;
        let none = self.accounts.all.iter().all(|a| a.calendar.is_none());
        self.show_accounts(none);
        self.dates.open = None;
        (self.dates.day, self.dates.small) = (self.dates.today(), first(self.dates.today()));
        self.begin_view();
    }

    pub fn dates_heard(&mut self, calendars: Vec<Calendar>) {
        self.dates.calendars = calendars;
        self.ask_days();
    }

    fn ask_days(&mut self) {
        if self.area == Area::Dates {
            let (from, to) = self.dates.span();
            self.mails.wants.push(Want::Days(from, to));
        }
    }

    /// From the morning on, or the month of the year it is about.
    fn begin_view(&mut self) {
        self.dates.scroll = Scroll::default();
        self.dates.grid = Scroll((MORNING * D.hour - M.pad) as f32);
        if self.dates.view == View::Year {
            self.dates.grid = Scroll::default();
            let i = self.dates.day.month0() as usize;
            let (r, area) = (self.year_month(i), self.sheet().main);
            let end = r.bottom() - area.y + D.small_gap as f32;
            self.dates.grid.show(r.y - area.y, end, area.h);
        }
        self.ask_days();
    }

    fn show_view(&mut self, view: View) {
        self.dates.accounts = false;
        if std::mem::replace(&mut self.dates.view, view) != view {
            self.accounts.view = view;
            self.mails.wants.push(Want::Accounts);
        }
        self.dates.open = None;
        self.begin_view();
    }

    /// Show this day. What shows already is not asked for again.
    fn turn_to(&mut self, day: NaiveDate) {
        let before = self.dates.span();
        let dates = &mut self.dates;
        (dates.day, dates.open, dates.scroll) = (day, None, Scroll::default());
        (dates.accounts, dates.small) = (false, first(day));
        if self.dates.span() != before {
            self.ask_days();
        }
    }

    /// One back or on of what shows.
    fn turn(&mut self, on: bool) {
        let day = self.dates.day;
        let days = |n| match on {
            true => day.checked_add_days(Days::new(n)),
            false => day.checked_sub_days(Days::new(n)),
        };
        let months = |n| match on {
            true => day.checked_add_months(Months::new(n)),
            false => day.checked_sub_months(Months::new(n)),
        };
        let to = match self.dates.view {
            View::Day => return self.turn_to(days(1).unwrap_or(day)),
            View::Week => return self.turn_to(days(7).unwrap_or(day)),
            View::Month => first(months(1).unwrap_or(day)),
            View::Year => months(12).and_then(|d| d.with_ordinal(1)).unwrap_or(day),
        };
        // Of another month or year the day is today, or the first.
        self.turn_to(to);
        let ((from, last), today) = (self.dates.span(), self.dates.today());
        let same = match self.dates.view {
            View::Month => first(today) == to,
            _ => (from..=last).contains(&today),
        };
        if same {
            self.turn_to(today);
        }
    }

    pub fn arrange_dates(&mut self) {
        if self.area != Area::Dates {
            return;
        }
        self.arrange_hours();
        let list = self.day_list();
        self.dates.arrange(list.w);
        self.dates.scroll.by(0.0, list.h, self.dates.height);
        let (area, height) = self.dates_grid();
        self.dates.grid.by(0.0, area.h, height);
    }

    // ---- what a press does ----

    pub fn use_date(&mut self, what: When) {
        match what {
            When::View(view) => self.show_view(view),
            When::SmallBack => {
                let back = self.dates.small.checked_sub_months(Months::new(1));
                self.dates.small = back.unwrap_or(self.dates.small);
            }
            When::SmallOn => {
                let on = self.dates.small.checked_add_months(Months::new(1));
                self.dates.small = on.unwrap_or(self.dates.small);
            }
            When::Small(i) => self.turn_to(cell_day(self.dates.small, i)),
            When::Accounts | When::Owner(_) => self.show_accounts(true),
            When::Again => self.mails.wants.push(Want::DatesAgain),
            When::Calendar(id) => {
                let known = self.dates.calendars.iter_mut().find(|c| c.id == id);
                if let Some(calendar) = known {
                    calendar.shown = !calendar.shown;
                    let shown = calendar.shown;
                    self.mails.wants.push(Want::ShowCalendar(id, shown));
                }
            }
            When::Connect(i) => self.connect_dates(i),
            When::Disconnect(i) => self.disconnect_dates(i),
            When::Previous => self.turn(false),
            When::Next => self.turn(true),
            When::Today => self.turn_to(self.dates.today()),
            When::Day(i) => self.turn_to(self.dates.cell_day(i)),
            When::Week(row) => {
                self.turn_to(self.dates.cell_day(row * 7));
                self.show_view(View::Week);
            }
            When::Column(i) => {
                if let Some(day) = self.dates.columns().get(i) {
                    self.turn_to(*day);
                }
            }
            When::Month(i) => {
                self.turn_to(self.dates.month(i));
                self.show_view(View::Month);
            }
            When::Inside(month, i) => {
                self.turn_to(cell_day(self.dates.month(month), i));
                self.show_view(View::Day);
            }
            When::Block(i) => {
                let block = self.dates.blocks.get(i);
                let day = block.and_then(|b| self.dates.columns().get(b.column).copied());
                let which = block.map(|b| b.which);
                if let (Some(day), Some(which)) = (day, which) {
                    let same = self.dates.day == day;
                    let open = self.dates.open.filter(|_| same);
                    self.turn_to(day);
                    self.dates.open = open;
                    self.turn_open(which);
                }
            }
            When::Event(i) => {
                if let Some(which) = self.dates.entries.get(i).map(|e| e.which) {
                    self.turn_open(which);
                }
            }
        }
        self.arrange();
    }

    /// Opens an appointment on the page of its day, or closes it.
    fn turn_open(&mut self, which: usize) {
        let key = self.dates.all.get(which).map(|h| (h.event, h.start));
        self.dates.open = key.filter(|_| key != self.dates.open);
        self.arrange_dates();
        let view = self.day_list().h;
        if let Some(entry) = self.dates.entries.iter().find(|e| e.which == which) {
            let (top, end) = (entry.top, entry.top + entry.height);
            self.dates.scroll.show(top, end, view);
        }
    }

    pub fn dates_wheel(&mut self, steps: f64, x: f64, y: f64) -> bool {
        if self.dates.accounts {
            return false;
        }
        let list = self.day_list();
        if list.contains(x, y) {
            let height = self.dates.height;
            return self.dates.scroll.by(scroll::way(steps), list.h, height);
        }
        if self.dates.view != View::Month {
            let (area, height) = self.dates_grid();
            return self.dates.grid.by(scroll::way(steps), area.h, height);
        }
        // A touchpad sends parts of a step.
        let turns = steps.abs() >= 1.0 && self.sheet().main.contains(x, y);
        if turns {
            self.turn(steps > 0.0);
            self.arrange();
        }
        turns
    }

    pub fn dates_key(&mut self, key: Key) -> Action {
        if key == Key::F5 {
            self.mails.wants.push(Want::DatesAgain);
            return Action::Redraw;
        }
        if self.dates.accounts {
            if key != Key::Escape {
                return Action::None;
            }
            self.show_accounts(false);
            self.ask_days();
            return Action::Redraw;
        }
        let day = self.dates.day;
        let hours = matches!(self.dates.view, View::Day | View::Week);
        let to = match key {
            Key::Left => day.checked_sub_days(Days::new(1)),
            Key::Right => day.checked_add_days(Days::new(1)),
            Key::Up | Key::Down if hours => {
                let way = if key == Key::Down { D.hour } else { -D.hour };
                let (area, height) = self.dates_grid();
                self.dates.grid.by(way as f32, area.h, height);
                None
            }
            Key::Up => day.checked_sub_days(Days::new(7)),
            Key::Down => day.checked_add_days(Days::new(7)),
            Key::PageUp | Key::PageDown => {
                self.turn(key == Key::PageDown);
                None
            }
            Key::Home => Some(self.dates.today()),
            Key::Escape => {
                self.dates.open = None;
                None
            }
            _ => return Action::None,
        };
        if let Some(to) = to {
            self.turn_to(to);
        }
        self.arrange();
        Action::Redraw
    }
}

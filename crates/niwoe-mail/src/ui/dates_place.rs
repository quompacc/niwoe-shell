//! Where the parts of the calendar are.

use niwoe_i18n::t;
use niwoe_mail::cal::View;
use niwoe_scene::draw::line_height;
use niwoe_scene::input::button_width;
use niwoe_scene::kit::Rect;
use niwoe_scene::{segments, window};
use niwoe_tokens::Input;

use super::app::{App, Target, M};
use super::area::Area;
use super::dates::{Entry, When, CELLS, D, VIEWS};

/// What shows, and the page of the day beside or below it.
pub struct Sheet {
    pub main: Rect,
    pub day: Option<Rect>,
    pub beside: bool,
}

/// The rows of a month and its names, without the title.
const SMALL: i32 = D.small_names + 6 * D.small_row;

/// A day of a small month whose title begins at the top of `r`.
pub fn small_cell(r: Rect, i: usize) -> Rect {
    let (w, h) = (r.w / 7.0, D.small_row as f32);
    let y = r.y + (D.small_head + D.small_names) as f32;
    Rect::new(r.x + (i % 7) as f32 * w, y + (i / 7) as f32 * h, w, h)
}

impl App {
    // ---- the left column ----

    fn dates_switch(&self) -> Rect {
        let (rail, pad) = (M.rail as f32, M.side_pad as f32);
        let w = (M.side - M.rail - 2 * M.side_pad) as f32;
        Rect::new(rail + pad, M.head as f32, w, D.switch as f32)
    }

    pub fn dates_views(&self) -> (Rect, [(View, Rect); 4]) {
        let bar = self.dates_switch();
        let part = |i: usize| (VIEWS[i], segments::part(bar, 4, i));
        (bar, std::array::from_fn(part))
    }

    pub fn dates_small(&self) -> Rect {
        let bar = self.dates_switch();
        let y = bar.bottom() + M.gap_small as f32;
        Rect::new(bar.x, y, bar.w, (D.small_head + SMALL) as f32)
    }

    pub fn small_turners(&self) -> [(When, Rect); 2] {
        let (r, side) = (self.dates_small(), D.small_head as f32);
        let on = r.right() - side;
        [
            (When::SmallBack, Rect::new(on - side, r.y, side, side)),
            (When::SmallOn, Rect::new(on, r.y, side, side)),
        ]
    }

    /// Where the rows with the calendars begin.
    pub fn dates_top(&self) -> f32 {
        self.dates_small().bottom() + M.gap_small as f32
    }

    pub fn dates_rows(&self) -> Vec<Target> {
        let mut rows = Vec::new();
        rows.extend(self.can_plan().then_some(Target::New));
        let own = |id: u32| self.dates.calendars.iter().filter(move |c| c.account == id);
        let with = |id: &u32| own(*id).next().is_some();
        let several = self.accounts.all.iter().map(|a| a.id).filter(with).count() > 1;
        for account in self.accounts.all.iter().filter(|a| with(&a.id)) {
            if several {
                rows.push(Target::Date(When::Owner(account.id)));
            }
            rows.extend(own(account.id).map(|c| Target::Date(When::Calendar(c.id))));
        }
        rows
    }

    fn dates_column_at(&self, x: f64, y: f64) -> Option<When> {
        let hit = |r: Rect| r.contains(x, y);
        let view = self.dates_views().1.into_iter().find(|v| hit(v.1));
        let turner = || self.small_turners().into_iter().find(|t| hit(t.1));
        let small = self.dates_small();
        let day = || (0..CELLS).find(|i| hit(small_cell(small, *i)));
        view.map(|v| When::View(v.0))
            .or_else(|| turner().map(|t| t.0))
            .or_else(|| day().map(When::Small))
    }

    /// The line of the time it is is in sight.
    pub fn shows_now(&self) -> bool {
        let days = self.dates.columns();
        let hours = self.area == Area::Dates && !self.links.on;
        hours && days.contains(&self.dates.today())
    }

    // ---- beside it ----

    pub fn sheet(&self) -> Sheet {
        let (x, y) = (M.side as f32, M.head as f32);
        let (w, h) = (self.width as f32 - x, self.height as f32 - y);
        let day = D.day as f32;
        let whole = Sheet {
            main: Rect::new(x, y, w, h),
            day: None,
            beside: false,
        };
        let form = self.dates.form.is_some();
        let below = match self.dates.view {
            _ if form && w < day + D.month_min as f32 => {
                return Sheet {
                    day: Some(whole.main),
                    ..whole
                };
            }
            View::Year if !form => return whole,
            // The hours need the room, until something is open.
            View::Day | View::Week if self.dates.open.is_none() && !form => return whole,
            _ if w >= day + D.month_min as f32 => {
                return Sheet {
                    main: Rect::new(x, y, w - day, h),
                    day: Some(Rect::new(x + w - day, y, day, h)),
                    beside: true,
                };
            }
            View::Month => h - (D.names + CELLS as i32 / 7 * D.low) as f32,
            _ => D.below as f32,
        };
        Sheet {
            main: Rect::new(x, y, w, h - below),
            day: Some(Rect::new(x, y + h - below, w, below)),
            beside: false,
        }
    }

    /// The names of the days, then the days.
    pub fn names(&self) -> Rect {
        let (pad, weeks) = (M.side_pad as f32, D.weeks as f32);
        let r = self.sheet().main;
        Rect::new(r.x + weeks, r.y, r.w - weeks - pad, D.names as f32)
    }

    pub fn cell(&self, i: usize) -> Rect {
        let (names, sheet) = (self.names(), self.sheet());
        let rows = (CELLS / 7) as f32;
        let below = if sheet.beside { M.side_pad as f32 } else { 0.0 };
        let (w, h) = (names.w / 7.0, (sheet.main.h - names.h - below) / rows);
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

    /// The number of a week beside its row.
    pub fn week(&self, row: usize) -> Rect {
        let (r, x) = (self.cell(row * 7), self.sheet().main.x);
        let side = M.line_gap as f32;
        Rect::new(x + side, r.y, r.x - x - side, r.h)
    }

    /// Over it: back, on, and to today where the window's own buttons leave
    /// room for that.
    pub fn turners(&self) -> Vec<(When, Rect)> {
        let side = M.row as f32;
        let y = (M.head as f32 - side) / 2.0;
        let x = (M.side + M.side_pad) as f32;
        let gap = M.line_gap as f32;
        let title = niwoe_ui::measure_strong(&self.dates.title(), M.text).0 as f32;
        let place = self.dates_title();
        let after = place.x + title + M.gap as f32;
        let word = button_width(t!("Today"));
        let h = Input::DEFAULT.button as f32;
        let mut all = vec![
            (When::Previous, Rect::new(x, y, side, side)),
            (When::Next, Rect::new(x + side + gap, y, side, side)),
        ];
        let today = Rect::new(after, (M.head as f32 - h) / 2.0, word, h);
        if today.right() <= place.right() {
            all.push((When::Today, today));
        }
        all
    }

    pub fn dates_title(&self) -> Rect {
        let x = (M.side + M.side_pad + 2 * M.row + M.line_gap + M.row_pad) as f32;
        let own = window::places(self.frame, self.width as f32);
        let own = own.map(|(_, r)| r.x).fold(self.width as f32, f32::min);
        Rect::new(x, 0.0, own - M.gap_small as f32 - x, M.head as f32)
    }

    /// The appointments of the day, below its name.
    pub fn day_list(&self) -> Rect {
        let Some(r) = self.sheet().day else {
            return Rect::default();
        };
        let pad = M.pad as f32;
        let head = line_height(M.text) + (M.gap_small + M.gap) as f32;
        Rect::new(r.x + pad, r.y + head, r.w - 2.0 * pad, r.h - head)
    }

    fn entry_place(&self, entry: &Entry) -> Rect {
        let list = self.day_list();
        let y = list.y + entry.top - self.dates.scroll.0;
        Rect::new(list.x, y, list.w, entry.height)
    }

    /// What scrolls in it, and how tall that is.
    pub fn dates_grid(&self) -> (Rect, f32) {
        match self.dates.view {
            View::Day | View::Week => (self.hours_area(), (24 * D.hour) as f32),
            View::Month => (Rect::default(), 0.0),
            View::Year => {
                let rows = 12_usize.div_ceil(self.year_columns()) as i32;
                let height = rows * (D.small_head + SMALL + D.small_gap);
                (self.sheet().main, height as f32)
            }
        }
    }

    fn year_columns(&self) -> usize {
        let small = self.dates_small().w + D.small_gap as f32;
        ((self.sheet().main.w / small) as usize).clamp(1, 4)
    }

    /// A month of the year, title and all.
    pub fn year_month(&self, i: usize) -> Rect {
        let (area, n) = (self.sheet().main, self.year_columns());
        let (small, step) = (self.dates_small(), area.w / n as f32);
        let x = area.x + (i % n) as f32 * step + (step - small.w) / 2.0;
        let y = (i / n) as f32 * (small.h + D.small_gap as f32);
        let y = area.y + y - self.dates.grid.0;
        Rect::new(x.round(), y, small.w, small.h)
    }

    fn year_at(&self, x: f64, y: f64) -> Option<When> {
        let i = (0..12).find(|i| self.year_month(*i).contains(x, y))?;
        let r = self.year_month(i);
        let title = Rect {
            h: D.small_head as f32,
            ..r
        };
        if title.contains(x, y) {
            return Some(When::Month(i));
        }
        let month = self.dates.month(i);
        let inside = |c: &usize| {
            let day = super::dates::cell_day(month, *c);
            super::dates::first(day) == month && small_cell(r, *c).contains(x, y)
        };
        let cell = (0..CELLS).find(inside)?;
        Some(When::Inside(i, cell))
    }

    pub fn dates_at(&self, x: f64, y: f64) -> Target {
        let hit = |r: Rect| r.contains(x, y);
        if x < f64::from(M.side) {
            let part = self.dates_column_at(x, y);
            return part.map_or(Target::Ground, Target::Date);
        }
        if self.links.on {
            return self.links_at(x, y);
        }
        if let Some((what, _)) = self.turners().into_iter().find(|(_, r)| hit(*r)) {
            return Target::Date(what);
        }
        if let Some(bit) = self.plan_at(x, y) {
            return bit.map_or(Target::Ground, |bit| Target::Date(When::Bit(bit)));
        }
        if hit(self.day_list()) {
            for what in [When::Change, When::Delete] {
                if self.tool_place(what).is_some_and(hit) {
                    return Target::Date(what);
                }
            }
            let mut entries = self.dates.entries.iter();
            let entry = entries.position(|e| hit(self.entry_place(e)));
            return entry.map_or(Target::Ground, |i| Target::Date(When::Event(i)));
        }
        if !hit(self.sheet().main) {
            return Target::Ground;
        }
        let part = match self.dates.view {
            View::Day | View::Week => self.hours_at(x, y),
            View::Year => self.year_at(x, y),
            View::Month => {
                let day = (0..CELLS).find(|i| hit(self.cell(*i)));
                let week = || (0..CELLS / 7).find(|i| hit(self.week(*i)));
                day.map(When::Day).or_else(|| week().map(When::Week))
            }
        };
        part.map_or(Target::Ground, Target::Date)
    }
}

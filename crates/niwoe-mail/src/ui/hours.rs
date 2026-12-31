//! A day or a week with its hours: what lies side by side, and where.

use chrono::{NaiveDate, NaiveDateTime, TimeDelta, Timelike};
use niwoe_mail::cal::View;
use niwoe_scene::kit::Rect;

use super::app::{App, M};
use super::dates::{When, D};

/// So long something looks at least, in hours: room for a line.
const LEAST: f32 = 0.5;

/// An appointment over the hours of a day.
#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    /// Which one in [`super::dates::Dates::all`].
    pub which: usize,
    pub column: usize,
    pub lies: Lies,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Lies {
    /// The whole day, in this row over the hours.
    Over(usize),
    /// From one hour to another, as one of several beside each other.
    Hours {
        from: f32,
        to: f32,
        lane: usize,
        lanes: usize,
    },
}

/// The hours of `day` something takes, midnight to midnight at most.
fn within(day: NaiveDate, start: NaiveDateTime, end: NaiveDateTime) -> (f32, f32) {
    let hour = |at: NaiveDateTime| match at.date().cmp(&day) {
        std::cmp::Ordering::Less => 0.0,
        std::cmp::Ordering::Equal => at.hour() as f32 + at.minute() as f32 / 60.0,
        std::cmp::Ordering::Greater => 24.0,
    };
    let from = hour(start).min(24.0 - LEAST);
    (from, hour(end).max(from + LEAST))
}

/// For each its lane and how many there are: those that touch in time share
/// the width. Sorted by when they begin.
fn lanes(all: &[(f32, f32)]) -> Vec<(usize, usize)> {
    let mut places = vec![(0, 1); all.len()];
    let (mut ends, mut begin): (Vec<f32>, usize) = (Vec::new(), 0);
    let close = |ends: &mut Vec<f32>, places: &mut [(usize, usize)]| {
        places.iter_mut().for_each(|p| p.1 = ends.len().max(1));
        ends.clear();
    };
    for (i, (from, to)) in all.iter().enumerate() {
        if ends.iter().all(|end| end <= from) {
            close(&mut ends, &mut places[begin..i]);
            begin = i;
        }
        let lane = ends.iter().position(|end| end <= from);
        let lane = lane.unwrap_or_else(|| {
            ends.push(0.0);
            ends.len() - 1
        });
        ends[lane] = *to;
        places[i].0 = lane;
    }
    close(&mut ends, &mut places[begin..]);
    places
}

impl App {
    pub fn arrange_hours(&mut self) {
        let mut blocks = Vec::new();
        for (column, day) in self.dates.columns().into_iter().enumerate() {
            let (mut over, mut timed) = (Vec::new(), Vec::new());
            for (which, h) in self.dates.on_day(day) {
                match h.whole_day || h.end - h.start >= TimeDelta::days(1) {
                    true => over.push(which),
                    false => timed.push((which, within(day, h.start, h.end))),
                }
            }
            // The last row says how many there is no room for.
            let shown = if over.len() > D.strip {
                D.strip - 1
            } else {
                over.len()
            };
            blocks.extend(
                over.iter()
                    .take(shown)
                    .enumerate()
                    .map(|(row, which)| Block {
                        which: *which,
                        column,
                        lies: Lies::Over(row),
                    }),
            );
            timed.sort_by(|a, b| a.1 .0.total_cmp(&b.1 .0));
            let spans: Vec<_> = timed.iter().map(|t| t.1).collect();
            for ((which, (from, to)), (lane, lanes)) in timed.into_iter().zip(lanes(&spans)) {
                let lies = Lies::Hours {
                    from,
                    to,
                    lane,
                    lanes,
                };
                blocks.push(Block {
                    which,
                    column,
                    lies,
                });
            }
        }
        self.dates.blocks = blocks;
    }

    /// Of a day: how many lie over the hours, shown or not.
    pub fn over(&self, day: NaiveDate) -> usize {
        let all = self.dates.on_day(day);
        all.filter(|(_, h)| h.whole_day || h.end - h.start >= TimeDelta::days(1))
            .count()
    }

    fn strip_top(&self) -> f32 {
        let heads = match self.dates.view {
            View::Day => 0,
            _ => D.heads,
        };
        self.sheet().main.y + heads as f32
    }

    /// The hours, below the names and what lasts all day.
    pub fn hours_area(&self) -> Rect {
        let (r, top) = (self.sheet().main, self.strip_top());
        let days = self.dates.columns();
        let rows = days.iter().map(|d| self.over(*d)).max().unwrap_or(0);
        let strip = match rows.min(D.strip) as i32 {
            0 => 0,
            n => n * (D.event + D.event_gap) + M.line_gap,
        };
        let y = top + strip as f32;
        Rect::new(r.x, y, r.w, r.bottom() - y)
    }

    /// A day from its name down to the end of the page.
    pub fn column(&self, i: usize) -> Rect {
        let r = self.sheet().main;
        let (times, n) = (D.times as f32, self.dates.columns().len().max(1));
        let w = (r.w - times - M.side_pad as f32) / n as f32;
        let edge = |i: usize| (i as f32 * w).round();
        let x = r.x + times + edge(i);
        Rect::new(x, r.y, edge(i + 1) - edge(i), r.h)
    }

    /// A row over the hours of a day.
    pub fn strip_row(&self, column: usize, row: usize) -> Rect {
        let (r, step) = (self.column(column), (D.event + D.event_gap) as f32);
        let y = self.strip_top() + row as f32 * step;
        Rect::new(r.x + 1.0, y, r.w - 3.0, D.event as f32)
    }

    pub fn block(&self, block: &Block) -> Rect {
        match block.lies {
            Lies::Over(row) => self.strip_row(block.column, row),
            Lies::Hours {
                from,
                to,
                lane,
                lanes,
            } => {
                let r = self.column(block.column);
                let (w, hour) = ((r.w - 2.0) / lanes as f32, D.hour as f32);
                let y = self.hours_area().y - self.dates.grid.0;
                let x = r.x + 1.0 + lane as f32 * w;
                Rect::new(x, y + from * hour + 1.0, w - 1.0, (to - from) * hour - 2.0)
            }
        }
    }

    pub fn hours_at(&self, x: f64, y: f64) -> Option<When> {
        let area = self.hours_area();
        let hit = |b: &Block| {
            let seen = matches!(b.lies, Lies::Over(_)) || area.contains(x, y);
            seen && self.block(b).contains(x, y)
        };
        let block = self.dates.blocks.iter().position(hit).map(When::Block);
        let mut columns = 0..self.dates.columns().len();
        block.or_else(|| {
            let column = columns.find(|i| self.column(*i).contains(x, y));
            column.map(When::Column)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_overlaps_shares_the_width_and_the_rest_has_it_alone() {
        let all = [(8.0, 9.0), (8.5, 10.0), (9.0, 9.5), (10.0, 11.0)];
        assert_eq!(lanes(&all), [(0, 2), (1, 2), (0, 2), (0, 1)]);
        assert!(lanes(&[]).is_empty());
    }

    #[test]
    fn a_night_ends_at_midnight_and_goes_on_the_next_day() {
        let (day, at) = ("2027-01-22", |s: &str| s.parse().unwrap());
        let (from, to) = (at("2027-01-22T21:30:00"), at("2027-01-23T07:15:00"));
        let day: NaiveDate = day.parse().unwrap();
        assert_eq!(within(day, from, to), (21.5, 24.0));
        assert_eq!(within(day.succ_opt().unwrap(), from, to), (0.0, 7.25));
        let late = at("2027-01-22T23:55:00");
        assert_eq!(within(day, late, late), (23.5, 24.0));
    }
}

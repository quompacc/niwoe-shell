//! The columns of the list: the name, and those the user chose beside it.

use niwoe_folder::browser::Sort;
use niwoe_folder::Entry;
use niwoe_i18n::t;
use niwoe_tokens::Files;
use serde::{Deserialize, Serialize};

const M: Files = Files::DEFAULT;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Column {
    Kind,
    Changed,
    Created,
    Owner,
    Rights,
    Size,
}

impl Column {
    /// From the left to the right.
    pub const ALL: [Column; 6] = [
        Column::Kind,
        Column::Changed,
        Column::Created,
        Column::Owner,
        Column::Rights,
        Column::Size,
    ];

    /// The first one goes first when there is no room for all.
    const LEAVE: [Column; 6] = [
        Column::Rights,
        Column::Owner,
        Column::Created,
        Column::Kind,
        Column::Changed,
        Column::Size,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Column::Kind => t!("Type"),
            Column::Changed => t!("Changed"),
            Column::Created => t!("Created##file"),
            Column::Owner => t!("Owner"),
            Column::Rights => t!("Permissions"),
            Column::Size => t!("Size"),
        }
    }

    pub fn sort(self) -> Sort {
        match self {
            Column::Kind => Sort::Kind,
            Column::Changed => Sort::Modified,
            Column::Created => Sort::Created,
            Column::Owner => Sort::Owner,
            Column::Rights => Sort::Rights,
            Column::Size => Sort::Size,
        }
    }

    pub fn of(self, e: &Entry) -> &str {
        match self {
            Column::Kind => &e.kind,
            Column::Changed => &e.date,
            Column::Created => &e.more.created,
            Column::Owner => &e.more.owner,
            Column::Rights => &e.more.rights,
            Column::Size => &e.amount,
        }
    }

    /// Numbers stand at the right edge.
    pub fn at_right(self) -> bool {
        self == Column::Size
    }

    fn width(self) -> f32 {
        let w = match self {
            Column::Kind => M.kind,
            Column::Changed | Column::Created => M.date,
            Column::Owner => M.owner,
            Column::Rights => M.rights,
            Column::Size => M.size,
        };
        w as f32
    }
}

/// Where they are in a row of the list.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Columns {
    pub name: f32,
    pub name_w: f32,
    /// The left edge and the width, as in `Column::ALL`; `None` is not
    /// shown.
    places: [Option<(f32, f32)>; 6],
}

impl Columns {
    pub fn new(width: f32, chosen: &[Column]) -> Columns {
        let pad = M.place_pad as f32;
        let gap = M.pad as f32 / 2.0;
        let name = pad + M.row_sign as f32 + pad;
        let mut shown = Column::ALL.map(|c| chosen.contains(&c));
        let left = |shown: &[bool; 6]| {
            let all = Column::ALL.iter().zip(shown).filter(|(_, on)| **on);
            width - pad - name - all.map(|(c, _)| c.width() + gap).sum::<f32>()
        };
        for goes in Column::LEAVE {
            if left(&shown) >= M.name_min as f32 {
                break;
            }
            shown[Column::ALL.iter().position(|c| *c == goes).unwrap_or(0)] = false;
        }
        let name_w = left(&shown).max(0.0);
        let mut x = name + name_w;
        let places = std::array::from_fn(|i| {
            shown[i].then(|| {
                let (at, w) = (x + gap, Column::ALL[i].width());
                x = at + w;
                (at, w)
            })
        });
        Columns {
            name,
            name_w,
            places,
        }
    }

    /// Those there is room for, with their left edge and width.
    pub fn shown(&self) -> impl Iterator<Item = (Column, f32, f32)> + '_ {
        let all = Column::ALL.into_iter().zip(self.places);
        all.filter_map(|(c, place)| place.map(|(x, w)| (c, x, w)))
    }

    /// What a click on the heads at `x` sorts by.
    pub fn sort_at(&self, x: f32) -> Sort {
        let under = self.shown().filter(|(_, from, _)| x >= *from).last();
        under.map_or(Sort::Name, |(c, _, _)| c.sort())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(width: f32, chosen: &[Column]) -> Vec<Column> {
        let all = Columns::new(width, chosen);
        all.shown().map(|(c, _, _)| c).collect()
    }

    #[test]
    fn only_what_was_chosen_shows_always_in_the_same_order() {
        use Column::*;
        assert_eq!(shown(1200.0, &[Size, Owner, Kind]), [Kind, Owner, Size]);
        assert_eq!(shown(1200.0, &[]), []);
        assert_eq!(shown(1200.0, &Column::ALL), Column::ALL);
    }

    #[test]
    fn a_narrow_list_keeps_the_name_and_gives_up_one_after_the_other() {
        use Column::*;
        let mut before = 6;
        for width in (300..1200).rev().step_by(10) {
            let c = Columns::new(width as f32, &Column::ALL);
            let now = c.shown().count();
            assert!(now <= before);
            assert!(c.name_w >= M.name_min as f32 || now == 0, "{width}");
            before = now;
        }
        // What the smallest window leaves for it.
        let least = (M.min_width - M.side - 2 * M.pad) as f32;
        assert_eq!(shown(least, &[Kind, Changed, Size]), [Size]);
    }

    #[test]
    fn columns_never_overlap_and_a_click_finds_the_one_under_it() {
        let c = Columns::new(1200.0, &Column::ALL);
        let mut end = c.name + c.name_w;
        for (column, x, w) in c.shown() {
            assert!(x > end);
            assert_eq!(c.sort_at(x + w / 2.0), column.sort());
            end = x + w;
        }
        assert!(end <= 1200.0);
        assert_eq!(c.sort_at(c.name + 5.0), Sort::Name);
    }
}

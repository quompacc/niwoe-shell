//! Words of the calendar that several programs show.

use crate::t;

/// The days of a week in short, from Monday on.
pub fn week_words() -> [&'static str; 7] {
    [
        t!("Mon"),
        t!("Tue"),
        t!("Wed"),
        t!("Thu"),
        t!("Fri"),
        t!("Sat"),
        t!("Sun"),
    ]
}

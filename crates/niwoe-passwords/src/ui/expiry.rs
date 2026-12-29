//! When a password expires: a day, as it is written and typed.

use niwoe_i18n::t;
use niwoe_scene::field::Field;
use niwoe_sys::local_time;

/// Months from now that are offered.
const MONTHS: [u32; 3] = [3, 6, 12];

pub struct Expiry {
    pub field: Field,
    /// As it was in the file: the time of the day is kept, too.
    was: Option<i64>,
}

/// A line of the list below the field.
pub struct Offer {
    pub said: String,
    /// What comes into the field.
    pub date: String,
}

impl Expiry {
    pub fn new(was: Option<i64>) -> Expiry {
        Expiry {
            field: Field::new(&written(was)),
            was,
        }
    }

    /// What is typed: none is never. An error has what it was before.
    pub fn read(&self) -> Result<Option<i64>, Option<i64>> {
        let text = self.field.text.trim();
        if text == written(self.was) {
            return Ok(self.was);
        }
        match text {
            "" => Ok(None),
            text => day(text).map(Some).ok_or(self.was),
        }
    }
}

/// The day of `at` in numbers, nothing for never.
pub fn written(at: Option<i64>) -> String {
    at.and_then(local_time::date)
        .map(|(year, month, day)| niwoe_i18n::date(year, month, day))
        .unwrap_or_default()
}

/// The end of a day like "31.12.2027", "31.12.27" or "2027-12-31".
fn day(text: &str) -> Option<i64> {
    let parts = |by: char| -> Option<[u32; 3]> {
        let parts: Result<Vec<u32>, _> = text.split(by).map(|p| p.trim().parse()).collect();
        parts.ok()?.try_into().ok()
    };
    let (year, month, day) = match (parts('-'), parts('.')) {
        (Some([year, month, day]), _) => (year, month, day),
        (None, Some([day, month, year])) if year < 100 => (2000 + year, month, day),
        (None, Some([day, month, year])) => (year, month, day),
        _ => return None,
    };
    end_of(i32::try_from(year).ok()?, month, day)
}

/// A password is good through the day it expires.
fn end_of(year: i32, month: u32, day: u32) -> Option<i64> {
    local_time::seconds((year, month, day, 23, 59))
}

/// The day `months` after another; the last of a month that is too short.
fn later((year, month, day): (i32, u32, u32), months: u32) -> Option<i64> {
    let month = month - 1 + months;
    let (year, month) = (year + (month / 12) as i32, month % 12 + 1);
    (day.saturating_sub(3)..=day)
        .rev()
        .find_map(|day| end_of(year, month, day))
}

pub fn offers() -> Vec<Offer> {
    let never = Offer {
        said: t!("Never##expires").into(),
        date: String::new(),
    };
    let mut out = vec![never];
    let Some((year, month, day, _, _)) = local_time::now() else {
        return out;
    };
    for months in MONTHS {
        let date = written(later((year, month, day), months));
        if date.is_empty() {
            continue;
        }
        let said = match months {
            12 => t!("In a year · {date}", date = date),
            _ => t!("In {months} months · {date}", months = months, date = date),
        };
        out.push(Offer { said, date });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use niwoe_i18n::{with_language, Language};

    #[test]
    fn a_day_is_read_as_it_is_written_here_and_elsewhere() {
        let end = end_of(2027, 12, 31);
        assert!(end.is_some());
        for text in ["31.12.2027", "31.12.27", "2027-12-31", "31. 12. 2027"] {
            assert_eq!(day(text), end, "{text}");
        }
        for odd in [
            "31.2.2027",
            "12/31/2027",
            "31.12.",
            "morgen",
            "1.2.3.4",
            "-1.2.27",
            "1.1.99999999999",
        ] {
            assert_eq!(day(odd), None, "{odd}");
        }
    }

    #[test]
    fn what_nobody_changed_keeps_its_time() {
        with_language(Language::German, || {
            let was = local_time::seconds((2027, 5, 3, 8, 30));
            let mut expiry = Expiry::new(was);
            assert_eq!(expiry.field.text, "03.05.2027");
            assert_eq!(expiry.read(), Ok(was));
            expiry.field.set("4.5.27");
            assert_eq!(expiry.read(), Ok(end_of(2027, 5, 4)));
            expiry.field.set("bald");
            assert_eq!(expiry.read(), Err(was));
            expiry.field.set(" ");
            assert_eq!(expiry.read(), Ok(None));
        });
    }

    #[test]
    fn months_end_where_they_end() {
        assert_eq!(later((2026, 11, 30), 3), end_of(2027, 2, 28));
        assert_eq!(later((2026, 12, 31), 12), end_of(2027, 12, 31));
        assert_eq!(later((2026, 8, 31), 6), end_of(2027, 2, 28));
        assert_eq!(offers().len(), 4);
        assert!(offers()[0].date.is_empty());
    }
}

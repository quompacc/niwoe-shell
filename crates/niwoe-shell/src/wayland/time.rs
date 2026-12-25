use niwoe_config::{ClockStyle, PanelDate};
use niwoe_i18n::t;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct LocalDate {
    pub(super) year: i32,
    pub(super) month: u8,
    pub(super) day: u8,
}

pub(super) fn local_date() -> Option<LocalDate> {
    // SAFETY: libc time APIs are called with valid pointers and outputs are validated before use.
    unsafe {
        let now = niwoe_sys::local_time::unix_now();
        let mut tm = std::mem::zeroed::<libc::tm>();
        if libc::localtime_r(&now, &mut tm).is_null() {
            return None;
        }

        let year = tm.tm_year + 1900;
        let month = (tm.tm_mon + 1) as u8;
        let day = tm.tm_mday as u8;
        if !(1..=12).contains(&month) || day == 0 {
            return None;
        }

        Some(LocalDate { year, month, day })
    }
}

/// Today in words, as the side panel's header shows it.
pub(super) fn long_date() -> String {
    // SAFETY: libc time APIs are called with valid pointers; the fields are
    // only used as checked indices and numbers.
    let tm = unsafe {
        let now = niwoe_sys::local_time::unix_now();
        let mut tm = std::mem::zeroed::<libc::tm>();
        if libc::localtime_r(&now, &mut tm).is_null() {
            return String::new();
        }
        tm
    };
    let weekday = [
        t!("Sunday"),
        t!("Monday"),
        t!("Tuesday"),
        t!("Wednesday"),
        t!("Thursday"),
        t!("Friday"),
        t!("Saturday"),
    ];
    let month = [
        t!("January"),
        t!("February"),
        t!("March"),
        t!("April"),
        t!("May"),
        t!("June"),
        t!("July"),
        t!("August"),
        t!("September"),
        t!("October"),
        t!("November"),
        t!("December"),
    ];
    let name = |names: &[&'static str], at: i32| names.get(at as usize).copied().unwrap_or("");
    t!(
        "{weekday}, {day} {month}",
        weekday = name(&weekday, tm.tm_wday),
        day = tm.tm_mday,
        month = name(&month, tm.tm_mon)
    )
}

/// The panel's clock: the time, two spaces, and the date when it is shown.
pub(super) fn formatted_time(style: ClockStyle) -> String {
    // SAFETY: libc time APIs are called with valid pointers; the fields are
    // only used as checked indices and numbers.
    let tm = unsafe {
        let now = niwoe_sys::local_time::unix_now();
        let mut tm = std::mem::zeroed::<libc::tm>();
        if libc::localtime_r(&now, &mut tm).is_null() {
            return String::new();
        }
        tm
    };
    clock_text(&tm, style)
}

fn clock_text(tm: &libc::tm, style: ClockStyle) -> String {
    let weekdays = [
        t!("Sun"),
        t!("Mon"),
        t!("Tue"),
        t!("Wed"),
        t!("Thu"),
        t!("Fri"),
        t!("Sat"),
    ];
    let months = [
        t!("Jan"),
        t!("Feb"),
        t!("Mar"),
        t!("Apr"),
        t!("May"),
        t!("Jun"),
        t!("Jul"),
        t!("Aug"),
        t!("Sep"),
        t!("Oct"),
        t!("Nov"),
        t!("Dec"),
    ];
    let name = |names: &[&'static str], at: i32| names.get(at as usize).copied().unwrap_or("");
    let month = name(&months, tm.tm_mon);
    let (hour, minute) = (tm.tm_hour as u32, tm.tm_min as u32);
    let time = niwoe_sys::local_time::written(hour, minute, style.twelve_hours);
    let date = match style.panel_date {
        PanelDate::None => return time,
        PanelDate::Date => t!("{day} {month}##panel", day = tm.tm_mday, month = month),
        PanelDate::Weekday => t!(
            "{weekday} {day} {month}##panel",
            weekday = name(&weekdays, tm.tm_wday),
            day = tm.tm_mday,
            month = month
        ),
    };
    format!("{time}  {date}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_panel_shows_what_was_chosen() {
        // SAFETY: tm is plain data; all zero is a valid value.
        let mut tm = unsafe { std::mem::zeroed::<libc::tm>() };
        (tm.tm_wday, tm.tm_mday, tm.tm_mon) = (4, 24, 11);
        (tm.tm_hour, tm.tm_min) = (15, 5);
        let text = |twelve_hours, panel_date| {
            let style = ClockStyle {
                twelve_hours,
                panel_date,
            };
            clock_text(&tm, style)
        };
        assert_eq!(text(false, PanelDate::Weekday), "15:05  Do. 24. Dez.");
        assert_eq!(text(false, PanelDate::Date), "15:05  24. Dez.");
        assert_eq!(text(true, PanelDate::None), "3:05 PM");
    }
}

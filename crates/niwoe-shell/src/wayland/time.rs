use niwoe_i18n::t;
use std::{
    ffi::{CStr, CString},
    ptr,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct LocalDate {
    pub(super) year: i32,
    pub(super) month: u8,
    pub(super) day: u8,
}

pub(super) fn local_date() -> Option<LocalDate> {
    // SAFETY: libc time APIs are called with valid pointers and outputs are validated before use.
    unsafe {
        let now = libc::time(ptr::null_mut());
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
        let now = libc::time(ptr::null_mut());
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

pub(super) fn formatted_time() -> String {
    // SAFETY: libc time/strftime calls use valid buffers and checked return values.
    unsafe {
        let now = libc::time(ptr::null_mut());
        let mut tm = std::mem::zeroed::<libc::tm>();
        if libc::localtime_r(&now, &mut tm).is_null() {
            return String::new();
        }
        let mut out = [0_i8; 64];
        let weekday = [
            t!("Sun"),
            t!("Mon"),
            t!("Tue"),
            t!("Wed"),
            t!("Thu"),
            t!("Fri"),
            t!("Sat"),
        ]
        .get(tm.tm_wday as usize)
        .copied()
        .unwrap_or("");
        let month = [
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
        ]
        .get(tm.tm_mon as usize)
        .copied()
        .unwrap_or("");
        let fmt = CString::new(t!(
            "%H:%M  {weekday} %-d {month}",
            weekday = weekday,
            month = month
        ))
        .expect("valid strftime format");
        let len = libc::strftime(out.as_mut_ptr(), out.len(), fmt.as_ptr(), &tm);
        if len == 0 {
            String::new()
        } else {
            CStr::from_ptr(out.as_ptr()).to_string_lossy().into_owned()
        }
    }
}

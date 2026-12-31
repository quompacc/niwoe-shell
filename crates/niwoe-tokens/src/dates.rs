//! The calendar in the mail program: the sheet of a month and the page of a
//! day. What it shares with the mail is in [`crate::Mail`].

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dates {
    /// The page of a day beside the month, and the least room the month
    /// needs for that: else the day is below.
    pub day: i32,
    pub month_min: i32,
    /// The names of the days over the month.
    pub names: i32,
    /// A day in the sheet where the page is below it.
    pub low: i32,
    /// The round ground of a day's number.
    pub number: i32,
    pub cell_pad: i32,
    /// An appointment in the sheet, and the room between two.
    pub event: i32,
    pub event_gap: i32,
    pub event_radius: i32,
    /// The colour of the calendar beside an appointment of the day.
    pub stripe: i32,
}

impl Dates {
    pub const DEFAULT: Dates = Dates {
        day: 340,
        month_min: 460,
        names: 26,
        low: 44,
        number: 24,
        cell_pad: 5,
        event: 19,
        event_gap: 2,
        event_radius: 5,
        stripe: 4,
    };
}

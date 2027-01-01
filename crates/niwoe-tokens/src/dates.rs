//! The calendar in the mail program: a day, a week, a month or a year, and
//! the page of a day. What it shares with the mail is in [`crate::Mail`].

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
    /// The numbers of the weeks beside the month.
    pub weeks: i32,
    /// The choice between day, week, month and year.
    pub switch: i32,
    /// A small month: its name, the names of the days, a row, a number.
    pub small_head: i32,
    pub small_names: i32,
    pub small_row: i32,
    pub small_number: i32,
    pub small_gap: i32,
    /// A dot under a day with appointments.
    pub small_dot: i32,
    /// One hour of a day or a week, and the times beside it.
    pub hour: i32,
    pub times: i32,
    /// The name and the number of a day over its hours.
    pub heads: i32,
    /// So many of a whole day show over the hours.
    pub strip: usize,
    /// The page below the hours, once an appointment is open.
    pub below: i32,
    /// The least width words need over the hours.
    pub words: i32,
    /// The line of the time it is.
    pub now: i32,
    /// The part of the date where a day and a time stand side by side, and
    /// the least lines for notes.
    pub date_part: f32,
    pub notes: usize,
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
        weeks: 28,
        switch: 30,
        small_head: 32,
        small_names: 20,
        small_row: 26,
        small_number: 24,
        small_gap: 16,
        small_dot: 4,
        hour: 48,
        times: 52,
        heads: 48,
        strip: 3,
        below: 190,
        words: 26,
        now: 2,
        date_part: 0.58,
        notes: 4,
    };
}

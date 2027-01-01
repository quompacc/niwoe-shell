//! The calendars and the address books of the accounts (CalDAV, RFC 4791,
//! CardDAV, RFC 6352). Appointments can be made, changed and taken away at the
//! provider, one at a time and only when the user says so; address books are
//! only read. An address book is kept like a calendar, a contact like an
//! appointment; [`Kind`] tells them apart.
//!
//! [`place`] finds the server, [`http`] asks it, [`dav`] reads what it says,
//! [`sync`] keeps the database in line with it, and [`dates`] works out when
//! something takes place, [`people`] who is in an address book, and
//! [`faces`] what they look like. [`change`] makes the text of an appointment
//! another, and [`write`] hands it to the provider.

pub mod change;
pub mod dates;
pub mod dav;
pub mod faces;
mod http;
mod lines;
pub mod people;
pub mod place;
pub mod sync;
#[cfg(test)]
mod tests_change;
#[cfg(test)]
mod tests_dates;
#[cfg(test)]
mod tests_server;
mod tidy;
pub mod write;
mod zone;

pub use dates::Happening;
pub use dav::Found;

use crate::net::Trouble;
use serde::{Deserialize, Serialize};

/// What an account may have at a server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Dates,
    People,
}

/// So much of the calendar shows at once.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum View {
    Day,
    Week,
    #[default]
    Month,
    Year,
}

/// A calendar or an address book as it is kept here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Calendar {
    pub id: i64,
    pub account: u32,
    pub kind: Kind,
    pub name: String,
    /// The colour it has at the provider.
    pub color: Option<[u8; 3]>,
    pub shown: bool,
    /// The user may put something into it.
    pub writable: bool,
}

/// How the calendars of an account are doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Asking,
    Fresh,
    Stuck(Trouble),
}

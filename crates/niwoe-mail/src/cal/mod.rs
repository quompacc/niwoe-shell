//! The calendars of the accounts (CalDAV, RFC 4791). They are only read:
//! nothing here can change one at the provider.
//!
//! [`place`] finds the server, [`http`] asks it, [`dav`] reads what it says,
//! [`sync`] keeps the database in line with it, and [`dates`] works out when
//! something takes place.

pub mod dates;
pub mod dav;
mod http;
pub mod place;
pub mod sync;
#[cfg(test)]
mod tests_dates;
#[cfg(test)]
mod tests_server;

pub use dates::Happening;
pub use dav::Found;

use crate::net::Trouble;
use serde::{Deserialize, Serialize};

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

/// A calendar as it is kept here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Calendar {
    pub id: i64,
    pub account: u32,
    pub name: String,
    /// The colour it has at the provider.
    pub color: Option<[u8; 3]>,
    pub shown: bool,
}

/// How the calendars of an account are doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Asking,
    Fresh,
    Stuck(Trouble),
}

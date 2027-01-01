//! KeePass databases (`.kdbx`) without a window: open, change and save them,
//! one-time codes, new passwords, and which ones are due for a change.
//! Docs: `docs/passwoerter.md`.

pub mod change;
pub mod cipher;
pub mod due;
pub mod folders;
pub mod generate;
mod header;
pub mod key_file;
mod merge;
#[cfg(test)]
mod merge_tests;
pub mod otp;
pub mod stick;
mod stick_setup;
#[cfg(test)]
mod stick_tests;
pub mod touch;
pub mod vault;
mod waiting;

pub use keepass::db::{fields, Entry, EntryId, EntryRef, GroupId, GroupRef, Value};
pub use keepass::Database;
pub use stick::Stick;
pub use vault::{Error, Unlock, Vault};
pub use waiting::NotTaken;

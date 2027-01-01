//! Backups of one account's home folder, made with restic.
//!
//! Every account sets up its own, with its own key; nothing runs as root
//! and nothing happens before it is set up. This crate knows the settings,
//! when a backup is due, where it can go and how restic is called. It has
//! no window and no state of its own; the shell's page is built on it.

pub mod found;
pub mod key;
pub mod parts;
pub mod places;
pub mod restic;
pub mod schedule;
pub mod settings;

pub use restic::{Failure, Repo, Snapshot};
pub use settings::{Every, Keep, Record, Settings};

/// What a run of restic is marked with. Retention touches only these: what
/// was in a taken-over backup before stays.
pub const TAG: &str = "niwoe";

#![deny(unsafe_code)]
//! File types and the programs that open them, from the XDG files alone.
//!
//! - [`MimeDb`]: shared-mime-info (`globs2`, `magic`, `aliases`,
//!   `subclasses`, `generic-icons`, the per-type XML for names).
//! - [`DesktopIndex`]: installed programs and the types they declare.
//! - [`Associations`]: the `mimeapps.list` files (defaults, added and
//!   removed associations), the user's before the system's.
//! - [`set_default`], [`reset_defaults`]: changes to the user's file.
//!
//! Everything is read once on load; lookups do no I/O except where noted.

mod apps;
mod assoc;
pub mod db;
mod edit;
mod glob;
mod magic;
pub mod uri;
pub mod user_dirs;
pub mod xbel;
mod xdg;

pub use apps::{App, DesktopIndex};
pub use assoc::{Associations, Candidates, Origin};
pub use db::MimeDb;
pub use edit::{reset_defaults, set_default};
pub use glob::fnmatch;
pub use magic::SNIFF_LEN;
pub use xdg::XdgDirs;

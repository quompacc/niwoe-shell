//! The files a window shows, without the window itself: reading folders (on
//! a worker thread), the places of the sidebar, an app's filters, previews
//! and the browsing state (folder, history, order, selection, focus).
//! Used by the file dialog (`niwoe-portal`) and the file manager
//! (`niwoe-files`).

pub mod browser;
pub mod choices;
pub mod crew;
pub mod crumbs;
pub mod disk;
pub mod filter;
pub use niwoe_scene::format;
pub mod held;
pub mod icons;
pub mod install;
pub mod launch;
pub mod md5;
pub mod name;
pub mod outside;
pub mod patient;
pub mod places;
pub mod preview;
pub mod previewer;
pub mod recent;
pub mod search;
pub mod shares;
pub mod theme;
pub mod thumb;
pub mod trash;
pub use niwoe_mime::uri;
pub mod worker;
pub mod xbel;

use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Why a folder shows no files.
#[derive(Debug, Clone, PartialEq)]
pub enum Failure {
    /// Reading it is not allowed.
    Denied,
    /// It went away (deleted, or the stick was pulled).
    Gone,
    /// Anything else, in the dialog's words.
    Other(String),
}

/// One file or folder in the open folder. Display texts are made on the
/// worker, so drawing only reads.
#[derive(Debug, Clone)]
pub struct Entry {
    pub name: Box<str>,
    /// The name in lower case, for sorting.
    pub key: Box<str>,
    pub dir: bool,
    /// Bytes (files).
    pub size: u64,
    /// Seconds since the epoch.
    pub mtime: i64,
    /// Its type (`application/pdf`, `inode/directory`) and the type's name
    /// in German ("PDF-Dokument").
    pub mime: Arc<str>,
    pub kind: Arc<str>,
    /// One of the user's own folders: what it is for.
    pub theme: Option<theme::Theme>,
    /// Starts with a dot.
    pub hidden: bool,
    /// Bit `i`: the app's filter `i` lets it through.
    pub filters: u64,
    /// "Heute, 09:12", "12.11.2026".
    pub date: Box<str>,
    /// "2,4 MB"; for folders "8 Objekte" once counted.
    pub amount: Box<str>,
    /// Chosen by the user (the window side sets it).
    pub chosen: bool,
    /// Search hits and recent files: the folder it is in (`None`: the
    /// open folder) and that folder for the second line ("Dokumente ›
    /// Haushalt").
    pub from: Option<Arc<Path>>,
    pub place: Box<str>,
    /// Search hits: the bytes of the name the search text matched.
    pub hit: Option<(u32, u32)>,
    /// "Zuletzt verwendet": when it was used (seconds; 0 elsewhere).
    pub used: i64,
    /// Its name on the disk where `name` is another: in the trash two
    /// things of one name get different ones.
    pub stored: Option<Box<str>>,
    pub more: More,
}

/// What the list shows only on demand.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct More {
    /// Seconds since the epoch, and as a date; 0 and empty where the drive
    /// does not know when a file was made.
    pub made: i64,
    pub created: Box<str>,
    /// The login name of whom it belongs to, or that person's number.
    pub owner: Arc<str>,
    /// "rwxr-xr-x".
    pub rights: Box<str>,
}

impl Entry {
    /// Where the entry is, with the open folder `dir` for plain listings.
    pub fn path_in(&self, dir: &Path) -> PathBuf {
        let name = self.stored.as_deref().unwrap_or(&self.name);
        self.from.as_deref().unwrap_or(dir).join(name)
    }
}

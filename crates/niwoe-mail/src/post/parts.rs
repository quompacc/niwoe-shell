//! The files of a mail: opened, or kept where the user wants them.

use std::fs::DirBuilder;
use std::io;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};

use niwoe_mime::{MimeDb, XdgDirs};
use niwoe_sys::atomic_file::{write_atomic, write_atomic_in_place, MODE_PRIVATE};

use super::{whole, News, Office, Order, Post};
use crate::letter::file_name;
use crate::mime;

/// What a file is wanted for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Goal {
    Show,
    /// To be kept as this file.
    Keep(PathBuf),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Taken {
    /// It lies here, to be opened.
    Shown(PathBuf),
    /// Not opened from a mail. It can be kept: its mail, part and name.
    OnlyKept(i64, u32, String),
    Kept,
    /// The mail could not be fetched.
    Away,
    /// It could not be written.
    NoRoom,
}

impl Post {
    pub fn take(&self, mail: i64, part: u32, goal: Goal) {
        let _ = self.0.send(Order::Take(mail, part, goal));
    }
}

impl Office {
    pub(super) fn take(&self, mail: i64, part: u32, goal: Goal) {
        let Some(open) = &self.open else { return };
        let (store, tell) = (open.store.clone(), self.tell.clone());
        let commands = self.commands(&store, mail);
        tokio::spawn(async move {
            let taken = match whole(&store, mail, commands).await {
                Ok((_, raw)) => {
                    let work = move || {
                        let kinds = MimeDb::load(&XdgDirs::from_env());
                        take(&raw, (mail, part), goal, passing().as_deref(), &kinds)
                    };
                    tokio::task::spawn_blocking(work).await.ok()
                }
                Err(_) => None,
            };
            tell(News::Taken(taken.unwrap_or(Taken::Away)));
        });
    }
}

/// Where files lie to be looked at: in memory, for this user alone, and
/// gone with the session. The mail on the disk is encrypted; they must not
/// lie beside it in the open.
fn passing() -> Option<PathBuf> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from)?;
    dir.is_absolute().then(|| dir.join("niwoe-mail"))
}

/// Only what is looked at. Programs, scripts, pages with scripts of their
/// own, archives and office files with macros are never opened out of a
/// mail.
fn is_shown(kind: &str) -> bool {
    const OFFICE: [&str; 6] = [
        "vnd.oasis.opendocument.text",
        "vnd.oasis.opendocument.spreadsheet",
        "vnd.oasis.opendocument.presentation",
        "vnd.openxmlformats-officedocument.wordprocessingml.document",
        "vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "vnd.openxmlformats-officedocument.presentationml.presentation",
    ];
    match kind.split_once('/') {
        Some(("image", rest)) => !rest.starts_with("svg"),
        // A list of addresses would tell the sender when it is played.
        Some(("audio" | "video", rest)) => {
            let lists = ["mpegurl", "scpls", "ms-asx", "ms-wax", "ms-wvx", "playlist"];
            !lists.iter().any(|list| rest.contains(list))
        }
        Some(("text", rest)) => ["plain", "csv", "markdown"].contains(&rest),
        Some(("application", rest)) => rest == "pdf" || OFFICE.contains(&rest),
        _ => false,
    }
}

/// Whether an OpenDocument file brings programs: they lie in folders of its
/// archive, and the archive names them in the open.
fn has_macros(data: &[u8]) -> bool {
    let named = |name: &[u8]| data.windows(name.len()).any(|part| part == name);
    data.starts_with(b"PK")
        && named(b"application/vnd.oasis.opendocument")
        && (named(b"Basic/") || named(b"Scripts/"))
}

fn take(
    raw: &[u8],
    (mail, part): (i64, u32),
    goal: Goal,
    passing: Option<&Path>,
    kinds: &MimeDb,
) -> Taken {
    let all = mime::parse_body(raw).attachments;
    let info = all.into_iter().find(|p| p.index == part);
    let found = info.and_then(|info| Some((info, mime::part_content(raw, part)?)));
    let Some((info, data)) = found else {
        return Taken::Away;
    };
    let name = file_name(info.name.as_deref().unwrap_or_default());
    let written = match goal {
        Goal::Keep(path) => write_atomic(&path, &data, MODE_PRIVATE).map(|()| Taken::Kept),
        Goal::Show => {
            // Its program goes by the name; one that says nothing, or a system
            // that knows no types, is no reason to try.
            if !kinds.type_of_name(&name).is_some_and(is_shown) || has_macros(&data) {
                return Taken::OnlyKept(mail, part, name);
            }
            show(&data, passing, &format!("{mail}-{part}"), &name).map(Taken::Shown)
        }
    };
    written.unwrap_or_else(|e| {
        tracing::warn!("a file of a mail: {e}");
        Taken::NoRoom
    })
}

fn show(data: &[u8], passing: Option<&Path>, place: &str, name: &str) -> io::Result<PathBuf> {
    let none = || io::Error::other("XDG_RUNTIME_DIR is not set");
    let dir = passing.ok_or_else(none)?.join(place);
    DirBuilder::new().recursive(true).mode(0o700).create(&dir)?;
    let path = dir.join(name);
    // Not to be written to: what is changed there would be lost.
    write_atomic_in_place(&path, data, 0o400)?;
    Ok(path)
}

#[cfg(test)]
#[path = "parts_tests.rs"]
mod tests;

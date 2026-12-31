//! The trash as the freedesktop.org specification has it, shared with
//! other programs: the user's own in `~/.local/share/Trash`, and one at
//! the top of every other drive (`.Trash-<uid>`), so nothing is copied to
//! throw it away. Drives in the network have none. The file dialog lists it.

use std::os::unix::fs::MetadataExt;
use std::path::{Component, Path, PathBuf};

use super::uri;
use niwoe_sys::mounts::unescape;

/// A thing in a trash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thrown {
    /// Where it lies now: `<trash>/files/<name>`.
    pub stored: PathBuf,
    /// Where it was.
    pub original: PathBuf,
    /// When it was thrown away (seconds since the epoch).
    pub at: i64,
}

/// File systems that can hold no trash: slow or not ours alone, and a
/// share that does not answer would hold up the whole list.
const REMOTE: [&str; 8] = [
    "cifs", "smb3", "smbfs", "nfs", "nfs4", "autofs", "sshfs", "davfs",
];

struct Mount {
    point: PathBuf,
    kind: String,
}

fn mounts() -> Vec<Mount> {
    let text = std::fs::read_to_string("/proc/self/mountinfo").unwrap_or_default();
    parse_mounts(&text)
}

fn parse_mounts(text: &str) -> Vec<Mount> {
    text.lines()
        .filter_map(|line| {
            let (left, right) = line.split_once(" - ")?;
            Some(Mount {
                point: unescape(left.split(' ').nth(4)?),
                kind: right.split(' ').next()?.to_owned(),
            })
        })
        .collect()
}

fn remote(kind: &str) -> bool {
    REMOTE.contains(&kind) || kind.starts_with("fuse.")
}

/// The user's own trash.
fn home() -> Option<PathBuf> {
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))?;
    Some(data.join("Trash"))
}

fn uid() -> u32 {
    // SAFETY: cannot fail.
    unsafe { libc::getuid() }
}

/// The trash at the top of a drive: the administrator's `.Trash/<uid>` when
/// that is safe to use, else `.Trash-<uid>`.
fn of_drive(top: &Path) -> Option<PathBuf> {
    let shared = top.join(".Trash");
    let sticky = std::fs::symlink_metadata(&shared)
        .is_ok_and(|m| m.is_dir() && m.mode() & libc::S_ISVTX != 0);
    let own = top.join(format!(".Trash-{}", uid()));
    let shared = sticky.then(|| shared.join(uid().to_string()));
    // A link or another user's folder is not trusted.
    shared
        .into_iter()
        .chain([own])
        .find(|dir| std::fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir() && m.uid() == uid()))
}

fn seconds(stamp: &str) -> Option<i64> {
    let (day, time) = stamp.trim().split_once('T')?;
    let mut day = day.split('-');
    let mut time = time.split(':');
    let number = |from: &mut std::str::Split<char>| from.next()?.parse::<u32>().ok();
    let year = i32::try_from(number(&mut day)?).ok()?;
    let (month, d) = (number(&mut day)?, number(&mut day)?);
    let (hour, minute) = (number(&mut time)?, number(&mut time)?);
    niwoe_sys::local_time::seconds((year, month, d, hour, minute))
}

fn note_of(stored: &Path) -> Option<PathBuf> {
    let name = stored.file_name()?;
    let files = stored.parent().filter(|p| p.ends_with("files"))?;
    let mut note = name.to_owned();
    note.push(".trashinfo");
    Some(files.parent()?.join("info").join(note))
}

/// What the note beside `stored` says.
fn look(stored: &Path) -> Option<Thrown> {
    let text = std::fs::read_to_string(note_of(stored)?).ok()?;
    let value = |key: &str| text.lines().find_map(|l| l.strip_prefix(key));
    let path = value("Path=")?.trim();
    let original = if path.starts_with('/') {
        uri::to_path(&format!("file://{path}"))?
    } else {
        // Relative: to the drive's top, never out of it.
        let trash = stored.parent()?.parent()?;
        let top = match trash.parent()? {
            shared if shared.ends_with(".Trash") => shared.parent()?,
            top => top,
        };
        let inside = uri::to_path(&format!("file:///{path}"))?;
        let inside = inside.strip_prefix("/").ok()?;
        if !inside
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
        {
            return None;
        }
        top.join(inside)
    };
    Some(Thrown {
        stored: stored.to_owned(),
        original,
        at: value("DeletionDate=").and_then(seconds).unwrap_or(0),
    })
}

/// Every trash there is: the user's own first.
fn all() -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = home().into_iter().filter(|t| t.is_dir()).collect();
    for m in mounts().iter().filter(|m| !remote(&m.kind)) {
        found.extend(of_drive(&m.point).filter(|t| !found.contains(t)));
    }
    found
}

/// All that was thrown away, on every drive.
pub fn list() -> Vec<Thrown> {
    let read = |trash: PathBuf| std::fs::read_dir(trash.join("files")).ok();
    let entries = all().into_iter().filter_map(read).flatten().flatten();
    entries
        .map(|e| {
            let stored = e.path();
            // Without its note a thing is still there and can be deleted.
            look(&stored).unwrap_or_else(|| Thrown {
                original: PathBuf::from(e.file_name()),
                stored,
                at: 0,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("niwoe-trash-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn a_drives_trash_leads_back_to_the_drive_and_never_out_of_it() {
        let root = root("drive");
        let trash = root.join(format!(".Trash-{}", uid()));
        std::fs::create_dir_all(trash.join("info")).unwrap();
        assert_eq!(of_drive(&root).as_ref(), Some(&trash));
        let note = |name: &str, path: &str| {
            let text = format!("[Trash Info]\nPath={path}\nDeletionDate=2026-12-24T18:30:05\n");
            std::fs::write(trash.join("info").join(format!("{name}.trashinfo")), text).unwrap();
            look(&trash.join("files").join(name))
        };
        let thrown = note("a", "Fotos/Mein%20Bild.jpg").unwrap();
        assert_eq!(thrown.original, root.join("Fotos/Mein Bild.jpg"));
        assert!(note("b", "../../etc/passwd").is_none());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_link_in_place_of_the_trash_is_not_followed() {
        let root = root("link");
        let own = root.join(format!(".Trash-{}", uid()));
        std::os::unix::fs::symlink("/tmp", &own).unwrap();
        assert!(of_drive(&root).is_none());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn mounts_are_read_with_their_kind() {
        let text = "36 25 0:32 / /mnt/nas\\040x rw - cifs //nas/x rw\n\
                    37 25 0:33 / /run/media/ed/A rw shared:1 - fuse.gvfsd-fuse x rw\n\
                    38 25 0:34 / / rw - btrfs /dev/sda2 rw\n";
        let m = parse_mounts(text);
        assert_eq!(m[0].point, Path::new("/mnt/nas x"));
        let far: Vec<bool> = m.iter().map(|m| remote(&m.kind)).collect();
        assert_eq!(far, [true, true, false]);
    }
}

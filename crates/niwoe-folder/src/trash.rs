//! The trash as the freedesktop.org specification has it, shared with
//! other programs: the user's own in `~/.local/share/Trash`, and one at
//! the top of every other drive (`.Trash-<uid>`), so nothing is copied to
//! throw it away. Drives in the network have none.

use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::{Component, Path, PathBuf};

use super::{format, uri};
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

/// The first mount point at or below `path`: such a folder is not moved or
/// deleted, the drive's files would go with it.
pub fn mount_in(path: &Path) -> Option<PathBuf> {
    // The mounts are told by their real places, the way here may lead over
    // a link. The thing itself stays unfollowed: only the link would go.
    let real = match (path.parent().map(Path::canonicalize), path.file_name()) {
        (Some(Ok(parent)), Some(name)) => parent.join(name),
        _ => path.to_owned(),
    };
    let path = &real;
    let mut points = mounts().into_iter().map(|m| m.point);
    points.find(|p| p.starts_with(path))
}

/// The user's own trash.
pub fn home() -> Option<PathBuf> {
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

/// The trash at the top of a drive, made when `make`: the administrator's
/// `.Trash/<uid>` when that is safe to use, else `.Trash-<uid>`.
fn of_drive(top: &Path, make: bool) -> Option<PathBuf> {
    let shared = top.join(".Trash");
    let sticky = std::fs::symlink_metadata(&shared)
        .is_ok_and(|m| m.is_dir() && m.mode() & libc::S_ISVTX != 0);
    let own = top.join(format!(".Trash-{}", uid()));
    let mut found = Vec::new();
    if sticky {
        found.push(shared.join(uid().to_string()));
    }
    found.push(own);
    found.into_iter().find(|dir| {
        if make {
            let _ = private_dir(dir);
        }
        // A link or another user's folder is not trusted.
        std::fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir() && m.uid() == uid())
    })
}

fn private_dir(dir: &Path) -> io::Result<()> {
    match std::fs::DirBuilder::new().mode(0o700).create(dir) {
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Ok(()),
        done => done,
    }
}

/// The top of the drive `path` lies on, if it can hold a trash.
fn top_of(path: &Path) -> Option<PathBuf> {
    let mounts = mounts();
    // Of two mounts at one point the later one covers the other.
    let mut best: Option<&Mount> = None;
    for m in &mounts {
        let longer = best.is_none_or(|b| m.point.as_os_str().len() >= b.point.as_os_str().len());
        if path.starts_with(&m.point) && longer {
            best = Some(m);
        }
    }
    best.filter(|m| !remote(&m.kind)).map(|m| m.point.clone())
}

/// Throw `path` away; says where it lies now. Fails where there is no
/// trash: the caller asks whether to delete it for good.
pub fn put(path: &Path) -> io::Result<PathBuf> {
    // The folder's real place, the thing itself unfollowed: a link is
    // thrown away, not what it points to.
    let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
        return Err(io::ErrorKind::InvalidInput.into());
    };
    let path = parent.canonicalize()?.join(name);
    let home = home().ok_or(io::ErrorKind::NotFound)?;
    let device = std::fs::symlink_metadata(&path)?.dev();
    if top_of(&path).is_some() {
        std::fs::create_dir_all(home.parent().unwrap_or(&home))?;
        private_dir(&home)?;
        if std::fs::metadata(&home)?.dev() == device {
            let written = uri::from_path(&path);
            let written = written.trim_start_matches("file://");
            match put_in(&home, &path, written) {
                Err(e) if e.raw_os_error() == Some(libc::EXDEV) => {}
                done => return done,
            }
        }
    }
    let top = top_of(&path).ok_or(io::ErrorKind::Unsupported)?;
    let trash = of_drive(&top, true).ok_or(io::ErrorKind::Unsupported)?;
    let inside = path.strip_prefix(&top).map_err(io::Error::other)?;
    let written = uri::from_path(&Path::new("/").join(inside));
    put_in(&trash, &path, written.trim_start_matches("file:///"))
}

fn put_in(trash: &Path, path: &Path, written: &str) -> io::Result<PathBuf> {
    let (files, info) = (trash.join("files"), trash.join("info"));
    private_dir(&files)?;
    private_dir(&info)?;
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    // Room for the number and ".trashinfo" within 255 bytes.
    let mut name = name.into_owned();
    while name.len() > 230 {
        name.pop();
    }
    for n in 1..10_000u32 {
        let stored = match n {
            1 => name.clone(),
            n => {
                let (stem, ext) = super::name::split(&name);
                format!("{stem}.{n}{ext}")
            }
        };
        let (to, note) = (
            files.join(&stored),
            info.join(format!("{stored}.trashinfo")),
        );
        let made = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&note);
        let mut file = match made {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            made => made?,
        };
        let text = format!("[Trash Info]\nPath={written}\nDeletionDate={}\n", stamp());
        let moved = file
            .write_all(text.as_bytes())
            .and_then(|()| niwoe_sys::rename::new(path, &to));
        match moved {
            Ok(()) => return Ok(to),
            Err(e) => {
                let _ = std::fs::remove_file(&note);
                if e.kind() != io::ErrorKind::AlreadyExists {
                    return Err(e);
                }
            }
        }
    }
    Err(io::ErrorKind::AlreadyExists.into())
}

fn stamp() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    format::local(secs).map_or_else(String::new, |t| {
        format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
            t.year,
            t.month,
            t.day,
            t.hour,
            t.minute,
            secs.rem_euclid(60)
        )
    })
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
pub fn look(stored: &Path) -> Option<Thrown> {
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
        found.extend(of_drive(&m.point, false).filter(|t| !found.contains(t)));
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

/// Whether `path` lies directly in a trash.
pub fn holds(path: &Path) -> bool {
    note_of(path).is_some_and(|note| note.exists())
        || all()
            .iter()
            .any(|t| path.parent() == Some(&t.join("files")))
}

/// `stored` is gone from the trash: so is its note.
pub fn forget(stored: &Path) {
    if let Some(note) = note_of(stored) {
        let _ = std::fs::remove_file(note);
    }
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
    fn a_drive_is_found_over_a_link_too() {
        let root = root("mount");
        let link = root.join("link");
        std::os::unix::fs::symlink("/", &link).unwrap();
        assert!(mount_in(Path::new("/proc")).is_some());
        assert!(mount_in(&link.join("proc")).is_some());
        // Only the link goes, nothing behind it.
        assert_eq!(mount_in(&link), None);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn what_is_thrown_away_knows_where_it_was() {
        let root = root("put");
        let trash = root.join("Trash");
        private_dir(&trash).unwrap();
        let file = root.join("Müll 1.txt");
        for text in ["eins", "zwei"] {
            std::fs::write(&file, text).unwrap();
            let written = uri::from_path(&file);
            let stored = put_in(&trash, &file, &written["file://".len()..]).unwrap();
            assert!(!file.exists());
            assert_eq!(std::fs::read_to_string(&stored).unwrap(), text);
            let thrown = look(&stored).unwrap();
            assert_eq!(thrown.original, file);
            assert!(thrown.at > 1_700_000_000);
        }
        assert!(trash.join("files/Müll 1.2.txt").exists());
        let stored = trash.join("files/Müll 1.txt");
        assert!(holds(&stored));
        forget(&stored);
        assert!(look(&stored).is_none());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_drives_trash_leads_back_to_the_drive_and_never_out_of_it() {
        let root = root("drive");
        let trash = of_drive(&root, true).unwrap();
        for dir in ["files", "info"] {
            private_dir(&trash.join(dir)).unwrap();
        }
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
        assert!(of_drive(&root, true).is_none());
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
        assert!(mount_in(Path::new("/")).is_some());
    }
}

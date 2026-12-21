//! The places of the sidebar: the home folder and the user folders from
//! `~/.config/user-dirs.dirs` (Musik and Videos only when they hold
//! something, decision of the user), the GTK bookmarks
//! (`~/.config/gtk-3.0/bookmarks`) and mounted removable drives under
//! `/run/media/$USER` (udisks2 is not there yet, plan section 3).

use std::path::{Path, PathBuf};

use super::uri;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Home,
    Documents,
    Pictures,
    Downloads,
    Music,
    Videos,
    Bookmark,
    Device,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub kind: Kind,
    pub label: String,
    pub path: PathBuf,
    /// Beside the label: a drive's size ("16 GB").
    pub note: String,
}

/// All places for `home`, read from the files under `config` and the
/// mount table in `mountinfo` (text of `/proc/self/mountinfo`).
pub fn read(home: &Path, config: &Path, user: &str, mountinfo: &str) -> Vec<Place> {
    let mut out = vec![Place {
        kind: Kind::Home,
        label: "Persönlicher Ordner".into(),
        path: home.to_path_buf(),
        note: String::new(),
    }];
    let dirs = std::fs::read_to_string(config.join("user-dirs.dirs")).unwrap_or_default();
    for (key, kind, label, fallback) in [
        (
            "XDG_DOCUMENTS_DIR",
            Kind::Documents,
            "Dokumente",
            "Dokumente",
        ),
        ("XDG_PICTURES_DIR", Kind::Pictures, "Bilder", "Bilder"),
        (
            "XDG_DOWNLOAD_DIR",
            Kind::Downloads,
            "Downloads",
            "Downloads",
        ),
        ("XDG_MUSIC_DIR", Kind::Music, "Musik", "Musik"),
        ("XDG_VIDEOS_DIR", Kind::Videos, "Videos", "Videos"),
    ] {
        let path = user_dir(&dirs, key, home).unwrap_or_else(|| home.join(fallback));
        // A user dir set to home itself means "none" (xdg-user-dirs).
        if path == home || !path.is_dir() {
            continue;
        }
        if matches!(kind, Kind::Music | Kind::Videos) && !has_content(&path) {
            continue;
        }
        out.push(Place {
            kind,
            label: label.into(),
            path,
            note: String::new(),
        });
    }
    let bookmarks = std::fs::read_to_string(config.join("gtk-3.0/bookmarks")).unwrap_or_default();
    out.extend(
        bookmarks_of(&bookmarks)
            .into_iter()
            .filter(|p| p.path.is_dir()),
    );
    out.extend(devices(mountinfo, user));
    out
}

/// `XDG_<NAME>_DIR="$HOME/Dokumente"` from the text of `user-dirs.dirs`.
pub fn user_dir(text: &str, key: &str, home: &Path) -> Option<PathBuf> {
    let line = text
        .lines()
        .map(str::trim)
        .find(|line| line.strip_prefix(key).is_some_and(|r| r.starts_with('=')))?;
    let value = line.split_once('=')?.1.trim().trim_matches('"');
    if let Some(rest) = value.strip_prefix("$HOME") {
        let rest = rest.trim_start_matches('/');
        return Some(if rest.is_empty() {
            home.to_path_buf()
        } else {
            home.join(rest)
        });
    }
    value.starts_with('/').then(|| PathBuf::from(value))
}

fn has_content(dir: &Path) -> bool {
    std::fs::read_dir(dir)
        .map(|mut entries| {
            entries.any(|e| e.is_ok_and(|e| !e.file_name().as_encoded_bytes().starts_with(b".")))
        })
        .unwrap_or(false)
}

/// The lines `file:///path Label` of a GTK bookmarks file.
pub fn bookmarks_of(text: &str) -> Vec<Place> {
    text.lines()
        .filter_map(|line| {
            let (target, label) = match line.trim().split_once(' ') {
                Some((target, label)) => (target, label.trim()),
                None => (line.trim(), ""),
            };
            let path = uri::to_path(target)?;
            let label = if label.is_empty() {
                path.file_name()?.to_string_lossy().into_owned()
            } else {
                label.to_owned()
            };
            Some(Place {
                kind: Kind::Bookmark,
                label,
                path,
                note: String::new(),
            })
        })
        .collect()
}

/// Mounted drives under `/run/media/<user>/` from `/proc/self/mountinfo`.
pub fn devices(mountinfo: &str, user: &str) -> Vec<Place> {
    let base = format!("/run/media/{user}/");
    mountinfo
        .lines()
        .filter_map(|line| unescape(line.split(' ').nth(4)?))
        .filter(|point| point.starts_with(&base) && point.len() > base.len())
        .map(|point| {
            let path = PathBuf::from(&point);
            Place {
                kind: Kind::Device,
                label: point[base.len()..].to_owned(),
                note: capacity(&path).map(super::format::size).unwrap_or_default(),
                path,
            }
        })
        .collect()
}

/// mountinfo writes space, tab, newline and backslash as `\ooo`.
fn unescape(field: &str) -> Option<String> {
    let bytes = field.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 4 <= bytes.len() {
            let code = std::str::from_utf8(bytes.get(i + 1..i + 4)?).ok()?;
            out.push(u8::from_str_radix(code, 8).ok()?);
            i += 4;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// A file system's size in bytes (`statvfs`).
fn capacity(path: &Path) -> Option<u64> {
    let c = std::ffi::CString::new(path.as_os_str().as_encoded_bytes()).ok()?;
    // SAFETY: plain data, written by statvfs.
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY: a valid C string and a valid out pointer.
    if unsafe { libc::statvfs(c.as_ptr(), &mut st) } != 0 {
        return None;
    }
    Some(st.f_blocks.saturating_mul(st.f_frsize))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_dirs_with_home_and_absolute_paths() {
        let text = "# xdg\nXDG_DOCUMENTS_DIR=\"$HOME/Dokumente\"\nXDG_MUSIC_DIR=\"$HOME/\"\n\
                    XDG_VIDEOS_DIR=\"/srv/videos\"\nXDG_DOCUMENTS_DIRX=\"$HOME/x\"\n";
        let home = Path::new("/home/ed");
        assert_eq!(
            user_dir(text, "XDG_DOCUMENTS_DIR", home),
            Some(PathBuf::from("/home/ed/Dokumente"))
        );
        assert_eq!(user_dir(text, "XDG_MUSIC_DIR", home), Some(home.into()));
        assert_eq!(
            user_dir(text, "XDG_VIDEOS_DIR", home),
            Some(PathBuf::from("/srv/videos"))
        );
        assert_eq!(user_dir(text, "XDG_PICTURES_DIR", home), None);
    }

    #[test]
    fn bookmarks_with_and_without_labels() {
        let marks = bookmarks_of(
            "file:///home/ed/Projekte Projekte\nfile:///home/ed/Vor%20lagen\nsftp://x/y Z\n",
        );
        assert_eq!(marks.len(), 2);
        assert_eq!(marks[0].label, "Projekte");
        assert_eq!(marks[1].label, "Vor lagen");
        assert_eq!(marks[1].path, PathBuf::from("/home/ed/Vor lagen"));
    }

    #[test]
    fn devices_are_the_users_media_mounts() {
        let info = "36 25 0:32 / /run/media/ed/USB\\040Stick rw,nosuid - vfat /dev/sdb1 rw\n\
                    37 25 0:33 / /run/media/other/X rw - vfat /dev/sdc1 rw\n\
                    38 25 0:34 / /home rw - ext4 /dev/sda2 rw\n";
        let found = devices(info, "ed");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].label, "USB Stick");
        assert_eq!(found[0].path, PathBuf::from("/run/media/ed/USB Stick"));
    }

    #[test]
    fn music_and_videos_only_with_content() {
        let root = std::env::temp_dir().join(format!("niwoe-places-{}", std::process::id()));
        let config = root.join("config");
        std::fs::create_dir_all(config.join("gtk-3.0")).unwrap();
        for dir in ["Dokumente", "Musik", "Videos"] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
        }
        std::fs::write(root.join("Videos/film.mkv"), b"x").unwrap();
        std::fs::write(root.join("Musik/.hidden"), b"x").unwrap();
        std::fs::write(
            config.join("gtk-3.0/bookmarks"),
            format!("file://{}/Dokumente Akten\n", root.display()),
        )
        .unwrap();
        let places = read(&root, &config, "nobody", "");
        let kinds: Vec<Kind> = places.iter().map(|p| p.kind).collect();
        assert_eq!(
            kinds,
            [Kind::Home, Kind::Documents, Kind::Videos, Kind::Bookmark]
        );
        assert_eq!(places[3].label, "Akten");
        std::fs::remove_dir_all(&root).unwrap();
    }
}

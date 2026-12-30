//! The places of the sidebar: the home folder and the user folders from
//! `~/.config/user-dirs.dirs`, all of them (wish of the user, 30.12.2026;
//! which there are says [`theme::ALL`]), the GTK bookmarks
//! (`~/.config/gtk-3.0/bookmarks`) and mounted removable drives under
//! `/run/media/$USER` (udisks2 is not there yet, plan section 3).

use niwoe_i18n::t;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use niwoe_ui::effect::Symbol;

use super::theme::{self, Theme};
use super::{patient, uri};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Home,
    /// One of the user's own folders.
    Own(Theme),
    Bookmark,
    Device,
    /// In the network (`shares.rs`).
    Share,
}

impl Kind {
    /// Its sign, the same in every sidebar.
    pub fn symbol(self) -> Symbol {
        match self {
            Kind::Home => Symbol::Home,
            Kind::Own(theme) => theme.symbol(),
            Kind::Bookmark => Symbol::Bookmark,
            Kind::Device => Symbol::Disk,
            Kind::Share => Symbol::NetworkWired,
        }
    }

    /// Always in the sidebar: a bookmark would only show it twice.
    pub fn fixed(self) -> bool {
        matches!(self, Kind::Home | Kind::Own(_))
    }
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
        label: t!("Home folder").into(),
        path: home.to_path_buf(),
        note: String::new(),
    }];
    let dirs = std::fs::read_to_string(config.join("user-dirs.dirs")).unwrap_or_default();
    for (theme, key, fallback) in theme::ALL {
        let path = user_dir(&dirs, key, home).unwrap_or_else(|| {
            let [german, english] = fallback.map(|name| home.join(name));
            if there(&german) {
                german
            } else {
                english
            }
        });
        // A user dir set to home itself means "none" (xdg-user-dirs).
        if path == home || !there(&path) {
            continue;
        }
        out.push(Place {
            kind: Kind::Own(theme),
            label: theme.label().into(),
            path,
            note: String::new(),
        });
    }
    let bookmarks = std::fs::read_to_string(config.join("gtk-3.0/bookmarks")).unwrap_or_default();
    let mut marked = bookmarks_of(&bookmarks);
    marked.retain(|mark| there(&mark.path) && !out.iter().any(|p| p.path == mark.path));
    out.extend(marked);
    out.extend(devices(mountinfo, user));
    out
}

/// A folder on a server that does not answer now is still a place.
fn there(path: &Path) -> bool {
    patient::is_dir(path) != Some(false)
}

pub use niwoe_mime::user_dirs::user_dir;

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

/// The bookmarks file `text` with `path` added at the end, or taken out
/// when it is there; `true` when it was added. Other lines stay as they
/// are.
pub fn toggle_bookmark(text: &str, path: &Path) -> (String, bool) {
    let marks = |line: &str| {
        let target = line.trim().split_once(' ').map_or(line.trim(), |(t, _)| t);
        uri::to_path(target).is_some_and(|p| p == path)
    };
    if text.lines().any(marks) {
        let mut out = String::with_capacity(text.len());
        for line in text.lines().filter(|l| !marks(l)) {
            out.push_str(line);
            out.push('\n');
        }
        return (out, false);
    }
    let mut out = text.to_owned();
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(&uri::from_path(path));
    out.push('\n');
    (out, true)
}

/// Add or take out the bookmark for `path` in `config`/gtk-3.0/bookmarks,
/// written to a new file and renamed over the old one.
pub fn store_bookmark(config: &Path, path: &Path) -> std::io::Result<bool> {
    change_bookmarks(config, |text| toggle_bookmark(text, path))
}

/// Write the bookmarks as `change` makes them of the old ones; one after
/// the other, so none is lost.
pub fn change_bookmarks<T>(
    config: &Path,
    change: impl FnOnce(&str) -> (String, T),
) -> std::io::Result<T> {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    let dir = config.join("gtk-3.0");
    let file = dir.join("bookmarks");
    let old = match std::fs::read_to_string(&file) {
        Ok(old) => old,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        // Not to be written over.
        Err(e) => return Err(e),
    };
    let (text, said) = change(&old);
    std::fs::create_dir_all(&dir)?;
    let tmp = dir.join("bookmarks.niwoe-neu");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, &file)?;
    Ok(said)
}

/// Mounted drives under `/run/media/<user>/` from `/proc/self/mountinfo`.
pub fn devices(mountinfo: &str, user: &str) -> Vec<Place> {
    let base = format!("/run/media/{user}/");
    mountinfo
        .lines()
        .filter_map(|line| {
            let point = niwoe_sys::mounts::unescape(line.split(' ').nth(4)?);
            point.into_os_string().into_string().ok()
        })
        .filter(|point| point.starts_with(&base) && point.len() > base.len())
        .map(|point| {
            let path = PathBuf::from(&point);
            Place {
                kind: Kind::Device,
                label: point[base.len()..].to_owned(),
                note: patient::ask(&path, capacity)
                    .flatten()
                    .map(super::format::size)
                    .unwrap_or_default(),
                path,
            }
        })
        .collect()
}

/// A file system's size in bytes.
fn capacity(path: &Path) -> Option<u64> {
    super::disk::space(path).map(|(size, _)| size)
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
    fn a_bookmark_is_added_and_taken_out_again() {
        let text = "file:///home/ed/Projekte Projekte\nsftp://nas/x\n";
        let (added, yes) = toggle_bookmark(text, Path::new("/home/ed/Mein Ordner"));
        assert!(yes);
        assert_eq!(added, format!("{text}file:///home/ed/Mein%20Ordner\n"));
        let (back, yes) = toggle_bookmark(&added, Path::new("/home/ed/Mein Ordner"));
        assert!(!yes);
        assert_eq!(back, text);
        let (gone, _) = toggle_bookmark(text, Path::new("/home/ed/Projekte"));
        assert_eq!(gone, "sftp://nas/x\n");
        assert_eq!(toggle_bookmark("", Path::new("/a")).0, "file:///a\n");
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
    fn every_own_folder_is_a_place_and_no_bookmark_shows_it_twice() {
        let root = std::env::temp_dir().join(format!("niwoe-places-{}", std::process::id()));
        let config = root.join("config");
        std::fs::create_dir_all(config.join("gtk-3.0")).unwrap();
        for (_, _, [german, _]) in theme::ALL {
            std::fs::create_dir_all(root.join(german)).unwrap();
        }
        std::fs::create_dir_all(root.join("Akten")).unwrap();
        let at = root.display();
        let marks = format!("file://{at}/Videos\nfile://{at}/Vorlagen\nfile://{at}/Akten\n");
        std::fs::write(config.join("gtk-3.0/bookmarks"), marks).unwrap();
        let kinds = |places: &[Place]| places.iter().map(|p| p.kind).collect::<Vec<_>>();
        let mut all = vec![Kind::Home];
        all.extend(theme::ALL.map(|(theme, ..)| Kind::Own(theme)));
        all.push(Kind::Bookmark);
        // Empty ones too.
        assert_eq!(kinds(&read(&root, &config, "nobody", "")), all);
        // One that is gone, and one set to "none".
        std::fs::remove_dir(root.join("Musik")).unwrap();
        std::fs::write(
            config.join("user-dirs.dirs"),
            "XDG_PUBLICSHARE_DIR=\"$HOME/\"\n",
        )
        .unwrap();
        all.retain(|k| !matches!(k, Kind::Own(Theme::Music | Theme::Public)));
        assert_eq!(kinds(&read(&root, &config, "nobody", "")), all);
        std::fs::remove_dir_all(&root).unwrap();
    }
}

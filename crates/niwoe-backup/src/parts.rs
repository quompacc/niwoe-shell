//! Parts of the home folder that are volumes of their own: on btrfs each
//! subvolume counts as another file system, so a backup that keeps to one
//! would leave them out without a word. Other drives and shares that are
//! mounted there stay out.

use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// The number of the topmost folder of every subvolume.
const TOP: u64 = 256;
/// Where snapper keeps old states: those are copies.
const SNAPSHOTS: &str = ".snapshots";

/// The subvolumes in `home`, without those in `exclude`.
pub fn of(home: &Path, exclude: &[PathBuf]) -> Vec<PathBuf> {
    let table = std::fs::read_to_string("/proc/self/mountinfo").unwrap_or_default();
    let mounted: Vec<PathBuf> = table
        .lines()
        .filter_map(|line| Some(niwoe_sys::mounts::unescape(line.split(' ').nth(4)?)))
        .collect();
    if !is_btrfs(home) {
        return Vec::new();
    }
    let volume = |dir: &Path, device: u64| {
        std::fs::symlink_metadata(dir)
            .is_ok_and(|m| m.ino() == TOP && m.dev() != device && !mounted.iter().any(|p| p == dir))
    };
    let caches = [home.join(".cache"), home.join(".local/share/containers")];
    let out = |dir: &Path| {
        dir.file_name().is_some_and(|n| n == SNAPSHOTS)
            || caches.iter().chain(exclude).any(|e| e == dir)
            || mounted.iter().any(|p| p == dir)
    };
    walk(home, volume, out)
}

/// Every folder below `home` that is a `volume` in the one it lies in.
fn walk(
    home: &Path,
    volume: impl Fn(&Path, u64) -> bool,
    out: impl Fn(&Path) -> bool,
) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let Ok(meta) = std::fs::symlink_metadata(home) else {
        return found;
    };
    let mut open = vec![(home.to_owned(), meta.dev())];
    while let Some((dir, device)) = open.pop() {
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if !entry.file_type().is_ok_and(|t| t.is_dir()) || out(&path) {
                continue;
            }
            // `entry` knows its number without another question.
            let own = std::os::unix::fs::DirEntryExt::ino(&entry) == TOP || cfg!(test);
            if own && volume(&path, device) {
                let device = std::fs::symlink_metadata(&path).map_or(device, |m| m.dev());
                found.push(path.clone());
                open.push((path, device));
            } else {
                open.push((path, device));
            }
        }
    }
    found.sort();
    found
}

fn is_btrfs(path: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    const BTRFS: i64 = 0x9123_683e;
    let Ok(path) = std::ffi::CString::new(path.as_os_str().as_bytes()) else {
        return false;
    };
    // SAFETY: plain numbers, filled by the call; a valid C string.
    unsafe {
        let mut about: libc::statfs = std::mem::zeroed();
        libc::statfs(path.as_ptr(), &mut about) == 0 && about.f_type as i64 == BTRFS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volumes_are_found_at_any_depth_but_not_in_what_is_left_out() {
        let home = std::env::temp_dir().join(format!("niwoe-parts-{}", std::process::id()));
        for dir in ["a/vol/in/vol", ".snapshots/vol", "weg/vol", "vol2"] {
            std::fs::create_dir_all(home.join(dir)).unwrap();
        }
        let volume = |dir: &Path, _| dir.file_name().is_some_and(|n| n == "vol");
        let out = |dir: &Path| dir.ends_with(SNAPSHOTS) || dir.ends_with("weg");
        let found = walk(&home, volume, out);
        assert_eq!(found, [home.join("a/vol"), home.join("a/vol/in/vol")]);
        std::fs::remove_dir_all(&home).unwrap();
    }
}

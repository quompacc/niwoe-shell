//! Read-only Btrfs snapshot of `/` before the system changes.
//!
//! Layout, chosen so a boot menu entry can be added later (niwoe-os, phase
//! 6): snapshots live in `/.snapshots` (on an installed NIWOE the subvolume
//! `@snapshots`), named `niwoe-YYYYMMDD-HHMMSS-<reason>` in UTC, so the name
//! sorts by time and tells why it was taken. Only names of exactly this
//! form are ever pruned; snapshots of other tools are left alone.
//!
//! The kernel does the work through two ioctls (create read-only snapshot,
//! destroy subvolume); no `btrfs` program is run.

use std::ffi::CString;
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub const PREFIX: &str = "niwoe-";
/// The newest snapshots kept. Weekly updates make this about a month back;
/// every snapshot pins the old files, so more costs real disk space.
pub const KEEP: usize = 5;
/// Kept while changes fail, so that good older ones survive some attempts.
pub const KEEP_AFTER_FAILURE: usize = 10;
/// Among the kept, at least this many from before updates: a few programs
/// from the store must not push all of those out.
const KEEP_UPDATES: usize = 3;
/// Below this much free space no snapshot is taken: the update then writes
/// new files while the snapshot still holds the old ones.
pub const MIN_FREE_BYTES: u64 = 1 << 30;

const BTRFS_SUPER_MAGIC: i64 = 0x9123_683E;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    Update,
    Install,
    Remove,
}

impl Reason {
    pub fn word(self) -> &'static str {
        match self {
            Reason::Update => "update",
            Reason::Install => "install",
            Reason::Remove => "remove",
        }
    }

    fn parse(word: &str) -> Option<Self> {
        [Reason::Update, Reason::Install, Reason::Remove]
            .into_iter()
            .find(|r| r.word() == word)
    }
}

/// Whether `/` can be snapshotted; `Err` names the file system.
pub fn support(root: &Path) -> Result<(), String> {
    let path = CString::new(root.as_os_str().as_encoded_bytes()).map_err(|e| e.to_string())?;
    // SAFETY: statfs writes into a zeroed struct we own.
    let mut st: libc::statfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statfs(path.as_ptr(), &mut st) } != 0 {
        return Err(io::Error::last_os_error().to_string());
    }
    #[allow(clippy::unnecessary_cast)]
    let magic = st.f_type as i64;
    if magic == BTRFS_SUPER_MAGIC {
        Ok(())
    } else {
        Err(fs_name(magic).to_string())
    }
}

fn fs_name(magic: i64) -> &'static str {
    match magic {
        0xEF53 => "ext4",
        0x5846_5342 => "xfs",
        0xF2F5_2010 => "f2fs",
        0x0102_1994 => "tmpfs",
        0x794C_7630 => "overlayfs",
        0x2FC1_2FC1 => "zfs",
        _ => "unbekannt",
    }
}

pub fn free_bytes(root: &Path) -> Option<u64> {
    let path = CString::new(root.as_os_str().as_encoded_bytes()).ok()?;
    // SAFETY: statvfs writes into a zeroed struct we own.
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    (unsafe { libc::statvfs(path.as_ptr(), &mut st) } == 0)
        .then(|| st.f_bavail as u64 * st.f_frsize as u64)
}

/// Whether `path` is a file system other than the one of `/`.
pub fn own_file_system(path: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    let device = |p: &Path| std::fs::metadata(p).map(|m| m.dev()).ok();
    matches!((device(path), device(Path::new("/"))), (Some(a), Some(b)) if a != b)
}

/// `niwoe-20261220-143005-update` for the given time (UTC).
pub fn name_for(time: SystemTime, reason: Reason) -> String {
    let secs = time
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let (y, m, d) = civil_from_days((secs / 86_400) as i64);
    let rest = secs % 86_400;
    format!(
        "{PREFIX}{y:04}{m:02}{d:02}-{:02}{:02}{:02}-{}",
        rest / 3600,
        rest / 60 % 60,
        rest % 60,
        reason.word()
    )
}

/// Days since 1970-01-01 → (year, month, day); Howard Hinnant's algorithm.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

/// True only for names this service made: prefix, 8 digits, 6 digits,
/// reason, and an optional `-2`… suffix for a second one in the same second.
pub fn is_ours(name: &str) -> bool {
    let Some(rest) = name.strip_prefix(PREFIX) else {
        return false;
    };
    let mut parts = rest.split('-');
    let date = parts.next().unwrap_or_default();
    let time = parts.next().unwrap_or_default();
    let reason = parts.next().unwrap_or_default();
    let extra = parts.next();
    date.len() == 8
        && date.bytes().all(|b| b.is_ascii_digit())
        && time.len() == 6
        && time.bytes().all(|b| b.is_ascii_digit())
        && Reason::parse(reason).is_some()
        && extra
            .is_none_or(|n| !n.is_empty() && n.len() <= 2 && n.bytes().all(|b| b.is_ascii_digit()))
        && parts.next().is_none()
}

/// The time part of one of our names, which sorts as text.
fn stamp(name: &str) -> &str {
    &name[..PREFIX.len() + 15]
}

/// The snapshots to delete so that `keep` of ours remain, oldest first.
/// `taken` (the one just made) is never among them, nor are the newest
/// [`KEEP_UPDATES`] from before updates. When another of ours
/// looks newer than `taken`, the clock is wrong now or was wrong then;
/// nothing is pruned (`Err` says so), as the names no longer tell which
/// snapshots are old.
pub fn to_prune(existing: &[String], keep: usize, taken: &str) -> Result<Vec<String>, String> {
    let mut ours: Vec<&String> = existing
        .iter()
        .filter(|n| is_ours(n) && n.as_str() != taken)
        .collect();
    if is_ours(taken) {
        if let Some(newer) = ours.iter().find(|n| stamp(n) > stamp(taken)) {
            return Err(format!(
                "Snapshot {newer} ist jünger als der eben angelegte – die Uhr stimmt nicht. \
                 Es wird kein alter Snapshot entfernt."
            ));
        }
    }
    ours.sort_by(|a, b| stamp(a).cmp(stamp(b)).then(a.cmp(b)));
    let others = keep.saturating_sub(1);
    let excess = ours.len().saturating_sub(others);
    let safe: Vec<&String> = ours
        .iter()
        .rev()
        .filter(|n| n[PREFIX.len() + 15..].starts_with("-update"))
        .take(KEEP_UPDATES.min(others))
        .copied()
        .collect();
    Ok(ours
        .into_iter()
        .filter(|n| !safe.contains(n))
        .take(excess)
        .cloned()
        .collect())
}

// ─── Kernel interface ────────────────────────────────────────────────────────

const BTRFS_IOCTL_MAGIC: u64 = 0x94;
const BTRFS_SUBVOL_RDONLY: u64 = 1 << 1;
const VOL_NAME_MAX_V2: usize = 4039;
const PATH_NAME_MAX: usize = 4087;

#[repr(C)]
struct VolArgsV2 {
    fd: i64,
    transid: u64,
    flags: u64,
    unused: [u64; 4],
    name: [u8; VOL_NAME_MAX_V2 + 1],
}

#[repr(C)]
struct VolArgs {
    fd: i64,
    name: [u8; PATH_NAME_MAX + 1],
}

const fn iow(nr: u64, size: usize) -> u64 {
    (1 << 30) | ((size as u64) << 16) | (BTRFS_IOCTL_MAGIC << 8) | nr
}
const SNAP_CREATE_V2: u64 = iow(23, std::mem::size_of::<VolArgsV2>());
const SNAP_DESTROY: u64 = iow(15, std::mem::size_of::<VolArgs>());

fn open_dir(path: &Path) -> io::Result<OwnedFd> {
    let c = CString::new(path.as_os_str().as_encoded_bytes())?;
    // SAFETY: plain open(2); the fd is owned right away.
    let fd = unsafe {
        libc::open(
            c.as_ptr(),
            libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC,
        )
    };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: fd was just returned by open and is not shared.
    Ok(unsafe { OwnedFd::from_raw_fd(fd) })
}

/// The snapshot directory: created 0700 when missing, must be a real
/// directory of the service's user (root) that nobody else can write to
/// (no link, nobody may plant names in it). Read and search rights for
/// others are taken away on the open directory: old programs in a snapshot
/// keep their setuid bit, and a user who could reach them could still run
/// a version whose hole the update has closed.
pub fn snapshot_dir(dir: &Path) -> io::Result<OwnedFd> {
    match std::fs::symlink_metadata(dir) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            use std::os::unix::fs::DirBuilderExt;
            std::fs::DirBuilder::new().mode(0o700).create(dir)?;
        }
        Err(e) => return Err(e),
        Ok(_) => {}
    }
    let fd = open_dir(dir)?;
    // SAFETY: fstat on our own fd.
    let mut st: libc::stat = unsafe { std::mem::zeroed() };
    if unsafe { libc::fstat(fd.as_raw_fd(), &mut st) } != 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: geteuid has no preconditions.
    if st.st_uid != unsafe { libc::geteuid() } || st.st_mode & 0o022 != 0 {
        return Err(io::Error::other(format!(
            "{} gehört nicht root oder ist für andere beschreibbar",
            dir.display()
        )));
    }
    if st.st_mode & 0o077 != 0 {
        // SAFETY: fchmod on the descriptor just checked, not on the path.
        if unsafe { libc::fchmod(fd.as_raw_fd(), 0o700) } != 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(fd)
}

/// Read-only snapshot of `source` as `dir/name`.
pub fn create(source: &Path, dir: &OwnedFd, name: &str) -> io::Result<()> {
    if name.len() > VOL_NAME_MAX_V2 || name.contains('/') || name.contains('\0') {
        return Err(io::Error::from(io::ErrorKind::InvalidInput));
    }
    let src = open_dir(source)?;
    let mut args = VolArgsV2 {
        fd: i64::from(src.as_raw_fd()),
        transid: 0,
        flags: BTRFS_SUBVOL_RDONLY,
        unused: [0; 4],
        name: [0; VOL_NAME_MAX_V2 + 1],
    };
    args.name[..name.len()].copy_from_slice(name.as_bytes());
    // SAFETY: the struct matches the kernel's btrfs_ioctl_vol_args_v2.
    let rc = unsafe { libc::ioctl(dir.as_raw_fd(), SNAP_CREATE_V2 as _, &mut args) };
    if rc < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Deletes the subvolume `dir/name`.
pub fn destroy(dir: &OwnedFd, name: &str) -> io::Result<()> {
    if name.len() > PATH_NAME_MAX || name.contains('/') || name.contains('\0') {
        return Err(io::Error::from(io::ErrorKind::InvalidInput));
    }
    let mut args = VolArgs {
        fd: 0,
        name: [0; PATH_NAME_MAX + 1],
    };
    args.name[..name.len()].copy_from_slice(name.as_bytes());
    // SAFETY: the struct matches the kernel's btrfs_ioctl_vol_args.
    let rc = unsafe { libc::ioctl(dir.as_raw_fd(), SNAP_DESTROY as _, &mut args) };
    if rc < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Takes the snapshot of `root` in `dir` and returns its name.
pub fn take_in(root: &Path, dir: &Path, reason: Reason, now: SystemTime) -> Result<String, String> {
    let fd = snapshot_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let base = name_for(now, reason);
    let mut name = base.clone();
    let mut n = 2;
    loop {
        match create(root, &fd, &name) {
            Ok(()) => return Ok(name),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists && n < 10 => {
                name = format!("{base}-{n}");
                n += 1;
            }
            Err(e) => return Err(e.to_string()),
        }
    }
}

/// Prunes ours in `dir` down to `keep`; one note per pruned (or
/// unprunable) snapshot.
pub fn prune_in(dir: &Path, keep: usize, taken: &str) -> Vec<String> {
    let fd = match snapshot_dir(dir) {
        Ok(fd) => fd,
        Err(e) => return vec![format!("{}: {e}", dir.display())],
    };
    match to_prune(&list(dir), keep, taken) {
        Ok(old) => old
            .into_iter()
            .map(|old| match destroy(&fd, &old) {
                Ok(()) => format!("Alter Snapshot entfernt: {old}"),
                Err(e) => format!("Alter Snapshot {old} nicht entfernt: {e}"),
            })
            .collect(),
        Err(note) => vec![note],
    }
}

/// Deletes the snapshot `taken`, only if the name is one of ours.
pub fn discard_in(dir: &Path, taken: &str) -> Result<(), String> {
    if !is_ours(taken) {
        return Err("fremder Name".into());
    }
    let fd = snapshot_dir(dir).map_err(|e| e.to_string())?;
    destroy(&fd, taken).map_err(|e| e.to_string())
}

pub fn list(dir: &Path) -> Vec<String> {
    std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .filter_map(|e| e.file_name().into_string().ok())
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn ioctl_numbers_match_the_kernel_headers() {
        assert_eq!(std::mem::size_of::<VolArgsV2>(), 4096);
        assert_eq!(std::mem::size_of::<VolArgs>(), 4096);
        assert_eq!(SNAP_CREATE_V2, 0x5000_9417);
        assert_eq!(SNAP_DESTROY, 0x5000_940F);
    }

    #[test]
    fn names_carry_utc_time_and_reason() {
        let t = UNIX_EPOCH + Duration::from_secs(1_797_777_005); // 2026-12-20 14:30:05 UTC
        assert_eq!(name_for(t, Reason::Update), "niwoe-20261220-143005-update");
        assert_eq!(
            name_for(UNIX_EPOCH, Reason::Install),
            "niwoe-19700101-000000-install"
        );
        let leap = UNIX_EPOCH + Duration::from_secs(1_709_164_800); // 2024-02-29
        assert_eq!(
            name_for(leap, Reason::Remove),
            "niwoe-20240229-000000-remove"
        );
        assert!(is_ours(&name_for(t, Reason::Remove)));
    }

    #[test]
    fn only_our_exact_names_count() {
        assert!(is_ours("niwoe-20261220-143005-update"));
        assert!(is_ours("niwoe-20261220-143005-update-2"));
        for other in [
            "niwoe-20261220-143005",
            "niwoe-2026122-143005-update",
            "niwoe-20261220-143005-backup",
            "niwoe-20261220-143005-update-",
            "niwoe-20261220-143005-update-x",
            "niwoe-20261220-143005-update-2-3",
            "snapper-1",
            "1",
            "@",
            "niwoe-",
        ] {
            assert!(!is_ours(other), "{other}");
        }
    }

    #[test]
    fn pruning_keeps_the_newest_of_ours_only() {
        let existing: Vec<String> = [
            "niwoe-20261201-100000-update",
            "niwoe-20261220-090000-install",
            "keep-me",
            "niwoe-20261105-100000-update",
            "niwoe-20261210-100000-remove",
            "niwoe-20261215-100000-update",
            "niwoe-20261218-100000-update",
            "niwoe-20261218-100000-update-2",
        ]
        .map(String::from)
        .to_vec();
        let taken = "niwoe-20261220-090000-install";
        assert_eq!(
            to_prune(&existing, KEEP, taken).unwrap(),
            vec![
                "niwoe-20261105-100000-update",
                "niwoe-20261201-100000-update"
            ]
        );
        assert!(to_prune(&existing, 50, taken).unwrap().is_empty());
        // The one just taken stays, whatever `keep` says.
        assert_eq!(to_prune(&existing, 0, taken).unwrap().len(), 6);
    }

    #[test]
    fn store_installs_do_not_push_out_the_update_snapshots() {
        let mut existing: Vec<String> = (1..=3)
            .map(|d| format!("niwoe-2026120{d}-100000-update"))
            .collect();
        for d in 10..=16 {
            let taken = format!("niwoe-202612{d}-100000-install");
            existing.push(taken.clone());
            let old = to_prune(&existing, KEEP, &taken).unwrap();
            existing.retain(|n| !old.contains(n));
        }
        assert_eq!(
            existing,
            [
                "niwoe-20261201-100000-update",
                "niwoe-20261202-100000-update",
                "niwoe-20261203-100000-update",
                "niwoe-20261215-100000-install",
                "niwoe-20261216-100000-install",
            ]
        );
    }

    #[test]
    fn a_wrong_clock_prunes_nothing() {
        let existing: Vec<String> = [
            "niwoe-20261218-100000-update",
            "niwoe-20261219-100000-update",
            "niwoe-20261220-100000-update",
            "niwoe-20261221-100000-update",
            "niwoe-20261222-100000-update",
            "niwoe-20000101-000005-update",
        ]
        .map(String::from)
        .to_vec();
        // The clock went back to 2000: the new snapshot looks oldest.
        let note = to_prune(&existing, KEEP, "niwoe-20000101-000005-update").unwrap_err();
        assert!(note.contains("Uhr"), "{note}");
    }

    #[test]
    fn the_snapshot_directory_is_closed_to_others() {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let root = std::env::temp_dir().join(format!("niwoe-snapdir-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        // Missing: created 0700.
        snapshot_dir(&root.join("new")).unwrap();
        assert_eq!(
            std::fs::metadata(root.join("new")).unwrap().mode() & 0o777,
            0o700
        );
        // 0755 from an earlier setup: closed to 0700.
        let open = root.join("open");
        std::fs::create_dir(&open).unwrap();
        std::fs::set_permissions(&open, std::fs::Permissions::from_mode(0o755)).unwrap();
        snapshot_dir(&open).unwrap();
        assert_eq!(std::fs::metadata(&open).unwrap().mode() & 0o777, 0o700);
        // Writable for others: refused, not repaired.
        let shared = root.join("shared");
        std::fs::create_dir(&shared).unwrap();
        std::fs::set_permissions(&shared, std::fs::Permissions::from_mode(0o777)).unwrap();
        assert!(snapshot_dir(&shared).is_err());
        // A link: refused.
        std::os::unix::fs::symlink(&open, root.join("link")).unwrap();
        assert!(snapshot_dir(&root.join("link")).is_err());
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// Needs root and a Btrfs mount: `NIWOE_PKGD_BTRFS_TEST=/mnt/x`
    /// (a scratch file system, e.g. on a loop file). Run with `--ignored`.
    #[test]
    #[ignore]
    fn real_btrfs_snapshots_on_a_scratch_file_system() {
        let Some(mount) = std::env::var_os("NIWOE_PKGD_BTRFS_TEST") else {
            return;
        };
        let mount = Path::new(&mount);
        support(mount).expect("the test mount is Btrfs");
        std::fs::write(mount.join("etc-file"), b"before").unwrap();
        let dir = mount.join(".snapshots");
        let start = UNIX_EPOCH + Duration::from_secs(1_797_777_005);
        let mut names = Vec::new();
        for i in 0..7u64 {
            let name = take_in(
                mount,
                &dir,
                Reason::Update,
                start + Duration::from_secs(i * 60),
            )
            .unwrap();
            println!("{name} {:?}", prune_in(&dir, KEEP, &name));
            names.push(name);
        }
        // Same second again: a suffix, not a failure.
        let twin = take_in(
            mount,
            &dir,
            Reason::Update,
            start + Duration::from_secs(6 * 60),
        )
        .unwrap();
        assert_eq!(twin, format!("{}-2", names[6]));
        prune_in(&dir, KEEP, &twin);
        let mut left: Vec<String> = list(&dir).into_iter().filter(|n| is_ours(n)).collect();
        left.sort();
        assert_eq!(left.len(), KEEP);
        assert!(!left.contains(&names[0]) && !left.contains(&names[2]));
        // Read-only, and it holds the state of its time.
        let snap = dir.join(&names[6]);
        assert_eq!(std::fs::read(snap.join("etc-file")).unwrap(), b"before");
        let err = std::fs::write(snap.join("new"), b"x").unwrap_err();
        assert_eq!(err.raw_os_error(), Some(libc::EROFS));
        // A foreign snapshot in the same place is never pruned.
        let fd = snapshot_dir(&dir).unwrap();
        create(mount, &fd, "other-tool-1").unwrap();
        let last = take_in(
            mount,
            &dir,
            Reason::Install,
            start + Duration::from_secs(3600),
        )
        .unwrap();
        prune_in(&dir, KEEP, &last);
        assert!(discard_in(&dir, "other-tool-1").is_err());
        discard_in(&dir, &last).unwrap();
        assert!(!list(&dir).contains(&last));
        assert!(list(&dir).contains(&"other-tool-1".to_string()));
        for name in list(&dir) {
            destroy(&fd, &name).unwrap();
        }
        assert!(list(&dir).is_empty());
    }

    #[test]
    fn the_test_machine_root_is_some_file_system() {
        // Only checks that the call works; the type depends on the host.
        let _ = support(Path::new("/"));
        assert!(free_bytes(Path::new("/")).is_some());
        assert!(support(Path::new("/does/not/exist")).is_err());
    }
}

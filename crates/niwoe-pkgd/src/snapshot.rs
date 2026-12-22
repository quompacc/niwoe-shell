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

/// Seconds since 1970 from one of our names; the reverse of [`name_for`].
pub fn time_of(name: &str) -> Option<i64> {
    if !is_ours(name) {
        return None;
    }
    let part = |from: usize, len: usize| -> i64 {
        name[PREFIX.len() + from..][..len].parse().unwrap_or(0)
    };
    // SAFETY: timegm reads a tm we own; every field is set or zero.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    tm.tm_year = part(0, 4) as i32 - 1900;
    tm.tm_mon = part(4, 2) as i32 - 1;
    tm.tm_mday = part(6, 2) as i32;
    tm.tm_hour = part(9, 2) as i32;
    tm.tm_min = part(11, 2) as i32;
    tm.tm_sec = part(13, 2) as i32;
    Some(unsafe { libc::timegm(&mut tm) })
}

/// The local time of one of our names, "22.12.2026, 13:28": for polkit's
/// question.
pub fn local_time(name: &str) -> Option<String> {
    let secs: libc::time_t = time_of(name)?;
    // SAFETY: localtime_r writes into a zeroed tm we own.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    if unsafe { libc::localtime_r(&secs, &mut tm) }.is_null() {
        return None;
    }
    Some(format!(
        "{:02}.{:02}.{:04}, {:02}:{:02}",
        tm.tm_mday,
        tm.tm_mon + 1,
        tm.tm_year + 1900,
        tm.tm_hour,
        tm.tm_min
    ))
}

/// Our snapshots in `dir`, newest first. Empty when there is no `dir`.
pub fn list_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| is_ours(name))
        .collect();
    names.sort_by(|a, b| stamp(b).cmp(stamp(a)).then(b.cmp(a)));
    names
}

/// Whether the running system was set aside by `niwoe-rollback`: it runs
/// from `@vorher-…` until the restart, and what is changed in it is lost.
/// `mountinfo` is `/proc/self/mountinfo`.
pub fn set_aside(mountinfo: &str) -> bool {
    mountinfo
        .lines()
        .filter_map(|line| {
            let mut fields = line.split(' ').skip(3);
            Some((fields.next()?, fields.next()?))
        })
        .rfind(|(_, mounted)| *mounted == "/")
        .is_some_and(|(root, _)| root.starts_with("/@vorher-"))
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
#[path = "snapshot_tests.rs"]
mod tests;

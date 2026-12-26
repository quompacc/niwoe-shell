//! Where a backup can go: drives and shares the user has open, or any
//! folder. And how one that is away is opened again.

use niwoe_sys::mounts;
use std::ffi::CString;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The folder a new backup gets inside the place that was chosen.
pub const FOLDER: &str = "NIWOE-Sicherung";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Drive,
    Share,
    Folder,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub kind: Kind,
    pub path: PathBuf,
    pub name: String,
    /// Bytes; `None` when it does not say.
    pub free: Option<u64>,
    /// Plugged in but not mounted: `path` is the device, for [`open`].
    pub closed: bool,
    /// Tells it from another of the same name; empty when there is none.
    pub detail: String,
}

/// Free bytes for this user at `path`; servers that do not know say 0 of 0.
pub fn free(path: &Path) -> Option<u64> {
    let path = CString::new(path.as_os_str().as_bytes()).ok()?;
    // SAFETY: statvfs writes into a zeroed struct we own.
    unsafe {
        let mut fs = std::mem::zeroed::<libc::statvfs>();
        (libc::statvfs(path.as_ptr(), &mut fs) == 0 && fs.f_blocks > 0)
            .then(|| fs.f_bavail * fs.f_frsize)
    }
}

/// Removable drives and network folders from the mount table.
fn mounted(table: &str) -> Vec<(Kind, PathBuf)> {
    table
        .lines()
        .filter_map(|line| {
            let mut words = line.split(' ');
            let (path, kind) = (words.nth(1)?, words.next()?);
            let options = words.next()?;
            let path = mounts::unescape(path);
            let writable = options.split(',').any(|o| o == "rw");
            let kind = if mounts::is_network(kind) {
                Kind::Share
            } else if path.starts_with("/run/media") || path.starts_with("/media") {
                Kind::Drive
            } else {
                return None;
            };
            writable.then_some((kind, path))
        })
        .collect()
}

/// The user's open shares (Thunar and others mount them here).
fn shares_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR").map(|dir| Path::new(&dir).join("gvfs"))
}

/// A share or a drive by the name people know: "ablage auf nas".
pub fn name(path: &Path) -> String {
    let last = |p: &Path| {
        p.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| p.display().to_string())
    };
    match share(path) {
        Some((share, _)) => {
            let place = share.folder.as_deref().unwrap_or(&share.host);
            if place == share.host {
                place.to_string()
            } else {
                format!("{place} ({})", share.host)
            }
        }
        None => last(path),
    }
}

/// What people know a target by: its drive or share, not our folder there.
pub fn target_name(target: &Path) -> String {
    let place = target
        .parent()
        .filter(|dir| dir.ends_with(FOLDER))
        .and_then(Path::parent);
    name(place.unwrap_or(target))
}

/// May block on a dead server; call it on a worker.
pub fn list() -> Vec<Place> {
    let table = std::fs::read_to_string("/proc/self/mounts").unwrap_or_default();
    let mut found = mounted(&table);
    if let Some(entries) = shares_dir().and_then(|d| std::fs::read_dir(d).ok()) {
        found.extend(
            entries
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| share(path).is_some())
                .map(|path| (Kind::Share, path)),
        );
    }
    // Something mounted over itself is listed twice.
    let mut seen = std::collections::HashSet::new();
    found.retain(|(_, path)| seen.insert(path.clone()));
    let mut places: Vec<Place> = found
        .into_iter()
        .map(|(kind, path)| Place {
            kind,
            name: name(&path),
            free: free(&path),
            path,
            closed: false,
            detail: String::new(),
        })
        .chain(closed_drives())
        .collect();
    tell_apart(&mut places);
    places
}

/// The same share can be open twice, for two accounts or from fstab.
fn tell_apart(places: &mut [Place]) {
    let names: Vec<String> = places.iter().map(|p| p.name.clone()).collect();
    for place in places {
        if names.iter().filter(|name| **name == place.name).count() > 1 {
            place.detail = share(&place.path)
                .map_or_else(|| place.path.display().to_string(), |(s, _)| s.address());
        }
    }
}

/// USB drives with a file system that nothing has mounted.
fn closed_drives() -> Vec<Place> {
    Command::new("lsblk")
        .args(["--json", "--list", "--output"])
        .arg("PATH,LABEL,FSTYPE,RO,MOUNTPOINT,SIZE")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()
        .and_then(|out| read_closed(&out.stdout, on_usb))
        .unwrap_or_default()
}

/// Whether a disk or partition hangs on USB, by its way through the
/// kernel's devices. lsblk's own HOTPLUG says no even for some of these.
fn on_usb(device: &Path) -> bool {
    device
        .file_name()
        .and_then(|name| std::fs::canonicalize(Path::new("/sys/class/block").join(name)).ok())
        .is_some_and(|way| {
            way.components()
                .any(|part| part.as_os_str().as_bytes().starts_with(b"usb"))
        })
}

fn read_closed(json: &[u8], on_usb: impl Fn(&Path) -> bool) -> Option<Vec<Place>> {
    #[derive(serde::Deserialize)]
    struct Table {
        blockdevices: Vec<Device>,
    }
    #[derive(serde::Deserialize)]
    struct Device {
        path: PathBuf,
        label: Option<String>,
        fstype: Option<String>,
        ro: bool,
        mountpoint: Option<String>,
        size: String,
    }
    // Encrypted ones ask for a password: the file manager opens those.
    const NOT_FILES: [&str; 5] = ["crypto_LUKS", "swap", "LVM2_member", "iso9660", "udf"];
    let table: Table = serde_json::from_slice(json).ok()?;
    let usable = |device: &Device| {
        let kind = device.fstype.as_deref().unwrap_or_default();
        !device.ro
            && device.mountpoint.is_none()
            && !kind.is_empty()
            && !NOT_FILES.contains(&kind)
            && on_usb(&device.path)
    };
    let places = table.blockdevices.into_iter().filter(usable);
    Some(
        places
            .map(|device| Place {
                kind: Kind::Drive,
                name: device.label.unwrap_or(device.size),
                path: device.path,
                free: None,
                closed: true,
                detail: String::new(),
            })
            .collect(),
    )
}

/// Mounts a closed drive for this user; gives where its files are.
pub fn open(place: &Place) -> Option<PathBuf> {
    if !place.closed {
        return Some(place.path.clone());
    }
    let done = Command::new("timeout")
        .args(["30", "udisksctl", "mount", "--no-user-interaction", "-b"])
        .arg(&place.path)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success());
    if !done {
        return None;
    }
    let table = std::fs::read_to_string("/proc/self/mounts").ok()?;
    let device = std::fs::canonicalize(&place.path).ok()?;
    mount_of(&table, &device)
}

fn mount_of(table: &str, device: &Path) -> Option<PathBuf> {
    table.lines().find_map(|line| {
        let (from, rest) = line.split_once(' ')?;
        let to = rest.split(' ').next()?;
        (mounts::unescape(from) == device).then(|| mounts::unescape(to))
    })
}

/// What a folder below `$XDG_RUNTIME_DIR/gvfs` stands for.
struct Share {
    scheme: &'static str,
    host: String,
    port: Option<String>,
    user: Option<String>,
    folder: Option<String>,
}

/// The share of a path and the path of its root.
fn share(path: &Path) -> Option<(Share, PathBuf)> {
    let mut root = PathBuf::new();
    let mut parts = path.components();
    let entry = loop {
        let part = parts.next()?;
        root.push(part);
        if part.as_os_str() == "gvfs" {
            let entry = parts.next()?;
            root.push(entry);
            break entry.as_os_str().to_str()?;
        }
    };
    let (kind, values) = entry.split_once(':')?;
    let scheme = match kind {
        "smb-share" => "smb",
        "sftp" => "sftp",
        _ => return None,
    };
    let value = |key: &str| {
        values
            .split(',')
            .find_map(|pair| pair.strip_prefix(key)?.strip_prefix('='))
            .map(str::to_string)
    };
    let share = Share {
        scheme,
        host: value("server").or_else(|| value("host"))?,
        port: value("port"),
        user: value("user"),
        folder: value("share"),
    };
    Some((share, root))
}

impl Share {
    fn address(&self) -> String {
        let user = self.user.as_ref().map(|u| format!("{u}@"));
        let port = self.port.as_ref().map(|p| format!(":{p}"));
        format!(
            "{}://{}{}{}/{}",
            self.scheme,
            user.unwrap_or_default(),
            self.host,
            port.unwrap_or_default(),
            self.folder.as_deref().unwrap_or_default()
        )
    }
}

/// Opens the place of `target` when it is closed: a share with the password
/// in the keyring, a drive that is plugged in but not mounted. Asks nothing.
pub fn reopen(target: &Path) {
    let quiet = |command: &mut Command| {
        let _ = command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    };
    if let Some((share, root)) = share(target) {
        if !root.exists() {
            quiet(Command::new("timeout").args(["30", "gio", "mount", &share.address()]));
        }
    } else if let Some(device) = closed_device(target) {
        quiet(
            Command::new("timeout")
                .args(["30", "udisksctl", "mount", "--no-user-interaction", "-b"])
                .arg(device),
        );
    }
}

/// `Archiv` of `/run/media/mara/Archiv/…`, if that is not mounted.
fn drive_label(target: &Path) -> Option<&str> {
    let mut parts = target.strip_prefix("/run/media").ok()?.components();
    let label = parts.nth(1)?.as_os_str().to_str()?;
    (!target.exists()).then_some(label)
}

/// A label as udev names its link: "Mein Archiv" is `Mein\x20Archiv`.
fn link_name(label: &str) -> String {
    let mut name = String::with_capacity(label.len());
    for c in label.chars() {
        if c.is_ascii() && !c.is_ascii_alphanumeric() && !"#+-.:=@_".contains(c) {
            name.push_str(&format!("\\x{:02x}", c as u32));
        } else {
            name.push(c);
        }
    }
    name
}

/// The link to the plugged-in drive of `target` while it is not mounted.
/// udisks names the folder by the label, or by the number without one.
fn closed_device(target: &Path) -> Option<PathBuf> {
    let name = link_name(drive_label(target)?);
    ["by-label", "by-uuid"]
        .iter()
        .map(|kind| Path::new("/dev/disk").join(kind).join(&name))
        .find(|link| link.exists())
}

/// Whether the drive of `target` was plugged in after `since` and waits to
/// be opened. Cheap: it asks the kernel's list, no drive and no server.
pub fn came_back(target: &Path, since: i64) -> bool {
    use std::os::unix::fs::MetadataExt;
    closed_device(target)
        .and_then(|link| link.symlink_metadata().ok())
        .is_some_and(|link| link.ctime() >= since)
}

/// Whether `folder` is restic's own.
pub fn is_repository(folder: &Path) -> bool {
    folder.join("config").is_file() && folder.join("keys").is_dir()
}

/// The backups in a chosen folder: itself, or those NIWOE put there.
pub fn repositories(folder: &Path) -> Vec<PathBuf> {
    if is_repository(folder) {
        return vec![folder.to_path_buf()];
    }
    let inside = |dir: PathBuf| {
        let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| is_repository(path))
            .collect();
        found.sort();
        found
    };
    let mut found = inside(folder.join(FOLDER));
    if found.is_empty() {
        found = inside(folder.to_path_buf());
    }
    if found.is_empty() {
        // `Backups/computer` in a share that was chosen as a whole. Folders
        // only, and not without end: each one is a question to the server.
        found = std::fs::read_dir(folder)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|entry| !entry.file_name().as_bytes().starts_with(b"."))
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
            .take(200)
            .flat_map(|entry| inside(entry.path()))
            .collect();
        found.sort();
    }
    found
}

/// Where a new backup of this account goes in a chosen place; one folder
/// per account and machine, so they can share a drive.
pub fn new_target(place: &Path, user: &str, host: &str) -> PathBuf {
    let base = if place.file_name().is_some_and(|n| n == FOLDER) {
        place.to_path_buf()
    } else {
        place.join(FOLDER)
    };
    base.join(format!("{user}-{host}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drives_and_network_folders_come_from_the_mount_table() {
        let table = "/dev/sda2 / btrfs rw,noatime 0 0\n\
            /dev/sdb1 /run/media/mara/Mein\\040Archiv exfat rw,nosuid 0 0\n\
            /dev/sr0 /run/media/mara/CD iso9660 ro 0 0\n\
            //nas/dateien /mnt/nas cifs rw,relatime 0 0\n\
            gvfsd-fuse /run/user/1000/gvfs fuse.gvfsd-fuse rw 0 0\n";
        assert_eq!(
            mounted(table),
            [
                (Kind::Drive, PathBuf::from("/run/media/mara/Mein Archiv")),
                (Kind::Share, PathBuf::from("/mnt/nas")),
            ]
        );
    }

    #[test]
    fn a_closed_usb_drive_is_offered_and_found_once_it_is_open() {
        let json = br#"{"blockdevices":[
            {"path":"/dev/sda","label":null,"fstype":null,"ro":false,"mountpoint":null,"size":"2T"},
            {"path":"/dev/sda1","label":"Archiv","fstype":"ext4","ro":false,"mountpoint":null,"size":"2T"},
            {"path":"/dev/sda2","label":null,"fstype":"vfat","ro":false,"mountpoint":null,"size":"8G"},
            {"path":"/dev/sdb1","label":"zu","fstype":"crypto_LUKS","ro":false,"mountpoint":null,"size":"8G"},
            {"path":"/dev/sdc1","label":"offen","fstype":"ext4","ro":false,"mountpoint":"/x","size":"8G"},
            {"path":"/dev/nvme0n1p1","label":"EFI","fstype":"vfat","ro":false,"mountpoint":null,"size":"1G"}]}"#;
        let found = read_closed(json, |device| {
            device.starts_with("/dev/sda1")
                || device.starts_with("/dev/sda2")
                || device.starts_with("/dev/sdb1")
        })
        .unwrap();
        let names: Vec<&str> = found.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["Archiv", "8G"]);
        let table = "/dev/sda1 /run/media/mara/Mein\\040Archiv ext4 rw 0 0\n";
        assert_eq!(
            mount_of(table, Path::new("/dev/sda1")),
            Some("/run/media/mara/Mein Archiv".into())
        );
        assert_eq!(mount_of(table, Path::new("/dev/sda2")), None);
    }

    #[test]
    fn a_share_is_opened_again_by_its_address() {
        let path = Path::new("/run/user/1000/gvfs/smb-share:port=1445,server=nas,share=ablage/a/b");
        let (found, root) = share(path).unwrap();
        assert_eq!(found.address(), "smb://nas:1445/ablage");
        assert!(root.ends_with("smb-share:port=1445,server=nas,share=ablage"));
        assert_eq!(name(&root), "ablage (nas)");
        let sftp = Path::new("/run/user/1000/gvfs/sftp:host=nas,user=mara/srv");
        assert_eq!(share(sftp).unwrap().0.address(), "sftp://mara@nas/");
        assert!(share(Path::new("/run/user/1000/gvfs/mtp:host=x")).is_none());
        assert!(share(Path::new("/mnt/nas/ablage")).is_none());
    }

    #[test]
    fn places_of_the_same_name_say_how_they_differ() {
        let place = |path: &str| Place {
            kind: Kind::Share,
            path: path.into(),
            name: name(Path::new(path)),
            free: None,
            closed: false,
            detail: String::new(),
        };
        let mut places = [
            place("/run/user/1/gvfs/smb-share:server=nas,share=ablage"),
            place("/run/user/1/gvfs/smb-share:server=nas,share=ablage,user=mara"),
            place("/mnt/ablage"),
        ];
        tell_apart(&mut places);
        let details = places.map(|p| p.detail);
        assert_eq!(details, ["smb://nas/ablage", "smb://mara@nas/ablage", ""]);
    }

    #[test]
    fn each_account_has_its_folder() {
        let new = new_target(Path::new("/m"), "mara", "pc");
        assert_eq!(new, Path::new("/m/NIWOE-Sicherung/mara-pc"));
        let again = new_target(Path::new("/m/NIWOE-Sicherung"), "mara", "pc");
        assert_eq!(new, again);
        assert_eq!(
            target_name(Path::new("/m/Archiv/NIWOE-Sicherung/x")),
            "Archiv"
        );
        assert_eq!(target_name(Path::new("/m/Archiv/restic")), "restic");
        assert_eq!(
            drive_label(Path::new("/run/media/nobody/Archiv/NIWOE-Sicherung")).unwrap(),
            "Archiv"
        );
        assert_eq!(link_name("Mein Grün_1"), r"Mein\x20Grün_1");
    }

    #[test]
    fn a_backup_deeper_in_a_share_is_found() {
        let share = std::env::temp_dir().join(format!("niwoe-deeper-{}", std::process::id()));
        let repo = share.join("Backups/computer");
        std::fs::create_dir_all(repo.join("keys")).unwrap();
        std::fs::create_dir_all(share.join("Bilder/2026/keys")).unwrap();
        std::fs::write(repo.join("config"), b"x").unwrap();
        assert_eq!(repositories(&share), std::slice::from_ref(&repo));
        assert_eq!(
            repositories(&share.join("Backups")),
            std::slice::from_ref(&repo)
        );
        assert_eq!(repositories(&repo), std::slice::from_ref(&repo));
        assert!(repositories(&share.join("Bilder")).is_empty());
        std::fs::remove_dir_all(&share).unwrap();
    }
}

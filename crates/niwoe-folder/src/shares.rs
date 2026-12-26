//! What is open in the network: shares and phones the file manager opened
//! (gvfs, below `$XDG_RUNTIME_DIR/gvfs`) and mounted network folders.
//! Only names are read here; a server that is gone must not hold up the
//! dialog.

use std::path::{Path, PathBuf};

use niwoe_sys::mounts;

use super::places::{Kind, Place};

/// The mounted network folders of `mountinfo`, then what gvfs has open.
pub fn read(mountinfo: &str, gvfs: Option<&Path>) -> Vec<Place> {
    let mut out: Vec<Place> = mountinfo.lines().filter_map(mounted).collect();
    let names = |dir: &Path| -> Vec<PathBuf> {
        let entries = std::fs::read_dir(dir).into_iter().flatten().flatten();
        entries.map(|entry| entry.path()).collect()
    };
    let names = gvfs.and_then(|dir| super::patient::ask(dir, names));
    let mut open: Vec<Place> = names.into_iter().flatten().filter_map(opened).collect();
    open.sort_by(|a, b| a.label.cmp(&b.label));
    out.extend(open);
    out
}

/// The open share `path` lies in, by the name people know, and its folder:
/// gvfs calls that `smb-share:server=nas,share=ablage`.
pub fn root(path: &Path) -> Option<(String, &Path)> {
    let root = path
        .ancestors()
        .find(|dir| dir.parent().is_some_and(|above| above.ends_with("gvfs")))?;
    Some((opened(root.to_path_buf())?.label, root))
}

fn mounted(line: &str) -> Option<Place> {
    let (mount, system) = line.split_once(" - ")?;
    let kind = system.split(' ').next()?;
    if !mounts::is_network(kind) {
        return None;
    }
    let path = mounts::unescape(mount.split(' ').nth(4)?);
    let label = path.file_name()?.to_string_lossy().into_owned();
    Some(place(Kind::Share, label, path))
}

/// `smb-share:server=nas,share=ablage` is "ablage (nas)".
fn opened(path: PathBuf) -> Option<Place> {
    let (scheme, values) = path.file_name()?.to_str()?.split_once(':')?;
    let value = |key: &str| {
        values
            .split(',')
            .find_map(|pair| pair.strip_prefix(key)?.strip_prefix('='))
    };
    let host = value("server").or_else(|| value("host"))?;
    let (kind, label) = match (scheme, value("share")) {
        ("mtp" | "gphoto2" | "afc", _) => (Kind::Device, host.replace('_', " ")),
        (_, Some(share)) => (Kind::Share, format!("{share} ({host})")),
        _ => (Kind::Share, host.to_owned()),
    };
    Some(place(kind, label, path))
}

fn place(kind: Kind, label: String, path: PathBuf) -> Place {
    Place {
        kind,
        label,
        path,
        note: String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn network_folders_come_from_the_mount_table() {
        let info = "36 25 0:32 / /mnt/nas/Meine\\040Ablage rw shared:1 - cifs //nas/a rw\n\
                    38 25 0:34 / /home rw - ext4 /dev/sda2 rw\n";
        let found = read(info, None);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].kind, Kind::Share);
        assert_eq!(found[0].label, "Meine Ablage");
        assert_eq!(found[0].path, PathBuf::from("/mnt/nas/Meine Ablage"));
    }

    #[test]
    fn open_shares_and_phones_have_names_people_know() {
        let of = |name: &str| {
            let found = opened(Path::new("/run/user/1000/gvfs").join(name))?;
            Some((found.kind, found.label))
        };
        assert_eq!(
            of("smb-share:server=nas,share=ablage"),
            Some((Kind::Share, "ablage (nas)".into()))
        );
        assert_eq!(
            of("sftp:host=nas,user=mara"),
            Some((Kind::Share, "nas".into()))
        );
        assert_eq!(
            of("mtp:host=Fairphone_5"),
            Some((Kind::Device, "Fairphone 5".into()))
        );
        assert_eq!(of("something"), None);
        let share = Path::new("/run/user/1000/gvfs/smb-share:server=nas,share=ablage");
        let named = Some(("ablage (nas)".to_owned(), share));
        assert_eq!(root(share), named);
        assert_eq!(root(&share.join("Backups/pc")), named);
        assert_eq!(root(Path::new("/home/ed/gvfs/x")), None);
    }
}

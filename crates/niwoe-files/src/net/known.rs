//! Shares that are always at the left: those of the fstab, and those the
//! user keeps (in the GTK bookmarks, so other programs know them too).

use std::path::{Path, PathBuf};

use niwoe_folder::places::{Kind, Place};

use super::{parse, Address, Server};

/// A share that need not be connected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Known {
    pub label: String,
    pub address: Address,
    /// Where the system mounts it, if it does.
    pub folder: Option<PathBuf>,
    /// Put there by the user, who can take it away again.
    pub own: bool,
}

impl Known {
    /// Whether it is what is open at `path`.
    pub fn is_at(&self, path: &Path) -> bool {
        match &self.address {
            _ if self.folder.as_deref() == Some(path) => true,
            Address::Server(server) => is_open(path, server),
            _ => false,
        }
    }
}

/// Those of the fstab and the bookmarks.
pub fn read(config: &Path) -> Vec<Known> {
    let fstab = std::fs::read_to_string("/etc/fstab").unwrap_or_default();
    let marks = std::fs::read_to_string(config.join("gtk-3.0/bookmarks")).unwrap_or_default();
    let mut out = of_fstab(&fstab);
    for known in of_bookmarks(&marks) {
        if !out.iter().any(|k| k.address == known.address) {
            out.push(known);
        }
    }
    out
}

fn of_fstab(text: &str) -> Vec<Known> {
    text.lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let (what, folder, kind) = (fields.next()?, fields.next()?, fields.next()?);
            let options = fields.next().unwrap_or_default();
            let folder = PathBuf::from(folder.replace("\\040", " "));
            let mut set = options.split(',');
            let by_users = set.any(|o| matches!(o, "user" | "users"));
            let address = match kind {
                "cifs" | "smb3" | "nfs" | "nfs4" if by_users => Address::Fstab(folder.clone()),
                // Only root may mount it: the user connects to the same
                // share, without any right.
                "cifs" | "smb3" => {
                    let mut address = parse(&what.replace("\\040", " "))?;
                    if let Address::Server(server) = &mut address {
                        let name = |o: &str| {
                            let name = o.strip_prefix("username=");
                            name.or_else(|| o.strip_prefix("user=")).map(str::to_owned)
                        };
                        server.user = options.split(',').find_map(name).unwrap_or_default();
                    }
                    address
                }
                _ => return None,
            };
            Some(Known {
                label: folder.file_name()?.to_string_lossy().into_owned(),
                address,
                folder: Some(folder),
                own: false,
            })
        })
        .collect()
}

fn of_bookmarks(text: &str) -> Vec<Known> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            let (target, label) = line.split_once(' ').unwrap_or((line, ""));
            if target.starts_with("file:") || !target.contains("://") {
                return None;
            }
            let address = parse(target)?;
            let label = match label.trim() {
                "" => address.label(),
                label => label.to_owned(),
            };
            Some(Known {
                label,
                address,
                folder: None,
                own: true,
            })
        })
        .collect()
}

/// Keep `address` in the bookmarks as `label`, or take it out.
pub fn keep(config: &Path, address: &Address, label: &str, on: bool) -> std::io::Result<()> {
    let dir = config.join("gtk-3.0");
    let file = dir.join("bookmarks");
    let old = std::fs::read_to_string(&file).unwrap_or_default();
    let is_it = |line: &str| {
        let target = line.trim().split(' ').next().unwrap_or_default();
        !target.starts_with("file:") && parse(target).as_ref() == Some(address)
    };
    let mut text = String::with_capacity(old.len() + 64);
    for line in old.lines().filter(|l| !is_it(l)) {
        text.push_str(line);
        text.push('\n');
    }
    if on {
        text.push_str(&address.text());
        if label != address.label() {
            text.push(' ');
            text.push_str(label);
        }
        text.push('\n');
    }
    std::fs::create_dir_all(&dir)?;
    let tmp = dir.join("bookmarks.niwoe-neu");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, &file)
}

/// Add the known shares to the places: one that is open keeps its own
/// name, one that is not gets its address for a path.
pub fn join(places: &mut Vec<Place>, known: &[Known]) {
    for share in known {
        let open = places.iter_mut().find(|p| share.is_at(&p.path));
        match open {
            Some(place) => place.label.clone_from(&share.label),
            None => places.push(Place {
                kind: Kind::Share,
                label: share.label.clone(),
                path: share.address.path(),
                note: String::new(),
            }),
        }
    }
}

/// Whether gvfs has `server` open at `path`
/// (`…/gvfs/smb-share:server=nas,share=fotos`).
fn is_open(path: &Path, server: &Server) -> bool {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let Some((kind, values)) = name.split_once(':') else {
        return false;
    };
    let has = |key: &str, value: &str| {
        let value = format!("{key}={}", value.to_lowercase());
        values.to_lowercase().split(',').any(|v| v == value)
    };
    path.parent().is_some_and(|p| p.ends_with("gvfs"))
        && match server.ssh {
            true => kind == "sftp" && has("host", &server.host),
            false => {
                kind == "smb-share" && has("server", &server.host) && has("share", &server.share)
            }
        }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FSTAB: &str = "\
# //alt/weg /mnt/weg cifs x 0 0
UUID=1 / btrfs defaults 0 0
//192.0.2.10/ablage /mnt/server/ablage cifs credentials=/etc/x,uid=1000,noauto 0 0
//nas/fotos /mnt/fotos cifs users,noauto 0 0
nas:/srv /mnt/srv nfs noauto 0 0
";

    #[test]
    fn shares_of_the_fstab_are_known_by_the_name_of_their_folder() {
        let known = of_fstab(FSTAB);
        let texts: Vec<(String, String)> = known
            .iter()
            .map(|k| (k.label.clone(), k.address.text()))
            .collect();
        let pair = |a: &str, b: &str| (a.to_owned(), b.to_owned());
        assert_eq!(
            texts,
            [
                pair("ablage", "smb://192.0.2.10/ablage"),
                pair("fotos", "fstab:///mnt/fotos")
            ]
        );
    }

    #[test]
    fn an_open_share_is_not_listed_twice() {
        let known = of_fstab(FSTAB);
        let place = |path: &str| Place {
            kind: Kind::Share,
            label: "x".into(),
            path: path.into(),
            note: String::new(),
        };
        let mut none = Vec::new();
        join(&mut none, &known);
        assert_eq!(none.len(), 2);
        let mut open = vec![
            place("/run/user/1000/gvfs/smb-share:server=192.0.2.10,share=ablage"),
            place("/mnt/fotos"),
        ];
        join(&mut open, &known);
        let labels: Vec<&str> = open.iter().map(|p| p.label.as_str()).collect();
        assert_eq!(labels, ["ablage", "fotos"]);
    }

    #[test]
    fn a_kept_server_stands_beside_the_other_bookmarks() {
        let dir = std::env::temp_dir().join(format!("niwoe-known-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("gtk-3.0")).unwrap();
        let file = dir.join("gtk-3.0/bookmarks");
        std::fs::write(&file, "file:///srv Daten\n").unwrap();
        let address = parse("nas/fotos").unwrap();
        for _ in 0..2 {
            keep(&dir, &address, "Meine Fotos", true).unwrap();
        }
        let text = std::fs::read_to_string(&file).unwrap();
        assert_eq!(text, "file:///srv Daten\nsmb://nas/fotos Meine Fotos\n");
        assert_eq!(of_bookmarks(&text)[0].label, "Meine Fotos");
        keep(&dir, &address, "", false).unwrap();
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            "file:///srv Daten\n"
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}

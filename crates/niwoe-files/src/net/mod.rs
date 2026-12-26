//! Places that have to be connected first: servers and their shares, phones,
//! drives. All without any right of its own.
//! Connections are gvfs's (as the user, passwords in the keyring), or
//! `mount` where the fstab lets users do it.

pub mod devices;
pub mod disks;
pub mod find;
pub mod gvfs;
pub mod known;

use std::path::{Path, PathBuf};

/// Where something in the network is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Address {
    Server(Server),
    /// A folder of the fstab the user may mount.
    Fstab(PathBuf),
    /// A phone or camera, by gvfs's address without its last slash
    /// (`afc://<id>`, `mtp://<name>`).
    Device(String),
    /// A drive by its node (`/dev/sdb1`).
    Disk(PathBuf),
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Server {
    /// SSH instead of a Windows share.
    pub ssh: bool,
    pub user: String,
    pub host: String,
    pub port: Option<u16>,
    /// Of a Windows server; without one its shares are listed.
    pub share: String,
    /// Within the share or the server.
    pub path: String,
}

const FSTAB: &str = "fstab://";
const DISK: &str = "disk://";
const PHONES: [&str; 3] = ["afc", "mtp", "gphoto2"];

/// Where "Durchsuchen" lists the servers.
pub const AROUND: &str = "network://";

/// Whether `dir` is a list of servers or shares and no folder.
pub fn is_list(dir: &Path) -> bool {
    dir.to_str() == Some(AROUND) || server_of(dir).is_some()
}

/// The server whose shares `dir` lists.
pub fn server_of(dir: &Path) -> Option<Server> {
    match of_path(dir)? {
        Address::Server(s) if !s.ssh && s.share.is_empty() => Some(s),
        _ => None,
    }
}

/// The address of something plugged in, as gvfs writes it.
pub fn device(root: &str) -> Option<Address> {
    let (scheme, host) = root.trim_end_matches('/').split_once("://")?;
    let ok = PHONES.contains(&scheme) && !host.is_empty() && !host.contains('/');
    ok.then(|| Address::Device(format!("{scheme}://{host}")))
}

/// `text` as typed: `smb://nas/fotos`, `\\nas\fotos`, `sftp://mara@werk`,
/// or only a name, which is a Windows server.
pub fn parse(text: &str) -> Option<Address> {
    let text = text.trim();
    if let Some(folder) = text.strip_prefix(FSTAB) {
        return Some(Address::Fstab(folder.into()));
    }
    if let Some(node) = text.strip_prefix(DISK) {
        return Some(Address::Disk(node.into()));
    }
    if let Some(device) = device(text) {
        return Some(device);
    }
    let slashes = text.replace('\\', "/");
    let (scheme, rest) = match slashes.split_once("://") {
        Some((scheme, rest)) => (scheme.to_lowercase(), rest),
        None => ("smb".to_owned(), slashes.trim_start_matches('/')),
    };
    let ssh = match scheme.as_str() {
        "smb" | "cifs" => false,
        "sftp" | "ssh" => true,
        _ => return None,
    };
    let (place, path) = rest.split_once('/').unwrap_or((rest, ""));
    let (user, host) = place.rsplit_once('@').unwrap_or(("", place));
    // A password in the address is not taken over: it would stay in the
    // bookmarks and in sight. The server asks for it.
    let user = user.split(':').next().unwrap_or_default();
    let (host, port) = match host.rsplit_once(':') {
        Some((h, p)) if !h.contains(':') || h.ends_with(']') => (h, Some(p.parse().ok()?)),
        _ => (host, None),
    };
    let word = |c: char| c.is_alphanumeric() || "-_.:[]%".contains(c);
    if host.is_empty() || host.starts_with('-') || !host.chars().all(word) {
        return None;
    }
    let path = decoded(path)?;
    let path = path.trim_end_matches('/');
    let (share, path) = match (ssh, path.split_once('/')) {
        (true, _) => ("", path),
        (false, Some((share, path))) => (share, path),
        (false, None) => (path, ""),
    };
    if path.split('/').any(|part| part == "..") {
        return None;
    }
    Some(Address::Server(Server {
        ssh,
        user: decoded(user)?,
        host: host.to_lowercase(),
        port,
        share: share.to_owned(),
        path: path.to_owned(),
    }))
}

/// What the path of a place or entry stands for, if it is none of the disk.
pub fn of_path(path: &Path) -> Option<Address> {
    path.to_str().filter(|p| p.contains("://")).and_then(parse)
}

/// The server gvfs has open at `path`
/// (`…/gvfs/smb-share:server=nas,share=fotos,user=mara`).
pub fn of_open(path: &Path) -> Option<Address> {
    let name = path.file_name()?.to_str()?;
    let (kind, values) = name.split_once(':')?;
    let value = |key: &str| {
        let mut values = values.split(',');
        let value = values.find_map(|v| v.strip_prefix(key)?.strip_prefix('='));
        value.and_then(decoded)
    };
    let ssh = match kind {
        "smb-share" => false,
        "sftp" => true,
        _ => return None,
    };
    path.parent().filter(|p| p.ends_with("gvfs"))?;
    Some(Address::Server(Server {
        ssh,
        user: value("user").unwrap_or_default(),
        host: value(if ssh { "host" } else { "server" })?,
        port: value("port").and_then(|p| p.parse().ok()),
        share: value("share").unwrap_or_default(),
        path: String::new(),
    }))
}

impl Address {
    pub fn text(&self) -> String {
        match self {
            Address::Fstab(folder) => format!("{FSTAB}{}", folder.display()),
            Address::Disk(node) => format!("{DISK}{}", node.display()),
            Address::Device(root) => root.clone(),
            Address::Server(s) => {
                let mut out = String::from(if s.ssh { "sftp://" } else { "smb://" });
                if !s.user.is_empty() {
                    encode(&mut out, &s.user, "");
                    out.push('@');
                }
                out.push_str(&s.host);
                if let Some(port) = s.port {
                    out.push_str(&format!(":{port}"));
                }
                for part in [&s.share, &s.path] {
                    if !part.is_empty() {
                        out.push('/');
                        encode(&mut out, part, "/");
                    }
                }
                out
            }
        }
    }

    /// What it is called at the left.
    pub fn label(&self) -> String {
        let last = |p: &str| p.rsplit('/').next().unwrap_or_default().to_owned();
        match self {
            Address::Fstab(at) | Address::Disk(at) => last(&at.to_string_lossy()),
            Address::Device(_) => self.device_parts().1.replace('_', " "),
            Address::Server(s) => match (s.path.is_empty(), s.share.is_empty()) {
                (false, _) => format!("{} ({})", last(&s.path), s.host),
                (true, false) => format!("{} ({})", s.share, s.host),
                (true, true) => s.host.clone(),
            },
        }
    }

    pub fn path(&self) -> PathBuf {
        self.text().into()
    }

    /// Scheme and host of a device.
    pub fn device_parts(&self) -> (&str, String) {
        let Address::Device(root) = self else {
            return ("", String::new());
        };
        let (scheme, host) = root.split_once("://").unwrap_or_default();
        let host = match scheme {
            "afc" => host.split(':').next().unwrap_or(host),
            _ => host,
        };
        (scheme, decoded(host).unwrap_or_default())
    }

    /// The port of an iPhone's address: its photos have none.
    pub fn port(&self) -> Option<u16> {
        let Address::Device(root) = self else {
            return None;
        };
        let (_, port) = root.strip_prefix("afc://")?.split_once(':')?;
        port.parse().ok().filter(|p| *p > 1)
    }
}

fn encode(out: &mut String, text: &str, also: &str) {
    for &b in text.as_bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) || also.as_bytes().contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
}

fn decoded(text: &str) -> Option<String> {
    let mut out = Vec::with_capacity(text.len());
    let mut bytes = text.bytes();
    while let Some(b) = bytes.next() {
        if b != b'%' {
            out.push(b);
            continue;
        }
        // A lone sign is one: typed names have no escapes.
        let two = [bytes.next(), bytes.next()];
        match two {
            [Some(a), Some(c)] if a.is_ascii_hexdigit() && c.is_ascii_hexdigit() => {
                let digits = [a, c];
                let digits = std::str::from_utf8(&digits).ok()?;
                out.push(u8::from_str_radix(digits, 16).ok()?);
            }
            _ => {
                out.push(b'%');
                out.extend(two.into_iter().flatten());
            }
        }
    }
    String::from_utf8(out).ok().filter(|s| !s.contains('\0'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_understood_as_people_type_them() {
        for (typed, text) in [
            (
                "smb://NAS/Meine%20Fotos/2026/",
                "smb://nas/Meine%20Fotos/2026",
            ),
            (r"\\nas\fotos", "smb://nas/fotos"),
            ("nas", "smb://nas"),
            ("192.0.2.10/ablage", "smb://192.0.2.10/ablage"),
            ("sftp://mara@werk:2222/srv", "sftp://mara@werk:2222/srv"),
            ("fstab:///mnt/nas/a b", "fstab:///mnt/nas/a b"),
        ] {
            let address = parse(typed).unwrap();
            assert_eq!(address.text(), text);
            assert_eq!(parse(&address.text()), Some(address));
        }
        for wrong in [
            "",
            "http://a/b",
            "smb://",
            "smb://-o/x",
            "smb://a b/c",
            "smb://a/b/../c",
        ] {
            assert_eq!(parse(wrong), None, "{wrong}");
        }
        assert_eq!(of_path(Path::new("/mnt/nas")), None);
        let open = "/run/user/1/gvfs/smb-share:server=nas,share=meine%20fotos,user=mara";
        let open = of_open(Path::new(open)).unwrap();
        assert_eq!(open.text(), "smb://mara@nas/meine%20fotos");
        assert_eq!(of_open(Path::new("/mnt/nas/sftp:host=x")), None);
        // A password is not kept.
        let address = parse("smb://mara:geheim@nas/fotos").unwrap();
        assert_eq!(address.text(), "smb://mara@nas/fotos");
        assert_eq!(parse("nas/fotos").unwrap().label(), "fotos (nas)");
    }
}

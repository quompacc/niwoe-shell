//! Connecting over gvfs, asked on the session bus. It asks back for name
//! and password; the answers never touch a command line, and the keyring
//! keeps them when the user wants it.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use niwoe_i18n::t;
use tokio::sync::oneshot;
use zbus::zvariant::{ObjectPath, OwnedObjectPath, OwnedValue, Value};

use super::{Address, Server};
use crate::ops::Secret;

const DAEMON: &str = "org.gtk.vfs.Daemon";
const TRACKER: &str = "/org/gtk/vfs/mounttracker";
const TRACKER_FACE: &str = "org.gtk.vfs.MountTracker";
const OURS: &str = "/org/niwoe/Files/Mount";

/// What gvfs asks for (GAskPasswordFlags).
const SAVING: u32 = 8;
const ANONYMOUS: u32 = 16;
/// Its ways to keep a password (GPasswordSave).
const NEVER: u32 = 0;
const FOR_GOOD: u32 = 2;

/// Name and password for a server.
#[derive(Debug, Clone, PartialEq)]
pub struct Login {
    pub user: String,
    pub password: Secret,
    pub guest: bool,
    pub keep: bool,
}

/// What has to be asked on the way.
pub enum Ask {
    Login {
        user: String,
        /// The last answer did not fit.
        wrong: bool,
        can_keep: bool,
        guest: bool,
        reply: oneshot::Sender<Option<Login>>,
    },
    /// A question whether to go on, such as an unknown SSH key or a phone
    /// that has to be unlocked first.
    Choose {
        text: String,
        reply: oneshot::Sender<bool>,
    },
    /// The passphrase of an encrypted drive.
    Unlock {
        wrong: bool,
        reply: oneshot::Sender<Option<Secret>>,
    },
}

pub type Asker = Box<dyn Fn(Ask) + Send + Sync>;

/// The object gvfs asks back at.
struct Operation {
    ask: Asker,
    asked: Mutex<bool>,
    /// The user gave up: that is no failure to tell.
    gone: Arc<AtomicBool>,
}

type Password = (bool, bool, String, String, String, bool, u32);

#[zbus::interface(name = "org.gtk.vfs.MountOperation")]
impl Operation {
    async fn ask_password(
        &self,
        _message: String,
        user: String,
        domain: String,
        flags: u32,
    ) -> Password {
        let wrong = self
            .asked
            .lock()
            .map(|mut asked| std::mem::replace(&mut *asked, true))
            .unwrap_or(false);
        let (reply, answer) = oneshot::channel();
        (self.ask)(Ask::Login {
            user,
            wrong,
            can_keep: flags & SAVING != 0,
            guest: flags & ANONYMOUS != 0,
            reply,
        });
        let empty = String::new;
        match answer.await.ok().flatten() {
            None => {
                self.gone.store(true, Ordering::Relaxed);
                (true, true, empty(), empty(), empty(), false, NEVER)
            }
            Some(login) => {
                // "FIRMA\mara" names the domain as well.
                let (domain, user) = match login.user.split_once('\\') {
                    Some((domain, user)) => (domain.to_owned(), user.to_owned()),
                    None => (domain, login.user),
                };
                let save = if login.keep { FOR_GOOD } else { NEVER };
                (
                    true,
                    false,
                    login.password.0,
                    user,
                    domain,
                    login.guest,
                    save,
                )
            }
        }
    }

    async fn ask_question(&self, message: String, _choices: Vec<String>) -> (bool, bool, u32) {
        let (reply, answer) = oneshot::channel();
        (self.ask)(Ask::Choose {
            text: message,
            reply,
        });
        // The first answer is always the one that goes on.
        let on = answer.await.unwrap_or(false);
        if !on {
            self.gone.store(true, Ordering::Relaxed);
        }
        (true, !on, 0)
    }

    async fn show_processes(
        &self,
        _message: String,
        _choices: Vec<String>,
        _processes: Vec<i32>,
    ) -> (bool, bool, u32) {
        (true, true, 0)
    }

    async fn show_unmount_progress(&self, _message: String, _time: i64, _bytes: i64) {}

    async fn aborted(&self) {}
}

/// Bytes ended by a zero, as gvfs writes its texts.
fn bytes(text: &str) -> Vec<u8> {
    let mut out = text.as_bytes().to_vec();
    out.push(0);
    out
}

/// How gvfs names a place: its keys, all as text.
fn spec(address: &Address) -> Vec<(&'static str, String)> {
    let server = match address {
        Address::Server(server) => server,
        Address::Device(_) => {
            let (scheme, host) = address.device_parts();
            let mut keys = vec![("type", scheme.to_owned()), ("host", host)];
            keys.extend(address.port().map(|p| ("port", p.to_string())));
            return keys;
        }
        _ => return Vec::new(),
    };
    let host = server.host.clone();
    let mut keys = match (server.ssh, server.share.is_empty()) {
        (true, _) => vec![("type", "sftp".to_owned()), ("host", host)],
        (false, true) => vec![("type", "smb-server".to_owned()), ("server", host)],
        (false, false) => vec![
            ("type", "smb-share".to_owned()),
            ("server", host),
            ("share", server.share.to_lowercase()),
        ],
    };
    if !server.user.is_empty() {
        keys.push(("user", server.user.clone()));
    }
    keys.extend(server.port.map(|p| ("port", p.to_string())));
    keys
}

/// A mount as gvfs lists it.
type Mounted = (
    String,
    OwnedObjectPath,
    String,
    String,
    String,
    String,
    String,
    String,
    bool,
    Vec<u8>,
    (Vec<u8>, HashMap<String, OwnedValue>),
    Vec<u8>,
);

async fn mounts(bus: &zbus::Connection) -> zbus::Result<Vec<Mounted>> {
    let answer = bus
        .call_method(
            Some(DAEMON),
            TRACKER,
            Some(TRACKER_FACE),
            "ListMounts2",
            &(false,),
        )
        .await?;
    answer.body().deserialize()
}

fn text_of(value: &[u8]) -> String {
    let end = value.iter().position(|b| *b == 0).unwrap_or(value.len());
    String::from_utf8_lossy(&value[..end]).into_owned()
}

fn is_it(mounted: &Mounted, wanted: &[(&'static str, String)]) -> bool {
    let (_, keys) = &mounted.10;
    let value = |key: &str| {
        let value = keys.get(key).and_then(|v| v.try_clone().ok());
        let value = value.and_then(|v| Vec::<u8>::try_from(v).ok());
        value.map(|v| text_of(&v)).unwrap_or_default()
    };
    // An iPhone's photos and its apps differ only in the port.
    let apps = |port: String| port.parse().is_ok_and(|p: u16| p > 1);
    let phone = value("type") != "afc" || {
        let port = wanted.iter().find(|(key, _)| *key == "port");
        apps(value("port")) == port.is_some()
    };
    phone && wanted.iter().all(|(key, text)| value(key) == *text)
}

/// Connect; the folder it is at then, if it is one of the disk (the list of
/// a server's shares is not). An empty reason: the user gave up.
pub async fn connect(address: &Address, ask: Asker) -> Result<Option<PathBuf>, String> {
    let gone = Arc::new(AtomicBool::new(false));
    let wanted = spec(address);
    let run = async {
        let bus = zbus::Connection::session().await?;
        let folder = |all: &[Mounted]| {
            let found = all.iter().find(|m| is_it(m, &wanted))?;
            Some(PathBuf::from(text_of(&found.9)))
        };
        if let Some(open) = folder(&mounts(&bus).await?) {
            return Ok(Some(open));
        }
        let operation = Operation {
            ask,
            asked: Mutex::new(false),
            gone: Arc::clone(&gone),
        };
        bus.object_server().at(OURS, operation).await?;
        let name = bus.unique_name().map(ToString::to_string);
        let source = (name.unwrap_or_default(), ObjectPath::try_from(OURS)?);
        let keys = wanted.iter().map(|(k, v)| (*k, Value::from(bytes(v))));
        let keys: HashMap<&str, Value> = keys.collect();
        let place = (bytes("/"), keys);
        let to = Some(TRACKER_FACE);
        let done = bus
            .call_method(Some(DAEMON), TRACKER, to, "MountLocation", &(place, source))
            .await;
        // Another window may have been quicker: what counts is whether it
        // is there.
        match (folder(&mounts(&bus).await?), done) {
            (Some(open), _) => Ok(Some(open)),
            (None, Err(e)) => Err(e),
            (None, Ok(_)) => Ok(None),
        }
    };
    let result: zbus::Result<Option<PathBuf>> = run.await;
    let listing = matches!(address, Address::Server(s) if s.share.is_empty() && !s.ssh);
    match result {
        Ok(Some(_)) if listing => Ok(None),
        Ok(Some(root)) if !root.as_os_str().is_empty() => Ok(Some(inside(root, address))),
        Ok(_) => Err(t!("The connection is there, but its files cannot be shown.").into()),
        Err(_) if gone.load(Ordering::Relaxed) => Err(String::new()),
        Err(e) => Err(said(&e)),
    }
}

/// The folder meant below the root of a connection.
fn inside(root: PathBuf, address: &Address) -> PathBuf {
    match address {
        Address::Server(server) if !server.path.is_empty() => root.join(&server.path),
        // On an iPhone people look for their photos and videos.
        Address::Device(_) if address.device_parts().0 == "afc" && address.port().is_none() => {
            let photos = root.join("DCIM");
            if photos.is_dir() {
                photos
            } else {
                root
            }
        }
        _ => root,
    }
}

/// gvfs explains itself in the user's language.
pub fn said(e: &zbus::Error) -> String {
    match e {
        zbus::Error::MethodError(name, Some(text), _) => {
            tracing::info!("gvfs: {name}: {text}");
            text.clone()
        }
        e => e.to_string(),
    }
}

/// Let go of what is open at `folder` (`…/gvfs/<name>`).
pub async fn disconnect(folder: PathBuf) -> Result<(), String> {
    let run = async {
        let bus = zbus::Connection::session().await?;
        let all = mounts(&bus).await?;
        let Some(open) = all
            .iter()
            .find(|m| text_of(&m.9) == folder.to_string_lossy())
        else {
            return Ok(());
        };
        let none = ObjectPath::try_from("/")?;
        bus.call_method(
            Some(open.0.as_str()),
            open.1.as_str(),
            Some("org.gtk.vfs.Mount"),
            "Unmount",
            &("", none, 0u32),
        )
        .await?;
        Ok(())
    };
    let done: zbus::Result<()> = run.await;
    done.map_err(|e| said(&e))
}

/// The shares of a connected server, without the hidden ones.
pub fn shares(server: &Server) -> Result<Vec<Address>, String> {
    let root = Address::Server(server.clone()).text() + "/";
    let out = std::process::Command::new("gio")
        .args(["list", "-u", "-a", "standard::target-uri", &root])
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        let text = String::from_utf8_lossy(&out.stderr);
        let last = text.trim().rsplit(": ").next().unwrap_or_default();
        return Err(last.to_owned());
    }
    Ok(listed(&String::from_utf8_lossy(&out.stdout), server))
}

fn listed(text: &str, server: &Server) -> Vec<Address> {
    let shares = text.lines().filter_map(|line| {
        // Its own name for a share is not the one people know.
        let (_, uri) = line.split_once("standard::target-uri=")?;
        let uri = uri.trim();
        let name = uri.trim_end_matches('/').rsplit('/').next()?;
        let name = super::decoded(name)?;
        (!name.is_empty() && !name.ends_with('$')).then(|| {
            Address::Server(Server {
                share: name,
                ..server.clone()
            })
        })
    });
    shares.collect()
}

/// Run `mount` or `umount` on a folder of the fstab, as its line allows
/// the user.
pub fn fstab(program: &str, folder: &std::path::Path) -> Result<(), String> {
    let out = std::process::Command::new(program)
        .arg("--")
        .arg(folder)
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        return Ok(());
    }
    Err(String::from_utf8_lossy(&out.stderr).trim().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shares_are_read_and_hidden_ones_left_out() {
        let server = Server {
            host: "nas".into(),
            ..Server::default()
        };
        let text = "smb://nas/._Fotos\t0\t(mountable)\tstandard::target-uri=smb://nas/Fotos\n\
                    smb://nas/._M\t0\t(mountable)\tstandard::target-uri=smb://nas/Meine%20Musik\n\
                    smb://nas/._I\t0\t(mountable)\tstandard::target-uri=smb://nas/IPC$\n";
        let found = listed(text, &server);
        let texts: Vec<String> = found.iter().map(Address::text).collect();
        assert_eq!(texts, ["smb://nas/Fotos", "smb://nas/Meine%20Musik"]);
    }

    #[test]
    fn a_server_is_named_as_gvfs_wants_it() {
        let server = Server {
            host: "nas".into(),
            share: "Fotos".into(),
            user: "mara".into(),
            ..Server::default()
        };
        let keys = spec(&Address::Server(server));
        let text = |v: &str| v.to_owned();
        assert_eq!(keys[2], ("share", text("fotos")));
        assert_eq!(keys[3], ("user", text("mara")));
        let phone = super::super::device("afc://00-1F:3/").unwrap();
        let all = [("type", "afc"), ("host", "00-1F"), ("port", "3")];
        assert_eq!(spec(&phone), all.map(|(k, v)| (k, text(v))));
    }
}

//! Who can log in, and who logged in last.
//!
//! The list comes from `/etc/passwd`: accounts in the range of normal
//! users (`UID_MIN`..`UID_MAX` from `/etc/login.defs`, else 1000..60000)
//! with a login shell (listed in `/etc/shells` when that exists, never
//! `nologin` or `false`). Every file is read with a size limit.
//!
//! The last user is remembered by name only, in a file of the greeter's
//! own cache directory (mode 0600), as tuigreet's `--remember` did.

use std::fs::{File, OpenOptions};
use std::io::{self, Read};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use niwoe_sys::account::full_name;

/// Most users the login offers; more is not a desktop.
pub const MAX_USERS: usize = 64;
/// Largest `/etc/passwd`, `/etc/login.defs` or `/etc/shells` read.
const MAX_FILE: u64 = 1 << 20;
/// Longest user name kept (Linux allows 32 bytes).
const MAX_NAME: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UidRange {
    pub min: u32,
    pub max: u32,
}

impl Default for UidRange {
    fn default() -> Self {
        UidRange {
            min: 1000,
            max: 60000,
        }
    }
}

/// `UID_MIN` and `UID_MAX` from the text of `/etc/login.defs`.
pub fn uid_range(login_defs: &str) -> UidRange {
    let mut range = UidRange::default();
    for line in login_defs.lines() {
        let mut words = line.split_whitespace();
        let (Some(key), Some(value)) = (words.next(), words.next()) else {
            continue;
        };
        match (key, value.parse::<u32>()) {
            ("UID_MIN", Ok(v)) => range.min = v,
            ("UID_MAX", Ok(v)) => range.max = v,
            _ => {}
        }
    }
    range
}

/// The shells of `/etc/shells`.
pub fn shells(text: &str) -> Vec<&str> {
    text.lines()
        .map(str::trim)
        .filter(|l| l.starts_with('/'))
        .collect()
}

/// A name as a login takes it: short, no blanks or control characters, no
/// leading dash.
pub fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_NAME
        && !name.starts_with('-')
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | '$'))
}

/// The login names in `passwd` (its text), in file order.
#[cfg(test)]
pub fn parse(passwd: &str, range: UidRange, shells: Option<&[&str]>) -> Vec<String> {
    accounts(passwd, range, shells)
        .into_iter()
        .map(|account| account.name)
        .collect()
}

/// Someone who can log in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct User {
    /// The login name, for greetd and the memory.
    pub name: String,
    pub uid: u32,
    /// What the card shows: the full name, else the login name.
    pub shown: String,
}

/// The people in `passwd`, in file order.
pub fn accounts(passwd: &str, range: UidRange, shells: Option<&[&str]>) -> Vec<User> {
    let mut users: Vec<User> = Vec::new();
    for line in passwd.lines() {
        let fields: Vec<&str> = line.split(':').collect();
        let [name, _, uid, _, gecos, _, shell] = fields[..] else {
            continue;
        };
        let Ok(uid) = uid.parse::<u32>() else {
            continue;
        };
        let refused = shell.is_empty()
            || shell.ends_with("/nologin")
            || shell.ends_with("/false")
            || shells.is_some_and(|list| !list.contains(&shell));
        if uid < range.min || uid > range.max || refused || !valid_name(name) {
            continue;
        }
        if !users.iter().any(|u| u.name == name) {
            users.push(User {
                name: name.to_string(),
                uid,
                shown: full_name(gecos).unwrap_or_else(|| name.to_string()),
            });
        }
        if users.len() == MAX_USERS {
            break;
        }
    }
    tell_apart(&mut users);
    users
}

/// Two people with one name, or a full name that is another's login name:
/// those get their login name behind it, so nobody types a password into
/// the wrong account.
fn tell_apart(users: &mut [User]) {
    let same = |a: &str, b: &str| a.to_lowercase() == b.to_lowercase();
    let unclear: Vec<bool> = users
        .iter()
        .map(|user| {
            users.iter().any(|other| {
                other.name != user.name
                    && (same(&other.shown, &user.shown) || same(&other.name, &user.shown))
            })
        })
        .collect();
    for (user, unclear) in users.iter_mut().zip(unclear) {
        if unclear {
            user.shown = format!("{} ({})", user.shown, user.name);
        }
    }
}

/// Read `path` as text, at most [`MAX_FILE`] bytes.
fn read_limited(path: &Path) -> io::Result<String> {
    let mut text = String::new();
    File::open(path)?.take(MAX_FILE).read_to_string(&mut text)?;
    Ok(text)
}

/// The users of this system.
pub fn read() -> Vec<User> {
    let passwd = match read_limited(Path::new("/etc/passwd")) {
        Ok(text) => text,
        Err(error) => {
            tracing::error!("/etc/passwd: {error}");
            return Vec::new();
        }
    };
    let range = read_limited(Path::new("/etc/login.defs"))
        .map(|text| uid_range(&text))
        .unwrap_or_default();
    let shells_text = read_limited(Path::new("/etc/shells")).ok();
    let list = shells_text.as_deref().map(shells);
    accounts(&passwd, range, list.as_deref())
}

/// The kernel's id of this boot.
fn current_boot() -> Option<String> {
    std::fs::read_to_string("/proc/sys/kernel/random/boot_id")
        .ok()
        .map(|boot| boot.trim().to_string())
}

/// The file that remembers the last user.
#[derive(Debug, Clone)]
pub struct Memory {
    path: Option<PathBuf>,
}

impl Memory {
    /// `$NIWOE_GREETER_CACHE/last-user`, else
    /// `/var/cache/niwoe-greeter/last-user` (owned by the greeter user,
    /// mode 0700, set up by the package). `None` forgets nothing and
    /// remembers nothing (the preview).
    pub fn system() -> Memory {
        let dir = std::env::var_os("NIWOE_GREETER_CACHE")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| PathBuf::from("/var/cache/niwoe-greeter"));
        Memory::at(Some(dir.join("last-user")))
    }

    pub fn at(path: Option<PathBuf>) -> Memory {
        Memory { path }
    }

    /// The remembered name, if it is still one of `users`.
    pub fn recall(&self, users: &[String]) -> Option<String> {
        let path = self.path.as_ref()?;
        let mut text = String::new();
        OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
            .open(path)
            .ok()?
            .take(MAX_NAME as u64 + 1)
            .read_to_string(&mut text)
            .ok()?;
        let name = text.trim();
        users.iter().find(|u| *u == name).cloned()
    }

    /// A file beside `last-user` in the same private directory.
    pub fn path_beside(&self, name: &str) -> Option<PathBuf> {
        self.path.as_ref().map(|p| p.with_file_name(name))
    }

    /// Whether a login screen was already shown since the machine started;
    /// only reads.
    pub fn boot_known(&self) -> bool {
        let (Some(path), Some(boot)) = (self.path_beside("boot-id"), current_boot()) else {
            return false;
        };
        let mut seen = String::new();
        OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
            .open(&path)
            .and_then(|file| file.take(64).read_to_string(&mut seen))
            .is_ok_and(|_| seen.trim() == boot)
    }

    /// Whether this is the first login screen since the machine started
    /// (the boot picture comes before it); remembers this boot. After a
    /// logout or a crash of the login it is not.
    pub fn first_in_boot(&self) -> bool {
        let (Some(path), Some(boot)) = (self.path_beside("boot-id"), current_boot()) else {
            return true;
        };
        let known = self.boot_known();
        if !known {
            let written = niwoe_sys::atomic_file::write_atomic_in_place(
                &path,
                format!("{boot}\n").as_bytes(),
                niwoe_sys::atomic_file::MODE_PRIVATE,
            );
            if let Err(error) = written {
                tracing::warn!(%error, "boot not remembered");
            }
        }
        !known
    }

    /// Remember `name` (only the name, nothing else).
    pub fn remember(&self, name: &str) -> io::Result<()> {
        let Some(path) = self.path.as_ref() else {
            return Ok(());
        };
        if !valid_name(name) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let line = format!("{name}\n");
        niwoe_sys::atomic_file::write_atomic_in_place(
            path,
            line.as_bytes(),
            niwoe_sys::atomic_file::MODE_PRIVATE,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PASSWD: &str = "\
root:x:0:0:root:/root:/bin/bash
nobody:x:65534:65534:nobody:/nonexistent:/usr/bin/nologin
_greeter:x:998:998::/var/lib/greeter:/bin/false
eduard:x:1000:1000:Eduard:/home/eduard:/bin/bash
gast:x:1001:1001::/home/gast:/bin/zsh
dienst:x:1002:1002::/srv:/usr/sbin/nologin
falsch:x:1003:1003::/home/falsch:/bin/false
kaputt:x:abc:1004::/home/kaputt:/bin/sh
kurz:x:1005
-boese:x:1006:1006::/home/b:/bin/sh
eduard:x:1000:1000:Eduard:/home/eduard:/bin/bash
";

    #[test]
    fn only_people_with_a_login_shell_are_listed() {
        let users = parse(PASSWD, UidRange::default(), None);
        assert_eq!(users, ["eduard", "gast"]);
    }

    #[test]
    fn etc_shells_narrows_the_list() {
        let text = "# shells\n/bin/sh\n/bin/bash\n";
        let list = shells(text);
        assert_eq!(list, ["/bin/sh", "/bin/bash"]);
        assert_eq!(parse(PASSWD, UidRange::default(), Some(&list)), ["eduard"]);
    }

    #[test]
    fn login_defs_sets_the_range() {
        let defs = "# comment\nUID_MIN\t\t 1001\nUID_MAX 1001\nGID_MIN 1000\n";
        let range = uid_range(defs);
        assert_eq!(
            range,
            UidRange {
                min: 1001,
                max: 1001
            }
        );
        assert_eq!(parse(PASSWD, range, None), ["gast"]);
        assert_eq!(uid_range("UID_MIN x"), UidRange::default());
    }

    #[test]
    fn the_list_is_bounded() {
        let many: String = (0..200)
            .map(|i| format!("u{i}:x:{}:100::/home/u:/bin/sh\n", 2000 + i))
            .collect();
        assert_eq!(parse(&many, UidRange::default(), None).len(), MAX_USERS);
    }

    #[test]
    fn the_last_user_is_remembered_privately() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("niwoe-greeter-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let memory = Memory::at(Some(dir.join("last-user")));
        let users = vec!["eduard".to_string(), "gast".to_string()];
        assert_eq!(memory.recall(&users), None);
        memory.remember("gast").unwrap();
        assert_eq!(memory.recall(&users).as_deref(), Some("gast"));
        let mode = std::fs::metadata(dir.join("last-user"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
        // A name that is no longer a user is forgotten.
        assert_eq!(memory.recall(&users[..1]), None);
        assert!(memory.remember("../etc").is_err());
        // The boot picture comes only before the first login screen of a
        // boot, not after a logout.
        assert!(memory.first_in_boot());
        assert!(!memory.first_in_boot());
        assert!(Memory::at(None).first_in_boot());
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn shown(passwd: &str) -> Vec<(String, u32, String)> {
        accounts(passwd, UidRange::default(), None)
            .into_iter()
            .map(|user| (user.name, user.uid, user.shown))
            .collect()
    }

    #[test]
    fn the_card_shows_the_full_name_else_the_login_name() {
        assert_eq!(
            shown(PASSWD),
            [
                ("eduard".into(), 1000, "Eduard".into()),
                ("gast".into(), 1001, "gast".into()),
            ]
        );
    }

    #[test]
    fn people_with_one_name_are_told_apart() {
        let users = shown(
            "a:x:1000:1::/:/bin/sh\nida:x:1001:1:Ida Falk,Raum 3:/:/bin/sh\n\
             if2:x:1002:1:ida falk:/:/bin/sh\nb:x:1003:1:A:/:/bin/sh\n",
        );
        let names: Vec<&str> = users.iter().map(|(_, _, shown)| shown.as_str()).collect();
        assert_eq!(
            names,
            ["a (a)", "Ida Falk (ida)", "ida falk (if2)", "A (b)"]
        );
    }
}

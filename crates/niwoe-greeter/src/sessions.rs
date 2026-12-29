//! Which desktop starts after the login: the one with niri, or NIWOE's own
//! compositor where that is installed. Each user's choice is kept in a file
//! of the login's private cache directory.

use std::io::Read;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use niwoe_i18n::t;

use crate::config::DEFAULT_SESSION;
use crate::users::{valid_name, Memory};

/// The program of the package `niwoe-compositor`.
const COMPOSITOR: &str = "/usr/bin/niwoe-compositor";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Session {
    Niri,
    /// Only asked for where it is installed (`offered`).
    #[default]
    Own,
}

impl Session {
    pub fn label(self) -> &'static str {
        match self {
            Session::Niri => t!("NIWOE with niri"),
            Session::Own => "NIWOE",
        }
    }

    pub fn other(self) -> Session {
        match self {
            Session::Niri => Session::Own,
            Session::Own => Session::Niri,
        }
    }

    /// What is written to the file, and the argument of `niwoe-session`.
    fn word(self) -> &'static str {
        match self {
            Session::Niri => "niri",
            Session::Own => "niwoe",
        }
    }

    /// `base` for this session, as argv.
    pub fn command(self, base: &[String]) -> Vec<String> {
        let mut command = base.to_vec();
        if self == Session::Own {
            command.push(self.word().into());
        }
        command
    }
}

/// Whether there is anything to choose. Another command than ours (given
/// with `--session`) knows nothing of the two.
pub fn offered(command: &[String]) -> bool {
    command == [DEFAULT_SESSION] && Path::new(COMPOSITOR).is_file()
}

fn file(user: &str) -> Option<String> {
    valid_name(user).then(|| format!("session-{user}"))
}

/// What `user` chose the last time.
pub fn recall(memory: &Memory, user: &str) -> Session {
    let read = || {
        let path = memory.path_beside(&file(user)?)?;
        let mut text = String::new();
        std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
            .open(path)
            .ok()?
            .take(16)
            .read_to_string(&mut text)
            .ok()?;
        Some(text)
    };
    match read() {
        Some(text) if text.trim() == Session::Niri.word() => Session::Niri,
        _ => Session::default(),
    }
}

pub fn remember(memory: &Memory, user: &str, session: Session) -> std::io::Result<()> {
    let Some(path) = file(user).and_then(|name| memory.path_beside(&name)) else {
        return Ok(());
    };
    niwoe_sys::atomic_file::write_atomic_in_place(
        &path,
        format!("{}\n", session.word()).as_bytes(),
        niwoe_sys::atomic_file::MODE_PRIVATE,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_user_has_a_choice_of_their_own() {
        let dir = std::env::temp_dir().join(format!("niwoe-sessions-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let memory = Memory::at(Some(dir.join("last-user")));
        assert_eq!(recall(&memory, "eduard"), Session::Own);
        remember(&memory, "eduard", Session::Niri).unwrap();
        assert_eq!(recall(&memory, "eduard"), Session::Niri);
        assert_eq!(recall(&memory, "gast"), Session::Own);
        remember(&memory, "eduard", Session::Own).unwrap();
        assert_eq!(recall(&memory, "eduard"), Session::Own);
        // Nothing leaves the directory, and nonsense means the default.
        remember(&memory, "../x", Session::Niri).unwrap();
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::write(dir.join("session-gast"), "rm -rf /").unwrap();
        assert_eq!(recall(&memory, "gast"), Session::Own);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn only_our_own_start_knows_both() {
        let base = [DEFAULT_SESSION.to_string()];
        assert_eq!(Session::Niri.command(&base), ["niwoe-session"]);
        assert_eq!(Session::Own.command(&base), ["niwoe-session", "niwoe"]);
        assert!(!offered(&["sway".to_string()]));
    }
}

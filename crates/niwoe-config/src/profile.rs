//! What a person notes about themselves: `~/.config/niwoe/profile.toml`,
//! readable for this account only. It is a file of its own, so that a
//! shared or published `config.toml` never carries it, and it is not in
//! `/etc/passwd`, which every program and the login screen can read.

use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The longest file read; the two lines are far shorter.
const MAX_FILE: u64 = 64 * 1024;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub email: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub phone: String,
}

impl Profile {
    pub fn path() -> PathBuf {
        crate::config_directory().join("profile.toml")
    }

    /// The stored profile; empty without a file.
    pub fn load() -> io::Result<Profile> {
        Self::load_from(&Self::path())
    }

    pub fn load_from(path: &Path) -> io::Result<Profile> {
        use std::io::Read;
        let mut text = String::new();
        match std::fs::File::open(path) {
            Ok(file) => file.take(MAX_FILE).read_to_string(&mut text)?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Profile::default()),
            Err(error) => return Err(error),
        };
        toml::from_str(&text).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
    }

    pub fn save(&self) -> io::Result<()> {
        self.save_to(&Self::path())
    }

    /// Always private, also when the file was made readable before.
    pub fn save_to(&self, path: &Path) -> io::Result<()> {
        use std::os::unix::fs::PermissionsExt;
        let text = toml::to_string(self).map_err(io::Error::other)?;
        let private = std::fs::Permissions::from_mode(crate::atomic_file::MODE_PRIVATE);
        match std::fs::set_permissions(path, private) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        crate::atomic_file::write_atomic(path, text.as_bytes(), crate::atomic_file::MODE_PRIVATE)
    }
}

/// `typed` as an e-mail address; empty takes it away. Only what cannot be
/// one is refused.
pub fn email(typed: &str) -> Option<&str> {
    let typed = typed.trim();
    let (name, host) = match typed.rsplit_once('@') {
        _ if typed.is_empty() => return Some(typed),
        parts => parts?,
    };
    let plain = |c: char| !c.is_whitespace() && !c.is_control() && !matches!(c, '<' | '>' | ',');
    let fits = typed.len() <= 254 && typed.chars().all(plain);
    let host_fits = !host.is_empty() && !host.starts_with('.') && !host.ends_with('.');
    (fits && !name.is_empty() && !name.contains('@') && host_fits).then_some(typed)
}

/// `typed` as a phone number; empty takes it away.
pub fn phone(typed: &str) -> Option<&str> {
    let typed = typed.trim();
    let digits = typed.chars().filter(char::is_ascii_digit).count();
    let known =
        |c: char| c.is_ascii_digit() || matches!(c, ' ' | '+' | '-' | '/' | '(' | ')' | '.');
    let fits = typed.chars().count() <= 32 && typed.chars().all(known);
    (typed.is_empty() || (fits && digits >= 3)).then_some(typed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn it_is_kept_for_this_account_alone() {
        let dir = std::env::temp_dir().join(format!("niwoe-profile-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("profile.toml");
        assert_eq!(Profile::load_from(&path).unwrap(), Profile::default());
        let profile = Profile {
            email: "ida@example.org".into(),
            phone: String::new(),
        };
        let mode = || std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        profile.save_to(&path).unwrap();
        assert_eq!(mode(), 0o600);
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
        profile.save_to(&path).unwrap();
        assert_eq!(mode(), 0o600);
        assert_eq!(Profile::load_from(&path).unwrap(), profile);
        // A broken file is told, not taken for an empty one.
        std::fs::write(&path, "email = [").unwrap();
        assert!(Profile::load_from(&path).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn addresses_and_numbers_are_checked_lightly() {
        for good in ["", " ida@example.org ", "ida+x@münchen.example", "i@heim"] {
            assert_eq!(email(good), Some(good.trim()), "{good:?}");
        }
        for bad in [
            "ida",
            "@x.org",
            "ida@",
            "a@b@c.org",
            "i da@x.org",
            "Ida <i@x.org>",
            "i@x.",
        ] {
            assert_eq!(email(bad), None, "{bad:?}");
        }
        for good in ["", "+49 (0)30 123-45", "110"] {
            assert_eq!(phone(good), Some(good), "{good:?}");
        }
        for bad in ["12", "+", "null drei", &"1".repeat(33)] {
            assert_eq!(phone(bad), None, "{bad:?}");
        }
    }
}

//! Package names from callers. Nothing a caller sends reaches pacman unless
//! it passed this check: ASCII letters and digits plus `@ + - . _`, starting
//! with a letter or digit (so never an option), bounded in length and
//! count. Versions (`foo>=1`), repositories (`core/foo`),
//! paths and file names are refused.

/// Arch's longest package names are around 50 characters.
pub const MAX_NAME_LEN: usize = 96;
/// One store action or one selection of updates; a full update passes none.
pub const MAX_NAMES: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NameError {
    TooMany,
    Invalid(String),
}

impl std::fmt::Display for NameError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NameError::TooMany => write!(f, "more than {MAX_NAMES} package names"),
            // The rejected name is shown escaped and cut, never raw.
            NameError::Invalid(name) => write!(
                f,
                "invalid package name {:?}",
                name.chars().take(MAX_NAME_LEN).collect::<String>()
            ),
        }
    }
}

pub fn valid_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= MAX_NAME_LEN
        && bytes[0].is_ascii_alphanumeric()
        && bytes
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'@' | b'+' | b'-' | b'.' | b'_'))
        && !name.contains("..")
        && !name.ends_with(".pkg.tar.zst")
}

/// Packages the store may never remove, and never let an installation
/// replace: without them the system does not start (`base`, `glibc`, the
/// kernel, `systemd`, the boot), cannot update itself (`pacman`, the keys),
/// is not reached any more (`networkmanager`), or has no rights or desktop
/// (`sudo`, `polkit`, `greetd`, `niri`, NIWOE's own packages). pacman itself
/// refuses to remove what others still need; these are also those nothing
/// depends on. Installing or updating them stays allowed.
pub const PROTECTED: &[&str] = &[
    "base",
    "filesystem",
    "glibc",
    "systemd",
    "systemd-libs",
    "dbus",
    "dbus-broker",
    "pacman",
    "pacman-mirrorlist",
    "archlinux-keyring",
    "grub",
    "dracut",
    "mkinitcpio",
    "btrfs-progs",
    "cryptsetup",
    "linux-firmware",
    "networkmanager",
    "sudo",
    "polkit",
    "greetd",
    "niri",
];

pub fn is_protected(name: &str) -> bool {
    PROTECTED.contains(&name)
        || crate::parse::is_kernel(name)
        || name == "niwoe"
        || name.starts_with("niwoe-")
}

/// Checks every name and drops repeats, keeping the caller's order.
pub fn validate(names: &[String]) -> Result<Vec<String>, NameError> {
    if names.len() > MAX_NAMES {
        return Err(NameError::TooMany);
    }
    let mut out: Vec<String> = Vec::with_capacity(names.len());
    for name in names {
        if !valid_name(name) {
            return Err(NameError::Invalid(name.clone()));
        }
        if !out.contains(name) {
            out.push(name.clone());
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn real_arch_names_pass() {
        for name in [
            "pacman",
            "gtk4",
            "libstdc++5",
            "gtk+3",
            "xdg-desktop-portal-gtk",
            "python-pip",
            "r",
            "ttf-ms_fonts",
            "7zip",
        ] {
            assert!(valid_name(name), "{name}");
        }
    }

    #[test]
    fn options_patterns_paths_and_shell_are_refused() {
        for name in [
            "",
            "-y",
            "--force",
            "-Rf",
            ".hidden",
            "_x",
            "+x",
            "foo>=1.0",
            "foo=2",
            "foo*",
            "core/foo",
            "../etc/passwd",
            "foo..bar",
            "foo-1-1-any.pkg.tar.zst",
            "https://x.example/a",
            "a b",
            "a|b",
            "a;rm -rf /",
            "$(id)",
            "`id`",
            "a\nb",
            "a\0b",
            "ä",
            "foo\u{200b}",
        ] {
            assert!(!valid_name(name), "{name:?}");
        }
    }

    #[test]
    fn the_base_of_the_system_is_protected() {
        for name in [
            "base",
            "pacman",
            "glibc",
            "linux",
            "linux-lts",
            "systemd",
            "dbus-broker",
            "archlinux-keyring",
            "polkit",
            "niri",
            "niwoe-desktop",
            "niwoe-pkgd",
        ] {
            assert!(is_protected(name), "{name}");
        }
        for name in ["sl", "firefox", "linux-headers", "niwoes", "pacman-contrib"] {
            assert!(!is_protected(name), "{name}");
        }
    }

    #[test]
    fn length_is_bounded() {
        assert!(valid_name(&"a".repeat(MAX_NAME_LEN)));
        assert!(!valid_name(&"a".repeat(MAX_NAME_LEN + 1)));
    }

    #[test]
    fn validate_dedupes_and_limits_the_count() {
        let names = vec!["cairo".to_string(), "glib".into(), "cairo".into()];
        assert_eq!(validate(&names).unwrap(), vec!["cairo", "glib"]);
        let many: Vec<String> = (0..=MAX_NAMES).map(|i| format!("p{i}")).collect();
        assert_eq!(validate(&many), Err(NameError::TooMany));
        assert_eq!(
            validate(&["ok".into(), "-u".into()]),
            Err(NameError::Invalid("-u".into()))
        );
        assert!(validate(&[]).unwrap().is_empty());
    }
}

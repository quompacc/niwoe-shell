//! Package names from callers. Nothing a caller sends reaches xbps unless
//! it passed this check: ASCII letters and digits plus `+ - . _`, starting
//! with a letter or digit (so never an option), bounded in length and
//! count. Version patterns (`foo>=1`), exact versions (`foo-1.0_1`),
//! paths and file names are refused.

/// Void's longest package names are around 50 characters.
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
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.' | b'_'))
        && !name.contains("..")
        && !name.ends_with(".xbps")
        // `foo-1.0_1` is how xbps writes an exact version, not a name.
        && crate::parse::split_pkgver(name).is_none()
}

/// Packages the store may never remove, and never let an installation
/// replace: without them the system does not start (`base-system`,
/// `base-files`, `glibc`, the kernel, `runit`, `runit-void`), cannot update
/// itself (`xbps`), or has no seat, bus, rights or desktop (`dbus`,
/// `elogind`, `polkit`, `niri`, NIWOE's own packages). Most of the base is
/// also guarded by xbps itself, which refuses to remove a package others
/// still need; `base-system` is a meta package nothing depends on, and
/// with `-R` its removal would take everything it pulled in.
/// Installing or updating them stays allowed.
pub const PROTECTED: &[&str] = &[
    "base-system",
    "base-files",
    "xbps",
    "glibc",
    "linux-base",
    "runit",
    "runit-void",
    "dbus",
    "elogind",
    "polkit",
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
    fn real_void_names_pass() {
        for name in [
            "xbps",
            "linux6.18",
            "gtk+3",
            "Thunar",
            "SDL2-devel",
            "xdg-desktop-portal-gtk",
            "libstdc++",
            "python3.13",
            "font_misc",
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
            "foo<2",
            "foo*",
            "../etc/passwd",
            "a/b",
            "foo..bar",
            "pkg.xbps",
            "a b",
            "a;rm -rf /",
            "$(id)",
            "`id`",
            "a\nb",
            "a\0b",
            "ä",
            "foo\u{200b}",
            "cairo-1.18.6_1",
            "linux6.18-6.18.69_1",
            "xbps-0.60.7_1",
        ] {
            assert!(!valid_name(name), "{name:?}");
        }
    }

    #[test]
    fn the_base_of_the_system_is_protected() {
        for name in [
            "base-system",
            "xbps",
            "glibc",
            "linux",
            "linux6.18",
            "linux-lts",
            "runit-void",
            "dbus",
            "elogind",
            "polkit",
            "niri",
            "niwoe-desktop",
            "niwoe-pkgd",
        ] {
            assert!(is_protected(name), "{name}");
        }
        for name in [
            "sl",
            "firefox",
            "linux-firmware-network",
            "dbus-libs",
            "niwoes",
            "xbps-triggers",
        ] {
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

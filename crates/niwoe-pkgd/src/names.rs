//! Package names from callers. Nothing a caller sends reaches xbps unless
//! it passed this check: ASCII letters and digits plus `+ - . _`, starting
//! with a letter or digit (so never an option), bounded in length and
//! count. Version patterns (`foo>=1`), paths and file names are refused.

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
        ] {
            assert!(!valid_name(name), "{name:?}");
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

//! Accounts as `/etc/passwd` has them, and the full name people see.
//!
//! The fifth field (GECOS) starts with the full name; what follows a comma
//! is old office data. A login always uses the login name; the full name is
//! only shown, so it is cleaned first: it may come from anyone who may
//! change it, and the login screen shows it to everybody.

use std::ffi::CStr;

/// Longest full name shown or stored, in characters.
pub const MAX_FULL_NAME: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    /// The login name, the one PAM and greetd know.
    pub name: String,
    pub uid: u32,
    pub gecos: String,
    pub home: String,
    pub shell: String,
}

impl Account {
    /// The account of `uid` from the system's user database.
    pub fn of(uid: u32) -> Option<Account> {
        let mut size = 1024;
        loop {
            let mut buf = vec![0 as libc::c_char; size];
            // SAFETY: passwd is plain data; all zero is a valid value.
            let mut pwd: libc::passwd = unsafe { std::mem::zeroed() };
            let mut found: *mut libc::passwd = std::ptr::null_mut();
            // SAFETY: every pointer refers to a live local of the given size.
            let rc = unsafe { libc::getpwuid_r(uid, &mut pwd, buf.as_mut_ptr(), size, &mut found) };
            if rc == libc::ERANGE && size < 1 << 20 {
                size *= 4;
                continue;
            }
            if rc != 0 || found.is_null() || pwd.pw_name.is_null() {
                return None;
            }
            let text = |field: *const libc::c_char| {
                if field.is_null() {
                    return String::new();
                }
                // SAFETY: getpwuid_r succeeded, the field points into `buf`.
                let field = unsafe { CStr::from_ptr(field) };
                field.to_string_lossy().into_owned()
            };
            // SAFETY: as above. A login name that is not UTF-8 is no name
            // to log in with, never a changed one.
            let name = unsafe { CStr::from_ptr(pwd.pw_name) }.to_str().ok()?;
            return (!name.is_empty()).then(|| Account {
                name: name.to_owned(),
                uid,
                gecos: text(pwd.pw_gecos),
                home: text(pwd.pw_dir),
                shell: text(pwd.pw_shell),
            });
        }
    }

    /// The account this process runs as, by its real user id.
    pub fn own() -> Option<Account> {
        // SAFETY: getuid has no preconditions and cannot fail.
        Account::of(unsafe { libc::getuid() })
    }

    /// The name to show: the full name, else the login name.
    pub fn shown(&self) -> String {
        full_name(&self.gecos).unwrap_or_else(|| self.name.clone())
    }
}

/// Characters that have no place in a name: line ends and other controls,
/// and those that reorder or hide the text around them.
fn unseen(c: char) -> bool {
    c.is_control()
        || matches!(c,
            '\u{ad}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}'
            | '\u{180b}'..='\u{180f}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}' | '\u{3164}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}'
            | '\u{ffa0}' | '\u{fff0}'..='\u{fffb}' | '\u{e0000}'..='\u{e0fff}')
}

/// The full name in a GECOS field, fit to be shown; `None` without one.
pub fn full_name(gecos: &str) -> Option<String> {
    let name: String = gecos
        .split(',')
        .next()?
        .chars()
        .filter(|c| !unseen(*c))
        .collect();
    let name: String = name.trim().chars().take(MAX_FULL_NAME).collect();
    let name = name.trim_end();
    (!name.is_empty()).then(|| name.to_owned())
}

/// `typed` as a full name that may be stored: trimmed; empty takes the name
/// away. `None` when it is too long or has a character that would end the
/// field (`:`, `,`), is a control, or would not be seen.
pub fn storable_full_name(typed: &str) -> Option<&str> {
    let name = typed.trim();
    let fits = name.chars().count() <= MAX_FULL_NAME;
    let clean = !name.chars().any(|c| matches!(c, ':' | ',') || unseen(c));
    (fits && clean).then_some(name)
}

/// `gecos` with another full name; the office data behind it stays.
pub fn with_full_name(gecos: &str, name: &str) -> String {
    match gecos.split_once(',') {
        Some((_, rest)) => format!("{name},{rest}"),
        None => name.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_full_name_is_the_first_part_and_clean() {
        assert_eq!(full_name("Ida Falk,Raum 3,,").as_deref(), Some("Ida Falk"));
        assert_eq!(
            full_name("  Zoë Ångström ").as_deref(),
            Some("Zoë Ångström")
        );
        for none in ["", " ", ",Raum 3", "\u{200b}\u{202e}"] {
            assert_eq!(full_name(none), None, "{none:?}");
        }
        // Nothing turns the line around or breaks it.
        assert_eq!(full_name("Ida\u{202e}\n Falk").as_deref(), Some("Ida Falk"));
        let long = full_name(&"ä".repeat(500)).unwrap();
        assert_eq!(long.chars().count(), MAX_FULL_NAME);
    }

    #[test]
    fn a_name_that_would_break_the_file_is_refused() {
        assert_eq!(storable_full_name(" Ida Falk "), Some("Ida Falk"));
        assert_eq!(storable_full_name(""), Some(""));
        for bad in ["a:0:0", "Falk, Ida", "Ida\nroot", "a\u{202e}b", "a\0b"] {
            assert_eq!(storable_full_name(bad), None, "{bad:?}");
        }
        assert_eq!(storable_full_name(&"a".repeat(MAX_FULL_NAME + 1)), None);
    }

    #[test]
    fn office_data_stays_behind_a_new_name() {
        assert_eq!(with_full_name("Alt,Raum 3,12", "Neu"), "Neu,Raum 3,12");
        assert_eq!(with_full_name("Alt", "Neu"), "Neu");
        assert_eq!(with_full_name("Alt,,,", ""), ",,,");
    }

    #[test]
    fn accounts_come_by_user_id() {
        let root = Account::of(0).unwrap();
        assert_eq!((root.name.as_str(), root.uid), ("root", 0));
        assert!(!Account::own().unwrap().shown().is_empty());
        let nameless = Account {
            gecos: String::new(),
            ..root
        };
        assert_eq!(nameless.shown(), "root");
    }
}

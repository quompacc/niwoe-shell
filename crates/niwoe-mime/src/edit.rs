//! Changes to the user's `mimeapps.list` (`$XDG_CONFIG_HOME`). Only the
//! lines of the types in question change; other groups, comments and
//! unknown keys stay as they were. Written atomically.

use std::io;
use std::path::Path;

use crate::assoc::{ADDED, DEFAULTS};

/// Make `id` the default program for each of `mimes`, and put it first in
/// their `[Added Associations]` (so it stays a candidate even when its
/// desktop entry does not declare the type).
pub fn set_default(user_file: &Path, mimes: &[&str], id: &str) -> io::Result<()> {
    if !valid_id(id) || mimes.iter().any(|m| !valid_mime(m)) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "invalid type or ID",
        ));
    }
    update(user_file, |text| {
        let mut text = text.to_owned();
        for mime in mimes {
            text = set_key(&text, DEFAULTS, mime, Some(&format!("{id};")));
            let mut ids = vec![id.to_owned()];
            ids.extend(
                ids_of(&text, ADDED, mime)
                    .into_iter()
                    .filter(|other| other != id),
            );
            let value: String = ids.iter().map(|i| format!("{i};")).collect();
            text = set_key(&text, ADDED, mime, Some(&value));
        }
        text
    })
}

/// Drop the user's own default for each of `mimes`, so the system's
/// default applies again ("Auf Vorgaben zurücksetzen"). Associations stay.
pub fn reset_defaults(user_file: &Path, mimes: &[&str]) -> io::Result<()> {
    update(user_file, |text| {
        mimes.iter().fold(text.to_owned(), |text, mime| {
            set_key(&text, DEFAULTS, mime, None)
        })
    })
}

fn update(user_file: &Path, change: impl FnOnce(&str) -> String) -> io::Result<()> {
    let text = match std::fs::read_to_string(user_file) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e),
    };
    let new = change(&text);
    if new == text {
        return Ok(());
    }
    niwoe_sys::atomic_file::write_atomic(
        user_file,
        new.as_bytes(),
        niwoe_sys::atomic_file::MODE_SHARED,
    )
}

/// The IDs of `key` in `group` of `text`.
fn ids_of(text: &str, group: &str, key: &str) -> Vec<String> {
    let mut in_group = false;
    for line in text.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            in_group = name == group;
            continue;
        }
        if !in_group {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            if k.trim() == key {
                return v
                    .split(';')
                    .map(str::trim)
                    .filter(|id| !id.is_empty())
                    .map(str::to_owned)
                    .collect();
            }
        }
    }
    Vec::new()
}

/// `text` with `key=value` in `group` (replacing every line of the key),
/// or without the key when `value` is `None`. A missing group is added at
/// the end; a group left empty by a removal stays (harmless).
pub(crate) fn set_key(text: &str, group: &str, key: &str, value: Option<&str>) -> String {
    let mut out = String::with_capacity(text.len() + 64);
    let mut in_group = false;
    let mut found_group = false;
    let mut written = false;
    let line_for = |v: &str| format!("{key}={v}\n");
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(name) = trimmed.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            if in_group && !written {
                if let Some(v) = value {
                    insert_before_blank(&mut out, &line_for(v));
                }
                written = true;
            }
            in_group = name == group;
            found_group |= in_group;
        } else if in_group {
            if let Some((k, _)) = trimmed.split_once('=') {
                if k.trim() == key {
                    if let (Some(v), false) = (value, written) {
                        out.push_str(&line_for(v));
                        written = true;
                    }
                    continue;
                }
            }
        }
        out.push_str(line);
        out.push('\n');
    }
    if let Some(v) = value {
        if in_group && !written {
            out.push_str(&line_for(v));
        } else if !found_group {
            if !out.is_empty() && !out.ends_with("\n\n") {
                out.push('\n');
            }
            out.push_str(&format!("[{group}]\n"));
            out.push_str(&line_for(v));
        }
    }
    out
}

/// Put `line` before the blank lines that end `out` (so a new key stays
/// inside its group, above the empty line before the next group).
fn insert_before_blank(out: &mut String, line: &str) {
    let trimmed = out.trim_end_matches('\n').len();
    let blank = out.split_off(trimmed + usize::from(trimmed > 0));
    out.push_str(line);
    out.push_str(&blank);
}

fn valid_id(id: &str) -> bool {
    id.ends_with(".desktop")
        && !id.contains(['/', ';', '=', '\n', '[', ']'])
        && !id.starts_with('.')
}

fn valid_mime(mime: &str) -> bool {
    let mut parts = mime.split('/');
    let ok = |p: Option<&str>| {
        p.is_some_and(|p| {
            !p.is_empty()
                && p.chars()
                    .all(|c| c.is_ascii_alphanumeric() || "+-.^_!#$&*".contains(c))
        })
    };
    ok(parts.next()) && ok(parts.next()) && parts.next().is_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_replaced_in_place_and_others_stay() {
        let text = "# mine\n[Default Applications]\ntext/plain=a.desktop;\nimage/png=b.desktop;\n\n[Added Associations]\ntext/plain=a.desktop;\n";
        let out = set_key(text, DEFAULTS, "text/plain", Some("c.desktop;"));
        assert_eq!(
            out,
            "# mine\n[Default Applications]\ntext/plain=c.desktop;\nimage/png=b.desktop;\n\n[Added Associations]\ntext/plain=a.desktop;\n"
        );
    }

    #[test]
    fn a_new_key_goes_into_its_group_and_a_missing_group_is_added() {
        let text = "[Default Applications]\nimage/png=b.desktop;\n\n[Added Associations]\n";
        let out = set_key(text, DEFAULTS, "text/plain", Some("c.desktop;"));
        assert_eq!(
            out,
            "[Default Applications]\nimage/png=b.desktop;\ntext/plain=c.desktop;\n\n[Added Associations]\n"
        );
        let out = set_key("", DEFAULTS, "text/plain", Some("c.desktop;"));
        assert_eq!(out, "[Default Applications]\ntext/plain=c.desktop;\n");
        let out = set_key("[Other]\nx=y\n", ADDED, "a/b", Some("c.desktop;"));
        assert_eq!(
            out,
            "[Other]\nx=y\n\n[Added Associations]\na/b=c.desktop;\n"
        );
    }

    #[test]
    fn removing_a_key_keeps_the_rest() {
        let text = "[Default Applications]\ntext/plain=a.desktop;\nimage/png=b.desktop;\n";
        let out = set_key(text, DEFAULTS, "text/plain", None);
        assert_eq!(out, "[Default Applications]\nimage/png=b.desktop;\n");
        assert_eq!(set_key("", DEFAULTS, "text/plain", None), "");
    }

    #[test]
    fn ids_and_types_are_checked() {
        assert!(valid_id("org.gnome.Papers.desktop"));
        assert!(!valid_id("../x.desktop"));
        assert!(!valid_id("a;b.desktop"));
        assert!(!valid_id("evil\n[x].desktop"));
        assert!(valid_mime("application/vnd.oasis.opendocument.text"));
        assert!(valid_mime("x-scheme-handler/https"));
        assert!(!valid_mime("text"));
        assert!(!valid_mime("text/plain/x"));
        assert!(!valid_mime("text/pl ain"));
    }
}

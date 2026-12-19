//! NIWOE's own files in niri's configuration.
//!
//! The user's `config.kdl` is never rewritten. Settings land in files under
//! `generated/` next to it, which the shipped configuration includes with
//! `include optional=true "generated/<name>.kdl"`. niri reloads on its own
//! when an included file changes.
//!
//! Every write is checked first: the whole configuration is copied into a
//! temporary folder with the new file in place, and `niri validate -c` must
//! accept it. Only then is the file replaced, atomically by rename, so niri
//! never sees a half-written or broken file.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The folder of niri's configuration: `$NIRI_CONFIG`'s folder, else
/// `$XDG_CONFIG_HOME/niri`, else `~/.config/niri`.
pub fn config_dir() -> Option<PathBuf> {
    if let Some(file) = std::env::var_os("NIRI_CONFIG").filter(|v| !v.is_empty()) {
        return PathBuf::from(file).parent().map(Path::to_path_buf);
    }
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("niri"))
}

/// Path of a generated file, e.g. `generated/input.kdl`.
pub fn generated_path(dir: &Path, name: &str) -> PathBuf {
    dir.join("generated").join(format!("{name}.kdl"))
}

/// Read a generated file; empty if it does not exist.
pub fn read_generated(name: &str) -> String {
    config_dir()
        .map(|dir| fs::read_to_string(generated_path(&dir, name)).unwrap_or_default())
        .unwrap_or_default()
}

/// Whether the user's `config.kdl` mentions `generated/<name>.kdl`.
/// Without that include niri never sees what NIWOE writes.
pub fn is_included(name: &str) -> bool {
    config_dir()
        .and_then(|dir| fs::read_to_string(dir.join("config.kdl")).ok())
        .is_some_and(|text| mentions_include(&text, name))
}

fn mentions_include(config: &str, name: &str) -> bool {
    let needle = format!("generated/{name}.kdl");
    config.lines().any(|line| {
        let line = line.trim_start();
        line.starts_with("include") && line.contains(&needle)
    })
}

/// Validate and then atomically replace `generated/<name>.kdl`.
pub fn write_generated(name: &str, content: &str) -> io::Result<()> {
    let dir = config_dir().ok_or_else(|| io::Error::other("no niri config folder"))?;
    write_generated_in(&dir, name, content, &validate)
}

/// Remove `generated/<name>.kdl`; the include is optional, so niri falls
/// back to the user's own values.
pub fn remove_generated(name: &str) -> io::Result<()> {
    let dir = config_dir().ok_or_else(|| io::Error::other("no niri config folder"))?;
    match fs::remove_file(generated_path(&dir, name)) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

pub(crate) fn write_generated_in(
    dir: &Path,
    name: &str,
    content: &str,
    validate: &dyn Fn(&Path) -> io::Result<()>,
) -> io::Result<()> {
    if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
        return Err(io::Error::other(format!("bad generated name {name:?}")));
    }
    let main = dir.join("config.kdl");
    let check = TempDir::new()?;
    if main.is_file() {
        fs::copy(&main, check.0.join("config.kdl"))?;
    } else {
        fs::write(check.0.join("config.kdl"), "")?;
    }
    let check_generated = check.0.join("generated");
    fs::create_dir(&check_generated)?;
    if let Ok(entries) = fs::read_dir(dir.join("generated")) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|e| e == "kdl") {
                fs::copy(&path, check_generated.join(entry.file_name()))?;
            }
        }
    }
    fs::write(generated_path(&check.0, name), content)?;
    validate(&check.0.join("config.kdl"))?;

    let target = generated_path(dir, name);
    fs::create_dir_all(dir.join("generated"))?;
    write_atomic(&target, content.as_bytes())
}

/// Unique sibling temp file (`create_new`), fsync, rename; an existing file
/// keeps its permission bits, a new one gets 0644 because niri reads it.
/// (Same scheme as `niwoe_config::atomic_file`; this crate stays free of
/// other NIWOE dependencies.)
fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    use std::{
        io::Write,
        os::unix::fs::{OpenOptionsExt, PermissionsExt},
        time::{SystemTime, UNIX_EPOCH},
    };
    let mode = fs::metadata(path)
        .map(|m| m.permissions().mode() & 0o7777)
        .unwrap_or(0o644);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    let mut name = std::ffi::OsString::from(".");
    name.push(path.file_name().unwrap_or_default());
    name.push(format!(".{}-{nanos}.tmp", std::process::id()));
    let temp = path.with_file_name(name);
    let result = (|| {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(mode)
            .open(&temp)?;
        file.set_permissions(fs::Permissions::from_mode(mode))?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

fn validate(config: &Path) -> io::Result<()> {
    let out = Command::new("niri")
        .arg("validate")
        .arg("-c")
        .arg(config)
        .env("RUST_LOG", "error")
        .output()?;
    if out.status.success() {
        Ok(())
    } else {
        let message = String::from_utf8_lossy(&out.stderr);
        Err(io::Error::other(format!(
            "niri rejected the configuration: {}",
            message.trim()
        )))
    }
}

/// A private folder under the runtime directory, removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    fn new() -> io::Result<Self> {
        let base = std::env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos())
            .unwrap_or(0);
        let path = base.join(format!("niwoe-niri-check-{}-{nanos}", std::process::id()));
        fs::create_dir(&path)?;
        Ok(Self(path))
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Code points KDL forbids unescaped in a document: bidirectional controls
/// and the byte order mark (other controls are caught by `is_control`).
fn is_kdl_disallowed(c: char) -> bool {
    matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}')
}

/// Quote a string for KDL. Control characters become `\n`, `\r`, `\t` or
/// `\u{..}` so a value can never end the string or smuggle in a line break.
pub fn kdl_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() || is_kdl_disallowed(c) => {
                out.push_str(&format!("\\u{{{:x}}}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch() -> TempDir {
        TempDir::new().unwrap()
    }

    #[test]
    fn atomic_write_keeps_mode_and_leaves_no_temp_file() {
        use std::os::unix::fs::PermissionsExt;
        let dir = scratch();
        let path = dir.0.join("x.kdl");
        write_atomic(&path, b"one").unwrap();
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o644
        );
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        write_atomic(&path, b"two").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"two");
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);
    }

    #[test]
    fn a_valid_file_replaces_the_old_one_and_sees_the_others() {
        let dir = scratch();
        fs::write(dir.0.join("config.kdl"), "include \"generated/a.kdl\"").unwrap();
        fs::create_dir(dir.0.join("generated")).unwrap();
        fs::write(dir.0.join("generated/other.kdl"), "x").unwrap();
        let seen = std::cell::RefCell::new(Vec::new());
        let check = |config: &Path| {
            let folder = config.parent().unwrap();
            seen.borrow_mut().push((
                fs::read_to_string(folder.join("generated/a.kdl")).unwrap(),
                folder.join("generated/other.kdl").is_file(),
            ));
            Ok(())
        };
        write_generated_in(&dir.0, "a", "new", &check).unwrap();
        assert_eq!(seen.borrow()[0], ("new".to_string(), true));
        assert_eq!(
            fs::read_to_string(generated_path(&dir.0, "a")).unwrap(),
            "new"
        );
        assert!(!dir.0.join("generated/a.kdl.partial").exists());
    }

    #[test]
    fn a_rejected_file_leaves_the_old_one() {
        let dir = scratch();
        fs::create_dir(dir.0.join("generated")).unwrap();
        fs::write(generated_path(&dir.0, "a"), "old").unwrap();
        let reject = |_: &Path| Err(io::Error::other("no"));
        assert!(write_generated_in(&dir.0, "a", "broken", &reject).is_err());
        assert_eq!(
            fs::read_to_string(generated_path(&dir.0, "a")).unwrap(),
            "old"
        );
    }

    #[test]
    fn names_cannot_leave_the_folder() {
        let dir = scratch();
        let ok = |_: &Path| Ok(());
        for name in ["../x", "a/b", "", "a.kdl"] {
            assert!(write_generated_in(&dir.0, name, "", &ok).is_err(), "{name}");
        }
    }

    #[test]
    fn includes_are_found_but_comments_are_not() {
        let config = "// include \"generated/a.kdl\"\ninclude optional=true \"generated/b.kdl\"\n";
        assert!(!mentions_include(config, "a"));
        assert!(mentions_include(config, "b"));
    }

    #[test]
    fn kdl_strings_are_escaped() {
        assert_eq!(kdl_string(r#"a"b\c"#), r#""a\"b\\c""#);
    }

    #[test]
    fn kdl_control_characters_are_escaped() {
        assert_eq!(kdl_string("a\r\n\tb"), r#""a\r\n\tb""#);
        assert_eq!(kdl_string("a\u{1}b\u{7f}"), r#""a\u{1}b\u{7f}""#);
        assert_eq!(kdl_string("\u{202e}x\u{feff}"), r#""\u{202e}x\u{feff}""#);
        assert_eq!(kdl_string("Grüße €"), "\"Grüße €\"");
    }
}

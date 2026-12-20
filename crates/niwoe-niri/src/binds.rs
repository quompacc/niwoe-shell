//! The key bindings niri runs with, read from its configuration.
//!
//! niri 26.04 (`niri-config/src/lib.rs`) reads `config.kdl` and the files it
//! names with `include` at the top level, in order: a later `binds` section
//! replaces the bindings of the same keys from before and adds the rest.
//! The bindings of the window switcher (`recent-windows { binds { … } }`)
//! replace niri's built-in ones from the first such section on; normal
//! bindings of the same keys win over them.
//!
//! The files are someone else's input: each is read up to [`MAX_FILE_BYTES`],
//! includes go at most [`MAX_INCLUDE_DEPTH`] deep (niri's own limit) and at
//! most [`MAX_FILES`] files are read, a file including itself is an error.
//! Nothing here panics on bad input; it reports why it could not read.

use crate::kdl::{self, Node, Value};
use std::io::Read;
use std::path::{Path, PathBuf};

/// Largest file read. NIWOE's configuration is about 12 KiB.
pub const MAX_FILE_BYTES: u64 = 1 << 20;
/// Include levels; niri refuses the tenth (`RECURSION_LIMIT`).
pub const MAX_INCLUDE_DEPTH: usize = 9;
/// Files read in all, the main one included.
pub const MAX_FILES: usize = 64;

/// One key binding.
#[derive(Clone, Debug, PartialEq)]
pub struct Bind {
    /// The key as written, e.g. `Mod+Shift+Q` or `Mod+WheelScrollDown`.
    pub key: String,
    pub title: Title,
    /// The action's name, e.g. `spawn` or `focus-workspace`.
    pub action: String,
    /// The action's arguments as text (`spawn "kitty"` → `["kitty"]`).
    pub args: Vec<String>,
    /// The action's properties (`next-window filter="app-id"`).
    pub props: Vec<(String, String)>,
    pub repeat: bool,
    pub cooldown_ms: Option<u64>,
    pub allow_when_locked: bool,
    pub allow_inhibiting: bool,
    /// A binding of the window switcher (`recent-windows`).
    pub switcher: bool,
}

/// `hotkey-overlay-title`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Title {
    /// Not given.
    Default,
    /// `null`: hidden from overviews.
    Hidden,
    Text(String),
}

#[derive(Debug)]
pub enum ReadError {
    /// No configuration file (or an include that is not optional).
    Missing(PathBuf),
    /// A file could not be read, is too large or not UTF-8.
    Unreadable(PathBuf, String),
    /// A file is not valid KDL.
    Syntax(PathBuf, kdl::Error),
    /// Includes nest too deeply, too many files, or a file includes itself.
    Includes(PathBuf, &'static str),
}

impl std::fmt::Display for ReadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReadError::Missing(path) => write!(f, "{} is missing", path.display()),
            ReadError::Unreadable(path, why) => write!(f, "{}: {why}", path.display()),
            ReadError::Syntax(path, error) => write!(f, "{}, {error}", path.display()),
            ReadError::Includes(path, why) => write!(f, "{}: {why}", path.display()),
        }
    }
}

impl std::error::Error for ReadError {}

/// The bindings of the running configuration (`config_dir()/config.kdl`).
pub fn read() -> Result<Vec<Bind>, ReadError> {
    let dir = crate::config::config_dir()
        .ok_or_else(|| ReadError::Missing(PathBuf::from("~/.config/niri")))?;
    let home = std::env::var_os("HOME").map(PathBuf::from);
    read_from(&dir.join("config.kdl"), home.as_deref())
}

/// The bindings of the configuration at `path`; `home` expands `~/`.
pub fn read_from(path: &Path, home: Option<&Path>) -> Result<Vec<Bind>, ReadError> {
    let mut walk = Walk::new(home, true);
    walk.file(path, false)?;
    Ok(walk.finish())
}

/// The bindings of one document; its includes are not followed.
pub fn from_text(text: &str) -> Result<Vec<Bind>, kdl::Error> {
    let mut walk = Walk::new(None, false);
    let nodes = kdl::parse(text)?;
    // Without includes nothing can fail.
    let _ = walk.document(&nodes, Path::new(""), Path::new(""));
    Ok(walk.finish())
}

struct Walk<'a> {
    home: Option<&'a Path>,
    follow_includes: bool,
    /// The files being read, outermost first (cycle check).
    stack: Vec<PathBuf>,
    files: usize,
    binds: Vec<Bind>,
    /// `None` until a `recent-windows` section with `binds` was seen.
    switcher: Option<Vec<Bind>>,
    switcher_off: bool,
}

impl<'a> Walk<'a> {
    fn new(home: Option<&'a Path>, follow_includes: bool) -> Self {
        Self {
            home,
            follow_includes,
            stack: Vec::new(),
            files: 0,
            binds: Vec::new(),
            switcher: None,
            switcher_off: false,
        }
    }

    /// The normal bindings, then the switcher's that no normal one shadows.
    fn finish(self) -> Vec<Bind> {
        let switcher = if self.switcher_off {
            Vec::new()
        } else {
            self.switcher.unwrap_or_else(default_switcher)
        };
        let switcher: Vec<Bind> = switcher
            .into_iter()
            .filter(|s| !self.binds.iter().any(|b| same_key(&b.key, &s.key)))
            .collect();
        let mut binds = self.binds;
        binds.extend(switcher);
        binds
    }

    fn file(&mut self, path: &Path, optional: bool) -> Result<(), ReadError> {
        if self.stack.len() > MAX_INCLUDE_DEPTH {
            return Err(ReadError::Includes(path.into(), "includes nest too deeply"));
        }
        let identity = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        if self.stack.contains(&identity) {
            return Err(ReadError::Includes(path.into(), "the file includes itself"));
        }
        self.files += 1;
        if self.files > MAX_FILES {
            return Err(ReadError::Includes(path.into(), "too many included files"));
        }
        let text = match read_bounded(path) {
            Ok(text) => text,
            Err(ReadError::Missing(_)) if optional => return Ok(()),
            Err(error) => return Err(error),
        };
        let nodes = kdl::parse(&text).map_err(|e| ReadError::Syntax(path.into(), e))?;
        self.stack.push(identity);
        let base = path.parent().unwrap_or(Path::new("")).to_path_buf();
        let result = self.document(&nodes, &base, path);
        self.stack.pop();
        result
    }

    fn document(&mut self, nodes: &[Node], base: &Path, path: &Path) -> Result<(), ReadError> {
        for node in nodes {
            match node.name.as_str() {
                "binds" => merge(&mut self.binds, binds_of(node, false)),
                "recent-windows" => self.recent_windows(node),
                "include" if self.follow_includes => self.include(node, base, path)?,
                _ => {}
            }
        }
        Ok(())
    }

    fn include(&mut self, node: &Node, base: &Path, from: &Path) -> Result<(), ReadError> {
        let Some(Value::String(target)) = node.args.first() else {
            return Err(ReadError::Includes(from.into(), "include without a path"));
        };
        let optional = node.prop("optional") == Some(&Value::Bool(true));
        let path = match (target.strip_prefix("~/"), self.home) {
            (Some(rest), Some(home)) => home.join(rest),
            (Some(_), None) => return Err(ReadError::Missing(PathBuf::from(target))),
            (None, _) => base.join(target),
        };
        self.file(&path, optional)
    }

    fn recent_windows(&mut self, node: &Node) {
        if node.child("off").is_some() {
            self.switcher_off = true;
        }
        if let Some(section) = node.child("binds") {
            let list = self.switcher.get_or_insert_with(Vec::new);
            merge(list, binds_of(section, true));
        }
    }
}

/// Later bindings replace earlier ones of the same key (niri's rule).
fn merge(list: &mut Vec<Bind>, new: Vec<Bind>) {
    list.retain(|old| !new.iter().any(|b| same_key(&b.key, &old.key)));
    list.extend(new);
}

fn read_bounded(path: &Path) -> Result<String, ReadError> {
    let unreadable = |why: String| ReadError::Unreadable(path.into(), why);
    let file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(ReadError::Missing(path.into()))
        }
        Err(e) => return Err(unreadable(e.to_string())),
    };
    let mut bytes = Vec::new();
    file.take(MAX_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| unreadable(e.to_string()))?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(unreadable("larger than 1 MiB".into()));
    }
    String::from_utf8(bytes).map_err(|_| unreadable("not UTF-8".into()))
}

/// The bindings of one `binds` section. A child without exactly one action
/// is skipped, as niri does not run it either.
fn binds_of(section: &Node, switcher: bool) -> Vec<Bind> {
    let mut list: Vec<Bind> = Vec::new();
    for node in &section.children {
        let Some(action) = node.children.first() else {
            continue;
        };
        let bool_prop = |name, default| match node.prop(name) {
            Some(Value::Bool(value)) => *value,
            _ => default,
        };
        let title = match node.prop("hotkey-overlay-title") {
            None => Title::Default,
            Some(Value::Null) => Title::Hidden,
            Some(value) => Title::Text(value.text().unwrap_or_default().to_string()),
        };
        let bind = Bind {
            key: node.name.clone(),
            title,
            action: action.name.clone(),
            args: action
                .args
                .iter()
                .filter_map(|v| v.text().map(str::to_string))
                .collect(),
            props: action
                .props
                .iter()
                .filter_map(|(n, v)| Some((n.clone(), v.text()?.to_string())))
                .collect(),
            repeat: bool_prop("repeat", true),
            cooldown_ms: node
                .prop("cooldown-ms")
                .and_then(Value::text)
                .and_then(|t| t.parse().ok()),
            allow_when_locked: bool_prop("allow-when-locked", false),
            // niri never lets this action be inhibited.
            allow_inhibiting: action.name != "toggle-keyboard-shortcuts-inhibit"
                && bool_prop("allow-inhibiting", true),
            switcher,
        };
        merge(&mut list, vec![bind]);
    }
    list
}

/// niri's switcher bindings when the configuration names none
/// (`recent_windows.rs`, `default_binds`).
fn default_switcher() -> Vec<Bind> {
    let mut list = Vec::new();
    for base in ["Alt", "Mod"] {
        for (key, filter) in [("Tab", None), ("grave", Some("app-id"))] {
            for (shift, action) in [("", "next-window"), ("Shift+", "previous-window")] {
                list.push(Bind {
                    key: format!("{base}+{shift}{key}"),
                    title: Title::Default,
                    action: action.into(),
                    args: Vec::new(),
                    props: filter
                        .map(|f| vec![("filter".to_string(), f.to_string())])
                        .unwrap_or_default(),
                    repeat: true,
                    cooldown_ms: None,
                    allow_when_locked: false,
                    allow_inhibiting: true,
                    switcher: true,
                });
            }
        }
    }
    list
}

/// Modifier bits and the trigger of a key, in one comparable form:
/// `Mod+Shift+q` and `shift+MOD+Q` are the same key to niri.
pub fn key_identity(key: &str) -> (u8, String) {
    let mut parts: Vec<&str> = key.split('+').collect();
    let trigger = parts.pop().unwrap_or_default().trim().to_lowercase();
    let mut mods = 0u8;
    for part in parts {
        mods |= match part.trim().to_ascii_lowercase().as_str() {
            "mod" => 1,
            "ctrl" | "control" => 2,
            "shift" => 4,
            "alt" => 8,
            "super" | "win" => 16,
            "iso_level3_shift" | "mod5" => 32,
            "iso_level5_shift" | "mod3" => 64,
            _ => 128,
        };
    }
    (mods, trigger)
}

fn same_key(a: &str, b: &str) -> bool {
    key_identity(a) == key_identity(b)
}

#[cfg(test)]
#[path = "binds_tests.rs"]
mod tests;

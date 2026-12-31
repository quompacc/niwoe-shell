#![deny(unsafe_code)]
//! Cached, platform-neutral application metadata for NIWOE shell clients.
//!
//! Filesystem discovery and desktop-entry parsing happen in Rust. UI documents
//! receive only the validated snapshot and never ambient filesystem access.

use std::{
    cmp::Ordering,
    collections::HashSet,
    env, fs,
    path::{Path, PathBuf},
};

use tracing::debug;
mod desktop_entry;
mod restore;

pub use desktop_entry::{launch_argv, locale_keys, DesktopEntry, ExecArg};
#[cfg(test)]
mod restore_tests;

const XDG_DATA_DIRS_DEFAULT: &str = "/usr/local/share:/usr/share";
const NIWOE_DESKTOP_ENV: &str = "NIWOE";

// These desktop files describe helper processes, configuration frontends or
// applications that are not viable as empty standalone launches. They remain
// installed for MIME/actions and direct use, but do not belong in the primary
// application catalogue.
const NON_LAUNCHER_DESKTOP_IDS: &[&str] = &[
    "foot-server.desktop",
    "footclient.desktop",
    "org.gnome.Adwaita1.Demo.desktop",
    "org.gnome.Decibels.desktop",
    "org.gnome.Yelp.desktop",
    "panel-preferences.desktop",
    "thunar-bulk-rename.desktop",
    "thunar-settings.desktop",
    "xfce4-about.desktop",
    // The settings have their own pages for these; `system-config-printer`
    // opens from there for a printer that needs a driver.
    "cups.desktop",
    "system-config-printer.desktop",
    "qt5ct.desktop",
    "qt6ct.desktop",
    // Tools for testing hardware that come along with libraries.
    "lstopo.desktop",
    "qv4l2.desktop",
    "qvidcap.desktop",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopApp {
    pub startup_wm_class: Option<String>,
    pub(crate) file_argv: Option<Vec<ExecArg>>,
    pub desktop_id: String,
    pub name: String,
    pub program: String,
    pub args: Vec<String>,
    pub terminal: bool,
    pub categories: Vec<String>,
    pub icon_name: Option<String>,
    /// Lowercase words the Hub search also finds the program by: its
    /// keywords and generic name (localized and English) and the name of
    /// its executable ("loupe" finds "Bildbetrachter").
    pub keywords: Vec<String>,
    name_key: String,
    exec_key: String,
}

impl DesktopApp {
    pub fn load_system() -> Vec<Self> {
        Self::load_from_dirs(desktop_app_dirs())
    }

    pub fn new(name: String, exec_argv: Vec<String>, terminal: bool) -> Self {
        let name = name.trim().to_string();
        let program = exec_argv.first().cloned().unwrap_or_default();
        let args = exec_argv.iter().skip(1).cloned().collect::<Vec<_>>();
        let exec = argv_to_display(&program, &args);
        Self {
            startup_wm_class: None,
            file_argv: None,
            desktop_id: String::new(),
            name_key: name.to_lowercase(),
            exec_key: exec.to_lowercase(),
            name,
            program,
            args,
            terminal,
            categories: Vec::new(),
            icon_name: None,
            keywords: Vec::new(),
        }
    }

    /// Entries of the `applications` folders `dirs`, in XDG order. Each
    /// desktop file ID (the path below the folder, `/` → `-`) counts once:
    /// the first folder that has it wins, and a winning entry that is
    /// Hidden, NoDisplay or otherwise unusable hides the ID.
    pub fn load_from_dirs(dirs: Vec<PathBuf>) -> Vec<Self> {
        let mut apps = Vec::new();
        let mut seen = HashSet::new();
        for dir in dirs {
            let mut files = Vec::new();
            collect_desktop_files(&dir, "", &mut files);
            files.sort();
            for (desktop_id, path) in files {
                if !seen.insert(desktop_id.clone()) {
                    continue;
                }
                apps.extend(Self::from_file(&path, desktop_id));
            }
        }
        apps.sort_by(cmp_apps);
        apps
    }

    fn from_file(path: &Path, desktop_id: String) -> Option<Self> {
        if !is_primary_launcher_entry(&desktop_id) {
            debug!(path=?path, "launcher ignored helper desktop entry");
            return None;
        }
        let raw = fs::read_to_string(path).ok()?;
        match Self::parse_entry(&raw, false, path.to_str()) {
            Ok(mut app) => {
                app.desktop_id = desktop_id;
                Some(app)
            }
            Err(reason) => {
                debug!(path=?path, reason, "launcher ignored desktop entry");
                None
            }
        }
    }

    pub fn parse(raw: &str) -> Result<Self, &'static str> {
        Self::parse_entry(raw, false, None)
    }

    /// Like [`Self::parse`], with the names for `locales`
    /// ([`locale_keys`]) instead of the process's locale.
    pub fn parse_localized(raw: &str, locales: &[String]) -> Result<Self, &'static str> {
        Self::parse_entry_in(raw, false, None, locales)
    }

    /// Resolve an installed MIME handler even when it is hidden from launch menus.
    /// Hidden/deleted entries and every other executable/visibility check still apply.
    pub fn parse_mime_handler(raw: &str) -> Result<Self, &'static str> {
        Self::parse_entry(raw, true, None)
    }

    fn parse_entry(
        raw: &str,
        allow_no_display: bool,
        location: Option<&str>,
    ) -> Result<Self, &'static str> {
        Self::parse_entry_in(raw, allow_no_display, location, process_locales())
    }

    fn parse_entry_in(
        raw: &str,
        allow_no_display: bool,
        location: Option<&str>,
        locales: &[String],
    ) -> Result<Self, &'static str> {
        let entry = DesktopEntry::parse(raw);
        if entry.get("Type") != Some("Application") {
            return Err("unsupported-type");
        }
        if entry.is_true("Hidden") || (entry.is_true("NoDisplay") && !allow_no_display) {
            return Err("hidden-or-nodisplay");
        }
        if entry
            .non_empty("OnlyShowIn")
            .is_some_and(|value| !desktop_env_list_contains(value, NIWOE_DESKTOP_ENV))
        {
            return Err("onlyshowin-excludes-niwoe");
        }
        if entry
            .non_empty("NotShowIn")
            .is_some_and(|value| desktop_env_list_contains(value, NIWOE_DESKTOP_ENV))
        {
            return Err("notshowin-includes-niwoe");
        }
        if entry
            .non_empty("TryExec")
            .is_some_and(|value| !is_executable_available(value.trim()))
        {
            return Err("tryexec-unavailable");
        }

        let name = entry.localized("Name", locales).ok_or("missing-name")?;
        let exec = entry.exec(location)?;
        let mut app = Self::new(
            name.to_owned(),
            launch_argv(&exec),
            entry.is_true("Terminal"),
        );
        if let Some(raw_categories) = entry.non_empty("Categories") {
            app.categories = parse_categories(raw_categories);
        }
        app.icon_name = entry.get("Icon").and_then(normalize_icon_name);
        app.keywords = search_keywords(&entry, locales, &app.program);
        app.startup_wm_class = entry.non_empty("StartupWMClass").map(str::to_owned);
        app.file_argv = file_argv(exec);
        if app.name.is_empty() || app.program.is_empty() {
            return Err("empty-name-or-exec");
        }
        Ok(app)
    }
}

/// The locale keys of this process (`LC_ALL`, `LC_MESSAGES`, `LANG`),
/// worked out once.
fn process_locales() -> &'static [String] {
    static LOCALES: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    LOCALES.get_or_init(|| {
        ["LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .find_map(|var| env::var(var).ok().filter(|value| !value.is_empty()))
            .map(|locale| locale_keys(&locale))
            .unwrap_or_default()
    })
}

/// Lowercase search words: `Keywords` and `GenericName`, localized and
/// plain, and the executable's file name; each once.
fn search_keywords(entry: &DesktopEntry, locales: &[String], program: &str) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    let mut push = |word: &str| {
        let word = word.trim().to_lowercase();
        if !word.is_empty() && !words.contains(&word) {
            words.push(word);
        }
    };
    for key in ["Keywords", "GenericName"] {
        for value in [entry.localized(key, locales), entry.non_empty(key)]
            .into_iter()
            .flatten()
        {
            value.split(';').for_each(&mut push);
        }
    }
    if let Some(exe) = Path::new(program).file_name().and_then(|n| n.to_str()) {
        push(exe);
    }
    words
}

/// The `Exec` arguments with their single `%f`/`%F` slot, when the program
/// comes first and there is exactly one file slot and no URL slot.
fn file_argv(exec: Vec<ExecArg>) -> Option<Vec<ExecArg>> {
    let slots = exec
        .iter()
        .filter(|arg| matches!(arg, ExecArg::Files(_)))
        .count();
    let single_file_slot = slots == 1
        && exec
            .iter()
            .all(|arg| !matches!(arg, ExecArg::Files('u' | 'U')));
    (single_file_slot && matches!(exec.first(), Some(ExecArg::Literal(_)))).then_some(exec)
}

fn is_primary_launcher_entry(desktop_id: &str) -> bool {
    !NON_LAUNCHER_DESKTOP_IDS.contains(&desktop_id)
}

fn parse_categories(raw: &str) -> Vec<String> {
    raw.split(';')
        .map(str::trim)
        .filter(|token| !token.is_empty())
        .map(|token| token.to_ascii_lowercase())
        .collect()
}

fn normalize_icon_name(raw: &str) -> Option<String> {
    let value = raw.trim();
    if value.is_empty() {
        return None;
    }
    if value.starts_with('/') {
        return Some(value.to_string());
    }
    let lowered = value.to_ascii_lowercase();
    if lowered.ends_with(".png") || lowered.ends_with(".svg") || lowered.ends_with(".xpm") {
        return value.rsplit_once('.').map(|(base, _)| base.to_string());
    }
    Some(value.to_string())
}

fn argv_to_display(program: &str, args: &[String]) -> String {
    std::iter::once(program)
        .chain(args.iter().map(String::as_str))
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn desktop_env_list_contains(value: &str, needle: &str) -> bool {
    value
        .split(';')
        .map(str::trim)
        .any(|entry| entry.eq_ignore_ascii_case(needle))
}

fn cmp_apps(left: &DesktopApp, right: &DesktopApp) -> Ordering {
    left.name_key
        .cmp(&right.name_key)
        .then_with(|| left.exec_key.cmp(&right.exec_key))
        .then_with(|| left.terminal.cmp(&right.terminal))
}

fn is_desktop_file(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("desktop"))
}

/// `.desktop` files below `dir` with their desktop file IDs; `prefix` is the
/// ID part of the folders above. Symlinked folders are not followed.
fn collect_desktop_files(dir: &Path, prefix: &str, out: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            collect_desktop_files(&path, &format!("{prefix}{name}-"), out);
        } else if is_desktop_file(&path) {
            out.push((format!("{prefix}{name}"), path));
        }
    }
}

fn desktop_app_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let mut seen = HashSet::new();
    let local = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")));
    if let Some(local) = local {
        push_unique_dir(&mut dirs, &mut seen, local.join("applications"));
    }
    let data_dirs = env::var("XDG_DATA_DIRS")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| XDG_DATA_DIRS_DEFAULT.to_string());
    for base in data_dirs
        .split(':')
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        push_unique_dir(
            &mut dirs,
            &mut seen,
            PathBuf::from(base).join("applications"),
        );
    }
    dirs
}

fn push_unique_dir(dirs: &mut Vec<PathBuf>, seen: &mut HashSet<PathBuf>, dir: PathBuf) {
    if seen.insert(dir.clone()) {
        dirs.push(dir);
    }
}

/// `binary_or_path` is an executable file, absolute or found in `PATH`
/// (`TryExec`).
pub fn is_executable_available(binary_or_path: &str) -> bool {
    if binary_or_path.is_empty() {
        return false;
    }
    let candidate = Path::new(binary_or_path);
    if candidate.is_absolute() {
        return is_executable_file(candidate);
    }
    env::var_os("PATH").is_some_and(|path| {
        env::split_paths(&path)
            .map(|entry| entry.join(binary_or_path))
            .any(|candidate| is_executable_file(&candidate))
    })
}

fn is_executable_file(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        path.metadata()
            .is_ok_and(|metadata| metadata.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        true
    }
}

#[cfg(test)]
mod tests;

//! Which installed programs can open which types: the `MimeType=` key of
//! every desktop entry in the `applications` folders.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use niwoe_app_catalog::DesktopEntry;

use crate::XdgDirs;

/// One program that can be chosen to open files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct App {
    /// Desktop file ID (`org.gnome.Papers.desktop`).
    pub id: String,
    /// Name in the user's language.
    pub name: String,
    /// `GenericName` in the user's language ("Webbrowser"), if any.
    pub generic_name: Option<String>,
    pub icon: Option<String>,
    /// The types it declares, as written (aliases not resolved).
    pub mime_types: Vec<String>,
    /// `NoDisplay=true`: a handler that is not listed in menus.
    pub no_display: bool,
    pub path: PathBuf,
}

/// The installed programs by desktop file ID. The first folder that has
/// an ID wins (the user's before the system's); a winning entry that is
/// `Hidden`, not an application, or whose `TryExec` is missing hides it.
#[derive(Debug, Default)]
pub struct DesktopIndex {
    apps: Vec<App>,
    by_id: HashMap<String, usize>,
    /// Type → apps that declare it, in folder order.
    by_mime: HashMap<String, Vec<usize>>,
}

impl DesktopIndex {
    pub fn load(dirs: &XdgDirs) -> Self {
        Self::load_from(&dirs.application_dirs(), &dirs.locales)
    }

    pub fn load_from(folders: &[PathBuf], locales: &[String]) -> Self {
        let mut index = DesktopIndex::default();
        let mut seen = std::collections::HashSet::new();
        for folder in folders {
            let mut files = Vec::new();
            collect(folder, "", &mut files);
            files.sort();
            for (id, path) in files {
                if !seen.insert(id.clone()) {
                    continue;
                }
                if let Some(app) = read_app(&path, id, locales) {
                    index.push(app);
                }
            }
        }
        index
    }

    fn push(&mut self, app: App) {
        let i = self.apps.len();
        self.by_id.insert(app.id.clone(), i);
        for mime in &app.mime_types {
            self.by_mime.entry(mime.clone()).or_default().push(i);
        }
        self.apps.push(app);
    }

    pub fn get(&self, id: &str) -> Option<&App> {
        self.by_id.get(id).map(|&i| &self.apps[i])
    }

    pub fn contains(&self, id: &str) -> bool {
        self.by_id.contains_key(id)
    }

    /// Programs that declare exactly `mime` (no aliases, no parents).
    pub fn declaring<'a>(&'a self, mime: &str) -> impl Iterator<Item = &'a App> + 'a {
        self.by_mime
            .get(mime)
            .into_iter()
            .flatten()
            .map(|&i| &self.apps[i])
    }

    pub fn apps(&self) -> &[App] {
        &self.apps
    }
}

fn read_app(path: &Path, id: String, locales: &[String]) -> Option<App> {
    let raw = std::fs::read_to_string(path).ok()?;
    let entry = DesktopEntry::parse(&raw);
    if entry.get("Type").is_some_and(|t| t != "Application") || entry.is_true("Hidden") {
        return None;
    }
    if let Some(try_exec) = entry.non_empty("TryExec") {
        if !niwoe_app_catalog::is_executable_available(try_exec) {
            return None;
        }
    }
    entry.non_empty("Exec")?;
    let name = entry.localized("Name", locales)?.to_owned();
    let mime_types = entry
        .get("MimeType")
        .unwrap_or("")
        .split(';')
        .map(str::trim)
        .filter(|m| m.contains('/'))
        .map(str::to_owned)
        .collect();
    Some(App {
        id,
        name,
        generic_name: entry
            .localized("GenericName", locales)
            .filter(|g| !g.is_empty())
            .map(str::to_owned),
        icon: entry.non_empty("Icon").map(str::to_owned),
        mime_types,
        no_display: entry.is_true("NoDisplay"),
        path: path.to_path_buf(),
    })
}

/// `.desktop` files below `dir` with their IDs (subfolder names joined
/// with `-`). Symlinked folders are not followed.
fn collect(dir: &Path, prefix: &str, out: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            collect(&path, &format!("{prefix}{name}-"), out);
        } else if name.ends_with(".desktop") {
            out.push((format!("{prefix}{name}"), path));
        }
    }
}

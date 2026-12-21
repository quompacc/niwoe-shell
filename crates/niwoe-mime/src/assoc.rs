//! Default programs and associations after the XDG "Association between
//! MIME types and applications" spec: the `mimeapps.list` files in their
//! lookup order, the user's first.

use std::path::{Path, PathBuf};

use crate::{DesktopIndex, MimeDb, XdgDirs};

pub(crate) const DEFAULTS: &str = "Default Applications";
pub(crate) const ADDED: &str = "Added Associations";
pub(crate) const REMOVED: &str = "Removed Associations";

/// One parsed `mimeapps.list`: per group the `type → [desktop IDs]` lines
/// in file order.
#[derive(Debug, Default, Clone)]
pub(crate) struct ListFile {
    pub(crate) path: PathBuf,
    defaults: Vec<(String, Vec<String>)>,
    added: Vec<(String, Vec<String>)>,
    removed: Vec<(String, Vec<String>)>,
}

impl ListFile {
    pub(crate) fn parse(path: PathBuf, text: &str) -> Self {
        let mut file = ListFile {
            path,
            ..Self::default()
        };
        let mut group: Option<&str> = None;
        for line in text.lines().map(str::trim) {
            if line.starts_with('#') || line.is_empty() {
                continue;
            }
            if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                group = [DEFAULTS, ADDED, REMOVED].into_iter().find(|g| *g == name);
                continue;
            }
            let Some(group) = group else { continue };
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let ids: Vec<String> = value
                .split(';')
                .map(str::trim)
                .filter(|id| id.ends_with(".desktop") && !id.chars().any(char::is_control))
                .map(str::to_owned)
                .collect();
            let target = match group {
                DEFAULTS => &mut file.defaults,
                ADDED => &mut file.added,
                _ => &mut file.removed,
            };
            let key = key.trim();
            // A key given twice keeps its first line (like desktop entries).
            if !target.iter().any(|(k, _)| k == key) {
                target.push((key.to_owned(), ids));
            }
        }
        file
    }

    fn get<'a>(list: &'a [(String, Vec<String>)], mime: &str) -> &'a [String] {
        list.iter()
            .find(|(k, _)| k == mime)
            .map(|(_, v)| v.as_slice())
            .unwrap_or(&[])
    }
}

/// Who set the default program of a type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// The user's own `mimeapps.list` ("Von dir gewählt").
    User,
    /// A file of the system ("Vorgabe von NIWOE").
    System,
    /// No list names one; the first capable program is used.
    Implicit,
}

/// All `mimeapps.list` files, read once.
#[derive(Debug, Default)]
pub struct Associations {
    files: Vec<ListFile>,
    user: PathBuf,
}

impl Associations {
    pub fn load(dirs: &XdgDirs) -> Self {
        let files = dirs
            .mimeapps_files()
            .into_iter()
            .filter_map(|path| {
                let text = std::fs::read_to_string(&path).ok()?;
                Some(ListFile::parse(path, &text))
            })
            .collect();
        Self {
            files,
            user: dirs.user_mimeapps(),
        }
    }

    /// From explicit files (path, content) in lookup order; `user` names
    /// the user's own file among them.
    pub fn from_texts(files: &[(&Path, &str)], user: &Path) -> Self {
        Self {
            files: files
                .iter()
                .map(|(path, text)| ListFile::parse(path.to_path_buf(), text))
                .collect(),
            user: user.to_path_buf(),
        }
    }

    /// The default program for exactly `mime`: the first installed ID in
    /// a `[Default Applications]` line, file by file; else the most
    /// preferred associated program. With its origin.
    pub fn default_for(&self, mime: &str, apps: &DesktopIndex) -> Option<(String, Origin)> {
        self.listed_default(mime, |id| apps.contains(id))
            .or_else(|| {
                self.associated(mime, apps)
                    .into_iter()
                    .next()
                    .map(|id| (id, Origin::Implicit))
            })
    }

    /// The default program for exactly `mime` as the lists name it: the
    /// first ID that `installed` accepts, file by file. No fallback to
    /// associated programs.
    pub fn listed_default(
        &self,
        mime: &str,
        installed: impl Fn(&str) -> bool,
    ) -> Option<(String, Origin)> {
        self.files.iter().find_map(|file| {
            let id = ListFile::get(&file.defaults, mime)
                .iter()
                .find(|id| installed(id))?;
            Some((id.clone(), self.origin_of(file)))
        })
    }

    /// The system's default for exactly `mime` (what applies once the
    /// user's own entry is gone): the lists outside the user's folder.
    pub fn preset_for(&self, mime: &str, apps: &DesktopIndex) -> Option<String> {
        self.files
            .iter()
            .filter(|file| self.origin_of(file) == Origin::System)
            .find_map(|file| {
                ListFile::get(&file.defaults, mime)
                    .iter()
                    .find(|id| apps.contains(id))
                    .cloned()
            })
    }

    /// The user's files: mimeapps.list and <desktop>-mimeapps.list in
    /// $XDG_CONFIG_HOME.
    fn origin_of(&self, file: &ListFile) -> Origin {
        if file.path.parent() == self.user.parent() {
            Origin::User
        } else {
            Origin::System
        }
    }

    /// The default program for `mime` or, failing that, for its nearest
    /// ancestor that has one (a C file opens in the text editor).
    pub fn default_with_parents(
        &self,
        mime: &str,
        db: &MimeDb,
        apps: &DesktopIndex,
    ) -> Option<(String, Origin)> {
        db.ancestors(mime)
            .into_iter()
            .find_map(|m| self.default_for(m, apps))
    }

    /// Programs associated with exactly `mime`, most preferred first:
    /// `[Added Associations]` file by file, then the desktop entries that
    /// declare it. `[Removed Associations]` hides a program in the files
    /// after the one that removes it and in the desktop entries.
    pub fn associated(&self, mime: &str, apps: &DesktopIndex) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut removed: Vec<&str> = Vec::new();
        for file in &self.files {
            for id in ListFile::get(&file.added, mime) {
                if apps.contains(id) && !removed.contains(&id.as_str()) && !out.contains(id) {
                    out.push(id.clone());
                }
            }
            removed.extend(
                ListFile::get(&file.removed, mime)
                    .iter()
                    .map(String::as_str),
            );
        }
        for app in apps.declaring(mime) {
            if !removed.contains(&app.id.as_str()) && !out.contains(&app.id) {
                out.push(app.id.clone());
            }
        }
        out
    }

    /// The programs for a file of type `mime`, split like the "Öffnen mit"
    /// dialog: those for the type itself (default first) and those that
    /// only take one of its ancestors (`text/plain` for a C file).
    pub fn candidates(&self, mime: &str, db: &MimeDb, apps: &DesktopIndex) -> Candidates {
        let ancestors = db.ancestors(mime);
        let mut exact: Vec<String> = Vec::new();
        let canonical = ancestors[0];
        if let Some((id, _)) = self.default_for(canonical, apps) {
            exact.push(id);
        }
        // Aliases name the same type: their programs count as exact.
        let aliases = std::iter::once(mime).filter(|m| *m != canonical);
        for m in std::iter::once(canonical).chain(aliases) {
            for id in self.associated(m, apps) {
                if !exact.contains(&id) {
                    exact.push(id);
                }
            }
        }
        let mut related: Vec<String> = Vec::new();
        for ancestor in ancestors.iter().skip(1) {
            if *ancestor == crate::db::OCTET_STREAM {
                continue;
            }
            // The ancestor's default first (the text editor for a script).
            let default = self.default_for(ancestor, apps).map(|(id, _)| id);
            for id in default.into_iter().chain(self.associated(ancestor, apps)) {
                if !exact.contains(&id) && !related.contains(&id) {
                    related.push(id);
                }
            }
        }
        Candidates { exact, related }
    }

    /// The user's own file (the only one NIWOE writes).
    pub fn user_file(&self) -> &Path {
        &self.user
    }
}

/// The programs for a type, see [`Associations::candidates`].
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Candidates {
    /// For the type itself; the default first.
    pub exact: Vec<String>,
    /// Only for an ancestor type.
    pub related: Vec<String>,
}

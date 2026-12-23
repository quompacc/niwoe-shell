//! Saving (boards 04 and 06, states of board 09): the name with its type,
//! the target folder with its free room, what keeps saving there, making
//! a folder, and the answer (after asking before overwriting, see
//! `confirm.rs`).

use niwoe_i18n::{mark, t};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use niwoe_tokens::FileDialog;

use super::confirm::Confirm;
use super::content::Step;
use super::crumbs::place_name;
use super::dialog::{Action, Dialog, Purpose};
use super::dialog_keys::{Key, Mods};
use super::field::{Edit, Field};
use super::hold::Fix;
use crate::files::{disk, name, uri};
use crate::portal::{Answer, Options};

const D: FileDialog = FileDialog::DEFAULT;
pub const NEW_FOLDER: &str = mark!("New folder");

/// Room and the right to write in one folder, looked up once per folder.
#[derive(Debug, Clone, PartialEq)]
pub struct Space {
    pub dir: PathBuf,
    pub free: Option<u64>,
    pub writable: bool,
    /// Looked up while the folder could not be read.
    pub failed: bool,
    /// Whether the open folder takes a new folder.
    pub here_writable: bool,
}

/// What a fix in the note does.
#[derive(Debug, Clone, PartialEq)]
pub enum Remedy {
    /// Take this name instead.
    Name(String),
    /// Go to this folder.
    Go(PathBuf),
}

/// What keeps saving here, with a way out.
#[derive(Debug, Clone, PartialEq)]
pub struct Trouble {
    pub text: String,
    pub fix: Option<(&'static str, Remedy)>,
}

impl Dialog {
    /// Turn the dialog into one that saves (`many`: SaveFiles).
    pub fn for_saving(&mut self, options: &Options, many: bool) {
        self.purpose = if many {
            Purpose::SaveMany(
                options
                    .files
                    .iter()
                    .map(|b| String::from_utf8_lossy(b).into_owned())
                    .filter(|n| !matches!(n.as_str(), "" | "." | "..") && !n.contains('/'))
                    .collect(),
            )
        } else {
            Purpose::Save
        };
        self.browser.multiple = false;
        self.browser.folders_only = many;
        let label = options.accept_label.as_deref().map(|l| l.replace('_', ""));
        self.label = match label {
            Some(l) if !l.trim().is_empty() => l,
            _ => t!("Save").into(),
        };
        if many {
            return;
        }
        // The file saved again: its folder and its name.
        let again = options
            .current_file
            .as_ref()
            .map(|b| PathBuf::from(std::ffi::OsStr::from_bytes(b)))
            .filter(|p| p.is_absolute());
        let mut text = options.current_name.clone().unwrap_or_default();
        if let Some(file) = again {
            if let Some(dir) = file.parent().filter(|d| d.is_dir()) {
                self.browser.dir = dir.to_path_buf();
            }
            if let Some(n) = file.file_name() {
                text = n.to_string_lossy().into_owned();
            }
        }
        let ext = self.filter_extension();
        if text.trim().is_empty() {
            text = format!(
                "{}{}",
                niwoe_i18n::t!("Untitled"),
                ext.as_deref().unwrap_or("")
            );
        }
        self.name.set(&text);
        self.first_extension = name::split(&text).1.to_owned();
        self.own_extension = self.own_extension_now();
        let stem = name::split(&text).0.len();
        self.name.select(0, stem);
        self.name_focus = true;
    }

    /// The extension the chosen filter stands for (".pdf").
    pub fn filter_extension(&self) -> Option<String> {
        let b = &self.browser;
        let filter = b.filter.and_then(|i| b.filters.get(i))?;
        // The name's own one when it fits the type (".html" of ".htm, .html").
        let own = name::split(&self.name.text).1;
        if !own.is_empty() && name::has_extension(filter, own) {
            return Some(own.to_ascii_lowercase());
        }
        name::extension(filter)
    }

    /// The folder an answer goes to: the chosen folder, else the open one.
    pub fn target_dir(&self) -> PathBuf {
        if self.purpose != Purpose::Save {
            let mut chosen = self
                .browser
                .visible
                .iter()
                .map(|&i| &self.browser.entries[i as usize])
                .filter(|e| e.chosen && e.dir);
            if let (Some(e), None) = (chosen.next(), chosen.next()) {
                return e.path_in(&self.browser.dir);
            }
        }
        self.browser.dir.clone()
    }

    /// Look up room and rights of the target folder when it changed (or
    /// went away meanwhile).
    pub(super) fn update_space(&mut self) {
        if self.purpose == Purpose::Open {
            return;
        }
        let dir = self.target_dir();
        let failed = self.browser.error.is_some();
        if self
            .space
            .as_ref()
            .is_some_and(|s| s.dir == dir && s.failed == failed)
        {
            return;
        }
        self.space = Some(Space {
            free: disk::space(&dir).map(|(_, free)| free).filter(|_| !failed),
            writable: disk::writable(&dir),
            here_writable: disk::writable(&self.browser.dir),
            failed,
            dir,
        });
    }

    /// Whether mark!("New folder") can work in the open folder.
    pub(super) fn writable_here(&self) -> bool {
        self.space.as_ref().is_none_or(|s| s.here_writable)
    }

    /// The folder cannot be read; an empty one is no hindrance.
    pub(super) fn stuck(&self) -> bool {
        self.hold.is_some() && self.browser.error.is_some()
    }

    /// What keeps saving here, if anything.
    pub(super) fn find_trouble(&self) -> Option<Trouble> {
        if !self.saving() || self.stuck() {
            return None;
        }
        if let Some(space) = self.space.as_ref().filter(|s| !s.writable) {
            let place = place_name(&space.dir, &self.home);
            let fix = (space.dir != self.home)
                .then(|| (t!("Home folder"), Remedy::Go(self.home.clone())));
            return Some(Trouble {
                text: t!(
                    "Saving in “{place}” is not allowed (read-only).",
                    place = place
                ),
                fix,
            });
        }
        if self.purpose != Purpose::Save {
            return None;
        }
        let problem = name::check(&self.name.text, D.name_max)?;
        Some(Trouble {
            text: problem.text(&self.name.text),
            fix: problem
                .suggestion()
                .map(|s| (t!("Take suggestion"), Remedy::Name(s.to_owned()))),
        })
    }

    /// Take the fix of the trouble.
    pub fn take_fix(&mut self) -> Action {
        let Some((_, remedy)) = self.trouble.as_ref().and_then(|t| t.fix.clone()) else {
            return Action::Redraw;
        };
        match remedy {
            Remedy::Name(n) => {
                self.name.set(&n);
                self.name_focus = true;
                self.relayout();
                Action::Redraw
            }
            Remedy::Go(dir) => self.go(dir),
        }
    }

    /// A way out of a state of board 09.
    pub fn hold_fix(&mut self, i: usize) -> Action {
        let Some(fix) = self
            .hold
            .as_ref()
            .and_then(|h| h.buttons.get(i))
            .map(|b| b.1)
        else {
            return Action::Redraw;
        };
        match fix {
            Fix::Back => match self.browser.back() {
                Some(g) => self.listing(g),
                None => Action::Redraw,
            },
            Fix::Home => {
                let home = self.home.clone();
                self.go(home)
            }
            Fix::Retry => {
                let g = self.browser.reload();
                self.listing(g)
            }
            Fix::Widen => self.set_scope(true),
            Fix::Clear => self.clear_search(),
        }
    }

    /// A new filter while saving: the name follows its extension unless
    /// the user chose one.
    pub fn follow_filter(&mut self) {
        if self.purpose != Purpose::Save || self.own_extension {
            return;
        }
        let b = &self.browser;
        let Some(filter) = b.filter.and_then(|i| b.filters.get(i)) else {
            return;
        };
        let has = |ext: &str| !ext.is_empty() && name::has_extension(filter, ext);
        if has(name::split(&self.name.text).1) {
            return;
        }
        let ext = if has(&self.first_extension) {
            Some(self.first_extension.clone())
        } else {
            name::extension(filter)
        };
        if let Some(ext) = ext {
            let renamed = name::with_extension(&self.name.text, &ext);
            let stem = name::split(&renamed).0.len();
            self.name.set(&renamed);
            self.name.select(0, stem);
        }
    }

    /// Whether the name's extension is not the chosen type's.
    fn own_extension_now(&self) -> bool {
        let b = &self.browser;
        let ext = name::split(&self.name.text).1;
        b.filter
            .and_then(|i| b.filters.get(i))
            .is_some_and(|f| name::extension(f).is_some() && !name::has_extension(f, ext))
    }

    /// After the name was edited.
    pub(super) fn name_edited(&mut self) {
        self.own_extension = self.own_extension_now();
        self.relayout();
    }

    /// A press in the name field `x` pixels from its text's start.
    pub fn press_name(&mut self, x: f32, extend: bool) -> Action {
        self.name_focus = true;
        self.name.click(x, D.body_size, extend);
        Action::Redraw
    }

    /// Where the name's text starts in the field.
    pub fn name_text_x(&self) -> f32 {
        self.name_rect.x + D.row_pad as f32 + D.name_icon as f32 + D.card_pad as f32
    }

    /// A file clicked while saving lends its name.
    pub fn borrow_name(&mut self, vis: usize) {
        if self.purpose != Purpose::Save {
            return;
        }
        let Some(e) = self.browser.entry(vis).filter(|e| !e.dir) else {
            return;
        };
        let text = e.name.to_string();
        self.name.set(&text);
        self.name.select(0, name::split(&text).0.len());
        self.name_edited();
    }

    /// Keys while the name field has the keyboard.
    pub fn name_key(&mut self, key: Key, mods: Mods, text: &str) -> Action {
        match self.name.key(key, mods, text) {
            Edit::Changed => {
                self.name_edited();
                Action::Redraw
            }
            Edit::Moved => Action::Redraw,
            Edit::Pass => match key {
                Key::Enter => self.save(),
                Key::Escape => Action::Answer(Answer::Cancelled),
                Key::Tab | Key::Down => {
                    self.name_focus = false;
                    if self.browser.focus.is_none() {
                        if let Some(to) = self.content.step(None, Step::Down) {
                            self.browser.focus_to(to, false, false);
                        }
                    }
                    self.after_choice()
                }
                _ => Action::None,
            },
        }
    }

    /// Start making a folder in the open one.
    pub fn start_new_folder(&mut self) -> Action {
        if !self.writable_here() || self.browser.error.is_some() {
            // No folder can be made here; the button is not shown.
            return Action::None;
        }
        let b = &self.browser;
        let taken = |n: &str| b.entries.iter().any(|e| &*e.name == n);
        let mut field = Field::new(&name::new_folder(taken));
        field.select_all();
        self.new_folder = Some(field);
        self.new_folder_error = None;
        self.scroll = 0.0;
        self.relayout();
        Action::Redraw
    }

    /// Keys while a new folder is being named.
    pub fn new_folder_key(&mut self, key: Key, mods: Mods, text: &str) -> Action {
        let Some(field) = self.new_folder.as_mut() else {
            return Action::None;
        };
        match field.key(key, mods, text) {
            Edit::Changed => {
                self.new_folder_error = None;
                Action::Redraw
            }
            Edit::Moved => Action::Redraw,
            Edit::Pass => match key {
                Key::Enter => self.make_folder(),
                Key::Escape => {
                    self.new_folder = None;
                    self.relayout();
                    Action::Redraw
                }
                _ => Action::None,
            },
        }
    }

    /// Make the named folder and go into it.
    fn make_folder(&mut self) -> Action {
        let Some(field) = self.new_folder.as_ref() else {
            return Action::None;
        };
        let typed = field.text.clone();
        if let Some(problem) = name::check(&typed, D.name_max) {
            self.new_folder_error = Some(problem.text(&typed));
            return Action::Redraw;
        }
        let path = self.browser.dir.join(&typed);
        match std::fs::create_dir(&path) {
            Ok(()) => {
                self.new_folder = None;
                self.go(path)
            }
            Err(e) => {
                self.new_folder_error = Some(match e.kind() {
                    std::io::ErrorKind::AlreadyExists => {
                        t!("“{name}” already exists.", name = typed)
                    }
                    std::io::ErrorKind::PermissionDenied => {
                        t!("Creating a folder is not allowed here.").into()
                    }
                    _ => t!("The folder could not be created ({error}).", error = e),
                });
                Action::Redraw
            }
        }
    }

    /// The main button while saving.
    pub fn save(&mut self) -> Action {
        if self.trouble.is_some() || self.stuck() {
            return Action::Redraw;
        }
        let dir = self.target_dir();
        match &self.purpose {
            Purpose::Save => {
                let typed = self.name.text.clone();
                let path = dir.join(&typed);
                if path.is_dir() {
                    // A folder's name: go in, as GTK does.
                    return self.go(path);
                }
                if !taken(&path) {
                    return answer(&[path]);
                }
                let existing = self.browser.entries.iter().find(|e| *e.name == *typed);
                let facts = existing.map(|e| (e.amount.to_string(), e.date.to_string()));
                let keep = name::keep_both(&typed, |n| taken(&dir.join(n)));
                let place = place_name(&dir, &self.home);
                self.confirm = Some(Confirm::single(&typed, &place, facts, &dir, &keep));
            }
            Purpose::SaveMany(names) => {
                let clash: Vec<&String> = names.iter().filter(|n| taken(&dir.join(n))).collect();
                if clash.is_empty() {
                    let paths: Vec<PathBuf> = names.iter().map(|n| dir.join(n)).collect();
                    return answer(&paths);
                }
                let place = place_name(&dir, &self.home);
                self.confirm = Some(Confirm::many(names, clash.len(), &place, &dir));
            }
            _ => return Action::None,
        }
        self.relayout();
        Action::Redraw
    }
}

/// Something has this name, also a link that leads nowhere: writing to it
/// would create the file it names.
pub fn taken(path: &Path) -> bool {
    path.symlink_metadata().is_ok()
}

/// The answer with these files.
pub fn answer(paths: &[PathBuf]) -> Action {
    Action::Answer(Answer::Files {
        uris: paths.iter().map(|p| uri::from_path(p)).collect(),
    })
}

/// "Downloads › Linux-Abbilder": the last two steps of `dir`.
pub fn short_path(dir: &Path, home: &Path) -> String {
    let name = place_name(dir, home);
    if crate::files::shares::root(dir).is_some_and(|(_, root)| root == dir) {
        return name;
    }
    match dir.parent() {
        Some(parent) if dir != home => format!("{} › {name}", place_name(parent, home)),
        // The home folder shows where it lives.
        _ => dir.to_string_lossy().into_owned(),
    }
}

#[cfg(test)]
#[path = "save_tests.rs"]
mod tests;

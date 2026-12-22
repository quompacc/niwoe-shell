//! The texts that follow the dialog's state: the main button, the
//! filter, the note under the files, the facts beside them.

use niwoe_i18n::t;
use std::sync::Arc;

use super::crumbs::place_name;
use super::dialog::{Dialog, Purpose};
use super::save::short_path;
use crate::files::browser::{Outcome, View};
use crate::files::preview::Preview;
use crate::files::{format, Failure};

/// Texts that follow the state, made when it changes.
#[derive(Debug, Default)]
pub struct Texts {
    pub accept: String,
    pub accept_on: bool,
    pub filter: String,
    pub note: String,
    pub summary: String,
    pub facts_title: String,
    pub facts_kind: String,
    pub facts: Vec<(&'static str, String)>,
    pub facts_mime: Option<(Arc<str>, bool)>,
    /// The grid's caption over the files ("DATEIEN · 8").
    pub files_caps: String,
    /// Saving and choosing a folder: the target instead of the facts.
    pub target: Option<TargetFacts>,
}

/// The facts card while saving or choosing a folder (boards 04 and 06).
#[derive(Debug, Default, Clone, PartialEq)]
pub struct TargetFacts {
    pub caps: &'static str,
    pub name: String,
    pub path: String,
    /// Label, value, and for yes/no values whether it is yes.
    pub rows: Vec<(&'static str, String, Option<bool>)>,
    /// SaveFiles: the names, and whether one is there already.
    pub files: Vec<(String, bool)>,
    pub foot: String,
}

impl Dialog {
    pub(super) fn refresh_texts(&mut self) {
        self.texts.target = self.target_facts();
        let facts_px = self.facts_px();
        let blocked = self.trouble.is_some() || self.stuck();
        let ext = (self.purpose == Purpose::Save)
            .then(|| self.filter_extension())
            .flatten();
        let b = &self.browser;
        let t = &mut self.texts;
        let count = b.accept_count();
        t.accept = if count > 1 && self.label == t!("Open") {
            t!("Open {count}", count = count)
        } else if count > 1 {
            format!("{} ({count})", self.label)
        } else {
            self.label.clone()
        };
        t.accept_on = !matches!(b.accept(), Outcome::Nothing);
        match &self.purpose {
            Purpose::Open => {}
            Purpose::Folder => {
                if self.label == t!("Choose") {
                    let target = t.target.as_ref().map_or("", |f| f.name.as_str());
                    t.accept = t!("Choose “{name}”", name = target);
                }
                t.accept_on = b.error.is_none();
            }
            Purpose::Save | Purpose::SaveMany(_) => {
                t.accept = self.label.clone();
                t.accept_on = !blocked;
            }
        }
        t.filter = b
            .filter
            .and_then(|i| b.filters.get(i))
            .map(|f| f.name.clone())
            .unwrap_or_else(|| t!("All files").into());
        if let Some(ext) = ext.filter(|e| !t.filter.contains(e.as_str())) {
            t.filter = format!("{} ({ext})", t.filter);
        }
        t.note = if let Some(Failure::Other(text)) = &b.error {
            text.clone()
        } else if let Some(trouble) = &self.trouble {
            trouble.text.clone()
        } else if b.error.is_some() || self.hold.is_some() {
            String::new()
        } else if b.loading && b.visible.is_empty() {
            t!("Reading …").into()
        } else if b.filtered_out > 0 {
            let n = b.filtered_out;
            if n == 1 {
                t!(
                    "1 file is hidden by the filter “{filter}”.",
                    filter = t.filter
                )
            } else {
                t!(
                    "{count} files are hidden by the filter “{filter}”.",
                    count = n,
                    filter = t.filter
                )
            }
        } else {
            match self.purpose {
                Purpose::Open => String::new(),
                Purpose::Save => {
                    t!("Existing files are paler: a click takes over the name.").into()
                }
                Purpose::Folder => t!("Only folders are shown here. A double click opens a folder, “Choose” takes the selected one.")
                    .into(),
                Purpose::SaveMany(_) => t!("Only folders are shown here. A double click opens a folder; with none selected, the open one is used.")
                    .into(),
            }
        };
        let files = b
            .visible
            .iter()
            .filter(|&&i| !b.entries[i as usize].dir)
            .count();
        t.files_caps = t!("FILES · {count}", count = files);
        let (n, size) = b.chosen_sum();
        t.summary = if n > 1 {
            t!(
                "{count} selected · {size} in total",
                count = n,
                size = format::size(size)
            )
        } else {
            String::new()
        };
        let place = place_name(&b.dir, &self.home);
        t.facts.clear();
        match b.focused() {
            Some(e) => {
                t.facts_title = e.name.to_string();
                t.facts_kind = e.kind.to_string();
                let seen = self.previews.get(super::previews::key(&b.dir, e), facts_px);
                let size = match seen {
                    Some(Preview::Text {
                        lines: Some(lines), ..
                    }) => format!("{} · {}", e.amount, lines_text(*lines)),
                    _ => e.amount.to_string(),
                };
                t.facts.push((t!("Size"), size));
                if let Some(Preview::Image { width, height, .. }) = seen {
                    if *width > 0 {
                        t.facts
                            .push((t!("Dimensions"), format!("{width} × {height} px")));
                    }
                }
                t.facts.push((t!("Changed"), e.date.to_string()));
                let place = if e.place.is_empty() {
                    place
                } else {
                    e.place.to_string()
                };
                t.facts.push((t!("Location"), place));
                t.facts_mime = Some((Arc::clone(&e.mime), e.dir));
            }
            None if b.view != View::Folder => {
                let n = b.visible.len() as u32;
                if let View::Search { text, root } = &b.view {
                    t.facts_title = t!("“{text}”", text = text);
                    t.facts_kind = t!("Search by name").into();
                    t.facts.push((t!("Results"), n.to_string()));
                    t.facts
                        .push((t!("Searched in"), place_name(root, &self.home)));
                } else {
                    t.facts_title = niwoe_i18n::tr(super::sidebar::RECENT).into();
                    t.facts_kind = t!("Files that still exist").into();
                    t.facts.push((t!("Count"), file_count(n as usize)));
                }
                t.facts_mime = None;
            }
            None => {
                t.facts_title = place;
                t.facts_kind = t!("Folder").into();
                let shown = b.entries.iter().filter(|e| !e.hidden).count();
                t.facts.push((t!("Content"), format::count(shown as u32)));
                t.facts_mime = None;
            }
        }
    }

    /// The target's facts while saving or choosing a folder.
    fn target_facts(&self) -> Option<TargetFacts> {
        if self.purpose == Purpose::Open {
            return None;
        }
        let b = &self.browser;
        let dir = self.target_dir();
        let mut f = TargetFacts {
            caps: if self.purpose == Purpose::Folder {
                t!("CHOSEN")
            } else {
                t!("SAVE IN")
            },
            name: place_name(&dir, &self.home),
            path: short_path(&dir, &self.home),
            ..TargetFacts::default()
        };
        let content = if b.error.is_some() {
            t!("unknown").to_owned()
        } else if dir == b.dir {
            let shown = b.entries.iter().filter(|e| !e.hidden);
            let (dirs, files) = shown.fold(
                (0, 0),
                |(d, f), e| {
                    if e.dir {
                        (d + 1, f)
                    } else {
                        (d, f + 1)
                    }
                },
            );
            match (dirs, files) {
                (0, 0) => t!("empty").to_owned(),
                (d, 0) => folders(d),
                (0, f) => file_count(f),
                (d, f) => format!("{}, {}", folders(d), file_count(f)),
            }
        } else {
            b.focused()
                .filter(|e| e.dir)
                .map_or(String::new(), |e| e.amount.to_string())
        };
        let space = self.space.as_ref().filter(|s| s.dir == dir);
        let free = space
            .and_then(|s| s.free)
            .map_or(t!("unknown").to_owned(), format::size);
        let writable = space.is_some_and(|s| s.writable);
        f.rows.push((t!("Content"), content, None));
        f.rows.push((t!("Free space"), free, None));
        match &self.purpose {
            Purpose::Folder => {
                let yes = if writable { t!("yes") } else { t!("no") };
                f.rows.push((t!("Writable"), yes.into(), Some(writable)));
                let open = place_name(&b.dir, &self.home);
                f.foot = t!(
                    "With none selected, the open folder is used (“{name}”).",
                    name = open
                );
            }
            Purpose::SaveMany(names) => {
                f.files = names
                    .iter()
                    .map(|n| (n.clone(), super::save::taken(&dir.join(n))))
                    .collect();
                let clash = f.files.iter().filter(|(_, c)| *c).count();
                if clash > 0 {
                    f.foot = t!(
                        "{count} of them already exist there; you will be asked.",
                        count = clash
                    );
                }
            }
            _ => {
                if !writable {
                    f.rows.push((t!("Writable"), t!("no").into(), Some(false)));
                }
            }
        }
        Some(f)
    }
}

fn lines_text(n: usize) -> String {
    if n == 1 {
        t!("1 line").into()
    } else {
        t!("{count} lines", count = n)
    }
}

fn folders(n: usize) -> String {
    if n == 1 {
        t!("1 folder").into()
    } else {
        t!("{count} folders", count = n)
    }
}

fn file_count(n: usize) -> String {
    if n == 1 {
        t!("1 file").into()
    } else {
        t!("{count} files", count = n)
    }
}

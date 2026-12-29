//! Browsing one folder: where the dialog is, where it was, the order of
//! the files, which of them show (hidden files, the app's filter, only
//! folders), which are chosen and which one has the keyboard focus.
//! No I/O: listings come in from the worker (`receive`), the window side
//! asks for them with the generation this returns.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering as AtomicOrdering};
use std::sync::Arc;

use super::filter::Filter;
use super::Entry;

#[path = "browser_beside.rs"]
mod beside;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sort {
    Name,
    Modified,
    Size,
    Kind,
    Created,
    Owner,
    Rights,
}

/// What opening an item or pressing the main button leads to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Go into this folder.
    Enter(PathBuf),
    /// Answer the app with these.
    Choose(Vec<PathBuf>),
    Nothing,
}

/// What the files are: the open folder, search hits below a folder, or
/// the recently used files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum View {
    Folder,
    Search {
        text: String,
        root: PathBuf,
    },
    Recent,
    /// What was thrown away, on every drive.
    Trash,
}

pub struct Browser {
    pub dir: PathBuf,
    pub view: View,
    /// The order before "Zuletzt verwendet" sorted by time.
    sort_before: Option<(Sort, bool)>,
    back: Vec<PathBuf>,
    forward: Vec<PathBuf>,
    /// Sorted: folders first, then by `sort`.
    pub entries: Vec<Entry>,
    /// Indices into `entries` of what shows, in order.
    pub visible: Vec<u32>,
    /// Index into `visible`.
    pub focus: Option<usize>,
    anchor: Option<usize>,
    pub sort: Sort,
    pub descending: bool,
    pub show_hidden: bool,
    pub filters: Arc<[Filter]>,
    pub filter: Option<usize>,
    pub multiple: bool,
    pub folders_only: bool,
    /// "Alles auswählen" takes folders as well (the file manager).
    pub folders_too: bool,
    pub loading: bool,
    pub error: Option<super::Failure>,
    /// Files the filter hides (hidden files not counted unless shown).
    pub filtered_out: usize,
    pub generation: u64,
    /// The newest generation, read by the worker to stop old listings.
    pub latest: Arc<AtomicU64>,
    /// After a reload or going up: what gets chosen and focused again.
    keep: Vec<Box<str>>,
    keep_focus: Option<Box<str>>,
}

impl Browser {
    pub fn new(dir: PathBuf, filters: Arc<[Filter]>, filter: Option<usize>) -> Self {
        Browser {
            dir,
            view: View::Folder,
            sort_before: None,
            back: Vec::new(),
            forward: Vec::new(),
            entries: Vec::new(),
            visible: Vec::new(),
            focus: None,
            anchor: None,
            sort: Sort::Name,
            descending: false,
            show_hidden: false,
            filters,
            filter,
            multiple: false,
            folders_only: false,
            folders_too: false,
            loading: false,
            error: None,
            filtered_out: 0,
            generation: 0,
            latest: Arc::new(AtomicU64::new(0)),
            keep: Vec::new(),
            keep_focus: None,
        }
    }

    /// Start a new listing of `dir`; the caller sends the job.
    fn begin(&mut self) -> u64 {
        self.generation += 1;
        self.latest.store(self.generation, AtomicOrdering::Relaxed);
        self.entries.clear();
        self.visible.clear();
        self.focus = None;
        self.anchor = None;
        self.loading = true;
        self.error = None;
        self.filtered_out = 0;
        self.generation
    }

    /// Show the first listing of the start folder.
    pub fn start(&mut self) -> u64 {
        self.begin()
    }

    /// Search below `root` for names containing `text`.
    pub fn search(&mut self, text: String, root: PathBuf) -> u64 {
        self.leave_recent();
        self.view = View::Search { text, root };
        self.keep.clear();
        self.keep_focus = None;
        self.begin()
    }

    /// The recently used files, newest first.
    pub fn recent(&mut self) -> u64 {
        self.newest_first(View::Recent)
    }

    /// What was thrown away, the last first.
    pub fn trash(&mut self) -> u64 {
        self.newest_first(View::Trash)
    }

    fn newest_first(&mut self, view: View) -> u64 {
        if self.view != view {
            self.leave_recent();
            self.sort_before = Some((self.sort, self.descending));
            self.sort = Sort::Modified;
            self.descending = true;
        }
        self.view = view;
        self.keep.clear();
        self.keep_focus = None;
        self.begin()
    }

    /// Go into `dir` with the focus on `name` ("Ordner zeigen").
    pub fn reveal_in(&mut self, dir: PathBuf, name: Box<str>) -> u64 {
        let generation = self.go(dir);
        self.keep_focus = Some(name);
        generation
    }

    /// Back to the open folder from a search or the recent files.
    pub fn folder(&mut self) -> u64 {
        self.leave_view();
        self.keep.clear();
        self.keep_focus = None;
        self.begin()
    }

    fn leave_view(&mut self) {
        self.leave_recent();
        self.view = View::Folder;
    }

    fn leave_recent(&mut self) {
        if let Some((sort, descending)) = self.sort_before.take() {
            self.sort = sort;
            self.descending = descending;
        }
    }

    /// Go into `dir`.
    pub fn go(&mut self, dir: PathBuf) -> u64 {
        self.leave_view();
        if dir != self.dir {
            let from = std::mem::replace(&mut self.dir, dir);
            self.back.push(from);
            self.forward.clear();
        }
        self.keep.clear();
        self.keep_focus = None;
        self.begin()
    }

    pub fn can_go_back(&self) -> bool {
        !self.back.is_empty() || self.view != View::Folder
    }

    pub fn can_go_forward(&self) -> bool {
        !self.forward.is_empty()
    }

    pub fn back(&mut self) -> Option<u64> {
        if self.view != View::Folder {
            return Some(self.folder());
        }
        let dir = self.back.pop()?;
        let from = std::mem::replace(&mut self.dir, dir);
        self.keep_focus = child_name(&from, &self.dir);
        self.forward.push(from);
        self.keep.clear();
        Some(self.begin())
    }

    pub fn forward(&mut self) -> Option<u64> {
        let dir = self.forward.pop()?;
        self.leave_view();
        let from = std::mem::replace(&mut self.dir, dir);
        self.back.push(from);
        self.keep.clear();
        self.keep_focus = None;
        Some(self.begin())
    }

    /// Up to the parent; the folder we came from gets the focus.
    pub fn up(&mut self) -> Option<u64> {
        let parent = self.dir.parent()?.to_path_buf();
        let from = self.dir.clone();
        let generation = self.go(parent);
        self.keep_focus = child_name(&from, &self.dir);
        Some(generation)
    }

    /// Nothing can be said about what is in here: it is still being read,
    /// or cannot be.
    pub fn unknown(&self) -> bool {
        self.entries.is_empty() && (self.loading || self.error.is_some())
    }

    /// Read the folder again (it changed), keeping choice and focus.
    pub fn reload(&mut self) -> u64 {
        // Still being read: what was to be chosen then still is.
        if self.loading {
            let (keep, focus) = (self.keep.clone(), self.keep_focus.clone());
            let generation = self.begin();
            (self.keep, self.keep_focus) = (keep, focus);
            return generation;
        }
        self.keep = self
            .entries
            .iter()
            .filter(|e| e.chosen)
            .map(|e| e.name.clone())
            .collect();
        self.keep_focus = self.focused().map(|e| e.name.clone());
        self.begin()
    }

    /// Read again and choose `names`, which are new.
    pub fn reload_to(&mut self, names: Vec<Box<str>>) -> u64 {
        self.keep_focus = names.first().cloned();
        self.keep = names;
        self.begin()
    }

    /// A chunk of the listing `generation`; false if it is an old one.
    pub fn receive(
        &mut self,
        generation: u64,
        entries: Vec<Entry>,
        last: bool,
        error: Option<super::Failure>,
    ) -> bool {
        if generation != self.generation {
            return false;
        }
        let focus_name = self.focused().map(|e| e.name.clone());
        self.entries.extend(entries.into_iter().map(|mut e| {
            e.chosen = self.keep.contains(&e.name);
            e
        }));
        if last {
            self.loading = false;
            self.error = error;
        }
        self.order();
        let want = focus_name.or_else(|| if last { self.keep_focus.clone() } else { None });
        self.focus = want.and_then(|name| self.position(&name));
        if last {
            self.keep.clear();
            self.keep_focus = None;
        }
        true
    }

    /// Item counts of subfolders.
    pub fn counted(&mut self, generation: u64, counts: Vec<(Box<str>, Box<str>)>) -> bool {
        if generation != self.generation {
            return false;
        }
        let mut counts: HashMap<Box<str>, Box<str>> = counts.into_iter().collect();
        for e in self.entries.iter_mut().filter(|e| e.dir) {
            if let Some(amount) = counts.remove(&e.name) {
                e.amount = amount;
            }
        }
        true
    }

    pub fn set_sort(&mut self, sort: Sort) {
        if self.sort == sort {
            self.descending = !self.descending;
        } else {
            self.sort = sort;
            // Newest and largest first are what one looks for.
            // The newest and the largest first, words from A to Z.
            self.descending = matches!(sort, Sort::Modified | Sort::Size | Sort::Created);
        }
        let focus = self.focused().map(|e| e.name.clone());
        self.order();
        self.focus = focus.and_then(|name| self.position(&name));
    }

    pub fn set_hidden(&mut self, show: bool) {
        self.show_hidden = show;
        self.refilter();
    }

    pub fn set_filter(&mut self, filter: Option<usize>) {
        self.filter = filter.filter(|&i| i < self.filters.len());
        self.refilter();
    }

    fn refilter(&mut self) {
        let focus = self.focused().map(|e| e.name.clone());
        self.show();
        self.focus = focus.and_then(|name| self.position(&name));
        self.anchor = None;
    }

    /// Sort the entries and work out what shows.
    fn order(&mut self) {
        let (sort, descending) = (self.sort, self.descending);
        let recent = matches!(self.view, View::Recent | View::Trash);
        self.entries.sort_by(|a, b| {
            let by = match sort {
                Sort::Name => Ordering::Equal,
                // The recent files: by their use.
                Sort::Modified if recent => a.used.cmp(&b.used),
                Sort::Modified => a.mtime.cmp(&b.mtime),
                Sort::Size => a.size.cmp(&b.size),
                Sort::Kind => a.kind.cmp(&b.kind),
                Sort::Created => a.more.made.cmp(&b.more.made),
                Sort::Owner => a.more.owner.cmp(&b.more.owner),
                Sort::Rights => a.more.rights.cmp(&b.more.rights),
            }
            .then_with(|| a.key.cmp(&b.key))
            .then_with(|| a.name.cmp(&b.name));
            b.dir
                .cmp(&a.dir)
                .then(if descending { by.reverse() } else { by })
        });
        self.show();
    }

    fn show(&mut self) {
        let bit = self.filter.map(|i| 1u64 << i);
        self.filtered_out = 0;
        self.visible.clear();
        for (i, e) in self.entries.iter_mut().enumerate() {
            let shown_at_all = self.show_hidden || !e.hidden;
            let passes = e.dir || bit.is_none_or(|bit| e.filters & bit != 0);
            if shown_at_all && !passes {
                self.filtered_out += 1;
            }
            if shown_at_all && passes && (e.dir || !self.folders_only) {
                self.visible.push(i as u32);
            } else {
                e.chosen = false;
            }
        }
    }

    fn position(&self, name: &str) -> Option<usize> {
        self.visible
            .iter()
            .position(|&i| *self.entries[i as usize].name == *name)
    }

    pub fn entry(&self, vis: usize) -> Option<&Entry> {
        self.visible.get(vis).map(|&i| &self.entries[i as usize])
    }

    pub fn focused(&self) -> Option<&Entry> {
        self.focus.and_then(|vis| self.entry(vis))
    }

    fn entry_mut(&mut self, vis: usize) -> Option<&mut Entry> {
        let i = *self.visible.get(vis)? as usize;
        self.entries.get_mut(i)
    }

    /// A click on item `vis`: alone, with Ctrl (add/remove) or Shift
    /// (a range). Only one item when the app wants one.
    pub fn click(&mut self, vis: usize, ctrl: bool, shift: bool) {
        if vis >= self.visible.len() {
            return;
        }
        if self.multiple && shift {
            self.select_range(self.anchor.unwrap_or(vis), vis);
        } else if self.multiple && ctrl {
            if let Some(e) = self.entry_mut(vis) {
                e.chosen = !e.chosen;
            }
            self.anchor = Some(vis);
        } else {
            self.choose_only(vis);
            self.anchor = Some(vis);
        }
        self.focus = Some(vis);
    }

    /// Move the keyboard focus to `vis`: choosing it alone, extending
    /// the range (Shift) or leaving the choice as it is (Ctrl).
    pub fn focus_to(&mut self, vis: usize, shift: bool, ctrl: bool) {
        let Some(last) = self.visible.len().checked_sub(1) else {
            return;
        };
        let vis = vis.min(last);
        if self.multiple && shift {
            let anchor = self.anchor.or(self.focus).unwrap_or(vis);
            self.anchor = Some(anchor);
            self.select_range(anchor, vis);
        } else if !(self.multiple && ctrl) {
            self.choose_only(vis);
            self.anchor = Some(vis);
        }
        self.focus = Some(vis);
    }

    /// Ctrl+Space: add or remove the focused item.
    pub fn toggle_focused(&mut self) {
        let Some(vis) = self.focus else { return };
        if !self.multiple {
            self.choose_only(vis);
        } else if let Some(e) = self.entry_mut(vis) {
            e.chosen = !e.chosen;
        }
    }

    pub fn select_all(&mut self) {
        if !self.multiple {
            return;
        }
        for &i in &self.visible {
            let e = &mut self.entries[i as usize];
            e.chosen = !e.dir || self.folders_only || self.folders_too;
        }
    }

    /// Choose exactly the shown items `which` says yes to (a frame drawn
    /// around them; nobody: a click beside them).
    pub fn choose_where(&mut self, which: impl Fn(usize) -> bool) {
        for (vis, &i) in self.visible.iter().enumerate() {
            self.entries[i as usize].chosen = which(vis);
        }
        self.focus = self.focus.filter(|&vis| which(vis));
        self.anchor = None;
    }

    fn choose_only(&mut self, vis: usize) {
        for e in &mut self.entries {
            e.chosen = false;
        }
        if let Some(e) = self.entry_mut(vis) {
            e.chosen = true;
        }
    }

    fn select_range(&mut self, from: usize, to: usize) {
        let (a, b) = (from.min(to), from.max(to));
        for e in &mut self.entries {
            e.chosen = false;
        }
        for vis in a..=b {
            if let Some(e) = self.entry_mut(vis) {
                e.chosen = true;
            }
        }
    }

    pub fn chosen(&self) -> impl Iterator<Item = &Entry> {
        self.visible
            .iter()
            .map(|&i| &self.entries[i as usize])
            .filter(|e| e.chosen)
    }

    /// How many are chosen and their size together (files only).
    pub fn chosen_sum(&self) -> (usize, u64) {
        self.chosen()
            .fold((0, 0), |(n, size), e| (n + 1, size + e.size))
    }

    /// What the main button gives: the chosen files (folders are entered
    /// when one alone is chosen); for a folder dialog the chosen folder
    /// or, with none, the open one.
    ///
    /// While the folder is read (again) the choice is not known, and the
    /// open folder must not stand in for the chosen one.
    pub fn accept(&self) -> Outcome {
        if self.folders_only {
            if self.loading {
                return Outcome::Nothing;
            }
            let dirs: Vec<PathBuf> = self.chosen().map(|e| e.path_in(&self.dir)).collect();
            return if dirs.is_empty() {
                Outcome::Choose(vec![self.dir.clone()])
            } else {
                Outcome::Choose(dirs)
            };
        }
        let files: Vec<PathBuf> = self
            .chosen()
            .filter(|e| !e.dir)
            .map(|e| e.path_in(&self.dir))
            .collect();
        if !files.is_empty() {
            return Outcome::Choose(files);
        }
        let mut dirs = self.chosen().filter(|e| e.dir);
        match (dirs.next(), dirs.next()) {
            (Some(dir), None) => Outcome::Enter(dir.path_in(&self.dir)),
            _ => Outcome::Nothing,
        }
    }

    /// Double click or Enter on item `vis`: a folder is entered, a file
    /// answers (with the other chosen files when several are).
    pub fn open(&self, vis: usize) -> Outcome {
        let Some(e) = self.entry(vis) else {
            return Outcome::Nothing;
        };
        if e.dir {
            return Outcome::Enter(e.path_in(&self.dir));
        }
        if e.chosen {
            return self.accept();
        }
        Outcome::Choose(vec![e.path_in(&self.dir)])
    }

    /// The number the main button counts ("2 öffnen").
    pub fn accept_count(&self) -> usize {
        if self.folders_only {
            self.chosen().count()
        } else {
            self.chosen().filter(|e| !e.dir).count()
        }
    }
}

/// The name of `dir`'s child on the way to `from`, if `from` is below it.
fn child_name(from: &Path, dir: &Path) -> Option<Box<str>> {
    let rest = from.strip_prefix(dir).ok()?;
    let first = rest.components().next()?;
    Some(first.as_os_str().to_string_lossy().into())
}

#[cfg(test)]
#[path = "browser_tests.rs"]
mod tests;

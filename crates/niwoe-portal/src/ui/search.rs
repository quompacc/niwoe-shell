//! Searching, "Zuletzt verwendet" and bookmarks in the dialog (board 03).
//! The search looks at names only (decision of the user) below the open
//! folder or the home folder; typing in the "Öffnen" dialog starts it,
//! as in GTK. Esc empties it, Alt+Enter shows the folder of a hit.
//! Ctrl+D or the context menu add or take out a folder's bookmark.

use niwoe_i18n::{mark, t, tr};
use std::path::PathBuf;

use niwoe_tokens::FileDialog;

use super::dialog::{Action, Dialog, Purpose};
use super::dialog_keys::{Key, Mods};
use super::field::{Edit, Field};
use super::layout::{Rect, Target};
use crate::files::browser::View;
use crate::files::places::Kind;

const D: FileDialog = FileDialog::DEFAULT;

/// The search field and its scope.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Search {
    pub field: Field,
    /// The field has the keyboard.
    pub focus: bool,
    /// Below the home folder instead of the open folder.
    pub wide: bool,
    /// The open folder when the search began (its scope "Nur in …").
    pub dir: PathBuf,
}

/// The context menu of a folder: one action on its bookmark.
#[derive(Debug, Clone, PartialEq)]
pub struct Context {
    pub path: PathBuf,
    /// "Lesezeichen hinzufügen" (or "… entfernen").
    pub adds: bool,
    pub row: Rect,
}

impl Dialog {
    /// Whether this dialog has the search (opening files).
    pub fn searches(&self) -> bool {
        self.purpose == Purpose::Open
    }

    /// Open the search field with `typed` in it.
    pub fn start_search(&mut self, typed: &str) -> Action {
        if !self.searches() {
            return Action::None;
        }
        self.location = None;
        self.menu = None;
        let search = self.search.get_or_insert_with(|| Search {
            wide: false,
            dir: self.browser.dir.clone(),
            ..Search::default()
        });
        search.focus = true;
        if typed.is_empty() {
            search.field.select_all();
            return Action::Redraw;
        }
        search.field.insert(typed);
        self.run_search()
    }

    /// Search again for what the field holds.
    pub fn run_search(&mut self) -> Action {
        let Some(s) = self.search.as_ref() else {
            return Action::None;
        };
        let text = s.field.text.trim().to_owned();
        if text.is_empty() {
            if self.browser.view == View::Folder {
                return Action::Redraw;
            }
            let generation = self.browser.folder();
            return self.listing(generation);
        }
        let root = if s.wide {
            self.home.clone()
        } else {
            s.dir.clone()
        };
        let generation = self.browser.search(text, root);
        self.listing(generation)
    }

    /// Empty the search and show the folder again.
    pub fn clear_search(&mut self) -> Action {
        self.search = None;
        if self.browser.view == View::Folder {
            return self.after_choice();
        }
        let generation = self.browser.folder();
        self.listing(generation)
    }

    /// The scope: the home folder (`true`) or the open folder.
    pub fn set_scope(&mut self, wide: bool) -> Action {
        match self.search.as_mut() {
            Some(s) if s.wide != wide => {
                s.wide = wide;
                self.run_search()
            }
            _ => Action::Redraw,
        }
    }

    /// "Zuletzt verwendet" from the sidebar.
    pub fn show_recent(&mut self) -> Action {
        self.search = None;
        self.location = None;
        let generation = self.browser.recent();
        self.listing(generation)
    }

    /// A key while the search is open; `None` lets the dialog have it.
    pub(super) fn search_key(&mut self, key: Key, mods: Mods, text: &str) -> Option<Action> {
        let s = self.search.as_mut()?;
        if key == Key::Escape {
            return Some(self.clear_search());
        }
        if key == Key::Enter && mods.alt {
            return Some(self.show_folder());
        }
        if !s.focus {
            let typing = !mods.ctrl && !mods.alt && !text.is_empty() && key != Key::Space;
            if typing && !text.chars().any(char::is_control) || key == Key::BackSpace {
                s.focus = true;
                s.field.caret = s.field.text.len();
                s.field.anchor = s.field.caret;
            } else {
                return None;
            }
        }
        match key {
            Key::Down | Key::Tab => {
                s.focus = false;
                if self.browser.focus.is_none() && !self.browser.visible.is_empty() {
                    self.browser.focus_to(0, false, false);
                }
                return Some(self.after_choice());
            }
            // Enter opens the focused hit, or the first.
            Key::Enter => {
                s.focus = false;
                if self.browser.focus.is_none() && !self.browser.visible.is_empty() {
                    self.browser.focus_to(0, false, false);
                }
                return None;
            }
            _ => {}
        }
        Some(match s.field.key(key, mods, text) {
            Edit::Changed => self.run_search(),
            Edit::Moved => Action::Redraw,
            Edit::Pass => Action::None,
        })
    }

    /// Alt+Enter: the folder of the focused hit, with the hit focused.
    pub fn show_folder(&mut self) -> Action {
        let Some(e) = self.browser.focused() else {
            return Action::None;
        };
        let Some(from) = e.from.as_deref().map(|p| p.to_path_buf()) else {
            return Action::None;
        };
        let name = e.name.clone();
        self.search = None;
        let generation = self.browser.reveal_in(from, name);
        self.listing(generation)
    }

    /// Ctrl+D: the bookmark of the focused folder, else the open one.
    pub fn toggle_bookmark(&mut self) -> Action {
        let path = match self.browser.focused() {
            Some(e) if e.dir => e.path_in(&self.browser.dir),
            _ if self.browser.view != View::Folder => return Action::None,
            _ => self.browser.dir.clone(),
        };
        if self.is_fixed(&path) {
            return Action::None;
        }
        Action::Bookmark(path)
    }

    pub fn is_bookmark(&self, path: &std::path::Path) -> bool {
        self.places
            .iter()
            .any(|p| p.kind == Kind::Bookmark && p.path == path)
    }

    fn is_fixed(&self, path: &std::path::Path) -> bool {
        let mut places = self.places.iter();
        *path == *self.home || places.any(|p| p.kind.fixed() && p.path == path)
    }

    /// The context menu for what is under (`x`, `y`), if it is a folder.
    pub fn context_at(&mut self, x: f64, y: f64) -> Action {
        let path = match self.hit(x, y) {
            Target::Place(i) => self.places.get(i).map(|p| p.path.clone()),
            Target::Item(v) => self
                .browser
                .entry(v)
                .filter(|e| e.dir)
                .map(|e| e.path_in(&self.browser.dir)),
            Target::Crumb(i) => self.crumbs.get(i).map(|c| c.path.clone()),
            _ => None,
        };
        // What is always in the sidebar needs no bookmark.
        let Some(path) = path.filter(|p| !self.is_fixed(p)) else {
            self.context = None;
            return Action::Redraw;
        };
        let adds = !self.is_bookmark(&path);
        let w = D.menu_width as f32;
        let h = D.menu_row as f32;
        let pad = D.card_pad as f32;
        let x = (x as f32).min(self.layout.width - w - pad);
        let y = (y as f32).min(self.layout.height - h - 2.0 * pad);
        self.context = Some(Context {
            path,
            adds,
            row: Rect::new(x + pad, y + pad, w - 2.0 * pad, h),
        });
        Action::Redraw
    }
}

impl Dialog {
    /// The scope row above the hits (laid out with the content).
    pub(super) fn place_scope(&mut self) {
        self.scope = [Rect::default(); 2];
        let Some(s) = self.search.as_ref() else {
            return;
        };
        if self.browser.view == View::Folder || self.hold.is_some() {
            return;
        }
        let row = self.content.add_scope();
        let h = D.pill_small_height as f32;
        let y = row.y + (row.h - h) / 2.0;
        let home_w = scope_width(tr(HOME_SCOPE), true);
        self.scope[0] = Rect::new(row.x, y, home_w, h);
        if s.dir != self.home {
            let here = here_label(&s.dir, &self.home);
            let x = row.x + home_w + D.button_gap as f32;
            self.scope[1] = Rect::new(x, y, scope_width(&here, false), h);
        }
    }

    /// Where the search field's text starts.
    pub fn search_text_x(&self) -> f32 {
        self.layout.search.x + D.row_pad as f32 + D.crumb_icon as f32 + D.card_pad as f32
    }

    /// The scope row's count ("12 Treffer · Namen").
    pub fn scope_count(&self) -> String {
        if self.browser.loading {
            return t!("Searching …").to_owned();
        }
        let n = self.browser.visible.len();
        let more = if n >= D.search_limit { "+" } else { "" };
        t!("{count} results · names", count = format_args!("{n}{more}"))
    }
}

pub const HOME_SCOPE: &str = mark!("Home folder");

/// „Nur in „Dokumente““.
pub fn here_label(dir: &std::path::Path, home: &std::path::Path) -> String {
    t!(
        "Only in “{name}”",
        name = super::crumbs::place_name(dir, home)
    )
}

/// A scope pill's width for `label`, with room for a symbol.
pub fn scope_width(label: &str, icon: bool) -> f32 {
    let icon = if icon {
        D.crumb_icon as f32 + D.card_pad as f32
    } else {
        0.0
    };
    niwoe_ui::measure_text(label, D.small_size).0 as f32 + 2.0 * D.button_pad as f32 + icon
}

#[cfg(test)]
#[path = "search_tests.rs"]
mod tests;

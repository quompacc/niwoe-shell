//! The file behind the window: read, written, changed by others, and what
//! becomes of changes on closing.

use std::path::PathBuf;

use niwoe_i18n::t;

use crate::app::{Action, App, Kind, State, PAGE_BYTES};
use crate::card::Card;
use crate::edit::Editor;
use crate::file::{Format, Loaded, Saved, Stamp};
use crate::syntax::States;
use crate::wrap::Wrap;

impl App {
    /// The file has been read: for the first time, or again.
    pub fn loaded(&mut self, loaded: Result<Loaded, String>) {
        let again = self.ready();
        let loaded = match loaded {
            Ok(loaded) => loaded,
            Err(e) if again => {
                self.told = Some(e);
                return;
            }
            Err(e) => {
                self.state = State::Failed(e);
                return;
            }
        };
        // The answer of the card was to give up what was typed.
        let give_up = std::mem::take(&mut self.give_up);
        if again && self.writable() && self.dirty() && !give_up {
            // Typed while it was read: that stays, and saving asks.
            self.told = Some(t!("Another program has changed the file.").into());
            return;
        }
        if !self.writable() {
            // It was a PDF, a body or the like before.
            self.forget();
            self.kind = Kind::Plain;
            self.shown = false;
        }
        let (caret, anchor) = (self.editor.caret, self.editor.anchor);
        self.editor = Editor::new(&loaded.text);
        self.format = loaded.format;
        self.stamp = loaded.stamp;
        self.wrap = Wrap::default();
        self.states = States::default();
        self.page = None;
        self.state = State::Ready;
        self.named(self.path.clone());
        if again {
            self.editor.select(anchor, caret);
        } else {
            self.shown = self.kind == Kind::Markdown
                && loaded.stamp.is_some()
                && !loaded.text.trim().is_empty()
                && loaded.text.len() <= PAGE_BYTES;
        }
        self.sync();
    }

    /// What is to be written; `None` when nothing is, or it is being done.
    pub fn writes(&mut self) -> Option<(PathBuf, String, Format)> {
        if self.saving.is_some() || !self.ready() || !self.writable() {
            return None;
        }
        let path = self.path.clone()?;
        self.saving = Some(self.editor.state());
        Some((path, self.editor.text(), self.format))
    }

    pub fn saved(&mut self, saved: Result<Saved, String>) -> Action {
        let state = self.saving.take();
        let closing = std::mem::take(&mut self.closing);
        match saved {
            Ok(saved) => {
                if saved.format.encoding != self.format.encoding {
                    self.told = Some(t!("Saved as UTF-8, for the new characters.").into());
                }
                self.format = saved.format;
                self.stamp = saved.stamp;
                if let Some(state) = state {
                    self.editor.kept(state);
                }
                if closing {
                    return self.close();
                }
            }
            Err(e) => self.told = Some(t!("Not saved: {error}", error = e)),
        }
        Action::Redraw
    }

    /// Save, but never over what someone else has written meanwhile.
    pub fn save(&mut self) -> Action {
        if !self.ready() || !self.writable() {
            return Action::None;
        }
        let Some(path) = &self.path else {
            return Action::SaveAs;
        };
        let now = Stamp::of(path);
        if now.is_some() && now != self.stamp && self.saving.is_none() {
            self.card = Some(Card::changed(&self.name));
            return Action::Redraw;
        }
        Action::Save
    }

    /// The user chose a place in a dialog, which has asked before
    /// replacing a file.
    pub fn save_to(&mut self, path: PathBuf) -> Action {
        self.stamp = Stamp::of(&path);
        self.named(Some(path));
        self.sync();
        Action::Save
    }

    /// No place was chosen.
    pub fn not_saved(&mut self) {
        self.closing = false;
    }

    pub fn save_and_close(&mut self) -> Action {
        self.closing = true;
        let action = self.save();
        if self.card.is_some() {
            // Another question came up: the answer to it does not close.
            self.closing = false;
        }
        action
    }

    pub fn close(&mut self) -> Action {
        if self.saving.is_some() {
            self.closing = true;
            return Action::None;
        }
        if self.dirty() {
            self.card = Some(Card::unsaved(&self.name));
            return Action::Redraw;
        }
        Action::Close
    }

    /// Something happened in the file's folder.
    pub fn looked(&mut self) -> Action {
        let Some(path) = self.path.as_deref().filter(|_| self.ready()) else {
            return Action::None;
        };
        let now = Stamp::of(path);
        if self.saving.is_some() || now == self.stamp {
            return Action::None;
        }
        if now.is_none() {
            // Only this window has the text now.
            if self.stamp.take().is_none() {
                return Action::None;
            }
            if self.writable() {
                self.editor.unkept();
            }
            self.told = Some(t!("The file is no longer in its place.").into());
            return Action::Redraw;
        }
        if self.dirty() {
            self.told = Some(t!("Another program has changed the file.").into());
            return Action::Redraw;
        }
        Action::Load
    }
}

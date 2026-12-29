//! The lists of the form, below the folder and the expiry.

use niwoe_i18n::t;
use niwoe_scene::kit::Rect;
use niwoe_ui::effect::Symbol;
use niwoe_vault::{GroupId, GroupRef};

use super::app::M;
use super::expiry;
use super::form::{Form, Spot};

/// The folders under `group` with their way, the bin left out.
pub fn folders(
    group: &GroupRef<'_>,
    way: &str,
    bin: Option<GroupId>,
    out: &mut Vec<(String, GroupId)>,
) {
    let mut inside: Vec<_> = group.groups().filter(|g| Some(g.id()) != bin).collect();
    inside.sort_by_key(|g| g.name.to_lowercase());
    for g in inside {
        let name = match way {
            "" => g.name.clone(),
            way => format!("{way} / {}", g.name),
        };
        out.push((name.clone(), g.id()));
        folders(&g, &name, bin, out);
    }
}

impl Form {
    /// Whether what has the keyboard comes with a list.
    pub fn lists(&self) -> bool {
        matches!(self.focus, Spot::Folder | Spot::Expires)
    }

    /// The lines of the list below what has the keyboard.
    pub fn offers(&self) -> Vec<(Symbol, String)> {
        let folder = |(name, there): (String, Option<GroupId>)| match there {
            Some(_) => (Symbol::Folder, name),
            None => (Symbol::FolderPlus, t!("New folder “{name}”", name = name)),
        };
        match self.focus {
            Spot::Folder => self.choices().into_iter().map(folder).collect(),
            // Somebody who types a date needs none of these.
            Spot::Expires if !self.searching => {
                let offers = expiry::offers().into_iter();
                offers.map(|o| (Symbol::Clock, o.said)).collect()
            }
            _ => Vec::new(),
        }
    }

    /// The keyboard goes to `spot`. In its list what is set is marked, so
    /// Enter changes nothing.
    pub fn enter(&mut self, spot: Spot) {
        if self.focus == spot {
            return;
        }
        self.focus = spot;
        self.searching = false;
        self.choice = match spot {
            Spot::Folder => {
                let same = |c: &(String, _)| c.0 == self.folder.text;
                self.choices().iter().position(same)
            }
            Spot::Expires => {
                let same = |o: &expiry::Offer| o.date == self.expiry.field.text;
                expiry::offers().iter().position(same)
            }
            _ => None,
        };
    }

    /// Take the line `i`; without one what is written stays.
    pub fn choose(&mut self, i: Option<usize>) {
        let text = i.and_then(|i| match self.focus {
            Spot::Folder => self.choices().into_iter().nth(i).map(|c| c.0),
            Spot::Expires => expiry::offers().into_iter().nth(i).map(|o| o.date),
            _ => None,
        });
        let field = match self.focus {
            Spot::Expires => &mut self.expiry.field,
            _ => &mut self.folder,
        };
        if let Some(text) = text {
            self.touched |= text != field.text;
            field.set(&text);
        }
        self.searching = false;
        self.focus = Spot::Nothing;
    }

    /// The mark in the list goes down or up.
    pub fn mark(&mut self, down: bool) {
        let last = self.offers().len().checked_sub(1);
        self.choice = last.map(|last| match (self.choice, down) {
            (None, _) => 0,
            (Some(i), true) => (i + 1).min(last),
            (Some(i), false) => i.saturating_sub(1),
        });
    }

    /// Something in the field with the keyboard became another.
    pub fn typed(&mut self) {
        self.touched = true;
        if self.lists() {
            self.searching = true;
            self.choice = (self.focus == Spot::Folder).then_some(0);
        }
    }

    /// The folders to choose from: a name, and its folder if there is one.
    pub fn choices(&self) -> Vec<(String, Option<GroupId>)> {
        let typed = self.folder.text.trim();
        let text = typed.to_lowercase();
        let hit = |name: &str| !self.searching || name.to_lowercase().contains(&text);
        let some = |f: &(String, GroupId)| (f.0.clone(), Some(f.1));
        let mut out: Vec<_> = self
            .folders
            .iter()
            .filter(|f| hit(&f.0))
            .map(some)
            .collect();
        out.truncate(M.choices);
        if self.searching && !typed.is_empty() && self.there(typed).is_none() {
            out.push((typed.to_owned(), None));
        }
        out
    }

    pub(super) fn there(&self, name: &str) -> Option<GroupId> {
        let same = |f: &&(String, GroupId)| f.0.to_lowercase() == name.to_lowercase();
        self.folders.iter().find(same).map(|f| f.1)
    }

    /// The list below the folder or the expiry while that has the
    /// keyboard and there is something to offer.
    pub fn list(&self) -> Option<Rect> {
        let offers = self.offers().len();
        let r = self.place(self.focus).filter(|_| offers > 0)?;
        let pad = M.side_pad as f32 / 2.0;
        let h = offers as f32 * M.row as f32 + 2.0 * pad;
        Some(Rect::new(r.x, r.bottom() + pad, r.w, h))
    }

    pub fn list_row(list: Rect, i: usize) -> Rect {
        let pad = M.side_pad as f32 / 2.0;
        let y = list.y + pad + i as f32 * M.row as f32;
        Rect::new(list.x + pad, y, list.w - 2.0 * pad, M.row as f32)
    }
}

//! Folders in the window: the rows, another name, away and back.

use niwoe_i18n::t;
use niwoe_scene::field::{Edit, Field};
use niwoe_scene::keys::{Key, Mods};
use niwoe_scene::kit::Rect;
use niwoe_vault::folders::{for_ever, in_bin, is_fixed, is_taken};
use niwoe_vault::GroupId;

use super::app::{Action, App, State, View, M};
use super::edit::Job;
use super::form::Spot;
use super::sheet::Sheet;
use crate::tree::Item;
use niwoe_scene::input::inner;

/// The sheet for another name.
pub struct Naming {
    pub id: GroupId,
    pub field: Field,
    pub error: Option<&'static str>,
}

/// Where the sign of a row starts, by how deep it lies.
pub fn sign_at(depth: usize) -> f32 {
    (M.row_pad + depth.min(6) as i32 * M.indent) as f32
}

impl App {
    /// The row `i` was chosen: it shows. A folder that shows already opens
    /// or closes.
    pub fn choose(&mut self, i: usize) -> Action {
        if !self.leave() {
            return self.stay();
        }
        let State::Open(o) = &mut self.state else {
            return Action::None;
        };
        match o.rows.get(i).map(|r| r.item) {
            Some(Item::All) => self.show(View::All),
            Some(Item::Due) => self.show(View::Due),
            Some(Item::Renew) if o.busy => {}
            Some(Item::Renew) => o.sheet = Some(Sheet::Renew),
            Some(Item::Entry(id)) => self.show(View::Entry(id)),
            Some(Item::Group(id)) if o.view != View::Folder(id) => {
                o.closed.remove(&id);
                self.show(View::Folder(id));
            }
            Some(Item::Group(_) | Item::Trash(_)) => return self.toggle(i),
            None => {}
        }
        Action::Redraw
    }

    /// Whether `x` is on the arrow before a folder: it opens and closes
    /// without showing.
    pub(super) fn on_arrow(&self, i: usize, x: f64) -> bool {
        let State::Open(o) = &self.state else {
            return false;
        };
        let Some(row) = o.rows.get(i) else {
            return false;
        };
        let end = self.row(i, 0.0).x + sign_at(row.depth) + M.icon as f32 + (M.row_pad / 2) as f32;
        matches!(row.item, Item::Group(_)) && (x as f32) < end
    }

    pub(super) fn toggle(&mut self, i: usize) -> Action {
        // While searching every folder is open.
        let searches = !self.search.text.trim().is_empty();
        let State::Open(o) = &mut self.state else {
            return Action::None;
        };
        if let Some(Item::Group(id) | Item::Trash(id)) = o.rows.get(i).map(|r| r.item) {
            if !searches {
                if !o.closed.remove(&id) {
                    o.closed.insert(id);
                }
                self.refresh();
            }
        }
        Action::Redraw
    }

    // ---- away and back ----

    pub(super) fn delete_folder(&mut self, id: GroupId) -> Action {
        let State::Open(o) = &mut self.state else {
            return Action::None;
        };
        let db = o.vault.db();
        if db.group(id).is_none() || is_fixed(db, id) {
            return Action::None;
        }
        if for_ever(db, id) {
            o.sheet = Some(Sheet::ForgetFolder(id));
            return Action::Redraw;
        }
        Action::Save(Job::DeleteFolder(id))
    }

    pub(super) fn restore(&mut self) -> Action {
        match &self.state {
            State::Open(o) if !o.busy => match o.view {
                View::Folder(id) if in_bin(o.vault.db(), id) => Action::Save(Job::Restore(id)),
                _ => Action::None,
            },
            _ => Action::None,
        }
    }

    // ---- another name ----

    pub(super) fn start_rename(&mut self, id: GroupId) -> Action {
        let State::Open(o) = &mut self.state else {
            return Action::None;
        };
        let db = o.vault.db();
        let Some(group) = db.group(id).filter(|_| !is_fixed(db, id)) else {
            return Action::None;
        };
        let mut field = Field::new(&group.name);
        field.select_all();
        o.sheet = Some(Sheet::Name(Naming {
            id,
            field,
            error: None,
        }));
        Action::Redraw
    }

    fn naming(&mut self) -> Option<&mut Naming> {
        match &mut self.state {
            State::Open(o) if !o.busy => match &mut o.sheet {
                Some(Sheet::Name(naming)) => Some(naming),
                _ => None,
            },
            _ => None,
        }
    }

    pub(super) fn name_spot(&mut self, spot: Spot) -> Action {
        match spot {
            Spot::Do => return self.rename(),
            Spot::Back => self.close_name(),
            _ => {}
        }
        Action::Redraw
    }

    fn close_name(&mut self) {
        if let State::Open(o) = &mut self.state {
            o.sheet = None;
        }
    }

    fn rename(&mut self) -> Action {
        let State::Open(o) = &mut self.state else {
            return Action::None;
        };
        let Some(Sheet::Name(naming)) = &mut o.sheet else {
            return Action::None;
        };
        let name = naming.field.text.trim().to_owned();
        if name.is_empty() {
            naming.error = Some(t!("The folder needs a name"));
            return Action::Redraw;
        }
        let (id, db) = (naming.id, o.vault.db());
        if is_taken(db, id, &name) {
            naming.error = Some(t!("There is a folder of that name already"));
            return Action::Redraw;
        }
        let same = db.group(id).is_none_or(|g| g.name == name);
        o.sheet = None;
        match same {
            true => Action::Redraw,
            false => Action::Save(Job::Rename(id, name)),
        }
    }

    pub(super) fn press_name(&mut self, x: f64, mods: Mods) -> Action {
        let (width, height) = (self.width, self.height);
        let State::Open(o) = &mut self.state else {
            return Action::Redraw;
        };
        let places = o.sheet.as_ref().map(|s| s.places(width, height));
        if let (Some(places), Some(Sheet::Name(naming))) = (places, &mut o.sheet) {
            let inner: Rect = inner(name_field(places.text));
            naming.field.click(x as f32 - inner.x, M.text, mods.shift);
        }
        Action::Redraw
    }

    pub(super) fn key_name(&mut self, key: Key, mods: Mods, text: &str) -> Action {
        let Some(naming) = self.naming() else {
            return Action::None;
        };
        match key {
            Key::Enter => return self.rename(),
            Key::Escape => self.close_name(),
            _ => match naming.field.key(key, mods, text) {
                Edit::Pass => return Action::None,
                Edit::Moved => {}
                Edit::Changed => naming.error = None,
            },
        }
        Action::Redraw
    }

    pub(super) fn paste_name(&mut self, line: &str) {
        if let Some(naming) = self.naming() {
            naming.field.insert(&line.replace(char::is_control, ""));
            naming.error = None;
        }
    }
}

/// The field in the text of the sheet; what is wrong stands below it.
pub fn name_field(text: Rect) -> Rect {
    Rect {
        h: M.input as f32,
        ..text
    }
}

//! Changing what is in the database: the form, the sheets before it, and
//! what is sent to be saved.

use std::io::ErrorKind;
use std::path::PathBuf;

use niwoe_i18n::t;
use niwoe_scene::field::Edit;
use niwoe_scene::keys::{Key, Mods};
use niwoe_scene::kit::Rect;
use niwoe_vault::change::{for_ever, Change};
use niwoe_vault::{EntryId, Error, Vault};
use zeroize::Zeroizing;

use super::app::{Action, App, Open, State, Target, View, M};
use super::area;
use super::form::{Form, Spot};
use super::rekey::NewKey;
use super::sheet::{Recipe, Sheet};

/// Work on a copy of the database, on a thread.
pub enum Job {
    Put(Change),
    Delete(EntryId),
    /// Give the file the recommended encryption.
    Renew,
    /// Give it another master password or key file.
    Key(NewKey),
}

/// What the thread brings back.
pub struct Saved {
    pub vault: Box<Vault>,
    /// The entry that was made or changed.
    pub id: Option<EntryId>,
    /// Changes of other devices came in with it.
    pub taken: bool,
    /// It opens with another password now, and with this key file or none.
    pub key: Option<Option<PathBuf>>,
}

/// Why it could not be saved, for people.
pub fn trouble(error: &Error) -> String {
    match error {
        Error::Io(e) => match e.kind() {
            ErrorKind::NotFound => t!("Not saved: the file is not there").into(),
            ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => {
                t!("Not saved: you may not write there").into()
            }
            _ => t!("Not saved: {error}", error = e),
        },
        Error::WrongKey => t!("The current password is wrong").into(),
        Error::NoKeyFile(_) => t!("The key file cannot be read").into(),
        Error::KeyChanged => t!("Not saved: the file has another password now").into(),
        Error::OldFormat => t!("Not saved: this file has an old format").into(),
        Error::Conflict => t!("Not saved: another device changed the same").into(),
        _ => t!("Not saved: the new file did not pass the check").into(),
    }
}

impl App {
    fn opened(&mut self) -> Option<&mut Open> {
        match &mut self.state {
            State::Open(o) => Some(o),
            State::Locked(_) => None,
        }
    }

    fn form(&mut self) -> Option<&mut Form> {
        self.opened()?.form.as_mut()
    }

    /// The buttons in the head, from the right.
    pub fn tools(&self) -> Vec<(Target, Rect)> {
        let State::Open(o) = &self.state else {
            return Vec::new();
        };
        let gap = M.row_pad as f32;
        let mut end = self.frame.start(self.width) as f32 - gap;
        let mut out = Vec::new();
        let mut put = |target, w: f32, h: f32, gap: f32| {
            let r = Rect::new(end - w, (M.head as f32 - h) / 2.0, w, h);
            out.push((target, r));
            end = r.x - gap;
        };
        if o.form.is_some() {
            for (spot, word) in [(Spot::Save, save_word(o)), (Spot::Discard, t!("Discard"))] {
                let w = niwoe_ui::measure_text(word, M.text).0 as f32;
                put(
                    Target::Form(spot),
                    w + 2.0 * M.ok_pad as f32,
                    M.input as f32,
                    gap,
                );
            }
            return out;
        }
        if o.busy {
            return out;
        }
        let size = M.button as f32;
        if let View::Entry(_) = o.view {
            put(Target::Delete, size, size, 0.0);
            put(Target::Edit, size, size, 0.0);
        }
        put(Target::New, size, size, 0.0);
        if o.view == View::All {
            let word = niwoe_ui::measure_text(rekey_word(), M.text).0 as f32;
            // Where there is little room a sign has to do.
            match self.width > M.rekey_from {
                true => put(
                    Target::Rekey,
                    word + 2.0 * M.ok_pad as f32,
                    M.input as f32,
                    0.0,
                ),
                false => put(Target::Rekey, size, size, 0.0),
            }
        }
        out
    }

    /// The form or sheet at a place; None when there is neither.
    pub(super) fn at_form(&self, o: &Open, x: f64, y: f64) -> Option<Target> {
        if let Some(sheet) = &o.sheet {
            let places = sheet.places(self.width, self.height);
            let hit = places.spots.iter().find(|(_, r)| r.contains(x, y));
            return Some(Target::Form(hit.map_or(Spot::Nothing, |s| s.0)));
        }
        let form = o.form.as_ref()?;
        if !self.body().contains(x, y) {
            return None;
        }
        Some(Target::Form(form.at(x, y + f64::from(o.scroll))))
    }

    /// Open the form: for the entry in sight, or a new one.
    pub fn edit(&mut self, new: bool) -> Action {
        let Some(o) = self.opened().filter(|o| o.form.is_none() && !o.busy) else {
            return Action::None;
        };
        let here = match o.view {
            View::Entry(id) => Some(id),
            _ => None,
        };
        if here.is_none() && !new {
            return Action::None;
        }
        let near = here.and_then(|id| o.vault.db().entry(id));
        let near = near.map(|e| e.parent().id());
        let id = here.filter(|_| !new);
        o.form = Some(Form::new(o.vault.db(), id, near));
        o.shown.clear();
        o.scroll = 0.0;
        self.typing = false;
        self.arrange();
        Action::Redraw
    }

    pub fn delete(&mut self) -> Action {
        let Some(o) = self.opened().filter(|o| !o.busy) else {
            return Action::None;
        };
        let View::Entry(id) = o.view else {
            return Action::None;
        };
        if for_ever(o.vault.db(), id) {
            o.sheet = Some(Sheet::Forget(id));
            return Action::Redraw;
        }
        Action::Save(Job::Delete(id))
    }

    /// Whether the form may go away for something else. What was typed is
    /// never lost by a click beside it.
    pub(super) fn leave(&mut self) -> bool {
        let Some(o) = self.opened() else {
            return true;
        };
        if o.busy || o.form.as_ref().is_some_and(|f| f.touched) {
            return false;
        }
        o.form = None;
        true
    }

    pub(super) fn stay(&self) -> Action {
        Action::Tell(t!("Save or discard first").into())
    }

    /// What was typed and not saved yet, to be saved as it is.
    pub fn unsaved(&self) -> Option<Job> {
        let State::Open(o) = &self.state else {
            return None;
        };
        let form = o.form.as_ref().filter(|f| f.touched && !o.busy)?;
        form.change(true).ok().map(Job::Put)
    }

    pub fn set_busy(&mut self, busy: bool) {
        if let Some(o) = self.opened() {
            o.busy = busy;
        }
    }

    pub fn saved(&mut self, saved: Saved) {
        self.typing = false;
        // Locked and opened again meanwhile: that may be another database.
        let Some(o) = self.opened().filter(|o| o.busy) else {
            return;
        };
        o.vault = *saved.vault;
        o.weak = o.vault.is_weak();
        o.busy = false;
        o.form = None;
        if matches!(o.sheet, Some(Sheet::Key(_))) {
            o.sheet = None;
        }
        o.scroll = 0.0;
        match saved.id.and_then(|id| o.vault.db().entry(id)) {
            Some(entry) => {
                o.view = View::Entry(entry.id());
                o.closed.remove(&entry.parent().id());
            }
            None => o.view = View::All,
        }
        self.refresh();
    }

    /// Nothing was saved; what was typed stays. Whether it says so itself.
    pub fn not_saved(&mut self, error: &Error) -> bool {
        let Some(o) = self.opened().filter(|o| o.busy) else {
            return false;
        };
        o.busy = false;
        if let Some(Sheet::Key(rekey)) = &mut o.sheet {
            rekey.error = Some(trouble(error));
            return true;
        }
        let Some(form) = &mut o.form else {
            return false;
        };
        form.error = Some(trouble(error));
        o.scroll = 0.0;
        self.arrange();
        true
    }

    // ---- the pointer ----

    pub(super) fn press_form(&mut self, spot: Spot, x: f64, y: f64, mods: Mods) -> Action {
        if spot == Spot::Length {
            self.slide(x);
            return Action::Redraw;
        }
        let Some(o) = self.opened().filter(|o| o.sheet.is_none() && !o.busy) else {
            return Action::Redraw;
        };
        let scroll = f64::from(o.scroll);
        let Some(form) = &mut o.form else {
            return Action::Redraw;
        };
        let writes = matches!(spot, Spot::Name(_) | Spot::Value(_) | Spot::Folder);
        if !writes {
            // The list of folders closes; a field keeps the keyboard.
            let list = form.focus == Spot::Folder && !matches!(spot, Spot::Choice(_));
            if list || spot == Spot::Nothing {
                form.focus = Spot::Nothing;
            }
            return Action::Redraw;
        }
        if spot == Spot::Folder && form.focus != spot {
            form.searching = false;
            form.choice = 0;
        }
        form.focus = spot;
        let Some(place) = form.place(spot) else {
            return Action::Redraw;
        };
        let inner = Form::inner(place);
        let (dx, dy) = (x as f32 - inner.x, (y + scroll) as f32 - inner.y);
        match spot {
            Spot::Value(i) if i + 1 == form.slots.len() => {
                let field = &mut form.slots[i].value;
                let lines = area::lines(&field.text, inner.w);
                let to = area::nearest(&field.text, &lines, dx, dy - M.row_pad as f32);
                field.caret = to;
                if !mods.shift {
                    field.anchor = to;
                }
            }
            Spot::Value(i) => form.slots[i].click(dx, mods.shift),
            _ => {
                if let Some(field) = form.focused() {
                    field.click(dx, M.text, mods.shift);
                }
            }
        }
        self.arrange();
        Action::Redraw
    }

    /// The length follows the pointer while it is held.
    pub(super) fn slide(&mut self, x: f64) {
        let (width, height) = (self.width, self.height);
        let Some(o) = self.opened() else { return };
        let Some(sheet) = &mut o.sheet else { return };
        let places = sheet.places(width, height).spots;
        let track = places.iter().find(|s| s.0 == Spot::Length);
        if let (Some((_, r)), Sheet::Make(recipe)) = (track, sheet) {
            recipe.slide((x as f32 - r.x) / r.w);
        }
    }

    pub(super) fn release_form(&mut self, spot: Spot) -> Action {
        let taste = self.taste;
        let Some(o) = self.opened().filter(|o| !o.busy) else {
            return Action::Redraw;
        };
        if let Some(Sheet::Key(_)) = &o.sheet {
            return self.rekey_spot(spot);
        }
        if let Some(sheet) = &mut o.sheet {
            match (spot, sheet) {
                (Spot::Back, _) => o.sheet = None,
                (Spot::Do, Sheet::Forget(id)) => {
                    let id = *id;
                    o.sheet = None;
                    return Action::Save(Job::Delete(id));
                }
                (Spot::Do, Sheet::Renew) => {
                    o.sheet = None;
                    return Action::Save(Job::Renew);
                }
                (Spot::Again, Sheet::Make(recipe)) => recipe.again(),
                (Spot::Letters(i), Sheet::Make(recipe)) => recipe.toggle(i),
                (Spot::Take, Sheet::Make(_)) => self.take(),
                _ => {}
            }
            return Action::Redraw;
        }
        let Some(form) = &mut o.form else {
            return Action::Redraw;
        };
        match spot {
            Spot::Save => return self.save(),
            Spot::Discard => {
                o.form = None;
                o.scroll = 0.0;
                self.typing = true;
            }
            Spot::Show(i) => form.slots[i].shown = !form.slots[i].shown,
            Spot::Make => o.sheet = Some(Sheet::Make(Recipe::new(taste))),
            Spot::Remove(i) => form.remove(i),
            Spot::More(secret) => form.more(secret),
            Spot::Choice(i) => form.choose(i),
            _ => {}
        }
        self.arrange();
        Action::Redraw
    }

    /// Put the password that was made into the form.
    fn take(&mut self) {
        let Some(o) = self.opened() else { return };
        let Some(Sheet::Make(recipe)) = o.sheet.take() else {
            return;
        };
        if let Some(form) = &mut o.form {
            form.touched = true;
            if let Some(slot) = form.password() {
                slot.set(&recipe.made);
            }
        }
        self.taste = recipe.taste;
    }

    fn save(&mut self) -> Action {
        let Some(o) = self.opened().filter(|o| !o.busy) else {
            return Action::None;
        };
        let Some(form) = &mut o.form else {
            return Action::None;
        };
        match form.change(false) {
            Ok(change) => {
                form.error = None;
                Action::Save(Job::Put(change))
            }
            Err(why) => {
                form.error = Some(why);
                o.scroll = 0.0;
                self.arrange();
                Action::Redraw
            }
        }
    }

    // ---- the keys ----

    pub(super) fn key_sheet(&mut self, key: Key) -> Action {
        let Some(o) = self.opened() else {
            return Action::None;
        };
        match (key, &mut o.sheet) {
            (Key::Escape, sheet) => *sheet = None,
            // Nothing is lost by it, unlike by deleting.
            (Key::Enter, sheet @ Some(Sheet::Renew)) => {
                *sheet = None;
                return Action::Save(Job::Renew);
            }
            (Key::Enter, Some(Sheet::Make(_))) => self.take(),
            (Key::Left, Some(Sheet::Make(r))) => r.set_length(r.taste.length - 1),
            (Key::Right, Some(Sheet::Make(r))) => r.set_length(r.taste.length + 1),
            // Going for ever needs a click.
            _ => return Action::None,
        }
        Action::Redraw
    }

    pub(super) fn key_form(&mut self, key: Key, mods: Mods, text: &str) -> Action {
        if mods.ctrl && key == Key::Char('s') {
            return self.save();
        }
        let Some(o) = self.opened().filter(|o| !o.busy) else {
            return Action::None;
        };
        let Some(form) = &mut o.form else {
            return Action::None;
        };
        let last = form.slots.len() - 1;
        let note = form.focus == Spot::Value(last);
        match key {
            Key::Tab => {
                form.step(mods.shift);
                self.arrange();
                self.scroll_there();
                return Action::Redraw;
            }
            Key::Escape if form.focus == Spot::Folder && form.searching => {
                form.choose(usize::MAX);
            }
            Key::Escape => {
                if !self.leave() {
                    return self.stay();
                }
                self.typing = true;
            }
            Key::Enter if form.focus == Spot::Folder => form.choose(form.choice),
            Key::Enter if !note || mods.ctrl => return self.save(),
            Key::Up if form.focus == Spot::Folder => form.choice = form.choice.saturating_sub(1),
            Key::Down if form.focus == Spot::Folder => {
                form.choice = (form.choice + 1).min(form.choices().len().saturating_sub(1));
            }
            Key::Char('c' | 'x') if mods.ctrl => {
                let cuts = key == Key::Char('x');
                return self.copy_selected(cuts);
            }
            _ => {
                let room = form.place(form.focus).map_or(0.0, |r| Form::inner(r).w);
                let Some(field) = form.focused() else {
                    return Action::None;
                };
                let edit = match note {
                    true => area::key(field, room, key, mods, text),
                    false => field.key(key, mods, text),
                };
                match edit {
                    Edit::Pass => return Action::None,
                    Edit::Moved => {}
                    Edit::Changed => form.typed(),
                }
            }
        }
        self.arrange();
        self.scroll_there();
        Action::Redraw
    }

    /// Nothing that is hidden can be copied from the form.
    fn copy_selected(&mut self, cuts: bool) -> Action {
        let Some(form) = self.form() else {
            return Action::None;
        };
        if let Spot::Value(i) = form.focus {
            if form.slots[i].is_hidden() {
                return Action::None;
            }
        }
        let Some(field) = form.focused() else {
            return Action::None;
        };
        let text = Zeroizing::new(field.selected().to_owned());
        if text.is_empty() {
            return Action::None;
        }
        if cuts {
            field.insert("");
            form.typed();
            self.arrange();
        }
        Action::Copy(text, t!("Text").into())
    }

    pub(super) fn paste_form(&mut self, text: &str) {
        let Some(o) = self.opened().filter(|o| !o.busy && o.sheet.is_none()) else {
            return;
        };
        let Some(form) = &mut o.form else { return };
        let note = form.focus == Spot::Value(form.slots.len() - 1);
        let Some(field) = form.focused() else { return };
        let text = Zeroizing::new(match note {
            true => text.replace('\r', ""),
            false => {
                let line = text.trim().lines().next().unwrap_or_default();
                line.replace(char::is_control, "")
            }
        });
        field.insert(&text);
        form.typed();
        self.arrange();
        self.scroll_there();
    }

    /// Scroll so that the field with the keyboard is seen.
    fn scroll_there(&mut self) {
        let body = self.body();
        let Some(o) = self.opened() else { return };
        let Some(form) = &o.form else { return };
        let Some(mut r) = form.place(form.focus) else {
            return;
        };
        if r.h > body.h / 2.0 {
            // Of a long note the line the caret is in.
            let line = niwoe_scene::draw::line_height(M.text);
            let field = &form.slots[form.slots.len() - 1].value;
            let lines = area::lines(&field.text, Form::inner(r).w);
            let (i, _) = area::caret(&field.text, &lines, field.caret);
            r = Rect::new(
                r.x,
                r.y + i as f32 * line,
                r.w,
                line + 2.0 * M.row_pad as f32,
            );
        }
        let pad = M.pad as f32;
        let (top, bottom) = (r.y - body.y - pad, r.bottom() - body.y + pad);
        o.scroll = o.scroll.max(bottom - body.h).min(top).max(0.0);
        self.arrange();
    }
}

/// The button that changes what opens the database.
pub fn rekey_word() -> &'static str {
    t!("Change master password")
}

pub fn save_word(o: &Open) -> &'static str {
    match o.busy {
        true => t!("Saving …"),
        false => t!("Save"),
    }
}

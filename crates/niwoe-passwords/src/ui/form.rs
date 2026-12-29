//! An entry while it is changed: its fields, where they are, and what
//! comes of them.

use niwoe_i18n::t;
use niwoe_scene::draw::line_height;
use niwoe_scene::field::Field;
use niwoe_scene::kit::Rect;
use niwoe_vault::change::{in_bin, Change, Filled, Folder};
use niwoe_vault::{fields, otp, Database, EntryId, EntryRef, GroupId, GroupRef};
use zeroize::{Zeroize, Zeroizing};

use super::app::M;
use super::area;
use super::page::button;

/// Room in a field before its text has to move, which leaves a copy.
const ROOM: usize = 1024;

/// A part of the form, or of the sheet before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spot {
    Save,
    Discard,
    /// The name of a field somebody made, and the value of any.
    Name(usize),
    Value(usize),
    Show(usize),
    /// Make a password.
    Make,
    Remove(usize),
    /// One more field, a secret one or not.
    More(bool),
    Folder,
    /// A folder in the list below that field.
    Choice(usize),
    // On the sheet.
    Length,
    Letters(usize),
    Again,
    Take,
    /// What is asked is wanted.
    Do,
    /// Close the sheet.
    Back,
    /// A master password, and the key file with it: make one, choose one
    /// or have none.
    Secret(usize),
    KeyNew,
    KeyPick,
    KeyNone,
    Nothing,
}

pub struct Slot {
    /// The field's name in the file, of those every entry has.
    known: Option<&'static str>,
    pub label: &'static str,
    pub name: Field,
    pub value: Field,
    pub secret: bool,
    pub shown: bool,
    /// As it was in the file.
    was: Zeroizing<String>,
}

impl Drop for Slot {
    fn drop(&mut self) {
        self.name.text.zeroize();
        self.value.text.zeroize();
    }
}

fn field(text: &str) -> Field {
    let mut field = Field::default();
    field.text.reserve(ROOM.max(2 * text.len()));
    field.insert(text);
    field
}

impl Slot {
    fn known(entry: Option<&EntryRef<'_>>, known: &'static str, label: &'static str) -> Slot {
        let value = entry.and_then(|e| e.fields.get(known));
        let text = value.map_or("", |v| v.as_str());
        let always = [fields::PASSWORD, fields::OTP].contains(&known);
        Slot {
            known: Some(known),
            label,
            name: Field::default(),
            value: field(text),
            secret: always || value.is_some_and(|v| v.is_protected()),
            shown: false,
            was: Zeroizing::new(text.to_owned()),
        }
    }

    fn made(name: &str, value: &str, secret: bool) -> Slot {
        Slot {
            known: None,
            label: "",
            name: field(name),
            value: field(value),
            secret,
            shown: false,
            was: Zeroizing::default(),
        }
    }

    pub fn is(&self, known: &str) -> bool {
        self.known == Some(known)
    }

    pub fn is_known(&self) -> bool {
        self.known.is_some()
    }

    /// Whether it can be hidden: a name of a user never is.
    pub fn hides(&self) -> bool {
        let open = [fields::TITLE, fields::USERNAME, fields::URL, fields::NOTES];
        self.secret && !self.known.is_some_and(|k| open.contains(&k))
    }

    pub fn is_hidden(&self) -> bool {
        self.hides() && !self.shown
    }

    /// Dots for a hidden value, with caret and selection at their places.
    pub fn dots(&self) -> Field {
        const DOT: &str = "•";
        let text = &self.value.text;
        let place = |at: usize| text[..at].chars().count() * DOT.len();
        Field {
            text: DOT.repeat(text.chars().count()),
            caret: place(self.value.caret),
            anchor: place(self.value.anchor),
            hidden: self.value.hidden.clone(),
        }
    }

    /// The caret goes to `x` in the field.
    pub fn click(&mut self, x: f32, extend: bool) {
        if !self.is_hidden() {
            return self.value.click(x, M.text, extend);
        }
        let mut dots = self.dots();
        dots.click(x, M.text, extend);
        let nth = dots.text[..dots.caret].chars().count();
        let text = &self.value.text;
        let to = text.char_indices().nth(nth).map_or(text.len(), |(i, _)| i);
        self.value.caret = to;
        if !extend {
            self.value.anchor = to;
        }
    }

    pub fn set(&mut self, text: &str) {
        self.value.text.zeroize();
        self.value = field(text);
    }
}

pub struct Form {
    pub id: Option<EntryId>,
    pub slots: Vec<Slot>,
    /// Folders by name, the outermost first.
    pub folders: Vec<(String, GroupId)>,
    pub folder: Field,
    /// Something was typed into it since it has the keyboard.
    pub searching: bool,
    pub choice: usize,
    /// What has the keyboard: a name, a value or the folder.
    pub focus: Spot,
    pub touched: bool,
    pub error: Option<String>,
    // As if nothing were scrolled:
    pub captions: Vec<(&'static str, Rect)>,
    pub cards: Vec<Rect>,
    /// A line with the slot in it; none is the folder.
    pub rows: Vec<(Option<usize>, Rect)>,
    pub places: Vec<(Spot, Rect)>,
    pub height: f32,
}

/// The folders under `group` with their way, the bin left out.
fn folders(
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
    /// For `entry`, or a new one in the folder `near`.
    pub fn new(db: &Database, id: Option<EntryId>, near: Option<GroupId>) -> Form {
        let entry = id.and_then(|id| db.entry(id));
        let e = entry.as_ref();
        let mut slots = vec![
            Slot::known(e, fields::TITLE, t!("Title##entry")),
            Slot::known(e, fields::USERNAME, t!("Username")),
            Slot::known(e, fields::PASSWORD, t!("Password")),
            Slot::known(e, fields::OTP, t!("One-time code")),
            Slot::known(e, fields::URL, t!("Website")),
        ];
        let notes = Slot::known(e, fields::NOTES, "");
        if let Some(entry) = e {
            let known = |n: &String| n == fields::NOTES || slots.iter().any(|s| s.is(n));
            let mut more: Vec<_> = entry
                .fields
                .iter()
                .filter(|(n, v)| !v.is_empty() && !known(n))
                .collect();
            more.sort_by_key(|(n, _)| n.to_lowercase());
            let more = more
                .into_iter()
                .map(|(n, v)| Slot::made(n, v.as_str(), v.is_protected()));
            let more: Vec<Slot> = more.collect();
            slots.extend(more);
        }
        slots.push(notes);
        let bin = niwoe_vault::change::bin(db);
        let mut all = vec![(t!("No folder").to_owned(), db.root().id())];
        folders(&db.root(), "", bin, &mut all);
        // Out of the bin it goes to the top, unless another is chosen.
        let there = id.filter(|id| !in_bin(db, *id));
        let there = there.and_then(|id| db.entry(id)).map(|e| e.parent().id());
        let there = if id.is_some() { there } else { near };
        let there = all.iter().find(|f| Some(f.1) == there).unwrap_or(&all[0]);
        Form {
            id,
            folder: Field::new(&there.0),
            slots,
            folders: all,
            searching: false,
            choice: 0,
            focus: Spot::Value(0),
            touched: false,
            error: None,
            captions: Vec::new(),
            cards: Vec::new(),
            rows: Vec::new(),
            places: Vec::new(),
            height: 0.0,
        }
    }

    // ---- folders ----

    /// What the list offers: a name, and its folder if there is one.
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

    fn there(&self, name: &str) -> Option<GroupId> {
        let same = |f: &&(String, GroupId)| f.0.to_lowercase() == name.to_lowercase();
        self.folders.iter().find(same).map(|f| f.1)
    }

    pub fn choose(&mut self, i: usize) {
        if let Some((name, _)) = self.choices().into_iter().nth(i) {
            self.touched |= name != self.folder.text;
            self.folder.set(&name);
        }
        self.searching = false;
        self.focus = Spot::Nothing;
    }

    // ---- what comes of it ----

    /// The entry as typed. `anyhow` takes what is not right too, as well as
    /// it can: there is nobody to ask.
    pub fn change(&self, anyhow: bool) -> Result<Change, String> {
        let mut out: Vec<Filled> = Vec::new();
        for slot in &self.slots {
            let mut value = Zeroizing::new(slot.value.text.clone());
            if slot.is(fields::OTP) && *value != *slot.was {
                if value.trim().is_empty() {
                    continue;
                }
                value = match otp::address(&value) {
                    Some(address) => address,
                    None if anyhow => slot.was.clone(),
                    None => return Err(t!("The key for the one-time code is not right").into()),
                };
            }
            let mut name = match slot.known {
                Some(name) => name.to_owned(),
                None => slot.name.text.trim().to_owned(),
            };
            if !slot.is_known() {
                if value.is_empty() {
                    continue;
                }
                let taken = |name: &str| {
                    let known = |s: &Slot| s.is(name);
                    self.slots.iter().any(known) || out.iter().any(|f| f.name == name)
                };
                if !anyhow && name.is_empty() {
                    return Err(t!("A field has no name yet").into());
                }
                if !anyhow && taken(&name) {
                    return Err(t!("“{name}” is there twice", name = name));
                }
                if name.is_empty() {
                    name = t!("Field").into();
                }
                while taken(&name) {
                    name.push_str(" +");
                }
            }
            out.push(Filled {
                name,
                value,
                secret: slot.secret,
            });
        }
        let folder = self.folder.text.trim();
        let folder = match (self.there(folder), folder) {
            (Some(id), _) => Folder::There(id),
            (None, "") => Folder::There(self.folders[0].1),
            (None, name) => Folder::New(name.to_owned()),
        };
        Ok(Change {
            id: self.id,
            folder,
            fields: out,
        })
    }

    /// Something in the field with the keyboard became another.
    pub fn typed(&mut self) {
        self.touched = true;
        if self.focus == Spot::Folder {
            self.searching = true;
            self.choice = 0;
        }
    }

    pub fn password(&mut self) -> Option<&mut Slot> {
        self.slots.iter_mut().find(|s| s.is(fields::PASSWORD))
    }

    /// One more field, before the note.
    pub fn more(&mut self, secret: bool) {
        let at = self.slots.len() - 1;
        self.slots.insert(at, Slot::made("", "", secret));
        self.focus = Spot::Name(at);
        self.touched = true;
    }

    pub fn remove(&mut self, i: usize) {
        self.slots.remove(i);
        self.focus = Spot::Nothing;
        self.touched = true;
    }

    /// The field with the keyboard.
    pub fn focused(&mut self) -> Option<&mut Field> {
        match self.focus {
            Spot::Folder => Some(&mut self.folder),
            Spot::Name(i) => self.slots.get_mut(i).map(|s| &mut s.name),
            Spot::Value(i) => self.slots.get_mut(i).map(|s| &mut s.value),
            _ => None,
        }
    }

    /// To the next field, or the one before.
    pub fn step(&mut self, back: bool) {
        let stop = |s: &Spot| matches!(s, Spot::Name(_) | Spot::Value(_) | Spot::Folder);
        let stops = self.places.iter().map(|p| p.0).filter(stop);
        let stops: Vec<Spot> = stops.collect();
        let at = stops.iter().position(|s| *s == self.focus);
        let to = match (at, back) {
            (Some(at), false) => (at + 1) % stops.len(),
            (Some(0), true) | (None, true) => stops.len() - 1,
            (Some(at), true) => at - 1,
            (None, false) => 0,
        };
        self.focus = stops[to];
        self.searching = false;
        if let Some(field) = self.focused() {
            field.select_all();
        }
    }

    // ---- where things are ----

    pub fn place(&self, spot: Spot) -> Option<Rect> {
        let mut places = self.places.iter();
        places.find(|p| p.0 == spot).map(|p| p.1)
    }

    /// Where the text of a field lies in it.
    pub fn inner(r: Rect) -> Rect {
        let pad = M.row_pad as f32;
        Rect::new(r.x + pad, r.y, r.w - 2.0 * pad, r.h)
    }

    /// The list below the folder while that has the keyboard.
    pub fn list(&self) -> Option<Rect> {
        let r = self
            .place(Spot::Folder)
            .filter(|_| self.focus == Spot::Folder)?;
        let pad = M.side_pad as f32 / 2.0;
        let h = self.choices().len() as f32 * M.row as f32 + 2.0 * pad;
        Some(Rect::new(r.x, r.bottom() + pad, r.w, h))
    }

    pub fn list_row(list: Rect, i: usize) -> Rect {
        let pad = M.side_pad as f32 / 2.0;
        let y = list.y + pad + i as f32 * M.row as f32;
        Rect::new(list.x + pad, y, list.w - 2.0 * pad, M.row as f32)
    }

    pub fn arrange(&mut self, body: Rect) {
        let f = |v: i32| v as f32;
        let (pad, gap) = (f(M.pad), f(M.gap));
        let x = body.x + pad;
        let w = (body.w - 2.0 * pad).min(f(M.form_max));
        let mut y = body.y + f(M.side_pad);
        self.captions.clear();
        self.cards.clear();
        self.rows.clear();
        self.places.clear();
        if self.error.is_some() {
            y += f(M.caption) + gap / 2.0;
        }
        let row = |y: &mut f32| {
            let r = Rect::new(x, *y, w, f(M.line));
            *y = r.bottom();
            r
        };
        let label = f(match w < f(M.lines_min) {
            true => M.label_small,
            false => M.label,
        });
        let start = x + f(M.card_pad) + label;
        let input = |r: Rect, buttons: usize| {
            let end = match buttons {
                0 => r.right() - f(M.side_pad),
                n => button(r, n - 1).x - f(M.side_pad) / 2.0,
            };
            Rect::new(
                start,
                r.middle() - f(M.input) / 2.0,
                end - start,
                f(M.input),
            )
        };
        let last = self.slots.len() - 1;
        let first = self
            .slots
            .iter()
            .take_while(|s| s.is_known())
            .count()
            .min(last);

        self.captions
            .push((t!("LOGIN"), Rect::new(x, y, w, f(M.caption))));
        y += f(M.caption);
        let top = y;
        for i in 0..first {
            let r = row(&mut y);
            self.rows.push((Some(i), r));
            let makes = self.slots[i].is(fields::PASSWORD);
            let hides = self.slots[i].hides();
            let buttons = usize::from(makes) + usize::from(hides);
            self.places.push((Spot::Value(i), input(r, buttons)));
            if hides {
                self.places.push((Spot::Show(i), button(r, buttons - 1)));
            }
            if makes {
                self.places.push((Spot::Make, button(r, 0)));
            }
            if i == 0 {
                let r = row(&mut y);
                self.rows.push((None, r));
                self.places.push((Spot::Folder, input(r, 0)));
            }
        }
        self.cards.push(Rect::new(x, top, w, y - top));
        y += gap;

        self.captions
            .push((t!("MORE FIELDS"), Rect::new(x, y, w, f(M.caption))));
        y += f(M.caption);
        let top = y;
        for i in first..last {
            let r = row(&mut y);
            self.rows.push((Some(i), r));
            let hides = self.slots[i].hides();
            let value = input(r, 1 + usize::from(hides));
            let left = r.x + f(M.side_pad);
            let name = Rect {
                x: left,
                w: start - f(M.side_pad) - left,
                ..value
            };
            self.places.push((Spot::Name(i), name));
            self.places.push((Spot::Value(i), value));
            if hides {
                self.places.push((Spot::Show(i), button(r, 1)));
            }
            self.places.push((Spot::Remove(i), button(r, 0)));
        }
        let r = row(&mut y);
        for (i, secret) in [true, false].into_iter().enumerate() {
            let half = (w - 3.0 * f(M.side_pad)) / 2.0;
            let x = x + f(M.side_pad) + i as f32 * (half + f(M.side_pad));
            let r = Rect::new(x, r.middle() - f(M.input) / 2.0, half, f(M.input));
            self.places.push((Spot::More(secret), r));
        }
        self.cards.push(Rect::new(x, top, w, y - top));
        y += gap;

        self.captions
            .push((t!("NOTE"), Rect::new(x, y, w, f(M.caption))));
        y += f(M.caption);
        let mut note = Rect::new(x, y, w, 0.0);
        let lines = area::lines(&self.slots[last].value.text, Form::inner(note).w).len();
        note.h = lines.max(M.note_lines) as f32 * line_height(M.text) + 2.0 * f(M.row_pad);
        self.places.push((Spot::Value(last), note));
        let list = self.list().map_or(0.0, |l| l.bottom());
        self.height = note.bottom().max(list) + pad - body.y;
    }

    /// What is at a place, given as if nothing were scrolled.
    pub fn at(&self, x: f64, y: f64) -> Spot {
        if let Some(list) = self.list().filter(|l| l.contains(x, y)) {
            let hit = |i: &usize| Form::list_row(list, *i).contains(x, y);
            let row = (0..self.choices().len()).find(hit);
            return row.map_or(Spot::Nothing, Spot::Choice);
        }
        let hit = self.places.iter().find(|(_, r)| r.contains(x, y));
        hit.map_or(Spot::Nothing, |(spot, _)| *spot)
    }
}

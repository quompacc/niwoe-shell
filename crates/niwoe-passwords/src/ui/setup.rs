//! The sheet that sets up a YubiKey: which slot, the secret to write down,
//! and a spare one with the same. What is in a slot goes only after it was
//! said twice: by choosing the slot and by the button that names it.

use niwoe_i18n::t;
use niwoe_scene::draw::line_height;
use niwoe_scene::keys::{Key, Mods};
use niwoe_scene::kit::Rect;
use niwoe_sys::password;
use niwoe_vault::stick::{self, Error, Found, Secret, SetUp, Slot};
use zeroize::Zeroizing;

use super::app::{Action, App, State, M};
use super::form::Spot;
use super::rekey::{Rekey, Tone};
use super::sheet::{Places, Sheet};
use super::stick::trouble;
use super::{in_thread, Got, Ui};
use crate::settings::Yubikey;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// Which slot of the one that is plugged in.
    Slot,
    /// What is stored there.
    Secret,
    Done,
}

pub struct Setup {
    /// The sheet it was asked from, as it was.
    back: Rekey,
    pub stage: Stage,
    pub found: Option<Found>,
    /// The chosen one: 0 or 1.
    pub slot: Option<usize>,
    pub touch: bool,
    made: Secret,
    /// One written down before, typed in instead.
    pub typed: Option<Zeroizing<String>>,
    /// While it is stored.
    pub busy: bool,
    pub error: Option<String>,
    /// The first one, when a spare one is set up now.
    first: Option<Yubikey>,
    /// It was not touched, so it was not checked.
    pub unchecked: bool,
}

impl Setup {
    fn new(back: Rekey, made: Secret) -> Setup {
        Setup {
            back,
            stage: Stage::Slot,
            found: None,
            slot: None,
            touch: false,
            made,
            typed: None,
            busy: false,
            error: None,
            first: None,
            unchecked: false,
        }
    }

    pub fn secret(&self) -> [Zeroizing<String>; 2] {
        self.made.lines()
    }

    pub fn spare(&self) -> bool {
        self.first.is_some()
    }

    /// What is in the chosen slot would go.
    pub fn over(&self) -> bool {
        match (&self.found, self.slot) {
            (Some(found), Some(slot)) => found.used[slot],
            _ => false,
        }
    }

    /// Below the name of a slot.
    pub fn state(&self, slot: usize) -> &'static str {
        let Some(found) = &self.found else {
            return "";
        };
        let of = [Slot::Slot1, Slot::Slot2][slot];
        match found.used[slot] {
            false => t!("Free"),
            true if found.answers.contains(&of) => t!("In use: answers questions already"),
            true => t!("In use##slot"),
        }
    }

    /// The two lines below the title.
    pub fn text(&self, looking: bool) -> ([&str; 2], Tone) {
        if let (Some(error), false) = (&self.error, self.busy) {
            return ([error, ""], Tone::Error);
        }
        let plain = |a, b| ([a, b], Tone::Plain);
        match (self.stage, &self.found) {
            _ if self.busy => plain(t!("Setting it up …"), t!("Leave it plugged in.")),
            (Stage::Slot, _) if looking => plain(t!("Looking for it …"), ""),
            (Stage::Slot, None) if self.spare() => plain(
                t!("Plug in the spare YubiKey, and only that one."),
                t!("It gets the same secret."),
            ),
            (Stage::Slot, None) => plain(t!("Plug in the YubiKey, and only that one."), ""),
            (_, _) if self.over() && self.stage != Stage::Done => (
                [
                    t!("What is in this slot is lost for ever."),
                    match (self.stage, self.typed.is_some() || self.spare()) {
                        (Stage::Secret, false) => {
                            t!("Write the secret down first: it is shown only now.")
                        }
                        _ => t!("Sign-ins that use it stop working."),
                    },
                ],
                Tone::Warning,
            ),
            (Stage::Slot, _) if self.slot.is_none() => plain(
                t!("Both slots are in use. Take one only if you no longer"),
                t!("need what is in it, or use another YubiKey."),
            ),
            (Stage::Slot, _) => plain(
                t!("A secret is stored in the slot. The database then opens"),
                t!("only with the master password and this YubiKey."),
            ),
            (Stage::Secret, _) if self.typed.is_some() => plain(
                t!("The secret of your other YubiKey: 40 characters,"),
                t!("0–9 and a–f. Spaces do not matter."),
            ),
            (Stage::Secret, _) => plain(
                t!("Write this down on paper: it is shown only now."),
                t!("With it you can set up a spare YubiKey."),
            ),
            (Stage::Done, _) if self.unchecked => (
                [
                    t!("It is set up, but was not touched for the check."),
                    t!("Take it for the database only once it was tried."),
                ],
                Tone::Warning,
            ),
            (Stage::Done, _) => plain(
                t!("It is set up and answers. A spare one is recommended."),
                t!("The database needs it once you press “Change”."),
            ),
        }
    }

    /// The words on the buttons: to leave, and to go on.
    pub fn words(&self) -> (&'static str, String) {
        match (self.stage, &self.found) {
            (Stage::Slot, None) => (t!("Cancel"), t!("Look for it").into()),
            (Stage::Slot, _) => (t!("Cancel"), t!("Next").into()),
            (Stage::Secret, _) if self.over() => {
                let slot = self.slot.map_or(0, |s| s + 1);
                (t!("Back"), t!("Overwrite slot {slot}", slot = slot))
            }
            (Stage::Secret, _) => (t!("Back"), t!("Set up").into()),
            (Stage::Done, _) => (t!("Set up a spare one"), t!("Done##set up").into()),
        }
    }

    /// Whether the way on is open.
    pub fn ready(&self, looking: bool) -> bool {
        !self.busy
            && !looking
            && (self.stage != Stage::Slot || self.found.is_none() || self.slot.is_some())
    }

    pub fn places(&self, width: i32, height: i32) -> Places {
        let f = |v: i32| v as f32;
        let (pad, gap, small) = (f(M.pad), f(M.gap), f(M.row_pad));
        let w = f(M.make);
        let (title, text) = (line_height(M.title), 2.0 * line_height(M.text));
        let rows = 3.0 * f(M.choice) + 2.0 * small;
        let h = title + text + rows + f(M.ok) + 3.0 * gap + 2.0 * pad;
        let x = ((f(width) - w) / 2.0).round();
        let sheet = Rect::new(x, ((f(height) - h) / 2.0).round(), w, h);
        let (x, w) = (x + pad, w - 2.0 * pad);
        let title = Rect::new(x, sheet.y + pad, w, title);
        let text = Rect::new(x, title.bottom() + gap, w, text);
        let top = text.bottom() + gap;
        let row = |i: usize| {
            let y = top + i as f32 * (f(M.choice) + small);
            Rect::new(x, y, w, f(M.choice))
        };
        // The secret has the room of two rows.
        let grade = Rect {
            h: 2.0 * f(M.choice) + small,
            ..row(0)
        };
        let mut spots = match (self.stage, &self.found) {
            (Stage::Slot, Some(_)) => vec![
                (Spot::Place(0), row(0)),
                (Spot::Place(1), row(1)),
                (Spot::Touch, row(2)),
            ],
            // The spare one gets the same.
            (Stage::Secret, _) if !self.spare() => vec![(Spot::Own, row(2))],
            _ => Vec::new(),
        };
        let (back, next) = self.words();
        let wide = |s: &str| niwoe_ui::measure_text(s, M.text).0 as f32 + 2.0 * f(M.ok_pad);
        let y = top + rows + gap;
        let next_w = wide(&next);
        let next = Rect::new(x + w - next_w, y, next_w, f(M.ok));
        let back_w = wide(back);
        let back = Rect::new(next.x - small - back_w, y, back_w, f(M.ok));
        spots.extend([(Spot::Do, next), (Spot::Back, back)]);
        Places {
            sheet,
            title,
            text,
            grade,
            spots,
        }
    }

    fn write(&mut self, text: &str) {
        let Some(typed) = self.typed.as_mut().filter(|_| !self.busy) else {
            return;
        };
        for ch in text.chars().filter(|c| c.is_ascii_hexdigit()) {
            password::push(typed, ch.to_ascii_lowercase());
        }
        self.error = None;
    }
}

/// For the thread: into which slot goes which secret.
pub struct Store {
    pub new: SetUp,
    pub secret: Secret,
}

impl App {
    pub(super) fn setup(&mut self) -> Option<&mut Setup> {
        match &mut self.state {
            State::Open(o) => match &mut o.sheet {
                Some(Sheet::SetUp(setup)) => Some(setup),
                _ => None,
            },
            State::Locked(_) => None,
        }
    }

    /// From the sheet for another master password.
    pub(super) fn start_setup(&mut self) -> Action {
        if self.finding {
            return Action::None;
        }
        let State::Open(o) = &mut self.state else {
            return Action::None;
        };
        let Some(made) = Secret::new() else {
            return Action::Tell(t!("The system has no random numbers now").into());
        };
        o.sheet = match o.sheet.take() {
            Some(Sheet::Key(back)) => Some(Sheet::SetUp(Box::new(Setup::new(back, made)))),
            other => other,
        };
        self.look()
    }

    fn look(&mut self) -> Action {
        self.finding = true;
        Action::FindStick
    }

    /// What is plugged in, when this sheet asked. Whether it did.
    pub(super) fn found_for_setup(&mut self, found: &Result<Vec<Found>, Error>) -> bool {
        let Some(setup) = self.setup() else {
            return false;
        };
        (setup.found, setup.slot, setup.error) = (None, None, None);
        let said = match found {
            Err(e) => trouble(e).into(),
            Ok(all) => match &all[..] {
                [] => trouble(&Error::DeviceNotFound).into(),
                [one] if setup.first.is_some_and(|f| f.serial == one.serial) => {
                    t!("This one is set up already. Plug in the other one.").into()
                }
                [one] => {
                    // One in use is never proposed.
                    setup.slot = [1, 0].into_iter().find(|i| !one.used[*i]);
                    setup.found = Some(one.clone());
                    return true;
                }
                _ => t!("More than one is plugged in. Leave only one.").into(),
            },
        };
        setup.error = Some(said);
        true
    }

    pub(super) fn setup_spot(&mut self, spot: Spot) -> Action {
        let looking = self.finding;
        let Some(setup) = self.setup().filter(|s| !s.busy) else {
            return Action::None;
        };
        match spot {
            Spot::Place(i) => setup.slot = Some(i),
            Spot::Touch => setup.touch = !setup.touch,
            Spot::Own => {
                setup.error = None;
                setup.typed = match setup.typed {
                    None => Some(password::new()),
                    Some(_) => None,
                };
            }
            Spot::Do if setup.ready(looking) => return self.setup_next(),
            Spot::Back => return self.setup_back(),
            _ => {}
        }
        Action::Redraw
    }

    fn setup_next(&mut self) -> Action {
        let Some(setup) = self.setup() else {
            return Action::None;
        };
        setup.error = None;
        match (setup.stage, &setup.found, setup.slot) {
            (Stage::Slot, None, _) => return self.look(),
            (Stage::Slot, ..) => setup.stage = Stage::Secret,
            (Stage::Secret, Some(found), Some(slot)) => {
                if let Some(typed) = &setup.typed {
                    let Some(own) = Secret::parse(typed) else {
                        setup.error = Some(t!("These are not 40 characters").into());
                        return Action::Redraw;
                    };
                    setup.made = own;
                }
                let store = Store {
                    new: SetUp {
                        serial: found.serial,
                        slot: [Slot::Slot1, Slot::Slot2][slot],
                        touch: setup.touch,
                        over: setup.over(),
                    },
                    secret: setup.made.clone(),
                };
                setup.busy = true;
                return Action::SetUpStick(store);
            }
            (Stage::Secret, ..) => {}
            (Stage::Done, ..) => self.leave_setup(),
        }
        Action::Redraw
    }

    fn setup_back(&mut self) -> Action {
        let Some(setup) = self.setup() else {
            return Action::None;
        };
        setup.error = None;
        match setup.stage {
            Stage::Slot => self.leave_setup(),
            Stage::Secret => setup.stage = Stage::Slot,
            Stage::Done => {
                (setup.stage, setup.typed) = (Stage::Slot, None);
                (setup.found, setup.slot) = (None, None);
            }
        }
        Action::Redraw
    }

    /// Back to the sheet before, with the YubiKey that was set up.
    fn leave_setup(&mut self) {
        let State::Open(o) = &mut self.state else {
            return;
        };
        o.sheet = match o.sheet.take() {
            Some(Sheet::SetUp(setup)) => {
                let mut back = setup.back;
                back.yubikey = setup.first.or(back.yubikey);
                back.error = None;
                Some(Sheet::Key(back))
            }
            other => other,
        };
    }

    /// It is stored, or not. Nobody hears it when it was locked meanwhile:
    /// the secret had been shown before.
    pub fn stick_set_up(&mut self, done: Result<bool, Error>) {
        self.touch = false;
        let Some(setup) = self.setup().filter(|s| s.busy) else {
            return;
        };
        setup.busy = false;
        match done {
            Ok(checked) => {
                let now = setup.found.as_ref().zip(setup.slot);
                let now = now.map(|(found, slot)| Yubikey {
                    serial: found.serial,
                    slot: slot as u8 + 1,
                });
                setup.first = setup.first.or(now);
                setup.unchecked = !checked;
                setup.stage = Stage::Done;
            }
            Err(e) => {
                // It may be another one now, or in use: look again.
                (setup.found, setup.slot, setup.stage) = (None, None, Stage::Slot);
                setup.error = Some(trouble(&e).into());
            }
        }
    }

    pub(super) fn key_setup(&mut self, key: Key, mods: Mods, text: &str) -> Action {
        let Some(setup) = self.setup().filter(|s| !s.busy) else {
            return Action::None;
        };
        match key {
            // What is in a slot does not go by a key pressed too often.
            Key::Enter if setup.stage == Stage::Secret && setup.over() => return Action::None,
            Key::Enter => return self.setup_spot(Spot::Do),
            Key::Escape if setup.stage == Stage::Done => self.leave_setup(),
            Key::Escape => return self.setup_back(),
            Key::BackSpace => {
                if let Some(typed) = &mut setup.typed {
                    match mods.ctrl {
                        true => password::clear(typed),
                        false => password::backspace(typed),
                    }
                    setup.error = None;
                }
            }
            _ if mods.ctrl || mods.alt => return Action::None,
            _ => setup.write(text),
        }
        Action::Redraw
    }

    pub(super) fn paste_setup(&mut self, line: &str) {
        if let Some(setup) = self.setup() {
            setup.write(line);
        }
    }
}

impl Ui {
    pub(super) fn set_up_stick(&mut self, store: Store) {
        let got = self.got.clone();
        self.follow_touch();
        in_thread("yubikey", move || {
            let done = stick::set_up(&store.new, &store.secret);
            if let Err(e) = &done {
                tracing::warn!("YubiKey not set up: {e}");
            }
            let _ = got.send(Got::StickSetUp(done));
        });
    }
}

#[cfg(test)]
#[path = "tests_setup.rs"]
mod tests;

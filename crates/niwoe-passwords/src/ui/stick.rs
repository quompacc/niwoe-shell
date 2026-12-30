//! A YubiKey for opening a database: finding the one that is plugged in,
//! choosing it, and saying what it waits for.

use niwoe_client::program::Program;
use std::time::Duration;

use niwoe_i18n::t;
use niwoe_vault::stick::{self, Error, Found, Slot};
use smithay_client_toolkit::reexports::calloop::timer::{TimeoutAction, Timer};

use super::app::{Action, App, State};
use super::sheet::Sheet;
use super::{in_thread, Got, Ui};
use crate::settings::Yubikey;

/// How soon the window says that a key waits for a finger.
const LOOK: Duration = Duration::from_millis(100);

pub fn trouble(error: &Error) -> &'static str {
    match error {
        Error::DeviceNotFound => t!("The YubiKey is not plugged in"),
        Error::NotTouched => t!("The YubiKey was not touched"),
        Error::NoAnswer => t!("This YubiKey is not set up for it"),
        Error::Used => t!("This slot is in use by now"),
        Error::Refused => t!("The YubiKey did not take it. A code may protect the slot."),
        Error::TooOld => t!("This YubiKey is too old for it"),
        Error::Busy(_) => t!("The YubiKey is in use or locked"),
        _ => t!("The YubiKey did not answer. Plug it in again."),
    }
}

/// Every slot that answers, the second first: the first one is mostly
/// used for typing codes.
fn choices(found: &[Found]) -> Vec<Yubikey> {
    let of = |f: &Found| {
        let serial = f.serial;
        let slots = [(Slot::Slot2, 2), (Slot::Slot1, 1)];
        let good = slots.into_iter().filter(|(s, _)| f.answers.contains(s));
        good.map(|(_, slot)| Yubikey { serial, slot })
            .collect::<Vec<_>>()
    };
    found.iter().flat_map(of).collect()
}

impl App {
    /// The YubiKey of what is asked for now: another key on the sheet, or
    /// the database to be opened.
    fn stick(&mut self) -> Option<&mut Option<Yubikey>> {
        match &mut self.state {
            State::Open(o) if !o.busy => match &mut o.sheet {
                Some(Sheet::Key(rekey)) => {
                    rekey.error = None;
                    Some(&mut rekey.yubikey)
                }
                _ => None,
            },
            State::Locked(l) if !l.busy && l.new.is_none() => {
                l.error = None;
                Some(&mut self.settings.yubikey)
            }
            _ => None,
        }
    }

    /// Off: look for one. On: the next that would answer, or off again.
    pub fn turn_stick(&mut self) -> Action {
        if self.finding {
            return Action::None;
        }
        let all = std::mem::take(&mut self.sticks);
        let Some(chosen) = self.stick() else {
            return Action::Redraw;
        };
        let Some(now) = *chosen else {
            self.finding = true;
            return Action::FindStick;
        };
        let after = all.iter().position(|y| *y == now).map_or(0, |i| i + 1);
        *chosen = all.get(after).copied();
        self.sticks = all;
        Action::Redraw
    }

    pub fn found_sticks(&mut self, found: Result<Vec<Found>, Error>) {
        self.finding = false;
        if self.found_for_setup(&found) {
            return;
        }
        let said = match found {
            Err(e) => trouble(&e),
            Ok(found) if found.is_empty() => trouble(&Error::DeviceNotFound),
            Ok(found) => {
                self.sticks = choices(&found);
                let first = self.sticks.first().copied();
                if first.is_some() {
                    if let Some(chosen) = self.stick() {
                        *chosen = first;
                    }
                    return;
                }
                trouble(&Error::NoAnswer)
            }
        };
        // Only where it was asked for.
        if self.stick().is_some() {
            self.file_trouble(said.into());
        }
    }

    /// The line below its name.
    pub fn stick_words(&self, chosen: Option<Yubikey>) -> String {
        match chosen {
            _ if self.finding => t!("Looking for it …").into(),
            Some(y) => t!("Slot {slot}", slot = y.slot),
            None => t!("Only if the database needs one").into(),
        }
    }
}

impl Ui {
    pub(super) fn find_stick(&mut self) {
        let got = self.got.clone();
        in_thread("yubikey", move || {
            let _ = got.send(Got::Sticks(stick::find()));
        });
    }

    /// While a file is read or written: say so when a key waits.
    pub(super) fn follow_touch(&mut self) {
        if std::mem::replace(&mut self.touching, true) {
            return;
        }
        let timer = Timer::from_duration(LOOK);
        let started = self.handle.insert_source(timer, |_, _, ui| {
            let works = ui.saving
                || matches!(&ui.app.state, State::Locked(l) if l.busy)
                || ui.app.setup().is_some_and(|s| s.busy);
            let waits = works && stick::wants_touch();
            if std::mem::replace(&mut ui.app.touch, waits) != waits {
                ui.redraw();
            }
            ui.touching = works;
            match works {
                true => TimeoutAction::ToDuration(LOOK),
                false => TimeoutAction::Drop,
            }
        });
        self.touching = started.is_ok();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::app::Target;
    use crate::ui::form::Spot;
    use crate::ui::tests::{click, german, open, spot};

    fn found(serial: u32, answers: &[Slot]) -> Found {
        Found {
            serial,
            answers: answers.to_vec(),
            used: [true; 2],
        }
    }

    fn said(app: &App) -> Option<&str> {
        match &app.state {
            State::Locked(l) => l.error.as_deref(),
            State::Open(_) => None,
        }
    }

    #[test]
    fn it_is_found_changed_and_taken_away() {
        german(|| {
            let mut app = open("stick");
            app.lock();
            assert!(matches!(click(&mut app, Target::Stick), Action::FindStick));
            assert!(matches!(click(&mut app, Target::Stick), Action::None));
            app.found_sticks(Ok(vec![found(7, &[Slot::Slot1, Slot::Slot2])]));
            let slot = |app: &App| app.settings.yubikey.map(|y| (y.serial, y.slot));
            assert_eq!(slot(&app), Some((7, 2)));
            click(&mut app, Target::Stick);
            assert_eq!(slot(&app), Some((7, 1)));
            click(&mut app, Target::Stick);
            assert_eq!(slot(&app), None);
            // One remembered from before goes with one click.
            app.settings.yubikey = Some(Yubikey { serial: 7, slot: 2 });
            app.sticks.clear();
            click(&mut app, Target::Stick);
            assert_eq!(slot(&app), None);
        });
    }

    #[test]
    fn what_is_missing_is_said() {
        german(|| {
            let mut app = open("stick-none");
            app.lock();
            app.turn_stick();
            app.found_sticks(Ok(Vec::new()));
            assert_eq!(said(&app), Some("Der YubiKey steckt nicht"));
            app.turn_stick();
            app.found_sticks(Ok(vec![found(7, &[])]));
            assert_eq!(
                said(&app),
                Some("Dieser YubiKey ist dafür nicht eingerichtet")
            );
            assert!(app.settings.yubikey.is_none());
            app.failed(&niwoe_vault::Error::Stick(Error::NotTouched));
            assert_eq!(said(&app), Some("Der YubiKey wurde nicht berührt"));
        });
    }

    #[test]
    fn the_sheet_takes_one_without_changing_what_opens_it_now() {
        german(|| {
            let mut app = open("stick-sheet");
            app.start_rekey();
            assert!(matches!(spot(&mut app, Spot::Stick), Action::FindStick));
            app.found_sticks(Ok(vec![found(7, &[Slot::Slot2])]));
            let State::Open(o) = &app.state else { panic!() };
            let Some(Sheet::Key(rekey)) = &o.sheet else {
                panic!()
            };
            assert_eq!(rekey.yubikey, Some(Yubikey { serial: 7, slot: 2 }));
            assert!(rekey.hint().0.contains("YubiKey"));
            assert!(app.settings.yubikey.is_none());
            // The answer comes when nobody asks any more: nothing happens.
            app.finding = true;
            spot(&mut app, Spot::Back);
            app.found_sticks(Ok(vec![found(8, &[Slot::Slot2])]));
            assert!(app.settings.yubikey.is_none());
        });
    }
}

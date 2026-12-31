//! Opening the database again with a touch of a YubiKey. The first time it
//! takes everything it is locked with; then the password is sealed so that
//! only the key opens it (`niwoe_vault::touch`), until the program ends.

use std::path::PathBuf;

use niwoe_i18n::t;
use niwoe_vault::touch::{seal, Sealed, Stop, Trouble};
use zeroize::Zeroizing;

use super::app::{Action, App, State};
use super::{in_thread, Got, Ui};

/// So many wrong answers, and only the password opens it.
const TRIES: u8 = 3;

/// What is known of it while the program runs.
#[derive(Default)]
pub struct Reopen {
    /// The password of this database.
    pub sealed: Option<(PathBuf, std::sync::Arc<Sealed>)>,
    /// A key is asked now, in this round. Answers of others come too late.
    pub waiting: Option<Stop>,
    round: u32,
    wrong: u8,
}

impl Reopen {
    /// Only the password opens it from now on.
    pub fn forget(&mut self) {
        self.stop();
        *self = Reopen {
            round: self.round,
            ..Reopen::default()
        };
    }

    pub fn stop(&mut self) {
        self.round = self.round.wrapping_add(1);
        if let Some(stop) = self.waiting.take() {
            stop.stop();
        }
    }

    pub fn begin(&mut self) -> (Stop, u32) {
        self.stop();
        let stop = Stop::default();
        self.waiting = Some(stop.clone());
        (stop, self.round)
    }

    /// Whether this is the answer waited for.
    fn ends(&mut self, round: u32) -> bool {
        self.round == round && self.waiting.take().is_some()
    }
}

fn words(trouble: Trouble) -> &'static str {
    match trouble {
        Trouble::NoPrograms => t!("The package libfido2 is missing"),
        Trouble::NotPluggedIn => t!("The YubiKey is not plugged in"),
        Trouble::Another => t!("This is another YubiKey than before"),
        Trouble::NotTouched => t!("The YubiKey was not touched"),
        Trouble::WantsPin => t!("This YubiKey asks for its PIN, that does not work here"),
        _ => t!("The YubiKey did not answer. Plug it in again."),
    }
}

impl App {
    /// Whether a touch opens what is locked now.
    pub fn reopens(&self) -> bool {
        let sealed = self.reopen.sealed.as_ref().map(|(path, _)| path);
        sealed.is_some() && sealed == self.settings.database.as_ref()
    }

    pub fn turn_reopen(&mut self) -> Action {
        self.settings.reopen = !self.settings.reopen;
        if !self.settings.reopen {
            self.reopen.forget();
        }
        Action::Keep
    }

    /// The line below its name.
    pub fn reopen_words(&self) -> &'static str {
        match self.settings.reopen {
            true if self.reopens() => t!("Ready until you quit"),
            _ => t!("After the first time, until you quit"),
        }
    }

    /// Somebody types the password instead.
    pub fn no_touch(&mut self) {
        if matches!(self.state, State::Locked(_)) {
            self.reopen.stop();
        }
    }

    pub fn sealed(
        &mut self,
        round: u32,
        path: PathBuf,
        sealed: Result<Sealed, Trouble>,
    ) -> Option<String> {
        if !self.reopen.ends(round) {
            return None;
        }
        Some(match sealed {
            Ok(sealed) => {
                self.reopen.sealed = Some((path, sealed.into()));
                t!("From now on a touch opens it again").into()
            }
            Err(trouble) => {
                tracing::warn!("not sealed: {trouble:?}");
                words(trouble).into()
            }
        })
    }

    /// The key gave the password, or did not. Whether to open with it.
    pub fn touched_again(
        &mut self,
        round: u32,
        answer: Result<Zeroizing<String>, Trouble>,
    ) -> Action {
        if !self.reopen.ends(round) {
            return Action::None;
        }
        let State::Locked(locked) = &mut self.state else {
            return Action::None;
        };
        match answer {
            Ok(password) => {
                locked.password = password;
                self.reopen.wrong = 0;
                self.unlock()
            }
            Err(trouble) => {
                locked.error = Some(words(trouble).into());
                if matches!(trouble, Trouble::Wrong | Trouble::Failed) {
                    self.reopen.wrong += 1;
                }
                if self.reopen.wrong >= TRIES {
                    self.reopen.forget();
                }
                Action::Redraw
            }
        }
    }
}

impl Ui {
    /// The window is locked and in sight: a touch is enough, if it can be.
    pub(super) fn ask_touch(&mut self) {
        let locked = matches!(&self.app.state, State::Locked(l) if !l.busy && l.new.is_none());
        if !locked || !self.app.reopens() || self.app.reopen.waiting.is_some() {
            return;
        }
        let Some((_, sealed)) = self.app.reopen.sealed.clone() else {
            return;
        };
        if let State::Locked(locked) = &mut self.app.state {
            locked.error = None;
        }
        let (stop, round) = self.app.reopen.begin();
        let got = self.got.clone();
        in_thread("touch", move || {
            let _ = got.send(Got::Touched(round, sealed.open(&stop)));
        });
    }

    /// Opened with everything: seal the password for the next time.
    pub(super) fn seal(&mut self, password: Zeroizing<String>) {
        let Some(path) = self.app.settings.database.clone() else {
            return;
        };
        if !self.app.settings.reopen || self.app.reopens() || password.is_empty() {
            return;
        }
        let mut known = self.app.settings.keys.clone();
        let (stop, round) = self.app.reopen.begin();
        let got = self.got.clone();
        in_thread("seal", move || {
            let sealed = seal(&password, &mut known, &stop);
            let _ = got.send(Got::Sealed(round, path, sealed, known));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::app::Target;
    use crate::ui::tests::{click, german, open, write};

    fn said(app: &App) -> Option<&str> {
        match &app.state {
            State::Locked(l) => l.error.as_deref(),
            State::Open(_) => None,
        }
    }

    #[test]
    fn a_touch_opens_with_the_password_it_gives() {
        german(|| {
            let mut app = open("touch");
            app.lock();
            let (_, round) = app.reopen.begin();
            let answer = Ok(Zeroizing::new("abc".into()));
            assert!(matches!(app.touched_again(round, answer), Action::Unlock));
            let State::Locked(l) = &app.state else {
                panic!()
            };
            assert_eq!((l.password.as_str(), l.busy), ("abc", true));
        });
    }

    #[test]
    fn an_answer_that_comes_too_late_opens_nothing() {
        let mut app = open("touch-late");
        app.lock();
        let (stop, round) = app.reopen.begin();
        write(&mut app, "a");
        assert!(stop.stopped());
        let answer = Ok(Zeroizing::new("abc".into()));
        assert!(matches!(app.touched_again(round, answer), Action::None));
        let State::Locked(l) = &app.state else {
            panic!()
        };
        assert_eq!((l.password.as_str(), l.busy), ("a", false));
    }

    #[test]
    fn wrong_answers_end_it_but_not_a_missing_finger() {
        german(|| {
            let mut app = open("touch-wrong");
            app.lock();
            let answer = |app: &mut App, trouble| {
                let (_, round) = app.reopen.begin();
                app.touched_again(round, Err(trouble));
                app.reopen.wrong
            };
            for _ in 0..5 {
                assert_eq!(answer(&mut app, Trouble::NotTouched), 0);
            }
            assert_eq!(said(&app), Some("Der YubiKey wurde nicht berührt"));
            assert_eq!(answer(&mut app, Trouble::Wrong), 1);
            assert_eq!(answer(&mut app, Trouble::Wrong), 2);
            // Forgotten, and the count begins anew.
            assert_eq!(answer(&mut app, Trouble::Wrong), 0);
            assert!(!app.reopens());
        });
    }

    #[test]
    fn it_is_turned_on_where_it_is_drawn() {
        let mut app = open("touch-turn");
        app.lock();
        assert!(matches!(click(&mut app, Target::Reopen), Action::Keep));
        assert!(app.settings.reopen);
        click(&mut app, Target::Reopen);
        assert!(!app.settings.reopen);
    }
}

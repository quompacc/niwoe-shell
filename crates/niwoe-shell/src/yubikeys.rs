//! The YubiKeys on the page "Benutzer": enrol, remove, and what a touch is
//! enough for. Root changes it (`crates/niwoe-yubikey`, docs/yubikey.md).

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::time::Duration;

use niwoe_sys::password::Password;
use niwoe_sys::yubikey::{self, Place, Refusal, Stick, HELPER, MAX, TOUCH};

/// The dialog that asks for rights waits for the person.
const PATIENCE: Duration = Duration::from_secs(300);
const PASSWORDS: &str = "niwoe-passwords";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Sticks {
    pub own: Vec<Stick>,
    pub sudo: bool,
    pub rights: bool,
    /// Whether our password manager is there; it enrols keys for itself.
    pub passwords: bool,
    /// A key being enrolled.
    pub step: Option<Step>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step {
    /// The password is being checked.
    Checking,
    /// The key blinks.
    Touch,
}

impl Sticks {
    pub(crate) fn gather(user: &str) -> Sticks {
        Sticks {
            own: yubikey::of(user),
            sudo: Place::Sudo.is_on(),
            rights: Place::Rights.is_on(),
            passwords: crate::spawn::is_executable_available(PASSWORDS),
            step: None,
        }
    }
}

/// A click in the card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    Remove(usize),
    Switch(Place, bool),
    OpenPasswords,
}

pub(crate) const ADD_ID: &str = "user-stick-add";
pub(crate) const PASSWORDS_ID: &str = "user-stick-passwords";
pub(crate) const REMOVE_IDS: [&str; MAX] = [
    "user-stick-remove-0",
    "user-stick-remove-1",
    "user-stick-remove-2",
    "user-stick-remove-3",
    "user-stick-remove-4",
    "user-stick-remove-5",
    "user-stick-remove-6",
    "user-stick-remove-7",
];
const SWITCHES: [(&str, Place, bool); 4] = [
    ("user-stick-sudo-on", Place::Sudo, true),
    ("user-stick-sudo-off", Place::Sudo, false),
    ("user-stick-rights-on", Place::Rights, true),
    ("user-stick-rights-off", Place::Rights, false),
];

/// The ids that turn `place` on and off.
pub(crate) fn switch_ids(place: Place) -> [&'static str; 2] {
    let id = |on| SWITCHES.iter().find(|s| s.1 == place && s.2 == on);
    [true, false].map(|on| id(on).map_or("", |s| s.0))
}

impl Action {
    pub(crate) fn parse(id: &str) -> Option<Action> {
        if id == PASSWORDS_ID {
            return Some(Action::OpenPasswords);
        }
        if let Some(at) = REMOVE_IDS.iter().position(|one| *one == id) {
            return Some(Action::Remove(at));
        }
        let (_, place, on) = SWITCHES.into_iter().find(|s| s.0 == id)?;
        Some(Action::Switch(place, on))
    }
}

pub(crate) fn open_passwords() {
    crate::spawn::detached_logged(Command::new(PASSWORDS), PASSWORDS);
}

/// A change on its way to the helper.
pub(crate) enum Change {
    Add {
        name: String,
        password: Password,
    },
    /// By its key handle: the list may be older than the files.
    Remove(String),
    Switch(Place, bool),
}

impl Change {
    /// Runs on a worker. `touch` is called when the key waits for one.
    pub(crate) fn make(self, touch: impl FnOnce()) -> Result<(), Refusal> {
        let mut command = Command::new("pkexec");
        command.arg(HELPER);
        match self {
            Change::Add { name, password } => {
                command.args(["add", &name]);
                return add(command, &password, touch);
            }
            Change::Remove(id) => command.args(["remove", &id]),
            Change::Switch(place, on) => {
                command.args(["switch", place.word(), if on { "on" } else { "off" }])
            }
        };
        match crate::process::privileged(HELPER, &mut command, PATIENCE) {
            true => Ok(()),
            false => Err(Refusal::Failed),
        }
    }
}

/// The helper ends by itself: no key waits longer than half a minute.
fn add(mut command: Command, password: &Password, touch: impl FnOnce()) -> Result<(), Refusal> {
    let started = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn();
    let mut child = started.map_err(|error| {
        tracing::warn!(%error, "pkexec did not start");
        Refusal::Failed
    })?;
    if let Some(mut hears) = child.stdin.take() {
        // In two pieces, so that no buffer keeps a copy.
        let _ = hears
            .write_all(password.as_bytes())
            .and_then(|()| hears.write_all(b"\n"));
    }
    let mut touch = Some(touch);
    if let Some(says) = child.stdout.take() {
        for line in BufReader::new(says).lines().map_while(Result::ok) {
            if let Some(touch) = touch.take_if(|_| line == TOUCH) {
                touch();
            }
        }
    }
    let ended = child.wait().map_err(|_| Refusal::Failed)?;
    match ended.code() {
        Some(0) => Ok(()),
        code => Err(Refusal::of(code.unwrap_or(1))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_id_has_its_action() {
        for (at, id) in REMOVE_IDS.into_iter().enumerate() {
            assert_eq!(Action::parse(id), Some(Action::Remove(at)));
        }
        for place in Place::ALL {
            let [on, off] = switch_ids(place);
            assert_eq!(Action::parse(on), Some(Action::Switch(place, true)));
            assert_eq!(Action::parse(off), Some(Action::Switch(place, false)));
        }
        assert_eq!(Action::parse("user-stick-x"), None);
    }

    /// A stand-in for the helper: it wants the password on its input and says
    /// when to touch.
    #[test]
    fn the_password_goes_in_and_the_touch_comes_out() {
        let helper = |script: &str| {
            let mut command = Command::new("sh");
            command.args(["-c", script]);
            command
        };
        let mut password = niwoe_sys::password::new();
        "ge heim".chars().for_each(|c| {
            niwoe_sys::password::push(&mut password, c);
        });
        let mut touched = false;
        let good = helper("read -r p; [ \"$p\" = 'ge heim' ] && echo touch");
        assert_eq!(add(good, &password, || touched = true), Ok(()));
        assert!(touched);
        let code = Refusal::WrongPassword.code();
        let bad = helper(&format!("echo other; exit {code}"));
        let none = || panic!("nothing to touch");
        assert_eq!(add(bad, &password, none), Err(Refusal::WrongPassword));
    }
}

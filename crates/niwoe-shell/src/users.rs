//! The page "Benutzer": who is signed in, with everything the account
//! knows, and the other people on this computer.
//!
//! The full name is in `/etc/passwd` and changes through a small helper
//! (`crates/niwoe-account`); e-mail and phone are in the account's own
//! private profile and are shown nowhere else.

use std::process::Command;
use std::time::Duration;

use niwoe_config::profile::{self, Profile};
use niwoe_i18n::t;
use niwoe_sys::account::{full_name, storable_full_name, Account};

const MIN_HUMAN_UID: u32 = 1000;
const MAX_HUMAN_UID: u32 = 60_000;
/// Void's group for people who may administer the computer.
const ADMIN_GROUP: &str = "wheel";
/// Other people listed at most.
const MAX_OTHERS: usize = 32;
const NAME_HELPER: &str = "/usr/libexec/niwoe-set-full-name";
/// The password dialog waits for the person.
const NAME_TIMEOUT: Duration = Duration::from_secs(300);

#[derive(Debug, Clone, Default)]
pub(crate) enum UserState {
    #[default]
    Loading,
    Ready(Box<UserAccounts>),
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct UserAccounts {
    /// The login name.
    pub login: String,
    /// Empty when the account has none.
    pub full_name: String,
    /// `None` when the private file cannot be read.
    pub profile: Option<Profile>,
    pub admin: bool,
    pub home: String,
    pub shell: String,
    /// The other people: shown name and login name.
    pub others: Vec<(String, String)>,
    /// What came of the last change.
    pub notice: Notice,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Notice {
    #[default]
    None,
    NameNotChanged,
    NotSaved,
}

impl UserAccounts {
    pub(crate) fn gather() -> UserState {
        let Some(own) = Account::own() else {
            return UserState::Unavailable;
        };
        let profile = Profile::load()
            .inspect_err(|error| tracing::warn!(%error, "profile.toml not read"))
            .ok();
        let read = |path| std::fs::read_to_string(path).unwrap_or_default();
        UserState::Ready(Box::new(UserAccounts {
            full_name: full_name(&own.gecos).unwrap_or_default(),
            profile,
            admin: own.uid == 0 || is_member(&read("/etc/group"), ADMIN_GROUP, &own.name),
            others: others(&read("/etc/passwd"), own.uid),
            login: own.name,
            home: own.home,
            shell: own.shell,
            notice: Notice::None,
        }))
    }

    /// What `field` holds now.
    pub(crate) fn value(&self, field: Field) -> &str {
        let profile = self.profile.as_ref();
        match field {
            Field::Name => &self.full_name,
            Field::Email => profile.map_or("", |profile| &profile.email),
            Field::Phone => profile.map_or("", |profile| &profile.phone),
        }
    }
}

/// Whether `name` is listed in `group` of `/etc/group`.
fn is_member(groups: &str, group: &str, name: &str) -> bool {
    groups.lines().any(|line| {
        let mut fields = line.split(':');
        fields.next() == Some(group)
            && fields
                .nth(2)
                .is_some_and(|list| list.split(',').any(|member| member == name))
    })
}

/// The people in `passwd` but for `own`: shown name and login name.
fn others(passwd: &str, own: u32) -> Vec<(String, String)> {
    let people = passwd.lines().filter_map(|line| {
        let fields: Vec<&str> = line.split(':').collect();
        let [login, _, uid, _, gecos, ..] = fields[..] else {
            return None;
        };
        let uid: u32 = uid.parse().ok()?;
        let person = (MIN_HUMAN_UID..MAX_HUMAN_UID).contains(&uid) && uid != own;
        (person && !login.is_empty()).then(|| {
            (
                full_name(gecos).unwrap_or_else(|| login.into()),
                login.into(),
            )
        })
    });
    people.take(MAX_OTHERS).collect()
}

/// What can be changed on the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Field {
    Name,
    Email,
    Phone,
}

impl Field {
    pub(crate) const ALL: [Field; 3] = [Field::Name, Field::Email, Field::Phone];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Field::Name => t!("Full name"),
            Field::Email => t!("E-mail"),
            Field::Phone => t!("Phone"),
        }
    }

    pub(crate) fn edit_id(self) -> &'static str {
        match self {
            Field::Name => "user-edit-name",
            Field::Email => "user-edit-email",
            Field::Phone => "user-edit-phone",
        }
    }

    /// `typed` as it is stored, or `None` when it cannot be one.
    fn checked(self, typed: &str) -> Option<&str> {
        match self {
            Field::Name => storable_full_name(typed),
            Field::Email => profile::email(typed),
            Field::Phone => profile::phone(typed),
        }
    }
}

/// A click on the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    Edit(Field),
    Save,
    Cancel,
}

impl Action {
    pub(crate) fn parse(id: &str) -> Option<Action> {
        match id {
            "user-save" => Some(Action::Save),
            "user-cancel" => Some(Action::Cancel),
            _ => Field::ALL
                .into_iter()
                .find(|field| field.edit_id() == id)
                .map(Action::Edit),
        }
    }
}

/// A line being typed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Edit {
    pub field: Field,
    pub typed: String,
    /// Tried to save, but this cannot be stored.
    pub refused: bool,
}

impl Edit {
    /// Longest text taken; the checks are stricter.
    const MAX: usize = 254;

    pub(crate) fn new(field: Field, accounts: &UserAccounts) -> Edit {
        Edit {
            field,
            typed: accounts.value(field).to_owned(),
            refused: false,
        }
    }

    pub(crate) fn push(&mut self, c: char) {
        if !c.is_control() && self.typed.chars().count() < Self::MAX {
            self.typed.push(c);
            self.refused = false;
        }
    }

    pub(crate) fn pop(&mut self) {
        self.typed.pop();
        self.refused = false;
    }

    /// The change to make; without one this marks the line as refused.
    pub(crate) fn change(&mut self) -> Option<Change> {
        let checked = self.field.checked(&self.typed);
        self.refused = checked.is_none();
        checked.map(|value| Change {
            field: self.field,
            value: value.to_owned(),
        })
    }
}

/// A checked value on its way into its file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Change {
    pub field: Field,
    pub value: String,
}

impl Change {
    /// Runs on a worker: the name asks for the password.
    pub(crate) fn make(self) -> Notice {
        if self.field == Field::Name {
            return set_name(&self.value);
        }
        // Read again, so that nothing older is written back.
        let saved = Profile::load().and_then(|mut profile| {
            match self.field {
                Field::Email => profile.email = self.value,
                _ => profile.phone = self.value,
            }
            profile.save()
        });
        match saved {
            Ok(()) => Notice::None,
            Err(error) => {
                tracing::warn!(%error, "profile.toml not saved");
                Notice::NotSaved
            }
        }
    }
}

fn set_name(name: &str) -> Notice {
    if !std::path::Path::new(NAME_HELPER).exists() {
        tracing::warn!("{NAME_HELPER} is missing");
        return Notice::NameNotChanged;
    }
    let mut command = Command::new("pkexec");
    command.arg(NAME_HELPER).arg(name);
    let done = crate::process::output_with_timeout(&mut command, NAME_TIMEOUT);
    let code = done.and_then(|output| output.status.code());
    if name_settled(code) {
        return Notice::None;
    }
    tracing::warn!(?code, "the full name was not changed");
    Notice::NameNotChanged
}

/// Done, or the person let it be: pkexec ends with 126 or 127 when the
/// password dialog was closed or refused, which that dialog told already.
fn name_settled(code: Option<i32>) -> bool {
    matches!(code, Some(0 | 126 | 127))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn sample() -> UserAccounts {
        UserAccounts {
            login: "ida".into(),
            full_name: "Ida Falk".into(),
            profile: Some(Profile {
                email: "ida@example.org".into(),
                phone: String::new(),
            }),
            admin: true,
            home: "/home/ida".into(),
            shell: "/bin/bash".into(),
            others: vec![
                ("Bo Winter".into(), "bo".into()),
                ("gast".into(), "gast".into()),
            ],
            notice: Notice::None,
        }
    }

    #[test]
    fn others_are_people_with_their_full_names() {
        let passwd = "root:x:0:0:root:/root:/bin/bash\n\
            ida:x:1000:1000:Ida Falk:/home/ida:/bin/bash\n\
            nobody:x:65534:65534:nobody:/nonexistent:/usr/sbin/nologin\n\
            bo:x:1001:1001:Bo Winter,Raum 3:/home/bo:/bin/zsh\n\
            gast:x:1002:1002::/home/gast:/bin/zsh\n\
            kaputt\nx:x:zahl:1::/:/bin/sh\n";
        assert_eq!(others(passwd, 1000), sample().others);
        assert!(others("", 1000).is_empty());
    }

    #[test]
    fn administrators_are_in_wheel() {
        let groups = "root:x:0:\nwheel:x:4:bo,ida\naudio:x:12:gast\n";
        assert!(is_member(groups, "wheel", "ida"));
        assert!(!is_member(groups, "wheel", "id"));
        assert!(!is_member(groups, "wheel", "gast"));
        assert!(!is_member("", "wheel", ""));
    }

    #[test]
    fn a_line_starts_with_what_is_there_and_is_checked() {
        let mut edit = Edit::new(Field::Email, &sample());
        assert_eq!(edit.typed, "ida@example.org");
        for _ in 0.."example.org".len() {
            edit.pop();
        }
        assert_eq!(edit.change(), None);
        assert!(edit.refused);
        "x.org\n ".chars().for_each(|c| edit.push(c));
        assert!(!edit.refused);
        let value = "ida@x.org".to_owned();
        let field = Field::Email;
        assert_eq!(edit.change(), Some(Change { field, value }));
        let mut name = Edit::new(Field::Name, &sample());
        name.push(':');
        assert_eq!(name.change(), None);
    }

    #[test]
    fn a_closed_password_dialog_is_no_error() {
        assert!([Some(0), Some(126), Some(127)]
            .into_iter()
            .all(name_settled));
        assert!(!name_settled(Some(1)) && !name_settled(None));
    }

    #[test]
    fn buttons_have_their_actions() {
        for field in Field::ALL {
            assert_eq!(Action::parse(field.edit_id()), Some(Action::Edit(field)));
        }
        assert_eq!(Action::parse("user-save"), Some(Action::Save));
        assert_eq!(Action::parse("user-edit-x"), None);
    }
}

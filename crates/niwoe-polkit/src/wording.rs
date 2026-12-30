//! What the dialog says: a short title naming the action, and below it only
//! what the title leaves open. For NIWOE's own actions both are built here:
//! "Minen installieren", then the package "gnome-mines". The package names
//! stay visible, so the user sees what is confirmed (audit finding M4). That
//! a password is needed the field says itself. Any other action gets a
//! general title and polkit's own message. Done once per request, never in
//! the render loop.
//!
//! polkitd hands the agent only its own details (`polkit.caller-pid`, …),
//! not the ones `niwoe-pkgd` gave (`packages`, `count`; seen in the VM,
//! 21.12.2026). The names come from polkit's message instead: polkitd fills
//! `$(packages)` into the message of the root-owned `.policy` file, whose
//! sentences are matched here ([`INSTALL_MESSAGES`], [`REMOVE_MESSAGES`]; a
//! test holds them to the file). A message that does not match is shown as
//! it is, under a general title.

use niwoe_i18n::{mark, t, tr};

const INSTALL: &str = "org.niwoe.packages.install";
const REMOVE: &str = "org.niwoe.packages.remove";
const UPDATE: &str = "org.niwoe.packages.update";
const ROLLBACK: &str = "org.niwoe.packages.rollback";
const CANCEL: &str = "org.niwoe.packages.cancel";
const REFRESH: &str = "org.niwoe.packages.refresh";
const CLOCK: &str = "org.niwoe.clock.set";
const FULL_NAME: &str = "org.niwoe.account.set-full-name";

/// The install messages of `org.niwoe.packages.policy` around
/// `$(packages)`: German, English.
const INSTALL_MESSAGES: [(&str, &str); 2] = [
    (
        "Zum Installieren von ",
        " ist das Passwort eines Administrators nötig.",
    ),
    ("Authentication is required to install ", "."),
];
/// The remove messages, as above.
const REMOVE_MESSAGES: [(&str, &str); 2] = [
    (
        "Zum Entfernen von ",
        " samt allem, was nur dafür gebraucht wurde, ist das Passwort eines Administrators nötig.",
    ),
    (
        "Authentication is required to remove ",
        " along with anything needed only for it.",
    ),
];

/// The rollback messages around `$(time)`.
const ROLLBACK_MESSAGES: [(&str, &str); 2] = [
    (
        "Zum Zurückkehren auf den Stand vom ",
        " ist das Passwort eines Administrators nötig. Programme und Systemeinstellungen sind danach wie damals.",
    ),
    (
        "Authentication is required to return the system to its state of ",
        ". Programs and system settings will be as they were then.",
    ),
];

/// Title of an action this agent knows nothing about.
pub const GENERAL_TITLE: &str = mark!("Password required");
/// Shown when polkit brings no message.
pub const GENERAL_MESSAGE: &str = mark!("A change to the system");

#[derive(Debug, PartialEq, Eq)]
pub struct Wording {
    pub title: String,
    /// Paragraphs, each wrapped on its own.
    pub paragraphs: Vec<String>,
}

/// The title and sentences for one request. `name_of` gives a package's
/// display name (the store's catalogue), if it has one.
pub fn describe(
    action_id: &str,
    message: &str,
    name_of: impl Fn(&str) -> Option<String>,
) -> Wording {
    let install = action_id == INSTALL;
    let templates = match action_id {
        INSTALL => &INSTALL_MESSAGES,
        REMOVE => &REMOVE_MESSAGES,
        UPDATE => return own(t!("Install updates")),
        CANCEL => return own(t!("Stop what is running")),
        REFRESH => return own(t!("Check for updates")),
        CLOCK => return own(t!("Set date and time")),
        FULL_NAME => return own(t!("Change your name")),
        // polkit's message names the time of the snapshot.
        ROLLBACK => {
            let time = between(message, &ROLLBACK_MESSAGES);
            return Wording {
                title: t!("Restore snapshot").into(),
                paragraphs: vec![time.map_or_else(|| shown_message(message), shown_message)],
            };
        }
        _ => return foreign(message),
    };
    let Some(names) = between(message, templates) else {
        return Wording {
            title: apps_title(install).into(),
            paragraphs: vec![shown_message(message)],
        };
    };
    let (total, single) = count(names);
    let mut said = false;
    let title = match single {
        Some(name) => {
            let shown = name_of(name).unwrap_or_else(|| name.into());
            said = shown == name;
            let name = shown;
            if install {
                t!("Install {name}", name = name)
            } else {
                t!("Remove {name}", name = name)
            }
        }
        None if total > 1 && install => t!("Install {count} apps", count = total),
        None if total > 1 => t!("Remove {count} apps", count = total),
        None => apps_title(install).into(),
    };
    // Nothing twice: only what the title does not name already.
    let paragraphs = match said {
        true => Vec::new(),
        false => vec![crate::details::sanitize(names)],
    };
    Wording { title, paragraphs }
}

/// What a message has in the place its template leaves open.
fn between<'a>(message: &'a str, templates: &[(&str, &str)]) -> Option<&'a str> {
    let found = templates
        .iter()
        .find_map(|(start, end)| message.strip_prefix(start)?.strip_suffix(end));
    found.filter(|found| !found.trim().is_empty())
}

fn apps_title(install: bool) -> &'static str {
    if install {
        t!("Install apps")
    } else {
        t!("Remove apps")
    }
}

/// How many packages `names` lists ("a, b … (+85)" is 87; 0 when it is not
/// a list of package names), and the name when there is exactly one.
fn count(names: &str) -> (usize, Option<&str>) {
    let (list, more) = match names.rsplit_once(" … (+") {
        Some((list, more)) => match more.strip_suffix(')').and_then(|n| n.parse().ok()) {
            Some(n) => (list, n),
            None => return (0, None),
        },
        None => (names, 0usize),
    };
    let parts: Vec<&str> = list.split(", ").collect();
    if !parts
        .iter()
        .all(|p| niwoe_catalog::pacman::valid_package_name(p))
    {
        return (0, None);
    }
    let total = parts.len() + more;
    (total, (total == 1).then(|| parts[0]))
}

/// The title says it all.
fn own(title: &str) -> Wording {
    Wording {
        title: title.into(),
        paragraphs: Vec::new(),
    }
}

/// Another program's action: a general title and polkit's message.
fn foreign(message: &str) -> Wording {
    Wording {
        title: tr(GENERAL_TITLE).into(),
        paragraphs: vec![shown_message(message)],
    }
}

/// polkit's message made visible, or the general sentence without one.
fn shown_message(message: &str) -> String {
    let message = crate::details::sanitize(message);
    if message.trim().is_empty() {
        tr(GENERAL_MESSAGE).to_string()
    } else {
        message
    }
}

/// A package's name in the store's catalogue (German where it has one).
pub fn catalog_name(package: &str) -> Option<String> {
    niwoe_catalog::builtin()
        .iter()
        .find(|e| e.package == package)
        .map(|e| e.name.clone())
}

#[cfg(test)]
#[path = "wording_tests.rs"]
mod tests;

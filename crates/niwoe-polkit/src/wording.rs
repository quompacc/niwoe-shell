//! What the dialog says: a short title naming the action, and the sentence
//! below it. For NIWOE's package actions both are built here: "Minen
//! installieren", then "Zum Installieren ist das Passwort eines
//! Administrators nötig." and "Paket: gnome-mines". The package names stay
//! visible below the title, so the user sees what is confirmed (audit
//! finding M4). Any other action gets a general title and polkit's own
//! message. Done once per request, never in the render loop.
//!
//! polkitd hands the agent only its own details (`polkit.caller-pid`, …),
//! not the ones `niwoe-pkgd` gave (`packages`, `count`; seen in the VM,
//! 21.12.2026). The names come from polkit's message instead: polkitd fills
//! `$(packages)` into the message of the root-owned `.policy` file, whose
//! sentences are matched here ([`INSTALL_MESSAGES`], [`REMOVE_MESSAGES`]; a
//! test holds them to the file). A message that does not match is shown as
//! it is, under a general title.

const INSTALL: &str = "org.niwoe.packages.install";
const REMOVE: &str = "org.niwoe.packages.remove";
const UPDATE: &str = "org.niwoe.packages.update";
const ROLLBACK: &str = "org.niwoe.packages.rollback";
const REFRESH: &str = "org.niwoe.packages.refresh";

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

/// Title of an action this agent knows nothing about.
pub const GENERAL_TITLE: &str = "Passwort erforderlich";
/// Shown when polkit brings no message.
pub const GENERAL_MESSAGE: &str =
    "Für diese Änderung am System ist das Passwort eines Administrators nötig.";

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
    let (verb, templates, sentence) = match action_id {
        INSTALL => (
            "installieren",
            &INSTALL_MESSAGES,
            "Zum Installieren ist das Passwort eines Administrators nötig.",
        ),
        REMOVE => (
            "entfernen",
            &REMOVE_MESSAGES,
            "Zum Entfernen samt allem, was nur dafür gebraucht wurde, ist das Passwort eines Administrators nötig.",
        ),
        UPDATE => {
            return own(
                "Aktualisierungen installieren",
                "Zum Installieren von Aktualisierungen ist das Passwort eines Administrators nötig.",
            )
        }
        // polkit's message names the time of the snapshot.
        ROLLBACK => {
            return Wording {
                title: "Snapshot wiederherstellen".into(),
                paragraphs: vec![shown_message(message)],
            }
        }
        REFRESH => {
            return own(
                "Nach Aktualisierungen suchen",
                "Zum Suchen nach Aktualisierungen ist eine Anmeldung nötig.",
            )
        }
        _ => return foreign(message),
    };
    let Some(names) = templates
        .iter()
        .find_map(|(start, end)| message.strip_prefix(start)?.strip_suffix(end))
        .filter(|names| !names.trim().is_empty())
    else {
        return Wording {
            title: format!("Programme {verb}"),
            paragraphs: vec![shown_message(message)],
        };
    };
    let (total, single) = count(names);
    let title = match single {
        Some(name) => format!("{} {verb}", name_of(name).unwrap_or_else(|| name.into())),
        None if total > 1 => format!("{total} Programme {verb}"),
        None => format!("Programme {verb}"),
    };
    let label = if single.is_some() { "Paket" } else { "Pakete" };
    Wording {
        title,
        paragraphs: vec![
            sentence.into(),
            format!("{label}: {}", crate::details::sanitize(names)),
        ],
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
        .all(|p| niwoe_catalog::xbps::valid_package_name(p))
    {
        return (0, None);
    }
    let total = parts.len() + more;
    (total, (total == 1).then(|| parts[0]))
}

/// NIWOE's update actions name no packages: a fixed title and sentence.
fn own(title: &str, sentence: &str) -> Wording {
    Wording {
        title: title.into(),
        paragraphs: vec![sentence.into()],
    }
}

/// Another program's action: a general title and polkit's message.
fn foreign(message: &str) -> Wording {
    Wording {
        title: GENERAL_TITLE.into(),
        paragraphs: vec![shown_message(message)],
    }
}

/// polkit's message made visible, or the general sentence without one.
fn shown_message(message: &str) -> String {
    let message = crate::details::sanitize(message);
    if message.trim().is_empty() {
        GENERAL_MESSAGE.to_string()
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

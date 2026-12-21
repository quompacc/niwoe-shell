//! What the dialog says: a short title naming the action, and the sentence
//! below it. For NIWOE's package actions both are built here from the
//! action and polkit's details (`packages`, `count`, filled in by
//! `niwoe-pkgd`): "Minen installieren", then "Zum Installieren ist das
//! Passwort eines Administrators nötig." and "Paket: gnome-mines". The
//! package names stay visible below the title, so the user sees what is
//! confirmed (audit finding M4). Any other action gets a general title and
//! polkit's own message. Done once per request, never in the render loop.

use std::collections::HashMap;

const INSTALL: &str = "org.niwoe.packages.install";
const REMOVE: &str = "org.niwoe.packages.remove";
const UPDATE: &str = "org.niwoe.packages.update";
const REFRESH: &str = "org.niwoe.packages.refresh";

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
    details: &HashMap<String, String>,
    name_of: impl Fn(&str) -> Option<String>,
) -> Wording {
    let count = details
        .get("count")
        .and_then(|c| c.trim().parse::<usize>().ok());
    let packages = details
        .get("packages")
        .map(|p| crate::details::sanitize(p.trim()))
        .filter(|p| !p.is_empty());
    let (verb, sentence) = match action_id {
        INSTALL => (
            "installieren",
            "Zum Installieren ist das Passwort eines Administrators nötig.",
        ),
        REMOVE => (
            "entfernen",
            "Zum Entfernen samt allem, was nur dafür gebraucht wurde, ist das Passwort eines Administrators nötig.",
        ),
        UPDATE => {
            return Wording {
                title: "Aktualisierungen installieren".into(),
                paragraphs: with_packages(
                    "Zum Installieren von Aktualisierungen ist das Passwort eines Administrators nötig.",
                    count,
                    packages,
                ),
            }
        }
        REFRESH => {
            return Wording {
                title: "Nach Aktualisierungen suchen".into(),
                paragraphs: vec!["Zum Suchen nach Aktualisierungen ist eine Anmeldung nötig.".into()],
            }
        }
        _ => return foreign(message),
    };
    let title = match (count, packages.as_deref()) {
        (Some(1), Some(name)) if niwoe_catalog::xbps::valid_package_name(name) => {
            format!(
                "{} {verb}",
                name_of(name).unwrap_or_else(|| name.to_string())
            )
        }
        (Some(n), _) if n > 1 => format!("{n} Programme {verb}"),
        _ => format!("Programme {verb}"),
    };
    Wording {
        title,
        paragraphs: with_packages(sentence, count, packages),
    }
}

/// The sentence, then "Paket: …" or "Pakete: …" when names came along.
fn with_packages(sentence: &str, count: Option<usize>, packages: Option<String>) -> Vec<String> {
    let mut paragraphs = vec![sentence.to_string()];
    if let Some(names) = packages {
        let label = if count == Some(1) { "Paket" } else { "Pakete" };
        paragraphs.push(format!("{label}: {names}"));
    }
    paragraphs
}

/// Another program's action: a general title and polkit's message.
fn foreign(message: &str) -> Wording {
    let message = crate::details::sanitize(message);
    let message = if message.trim().is_empty() {
        GENERAL_MESSAGE.to_string()
    } else {
        message
    };
    Wording {
        title: GENERAL_TITLE.into(),
        paragraphs: vec![message],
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

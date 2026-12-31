//! The languages of NIWOE's own texts.
//!
//! The source text is English and is its own key; `de.tsv` holds the German
//! one. A text without a translation is shown in English.
//!
//! - `t!("Printers")` is the text in the current language, `&'static str`,
//!   without an allocation, so it may be used while drawing.
//! - `t!("{count} printers", count = 3)` fills in values, a `String`.
//! - `mark!("Printers")` names a text in a constant table; `tr` translates
//!   it where the table is used.
//! - The same English word with two meanings gets a note after `##`, which
//!   is never shown: `t!("Open##button")`.
//!
//! The tests read every source of the workspace: a text in `t!` or `mark!`
//! without a line in `de.tsv` fails, and so does a line nobody uses.

mod week;

pub use week::week_words;

use std::cell::Cell;
use std::collections::HashMap;
use std::fmt::Display;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

const GERMAN: &str = include_str!("../de.tsv");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Language {
    German,
    English,
}

impl Language {
    pub const ALL: [Language; 2] = [Language::German, Language::English];

    /// Its name in itself, as language lists show it.
    pub const fn name(self) -> &'static str {
        match self {
            Language::German => "Deutsch",
            Language::English => "English",
        }
    }

    /// The value in config.toml.
    pub const fn code(self) -> &'static str {
        match self {
            Language::German => "de",
            Language::English => "en",
        }
    }

    /// "de", "de_DE.UTF-8", "de_AT@euro" → German; "C" and what NIWOE does
    /// not speak → English.
    pub fn from_locale(locale: &str) -> Language {
        let code = locale.split(['_', '.', '@', '-']).next().unwrap_or("");
        Self::ALL
            .into_iter()
            .find(|language| language.code().eq_ignore_ascii_case(code))
            .unwrap_or(Language::English)
    }
}

/// German until `init`: programs whose texts are not converted yet are
/// German, and the two never mix on one screen.
static CURRENT: AtomicU8 = AtomicU8::new(Language::German as u8);

thread_local! {
    static OVERRIDE: Cell<Option<Language>> = const { Cell::new(None) };
}

/// Choose the language: the user's setting, else the locale of the process,
/// else the system's (the login and D-Bus services start without one).
pub fn init(setting: Option<&str>) {
    let variable = |name: &str| std::env::var(name).ok();
    let system = || std::fs::read_to_string("/etc/locale.conf").unwrap_or_default();
    set(choose(setting, variable, system));
}

/// The value of `LANG` in the text of `/etc/locale.conf`.
fn system_locale(conf: &str) -> Option<String> {
    let value = conf
        .lines()
        .find_map(|line| line.trim().strip_prefix("LANG="))?;
    let value = value.trim().trim_matches(['"', '\'']);
    (!value.is_empty()).then(|| value.to_string())
}

pub fn set(language: Language) {
    CURRENT.store(language as u8, Ordering::Relaxed);
}

pub fn current() -> Language {
    OVERRIDE.get().unwrap_or_else(|| {
        if CURRENT.load(Ordering::Relaxed) == Language::English as u8 {
            Language::English
        } else {
            Language::German
        }
    })
}

/// Run `body` in `language` on this thread only (tests run side by side).
pub fn with_language<T>(language: Language, body: impl FnOnce() -> T) -> T {
    let before = OVERRIDE.replace(Some(language));
    let result = body();
    OVERRIDE.set(before);
    result
}

/// POSIX order: LC_ALL, LC_MESSAGES, LANG; an empty one counts as unset.
fn choose(
    setting: Option<&str>,
    variable: impl Fn(&str) -> Option<String>,
    system: impl FnOnce() -> String,
) -> Language {
    if let Some(setting) = setting.filter(|setting| !setting.is_empty()) {
        return Language::from_locale(setting);
    }
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .filter_map(variable)
        .find(|value| !value.is_empty())
        .or_else(|| system_locale(&system()))
        .map_or(Language::English, |value| Language::from_locale(&value))
}

fn german() -> &'static HashMap<&'static str, &'static str> {
    static TABLE: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    TABLE.get_or_init(|| lines().collect())
}

fn lines() -> impl Iterator<Item = (&'static str, &'static str)> {
    GERMAN
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .filter_map(|line| line.split_once('\t'))
}

/// `english` in the current language.
pub fn tr(english: &'static str) -> &'static str {
    let translated = match current() {
        Language::English => None,
        Language::German => german().get(english).copied(),
    };
    translated.unwrap_or_else(|| english.split_once("##").map_or(english, |(text, _)| text))
}

/// The text of the current language whose German line is `text`: for texts
/// that reach NIWOE in German, from its own configuration files. Reads the
/// whole table; not for drawing.
pub fn from_german(text: &str) -> Option<&'static str> {
    lines()
        .find(|(_, german)| *german == text)
        .map(|(english, _)| tr(english))
}

/// The text for an English one that is only known while running.
pub fn from_english(text: &str) -> Option<&'static str> {
    lines()
        .find(|(english, _)| *english == text)
        .map(|(english, _)| tr(english))
}

/// `text` with every `{name}` replaced. Values are never read as text to
/// fill in, so a file called "{count}" stays what it is.
pub fn fill(text: &str, values: &[(&str, &dyn Display)]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(text.len() + 16);
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let known = after.find('}').and_then(|close| {
            let value = values.iter().find(|(name, _)| *name == &after[..close])?;
            Some((close, value.1))
        });
        match known {
            Some((close, value)) => {
                let _ = write!(out, "{value}");
                rest = &after[close + 1..];
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// A day as numbers: "03.12.2026", in English "2026-12-03".
pub fn date(year: i32, month: u32, day: u32) -> String {
    match current() {
        Language::English => format!("{year:04}-{month:02}-{day:02}"),
        Language::German => format!("{day:02}.{month:02}.{year:04}"),
    }
}

/// A text as people sort and look for it: without case, and "Ä" beside "A",
/// however it is written.
pub fn plain(text: &str) -> String {
    let mut key = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_lowercase) {
        match c {
            'ä' | 'à' | 'á' | 'â' | 'ã' | 'å' => key.push('a'),
            'ö' | 'ò' | 'ó' | 'ô' | 'õ' | 'ø' => key.push('o'),
            'ü' | 'ù' | 'ú' | 'û' => key.push('u'),
            'è' | 'é' | 'ê' | 'ë' => key.push('e'),
            'ì' | 'í' | 'î' | 'ï' => key.push('i'),
            'ß' => key.push_str("ss"),
            'ç' => key.push('c'),
            'ñ' => key.push('n'),
            // Marks over the letter before.
            '\u{300}'..='\u{36f}' => {}
            c => key.push(c),
        }
    }
    key
}

/// `value` with `digits` places and the language's decimal sign.
pub fn decimal(value: f64, digits: usize) -> String {
    let text = format!("{value:.digits$}");
    match current() {
        Language::English => text,
        Language::German => text.replace('.', ","),
    }
}

#[macro_export]
macro_rules! t {
    ($text:literal) => { $crate::tr($text) };
    ($text:literal, $($name:ident = $value:expr),+ $(,)?) => {
        $crate::fill($crate::tr($text), &[$((stringify!($name), &$value)),+])
    };
}

/// A text for `tr` later, from a constant table.
#[macro_export]
macro_rules! mark {
    ($text:literal) => {
        $text
    };
}

#[cfg(test)]
mod tests;

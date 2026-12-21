//! The texts that follow the dialog's state: the main button, the
//! filter, the note under the files, the facts beside them.

use std::sync::Arc;

use super::crumbs::place_name;
use super::dialog::Dialog;
use crate::files::browser::Outcome;
use crate::files::format;

/// Texts that follow the state, made when it changes.
#[derive(Debug, Default)]
pub struct Texts {
    pub accept: String,
    pub accept_on: bool,
    pub filter: String,
    pub note: String,
    pub summary: String,
    pub facts_title: String,
    pub facts_kind: String,
    pub facts: Vec<(&'static str, String)>,
    pub facts_mime: Option<(Arc<str>, bool)>,
    /// The grid's caption over the files ("DATEIEN · 8").
    pub files_caps: String,
}

impl Dialog {
    pub(super) fn refresh_texts(&mut self) {
        let b = &self.browser;
        let t = &mut self.texts;
        let count = b.accept_count();
        t.accept = if count > 1 && self.label == "Öffnen" {
            format!("{count} öffnen")
        } else if count > 1 {
            format!("{} ({count})", self.label)
        } else {
            self.label.clone()
        };
        t.accept_on = !matches!(b.accept(), Outcome::Nothing);
        t.filter = b
            .filter
            .and_then(|i| b.filters.get(i))
            .map(|f| f.name.clone())
            .unwrap_or_else(|| "Alle Dateien".into());
        t.note = if let Some(error) = &b.error {
            error.clone()
        } else if b.loading && b.visible.is_empty() {
            "Wird gelesen …".into()
        } else if b.filtered_out > 0 {
            let n = b.filtered_out;
            let files = if n == 1 { "Datei ist" } else { "Dateien sind" };
            format!("{n} {files} durch den Filter „{}“ ausgeblendet.", t.filter)
        } else if b.visible.is_empty() {
            "Dieser Ordner ist leer.".into()
        } else {
            String::new()
        };
        let files = b
            .visible
            .iter()
            .filter(|&&i| !b.entries[i as usize].dir)
            .count();
        t.files_caps = format!("DATEIEN · {files}");
        let (n, size) = b.chosen_sum();
        t.summary = if n > 1 {
            format!("{n} ausgewählt · zusammen {}", format::size(size))
        } else {
            String::new()
        };
        let place = place_name(&b.dir, &self.home);
        t.facts.clear();
        match b.focused() {
            Some(e) => {
                t.facts_title = e.name.to_string();
                t.facts_kind = e.kind.to_string();
                t.facts.push(("Größe", e.amount.to_string()));
                t.facts.push(("Geändert", e.date.to_string()));
                t.facts.push(("Ort", place));
                t.facts_mime = Some((Arc::clone(&e.mime), e.dir));
            }
            None => {
                t.facts_title = place;
                t.facts_kind = "Ordner".into();
                t.facts
                    .push(("Inhalt", format::count(b.visible.len() as u32)));
                t.facts_mime = None;
            }
        }
    }
}

//! What "Öffnen mit" offers (board 07): the programs for the file's type
//! ("Empfohlen": the default and those that name the type, "Weitere
//! Programme": those for a family of it, the ones the app sent), all
//! other programs for "Alle Programme zeigen", and when nothing fits,
//! programs from the store's catalogue.

use niwoe_i18n::t;
use std::sync::Arc;

use niwoe_mime::Associations;
use niwoe_mime::{DesktopIndex, MimeDb};
use tiny_skia::Pixmap;

/// One installed program.
#[derive(Debug, Clone)]
pub struct Program {
    /// Desktop ID without `.desktop` (what the portal answers).
    pub id: String,
    pub name: String,
    /// The second line: its short name and whether it is the default.
    pub note: String,
    pub icon_names: Vec<String>,
    pub icon: Option<Arc<Pixmap>>,
    /// It opens plain text: shown first under "Trotzdem öffnen mit".
    pub reads_text: bool,
}

/// A program from the catalogue that can be installed.
#[derive(Debug, Clone)]
pub struct Offer {
    pub package: String,
    pub name: String,
    pub summary: String,
    /// The catalogue's icon (`/usr/share/niwoe/catalog/icons`).
    pub icon: Option<Arc<Pixmap>>,
}

/// Everything the dialog shows for one file.
#[derive(Debug, Clone, Default)]
pub struct Choices {
    pub mime: String,
    /// "PDF-Dokument", and short: "PDF" (from the first pattern).
    pub kind: String,
    pub short: String,
    pub recommended: Vec<Program>,
    pub others: Vec<Program>,
    /// All other programs that take files.
    pub rest: Vec<Program>,
    pub store: Vec<Offer>,
}

impl Choices {
    /// The files of the type in the plural: "PDF-Dateien" from the
    /// extension, else the description (shared-mime-info has only the
    /// singular).
    pub fn files(&self) -> String {
        if self.short != self.kind && !self.short.is_empty() {
            t!("{kind} files", kind = self.short)
        } else {
            self.kind.clone()
        }
    }

    /// Programs that fit the type at all.
    pub fn any(&self) -> bool {
        !self.recommended.is_empty() || !self.others.is_empty()
    }
}

fn bare(id: &str) -> &str {
    id.strip_suffix(".desktop").unwrap_or(id)
}

/// The last part of a reverse-DNS ID: `org.gnome.Papers` → `Papers`.
fn short_name(id: &str) -> &str {
    let id = bare(id);
    id.rsplit('.').next().unwrap_or(id)
}

/// The short name of a type: the extension of its first pattern in
/// capitals ("PDF"), else its description.
fn short_type(db: &MimeDb, mime: &str, kind: &str) -> String {
    db.patterns(mime)
        .iter()
        .find_map(|p| p.strip_prefix("*."))
        .filter(|ext| !ext.contains(['*', '?', '[']))
        .map(str::to_uppercase)
        .unwrap_or_else(|| kind.to_owned())
}

/// The choices for `mime`. `sent` are the IDs the app sent (from GIO);
/// `apps` the installed programs.
pub fn build(
    mime: &str,
    sent: &[String],
    db: &MimeDb,
    apps: &DesktopIndex,
    assoc: &Associations,
) -> Choices {
    let mime = db.unalias(mime).to_owned();
    let kind = db.comment(&mime).unwrap_or_else(|| mime.clone());
    let short = short_type(db, &mime, &kind);
    let found = assoc.candidates(&mime, db, apps);
    let default = assoc.default_for(&mime, apps);
    let default = default.map(|(id, _)| id);
    let program = |id: &str| -> Option<Program> {
        let app = apps.get(&format!("{}.desktop", bare(id)))?;
        let short_id = short_name(&app.id);
        // Only a reverse-DNS ID says something the name does not.
        let says_more = bare(&app.id).contains('.') && !short_id.eq_ignore_ascii_case(&app.name);
        let mut note = if !says_more {
            String::new()
        } else {
            short_id.to_owned()
        };
        if default.as_deref() == Some(app.id.as_str()) {
            if !note.is_empty() {
                note.push_str(" · ");
            }
            note.push_str(&t!("Default for {kind}", kind = short));
        }
        Some(Program {
            id: bare(&app.id).to_owned(),
            name: app.name.clone(),
            note,
            icon_names: app.icon.iter().cloned().collect(),
            icon: None,
            reads_text: app.mime_types.iter().any(|m| m == "text/plain"),
        })
    };
    let mut seen: Vec<String> = Vec::new();
    let mut take = |ids: &mut dyn Iterator<Item = &String>| -> Vec<Program> {
        let mut out = Vec::new();
        for id in ids {
            let key = bare(id).to_owned();
            if seen.contains(&key) {
                continue;
            }
            if let Some(p) = program(id) {
                seen.push(key);
                out.push(p);
            }
        }
        out
    };
    let recommended = take(&mut found.exact.iter());
    let sent_with_desktop: Vec<String> = sent
        .iter()
        .map(|s| format!("{}.desktop", bare(s)))
        .collect();
    let mut others = take(&mut found.related.iter());
    others.extend(take(&mut sent_with_desktop.iter()));
    let mut rest: Vec<Program> = {
        let ids: Vec<String> = apps
            .apps()
            .iter()
            .filter(|a| !a.no_display && !a.mime_types.is_empty())
            .map(|a| a.id.clone())
            .collect();
        take(&mut ids.iter())
    };
    // Text editors first: they show any file's content ("Trotzdem öffnen
    // mit", board 07), then by name.
    rest.sort_by_key(|p| (!p.reads_text, p.name.to_lowercase()));
    // What the store has for the type and is not installed yet (by name
    // or by the desktop ID's last part).
    let installed = |e: &niwoe_catalog::Entry| {
        apps.apps().iter().any(|a| {
            a.name.eq_ignore_ascii_case(&e.name)
                || short_name(&a.id).eq_ignore_ascii_case(&e.package)
        })
    };
    let store = {
        let ancestors = db.ancestors(&mime);
        niwoe_catalog::for_type(&mime, ancestors.get(1..).unwrap_or(&[]))
            .into_iter()
            .filter(|e| !installed(e))
            .map(|e| Offer {
                package: e.package.clone(),
                name: e.name.clone(),
                summary: e.summary.clone(),
                icon: None,
            })
            .take(4)
            .collect()
    };
    Choices {
        mime,
        kind,
        short,
        recommended,
        others,
        rest,
        store,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn desktop(dir: &Path, id: &str, name: &str, types: &str) {
        let text = format!(
            "[Desktop Entry]\nType=Application\nName={name}\nExec={id} %U\nIcon={id}\nMimeType={types}\n"
        );
        std::fs::write(dir.join(format!("{id}.desktop")), text).unwrap();
    }

    fn setup(tag: &str) -> (std::path::PathBuf, DesktopIndex) {
        let dir = std::env::temp_dir().join(format!("niwoe-choices-{tag}-{}", std::process::id()));
        let apps = dir.join("applications");
        std::fs::create_dir_all(&apps).unwrap();
        desktop(
            &apps,
            "org.gnome.Papers",
            "Dokumentbetrachter",
            "application/pdf;",
        );
        desktop(&apps, "firefox", "Firefox", "text/html;application/pdf;");
        desktop(&apps, "featherpad", "FeatherPad", "text/plain;");
        let index = DesktopIndex::load_from(&[apps], &[]);
        (dir, index)
    }

    #[test]
    fn the_default_comes_first_and_says_so() {
        let (dir, apps) = setup("pdf");
        let user = dir.join("mimeapps.list");
        let text = "[Default Applications]\napplication/pdf=org.gnome.Papers.desktop\n";
        let assoc = Associations::from_texts(&[(user.as_path(), text)], &user);
        let db = MimeDb::default();
        let c = build("application/pdf", &["firefox".into()], &db, &apps, &assoc);
        assert_eq!(c.recommended[0].id, "org.gnome.Papers");
        assert!(c.recommended[0].note.starts_with("Papers · Standard für"));
        assert_eq!(c.recommended.len(), 2);
        assert!(c.others.is_empty());
        assert!(c.rest.iter().any(|p| p.id == "featherpad"));
        assert!(c.store.iter().all(|o| o.package != "papers"), "installed");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_type_without_programs_offers_the_store() {
        let (dir, apps) = setup("zip");
        let assoc = Associations::default();
        let db = MimeDb::default();
        let c = build("application/zip", &[], &db, &apps, &assoc);
        assert!(!c.any());
        assert_eq!(c.store[0].package, "file-roller");
        assert_eq!(c.rest[0].id, "featherpad", "text editors first");
        assert_eq!(c.rest.len(), 3);
        let _ = std::fs::remove_dir_all(dir);
    }
}

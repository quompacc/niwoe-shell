//! What the page shows, read once on the Settings worker: per category
//! and per single type the current program, who chose it and the
//! programs on offer. Painting only reads it.
use super::{DefaultAppCategory, MAX_APPS_PER_CATEGORY};
use niwoe_i18n::t;
use niwoe_mime::{Associations, DesktopIndex, MimeDb};
use std::collections::HashMap;
use std::sync::Arc;

/// One program that can be chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Program {
    /// Desktop file ID (`org.gnome.Papers.desktop`).
    pub id: String,
    pub name: String,
    /// The second line: its generic name ("Webbrowser"), else empty.
    pub detail: String,
    pub icon: Option<String>,
}

/// Who chose the current program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Origin {
    /// The user's own `mimeapps.list` (t!("Chosen by you")).
    User,
    /// A file of the system or the session (t!("NIWOE default")).
    Preset,
    /// No file names one; the first capable program applies.
    Automatic,
}

impl Origin {
    fn from_mime(origin: niwoe_mime::Origin) -> Self {
        match origin {
            niwoe_mime::Origin::User => Self::User,
            niwoe_mime::Origin::System => Self::Preset,
            niwoe_mime::Origin::Implicit => Self::Automatic,
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::User => t!("Chosen by you"),
            Self::Preset => t!("NIWOE default"),
            Self::Automatic => t!("Chosen automatically"),
        }
    }
}

/// The current program of one type and the programs on offer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Assignment {
    /// The programs for the type; the current one first.
    pub programs: Vec<Program>,
    /// Set when there is a current program (`programs[0]`).
    pub origin: Option<Origin>,
    /// The system's default (what a reset brings back).
    pub preset: Option<String>,
}

impl Assignment {
    pub(crate) fn current(&self) -> Option<&Program> {
        self.origin.and(self.programs.first())
    }

    /// The candidate's second line: its generic name, and whether it is
    /// NIWOE's preset ("Papers · Vorgabe von NIWOE").
    pub(crate) fn detail_of(&self, program: &Program) -> String {
        let preset = self.preset.as_deref() == Some(program.id.as_str());
        match (program.detail.is_empty(), preset) {
            (_, false) => program.detail.clone(),
            (true, true) => Origin::Preset.label().into(),
            (false, true) => format!("{} · {}", program.detail, Origin::Preset.label()),
        }
    }

    fn read(mime: &str, db: &MimeDb, apps: &DesktopIndex, assoc: &Associations) -> Self {
        let current = assoc.default_for(mime, apps);
        let current_id = current.as_ref().map(|(id, _)| id.as_str());
        let mut ids: Vec<&str> = current_id.into_iter().collect();
        let candidates = assoc.candidates(mime, db, apps);
        for id in &candidates.exact {
            // Handlers hidden from menus are offered only when current.
            let shown = apps.get(id).is_some_and(|app| !app.no_display);
            if shown && !ids.contains(&id.as_str()) {
                ids.push(id);
            }
        }
        let programs = ids
            .into_iter()
            .take(MAX_APPS_PER_CATEGORY)
            .filter_map(|id| apps.get(id))
            .map(|app| Program {
                id: app.id.clone(),
                name: app.name.clone(),
                detail: app
                    .generic_name
                    .clone()
                    .filter(|generic| *generic != app.name)
                    .unwrap_or_default(),
                icon: app.icon.clone(),
            })
            .collect::<Vec<_>>();
        let origin = current
            .filter(|(id, _)| programs.first().is_some_and(|p| p.id == *id))
            .map(|(_, origin)| Origin::from_mime(origin));
        Self {
            programs,
            origin,
            preset: assoc.preset_for(mime, apps),
        }
    }
}

/// One single type of the sub page "Alle Dateitypen einzeln".
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TypeEntry {
    pub mime: &'static str,
    /// Its name ("PNG-Bild"), else the type itself.
    pub label: String,
    pub category: DefaultAppCategory,
    pub assignment: Assignment,
}

/// The page's data, read on the worker.
#[derive(Default)]
pub(crate) struct Snapshot {
    /// One per [`DefaultAppCategory::ALL`], in its order.
    pub groups: Vec<Assignment>,
    pub types: Vec<TypeEntry>,
    icons: HashMap<String, Arc<tiny_skia::Pixmap>>,
}

impl Snapshot {
    #[cfg(test)]
    pub(crate) fn load(dirs: &niwoe_mime::XdgDirs) -> Self {
        let db = MimeDb::load(dirs);
        let apps = DesktopIndex::load(dirs);
        let assoc = Associations::load(dirs);
        Self::read(&db, &apps, &assoc)
    }

    pub(crate) fn read(db: &MimeDb, apps: &DesktopIndex, assoc: &Associations) -> Self {
        let groups = DefaultAppCategory::ALL
            .iter()
            .map(|category| Assignment::read(category.representative_mime(), db, apps, assoc))
            .collect();
        let types = all_types()
            .map(|(category, mime)| TypeEntry {
                mime,
                label: db.comment(mime).unwrap_or_else(|| mime.to_owned()),
                category,
                assignment: Assignment::read(mime, db, apps, assoc),
            })
            .collect();
        Self {
            groups,
            types,
            icons: HashMap::new(),
        }
    }

    #[cfg(test)]
    pub(crate) fn from_parts(groups: Vec<Assignment>, types: Vec<TypeEntry>) -> Self {
        Self {
            groups,
            types,
            icons: HashMap::new(),
        }
    }

    pub(crate) fn group(&self, category: DefaultAppCategory) -> Option<&Assignment> {
        let index = DefaultAppCategory::ALL
            .iter()
            .position(|c| *c == category)?;
        self.groups.get(index)
    }

    pub(crate) fn icon(&self, program: &Program) -> Option<Arc<tiny_skia::Pixmap>> {
        program
            .icon
            .as_ref()
            .and_then(|name| self.icons.get(name))
            .cloned()
    }

    /// One bounded batch on the existing Settings worker, never during
    /// paint: the icons of every program the page can show.
    pub(crate) fn prepare_icons(&mut self, config: &(String, String)) {
        let names: std::collections::BTreeSet<String> = self
            .groups
            .iter()
            .chain(self.types.iter().map(|t| &t.assignment))
            .flat_map(|a| &a.programs)
            .filter_map(|p| p.icon.clone())
            .collect();
        let side =
            crate::output_scale::largest().len(niwoe_tokens::Hub::DEFAULT.app_icon_size as u32);
        let batch = crate::icons::IconCache::load_batch(
            &config.0,
            &config.1,
            &names.into_iter().collect::<Vec<_>>(),
            &[side],
        );
        self.icons = batch
            .into_iter()
            .filter_map(|(name, _, image)| {
                let pixmap = crate::icons::icon_image_to_pixmap(&image?)?;
                Some((name, Arc::new(pixmap)))
            })
            .collect();
    }
}

/// Every single type of every category, each once, in category order.
pub(crate) fn all_types() -> impl Iterator<Item = (DefaultAppCategory, &'static str)> {
    DefaultAppCategory::ALL
        .iter()
        .flat_map(|c| c.all_mimes().iter().map(move |m| (*c, *m)))
}

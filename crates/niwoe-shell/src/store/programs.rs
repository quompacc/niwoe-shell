//! The store's programs: the catalogue joined with what pacman reported and
//! the desktop entries of the Hub. Built once when either changes, never
//! while drawing.

use niwoe_catalog::{search, Category};

use super::scan::Scan;
use crate::launcher::DesktopApp;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Program {
    pub(crate) package: String,
    pub(crate) name: String,
    /// German catalogue text, else the package's English description.
    pub(crate) summary: String,
    pub(crate) category: Category,
    pub(crate) recommended: bool,
    pub(crate) popular: bool,
    /// Newest version in the repositories, if it is there.
    pub(crate) available: Option<String>,
    /// Installed version.
    pub(crate) installed: Option<String>,
    /// The Hub's identity of its desktop entry (to launch it) and the
    /// entry's icon name, when installed.
    pub(crate) app: Option<String>,
    pub(crate) icon: Option<String>,
    /// More words it is found by (the desktop entry's keywords).
    pub(crate) keywords: Vec<String>,
    /// The generated German description in paragraphs; empty when there
    /// is none (an English one is not shown).
    pub(crate) about: Vec<niwoe_catalog::extra::Paragraph>,
    /// The project's page from the generated data, if pacman has none.
    pub(crate) homepage: String,
    /// From Flathub, not from the repositories of the package service.
    pub(crate) flathub: bool,
}

impl Program {
    pub(crate) fn is_installed(&self) -> bool {
        self.installed.is_some()
    }

    fn fields(&self) -> search::Fields<'_> {
        search::Fields {
            name: &self.name,
            package: &self.package,
            summary: &self.summary,
            keywords: &self.keywords,
        }
    }
}

/// The visible desktop entry of a package: the one named like the package,
/// else its first one the Hub lists.
fn entry_of<'a>(ids: &[String], package: &str, apps: &'a [DesktopApp]) -> Option<&'a DesktopApp> {
    let shown = |id: &String| apps.iter().find(|a| &a.desktop_id == id);
    let own = format!("{}.desktop", package.to_lowercase());
    ids.iter()
        .find(|id| id.to_lowercase() == own)
        .and_then(shown)
        .or_else(|| ids.iter().find_map(shown))
}

/// The German description and the homepage the generator found.
fn extra_of(scan: &Scan, package: &str) -> (Vec<niwoe_catalog::extra::Paragraph>, String) {
    use niwoe_catalog::extra::Language;
    scan.extra
        .details
        .get(package)
        .map_or_else(Default::default, |e| {
            let about = match e.language {
                Language::German => e.description.clone(),
                Language::English => Vec::new(),
            };
            (about, e.homepage.clone())
        })
}

/// Every program the store shows: the catalogue in its order, then each
/// other installed package with a desktop entry the Hub lists.
pub(crate) fn build(scan: &Scan, apps: &[DesktopApp]) -> Vec<Program> {
    let catalogue = niwoe_catalog::builtin();
    let no_ids = Vec::new();
    let mut out: Vec<Program> = catalogue
        .iter()
        .map(|e| {
            let ids = scan.owners.get(&e.package).unwrap_or(&no_ids);
            let installed = scan.installed.get(&e.package).map(|(v, _)| v.clone());
            let app = installed
                .as_ref()
                .and_then(|_| entry_of(ids, &e.package, apps));
            let (about, homepage) = extra_of(scan, &e.package);
            Program {
                package: e.package.clone(),
                name: e.name.clone(),
                summary: e.summary.clone(),
                category: e.category,
                recommended: e.recommended,
                popular: e.popular,
                available: scan.available.get(&e.package).map(|(v, _)| v.clone()),
                installed,
                app: app.map(crate::hub_state::app_identity),
                icon: app.and_then(|a| a.icon_name.clone()),
                // The desktop entry's words, and the types it opens
                // (what "Öffnen mit" searches the store for).
                keywords: app
                    .map(|a| a.keywords.clone())
                    .unwrap_or_default()
                    .into_iter()
                    .chain(niwoe_catalog::type_words(&e.package))
                    .collect(),
                about,
                homepage,
                flathub: false,
            }
        })
        .collect();
    let mut others: Vec<Program> = scan
        .owners
        .iter()
        .filter(|(package, _)| !catalogue.iter().any(|e| &e.package == *package))
        .filter_map(|(package, ids)| {
            let (version, summary) = scan.installed.get(package)?;
            let app = entry_of(ids, package, apps)?;
            let (about, homepage) = extra_of(scan, package);
            Some(Program {
                package: package.clone(),
                name: app.name.clone(),
                summary: summary.clone(),
                category: Category::from_desktop(&app.categories),
                recommended: false,
                popular: false,
                available: None,
                installed: Some(version.clone()),
                app: Some(crate::hub_state::app_identity(app)),
                icon: app.icon_name.clone(),
                keywords: app.keywords.clone(),
                about,
                homepage,
                flathub: false,
            })
        })
        .collect();
    others.sort_by_key(|p| p.name.to_lowercase());
    out.extend(others);
    let flathub = from_flathub(&scan.flathub, &out, apps);
    out.extend(flathub);
    out
}

/// Flathub's programs, by name. One the store has from Arch is left out
/// unless it is installed from Flathub: Arch comes first.
fn from_flathub(
    scan: &crate::flathub::Scan,
    packages: &[Program],
    apps: &[DesktopApp],
) -> Vec<Program> {
    use std::collections::{HashMap, HashSet};
    let taken: HashSet<String> = packages
        .iter()
        .filter(|p| p.available.is_some() || p.is_installed())
        .flat_map(|p| [p.package.to_lowercase(), p.name.to_lowercase()])
        .collect();
    let entries: HashMap<&str, &DesktopApp> =
        apps.iter().map(|a| (a.desktop_id.as_str(), a)).collect();
    let mut out: Vec<(String, Program)> = scan
        .apps
        .iter()
        .filter_map(|app| {
            let installed = scan.installed.get(&app.id).cloned();
            let name = app.name.to_lowercase();
            let from_arch =
                taken.contains(&name) || app.package_names().iter().any(|n| taken.contains(n));
            if from_arch && installed.is_none() {
                return None;
            }
            let entry = entries
                .get(app.desktop_id.as_str())
                .filter(|_| installed.is_some());
            let program = Program {
                package: app.id.clone(),
                name: app.name.clone(),
                summary: format!("Flathub · {}", app.summary),
                category: app.category(),
                recommended: false,
                popular: false,
                available: Some(String::new()),
                installed,
                app: entry.map(|a| crate::hub_state::app_identity(a)),
                icon: entry.and_then(|a| a.icon_name.clone()),
                keywords: Vec::new(),
                about: Vec::new(),
                homepage: app.homepage.clone(),
                flathub: true,
            };
            Some((name, program))
        })
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out.into_iter().map(|(_, p)| p).collect()
}

/// Programs one can install or that are installed; a catalogue entry the
/// repositories do not have (yet) is left out.
pub(crate) fn shown(programs: &[Program]) -> impl Iterator<Item = &Program> {
    programs
        .iter()
        .filter(|p| p.available.is_some() || p.is_installed())
}

pub(crate) fn recommended(programs: &[Program]) -> Vec<&Program> {
    shown(programs).filter(|p| p.recommended).collect()
}

pub(crate) fn popular(programs: &[Program]) -> Vec<&Program> {
    shown(programs).filter(|p| p.popular).collect()
}

/// Arch's programs first, each part by name.
fn by_name(mut list: Vec<&Program>) -> Vec<&Program> {
    list.sort_by_cached_key(|p| (p.flathub, p.name.to_lowercase()));
    list
}

pub(crate) fn installed(programs: &[Program]) -> Vec<&Program> {
    by_name(shown(programs).filter(|p| p.is_installed()).collect())
}

pub(crate) fn in_category(programs: &[Program], category: Category) -> Vec<&Program> {
    by_name(shown(programs).filter(|p| p.category == category).collect())
}

/// Hits for `query`, best first; with the matched part of each name.
pub(crate) fn search<'a>(
    programs: &'a [Program],
    query: &str,
) -> Vec<(&'a Program, Option<(usize, usize)>)> {
    let q = query.trim().to_lowercase();
    let mut hits: Vec<_> = shown(programs)
        .filter_map(|p| search::rank(&p.fields(), &q).map(|hit| (p, hit)))
        .collect();
    hits.sort_by_cached_key(|(p, hit)| (hit.rank, p.flathub, p.name.to_lowercase()));
    hits.into_iter().map(|(p, hit)| (p, hit.matched)).collect()
}

/// Other programs of `program`'s category for its page, in the
/// catalogue's order (the recommended and popular ones come first there).
pub(crate) fn similar<'a>(programs: &'a [Program], program: &Program) -> Vec<&'a Program> {
    shown(programs)
        .filter(|p| p.category == program.category && p.package != program.package)
        .collect()
}

pub(crate) fn find<'a>(programs: &'a [Program], package: &str) -> Option<&'a Program> {
    programs.iter().find(|p| p.package == package)
}

#[cfg(test)]
#[path = "programs_tests.rs"]
mod tests;

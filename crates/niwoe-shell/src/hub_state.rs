//! Hub selection and search, derived from the niri snapshots, the program
//! catalogue and the settings pages. Never a second index.
use crate::settings_view::SettingsCategory;
use crate::wayland::{WindowInfo, WorkspaceEntry};

#[derive(Default)]
pub(crate) struct HubState {
    /// Keyboard selection: a tile or window at rest, a result row while
    /// searching.
    pub selected: Option<usize>,
    /// "Alle Programme": the result list shows every program.
    pub all_apps: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    /// A tile: index into the pinned programs.
    Pinned(usize),
    App(String),
    Window(String),
    Settings(SettingsCategory),
    /// The settings tile: the settings, on the page used last.
    SettingsHome,
    AllApps,
    AllWindows,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Group {
    Apps,
    Windows,
    Settings,
}

impl Group {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Group::Apps => "Programme",
            Group::Windows => "Offene Fenster",
            Group::Settings => "Einstellungen",
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct ResultRow {
    pub target: Target,
    pub group: Group,
    pub title: String,
    pub detail: String,
    /// The part of `title` the query matched, as a byte range.
    pub matched: Option<(usize, usize)>,
}

/// Results grouped as the Hub lists them: programs, windows, settings.
/// An empty query lists every program (the "Alle Programme" view).
pub(crate) fn search(
    workspaces: &[WorkspaceEntry],
    windows: &[WindowInfo],
    apps: &[crate::launcher::DesktopApp],
    query: &str,
    hidden: &std::collections::HashSet<String>,
) -> Vec<ResultRow> {
    let q = query.trim().to_lowercase();
    let visible = apps.iter().filter(|a| !hidden.contains(&a.program));
    if q.is_empty() {
        let mut rows: Vec<_> = visible.map(|a| app_row(a, None)).collect::<Vec<_>>();
        rows.sort_by_key(|r| r.title.to_lowercase());
        return rows;
    }
    let mut programs: Vec<_> = visible
        .filter_map(|a| find(&a.name, &q).map(|m| app_row(a, Some(m))))
        .collect();
    // Names that start with the query first, then the rest, each by name.
    programs.sort_by_key(|r| (r.matched.is_none_or(|m| m.0 != 0), r.title.to_lowercase()));
    let mut rows = programs;
    rows.extend(windows.iter().filter_map(|w| {
        let name = window_name(w);
        let title_hit = find(&w.title, &q);
        let app_hit = w.app_id.as_deref().and_then(|a| find(a, &q));
        (title_hit.is_some() || app_hit.is_some()).then(|| ResultRow {
            target: Target::Window(w.id.clone()),
            group: Group::Windows,
            matched: find(&name, &q),
            title: name,
            detail: window_detail(w, workspaces),
        })
    }));
    // Settings pages by name, or by a keyword that starts with the query
    // ("wlan" finds Netzwerk; a short query inside a keyword does not).
    let areas = ["Darstellung", "Programme", "Geräte", "System"];
    for (area, pages) in areas.into_iter().zip(SettingsCategory::ALL) {
        rows.extend(
            pages
                .iter()
                .filter(|c| {
                    find(c.label(), &q).is_some()
                        || c.search_keywords().iter().any(|k| k.starts_with(&q))
                })
                .map(|c| ResultRow {
                    target: Target::Settings(*c),
                    group: Group::Settings,
                    title: c.label().into(),
                    detail: format!("Einstellungen › {area}"),
                    matched: find(c.label(), &q),
                }),
        );
    }
    rows
}

fn app_row(app: &crate::launcher::DesktopApp, matched: Option<(usize, usize)>) -> ResultRow {
    ResultRow {
        target: Target::App(app_identity(app)),
        group: Group::Apps,
        title: app.name.clone(),
        detail: "Programm".into(),
        matched,
    }
}

/// Where `query` (lower case) sits in `text`, as a byte range of `text`.
fn find(text: &str, query: &str) -> Option<(usize, usize)> {
    let lower = text.to_lowercase();
    let start = lower.find(query)?;
    // Lowercasing can change byte lengths; then it is a match without a
    // highlight.
    if lower.len() == text.len() {
        Some((start, start + query.len()))
    } else {
        Some((0, 0))
    }
}

/// The bold line of a window row: its program, else its title.
pub(crate) fn window_name(w: &WindowInfo) -> String {
    w.app_id
        .clone()
        .filter(|a| !a.trim().is_empty())
        .or_else(|| (!w.title.trim().is_empty()).then(|| w.title.clone()))
        .unwrap_or_else(|| "Fenster".into())
}

/// The quiet line of a window row: its title and workspace.
pub(crate) fn window_detail(w: &WindowInfo, workspaces: &[WorkspaceEntry]) -> String {
    let place = workspace_label(w.workspace, workspaces);
    let mut detail = if w.title.trim().is_empty() {
        place
    } else {
        format!("{} · {place}", w.title)
    };
    if w.minimized {
        detail.push_str(" · Minimiert");
    }
    detail
}

/// "Bereich 2" for an unnamed workspace, else its niri name.
pub(crate) fn workspace_label(workspace: u8, workspaces: &[WorkspaceEntry]) -> String {
    workspaces
        .iter()
        .find(|e| e.workspace == workspace && e.name != workspace.to_string())
        .map(|e| e.name.clone())
        .unwrap_or_else(|| format!("Bereich {workspace}"))
}

/// "Arbeitsbereich 2" for an unnamed workspace, else its niri name.
pub(crate) fn workspace_title(entry: &WorkspaceEntry) -> String {
    if entry.name == entry.workspace.to_string() {
        format!("Arbeitsbereich {}", entry.workspace)
    } else {
        entry.name.clone()
    }
}

pub(crate) fn app_identity(app: &crate::launcher::DesktopApp) -> String {
    if app.desktop_id.is_empty() {
        app.program.clone()
    } else {
        app.desktop_id.clone()
    }
}

/// Wayland positive vertical axis means down/next; horizontal-only frames
/// carry a zero vertical axis and must leave the selection unchanged.
pub(crate) fn scroll_back(discrete: i32, absolute: f64) -> Option<bool> {
    let value = if discrete != 0 {
        f64::from(discrete)
    } else {
        absolute
    };
    (value != 0.0).then_some(value < 0.0)
}

#[cfg(test)]
mod tests;

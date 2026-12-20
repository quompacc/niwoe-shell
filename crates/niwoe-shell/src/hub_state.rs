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
    /// A shortcut by its key (`Shortcut::id`); it opens their page.
    Shortcut(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Group {
    Apps,
    Windows,
    Settings,
    Shortcuts,
}

impl Group {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Group::Apps => "Programme",
            Group::Windows => "Offene Fenster",
            Group::Settings => "Einstellungen",
            Group::Shortcuts => "Tastenkürzel",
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

/// What the Hub searches; borrowed from the shell.
pub(crate) struct Sources<'a> {
    pub workspaces: &'a [WorkspaceEntry],
    pub windows: &'a [WindowInfo],
    pub apps: &'a [crate::launcher::DesktopApp],
    pub hidden: &'a std::collections::HashSet<String>,
    pub shortcuts: &'a [crate::shortcuts::Shortcut],
}

/// Results grouped as the Hub lists them: programs, windows, settings,
/// shortcuts. An empty query lists every program ("Alle Programme").
pub(crate) fn search(sources: &Sources<'_>, query: &str) -> Vec<ResultRow> {
    let Sources {
        workspaces,
        windows,
        apps,
        hidden,
        shortcuts,
    } = *sources;
    let q = query.trim().to_lowercase();
    let visible = apps.iter().filter(|a| !hidden.contains(&a.program));
    if q.is_empty() {
        let mut rows: Vec<_> = visible.map(|a| app_row(a, None)).collect::<Vec<_>>();
        rows.sort_by_key(|r| r.title.to_lowercase());
        return rows;
    }
    // By name, else by a keyword, generic name or executable that starts
    // with the query ("loupe" finds "Bildbetrachter"); those show no
    // highlight.
    let mut programs: Vec<_> = visible
        .filter_map(|a| match find(&a.name, &q) {
            Some(m) => Some(app_row(a, Some(m))),
            None => a
                .keywords
                .iter()
                .any(|k| k.starts_with(&q))
                .then(|| app_row(a, None)),
        })
        .collect();
    // Names that start with the query first, then the rest, each by name.
    programs.sort_by_key(|r| (r.matched.is_none_or(|m| m.0 != 0), r.title.to_lowercase()));
    let mut rows = programs;
    rows.extend(windows.iter().filter_map(|w| {
        let name = window_name(w, apps);
        let name_hit = find(&name, &q);
        let title_hit = find(&w.title, &q);
        let app_hit = w.app_id.as_deref().and_then(|a| find(a, &q));
        (name_hit.is_some() || title_hit.is_some() || app_hit.is_some()).then(|| ResultRow {
            target: Target::Window(w.id.clone()),
            group: Group::Windows,
            matched: name_hit,
            detail: window_detail(w, &name, workspaces),
            title: name,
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
    // Shortcuts by their title; Enter opens their page.
    rows.extend(shortcuts.iter().filter_map(|s| {
        find(&s.title, &q).map(|matched| ResultRow {
            target: Target::Shortcut(s.id.clone()),
            group: Group::Shortcuts,
            title: s.title.clone(),
            detail: format!("Tastenkürzel › {}", s.group.label()),
            matched: Some(matched),
        })
    }));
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

/// The bold line of a window row: its program's name, else its app id,
/// else its title.
pub(crate) fn window_name(w: &WindowInfo, apps: &[crate::launcher::DesktopApp]) -> String {
    if let Some(app) = w.app_id.as_deref().and_then(|id| window_app(id, apps)) {
        return app.name.clone();
    }
    w.app_id
        .clone()
        .filter(|a| !a.trim().is_empty())
        .or_else(|| (!w.title.trim().is_empty()).then(|| w.title.clone()))
        .unwrap_or_else(|| "Fenster".into())
}

/// The catalogue entry of a window with `app_id`: its desktop file
/// (`firefox.desktop`, also the last part of `org.qbittorrent.qBittorrent`)
/// or its `StartupWMClass`, ignoring case: X11 programs report their class
/// ("FeatherPad" for `featherpad.desktop`).
pub(crate) fn window_app<'a>(
    app_id: &str,
    apps: &'a [crate::launcher::DesktopApp],
) -> Option<&'a crate::launcher::DesktopApp> {
    let id = app_id.trim();
    if id.is_empty() {
        return None;
    }
    let stem = |a: &'a crate::launcher::DesktopApp| a.desktop_id.trim_end_matches(".desktop");
    let class = |a: &crate::launcher::DesktopApp| {
        a.startup_wm_class
            .as_deref()
            .is_some_and(|c| c.eq_ignore_ascii_case(id))
    };
    apps.iter()
        .find(|a| stem(a) == id || a.startup_wm_class.as_deref() == Some(id))
        .or_else(|| {
            apps.iter()
                .find(|a| stem(a).eq_ignore_ascii_case(id) || class(a))
        })
        .or_else(|| {
            apps.iter().find(|a| {
                stem(a)
                    .rsplit('.')
                    .next()
                    .is_some_and(|last| last.eq_ignore_ascii_case(id))
            })
        })
}

/// The quiet line of a window row: its title and workspace. A title that
/// only repeats the program's `name` is left out.
pub(crate) fn window_detail(w: &WindowInfo, name: &str, workspaces: &[WorkspaceEntry]) -> String {
    let place = workspace_label(w.workspace, workspaces);
    let mut detail = if w.title.trim().is_empty() || w.title == name {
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

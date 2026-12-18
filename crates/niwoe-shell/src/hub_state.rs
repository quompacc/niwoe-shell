//! Hub page state and search, derived from the niri snapshots.
use crate::wayland::WindowInfo;
use crate::wayland::WorkspaceEntry;

pub(crate) const PAGE_SIZE: usize = niwoe_tokens::Hub::DEFAULT.workspace_columns as usize;
#[derive(Default)]
pub(crate) struct HubState {
    pub page: usize,
    pub selected: Option<usize>,
}
impl HubState {
    /// Keep the page inside the current workspace list.
    pub fn clamp_page(&mut self, workspaces: usize) {
        self.page = self.page.min(workspaces.saturating_sub(1) / PAGE_SIZE);
    }
}
/// The window a workspace card names: the first one that is not minimized.
pub(crate) fn preview_window(workspace: u8, windows: &[WindowInfo]) -> Option<&WindowInfo> {
    windows
        .iter()
        .find(|w| w.workspace == workspace && !w.minimized)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    Workspace(u8),
    Window(String),
    App(String),
}
#[derive(Clone)]
pub(crate) struct ResultRow {
    pub target: Target,
    pub title: String,
    pub detail: String,
}
// Derived from the existing snapshots and app catalogue, never a second index.
pub(crate) fn search(
    workspaces: &[WorkspaceEntry],
    windows: &[WindowInfo],
    apps: &[crate::launcher::DesktopApp],
    query: &str,
    hidden: &std::collections::HashSet<String>,
) -> Vec<ResultRow> {
    let q = query.trim().to_lowercase();
    let matches = |s: &str| s.to_lowercase().contains(&q);
    let mut rows: Vec<_> = workspaces
        .iter()
        .filter(|w| matches(&workspace_title(w)))
        .map(|w| ResultRow {
            target: Target::Workspace(w.workspace),
            title: workspace_title(w),
            detail: "Arbeitsbereich".into(),
        })
        .collect();
    rows.extend(
        windows
            .iter()
            .filter(|w| matches(&w.title) || w.app_id.as_deref().is_some_and(matches))
            .map(|w| ResultRow {
                target: Target::Window(w.id.clone()),
                title: if w.title.trim().is_empty() {
                    w.app_id.clone().unwrap_or_else(|| "Fenster".into())
                } else {
                    w.title.clone()
                },
                detail: format!(
                    "Fenster · {}{}",
                    workspaces
                        .iter()
                        .find(|entry| entry.workspace == w.workspace)
                        .map(workspace_title)
                        .unwrap_or_else(|| format!("Arbeitsbereich {}", w.workspace)),
                    if w.minimized { " · Minimiert" } else { "" }
                ),
            }),
    );
    rows.extend(
        apps.iter()
            .filter(|a| !hidden.contains(&a.program) && matches(&a.name))
            .map(|a| ResultRow {
                target: Target::App(app_identity(a)),
                title: a.name.clone(),
                detail: "Anwendung starten".into(),
            }),
    );
    rows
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
/// carry a zero vertical axis and must leave the page unchanged.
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

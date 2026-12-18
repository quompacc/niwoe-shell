//! Bounded, generation-scoped Hub preview state and search. Images never survive closure.
use crate::wayland::WindowInfo;
use crate::wayland::WorkspaceEntry;
use std::collections::HashMap;

pub(crate) const PAGE_SIZE: usize = niwoe_tokens::Hub::DEFAULT.workspace_columns as usize;
/// Visible (workspace, preview window) pairs, surface context and page.
type PreviewSignature = (Vec<(u8, Option<String>)>, String, usize);
#[derive(Default)]
pub(crate) struct HubState {
    pub page: usize,
    pub selected: Option<usize>,
    pub images: HashMap<String, tiny_skia::Pixmap>,
    generation: u64,
    signature: Option<PreviewSignature>,
    pending: HashMap<String, String>,
}
impl HubState {
    pub fn clear(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.signature = None;
        self.pending.clear();
        self.images.clear();
    }
    pub fn prepare(
        &mut self,
        workspaces: &[u8],
        windows: &[WindowInfo],
        context: String,
    ) -> Vec<(String, String)> {
        self.page = self
            .page
            .min(workspaces.len().saturating_sub(1) / PAGE_SIZE);
        let visible: Vec<_> = workspaces
            .iter()
            .skip(self.page * PAGE_SIZE)
            .take(PAGE_SIZE)
            .map(|&ws| (ws, preview_window(ws, windows).map(|w| w.id.clone())))
            .collect();
        if self.signature.as_ref() == Some(&(visible.clone(), context.clone(), self.page)) {
            return Vec::new();
        }
        self.clear();
        let requests: Vec<_> = visible
            .iter()
            .filter_map(|(_, id)| id.as_ref())
            .map(|id| {
                let request = format!("hub-{}-{}-{}", std::process::id(), self.generation, id);
                self.pending.insert(request.clone(), id.clone());
                (request, id.clone())
            })
            .collect();
        self.signature = Some((visible, context, self.page));
        requests
    }
    pub fn accept(
        &mut self,
        request: &str,
        id: &str,
        width: u32,
        height: u32,
        data: &[u8],
    ) -> bool {
        if self.pending.get(request).map(String::as_str) != Some(id) {
            return false;
        }
        self.pending.remove(request);
        if self.signature.is_none() {
            return false;
        }
        let h = niwoe_tokens::Hub::DEFAULT;
        if width == 0
            || height == 0
            || width > h.preview_width
            || height > h.preview_height
            || data.len() != width as usize * height as usize * 4
        {
            return false;
        }
        let mut rgba = data.to_vec();
        for pixel in rgba.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
            pixel[3] = u8::MAX;
        }
        let Some(image) =
            tiny_skia::Pixmap::from_vec(rgba, tiny_skia::IntSize::from_wh(width, height).unwrap())
        else {
            return false;
        };
        self.images.insert(id.into(), image);
        true
    }
}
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

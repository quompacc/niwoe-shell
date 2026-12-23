//! The "Arbeitsbereiche" page: named workspaces and the programs that
//! always open on them.
//!
//! niri keeps named workspaces (`workspace "…"`) even when they are empty,
//! in the order written, before its own dynamic ones. A window rule with
//! `open-on-workspace` sends a program's windows to its workspace. Both
//! land in `generated/workspaces.kdl`; the list itself is kept in
//! `config.toml` (`[workspaces]`).

use std::fmt::Write as _;

use niwoe_app_catalog::DesktopApp;
use niwoe_config::{WorkspaceApp, WorkspaceConfig};
use niwoe_niri::config::kdl_string;

/// The most workspaces the page manages (niri itself has no limit).
pub(crate) const MAX: usize = 9;
/// The most programs one workspace takes.
pub(crate) const MAX_APPS: usize = 6;
/// The longest name, in characters.
pub(crate) const MAX_NAME: usize = 24;
/// The most programs the page offers to choose from.
pub(crate) const MAX_CANDIDATES: usize = 256;

/// Widget ids of the page's indexed rows.
pub(crate) const OPEN_PREFIX: &str = "workspace-open-";
pub(crate) const UNASSIGN_PREFIX: &str = "workspace-unassign-";
pub(crate) const ASSIGN_PREFIX: &str = "workspace-assign-";

/// A click on the "Arbeitsbereiche" page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PageAction {
    Add,
    /// Show the details of a workspace.
    Open(usize),
    Back,
    Rename,
    MoveUp,
    /// Ask first; [`Self::DeleteNow`] does it, [`Self::Keep`] does not.
    Delete,
    DeleteNow,
    Keep,
    /// Take the open workspace's n-th program off it.
    Unassign(usize),
    /// Give the open workspace the n-th of `candidates`.
    Assign(usize),
}

impl PageAction {
    pub(crate) fn parse(id: &str) -> Option<Self> {
        let indexed = |prefix: &str| id.strip_prefix(prefix)?.parse::<usize>().ok();
        Some(match id {
            "workspace-add" => Self::Add,
            "workspace-back" => Self::Back,
            "workspace-rename" => Self::Rename,
            "workspace-up" => Self::MoveUp,
            "workspace-delete" => Self::Delete,
            "workspace-delete-now" => Self::DeleteNow,
            "workspace-keep" => Self::Keep,
            _ => {
                if let Some(n) = indexed(OPEN_PREFIX) {
                    Self::Open(n)
                } else if let Some(n) = indexed(UNASSIGN_PREFIX) {
                    Self::Unassign(n)
                } else {
                    Self::Assign(indexed(ASSIGN_PREFIX)?)
                }
            }
        })
    }
}

/// What a program's windows report to niri as app-id: the class from its
/// `.desktop` file, else the file's name.
pub(crate) fn app_id_of(app: &DesktopApp) -> String {
    app.startup_wm_class
        .as_deref()
        .map(str::trim)
        .filter(|class| !class.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| {
            app.desktop_id
                .strip_suffix(".desktop")
                .unwrap_or(&app.desktop_id)
                .to_owned()
        })
}

/// `generated/workspaces.kdl` for `list`.
pub(crate) fn kdl(list: &[WorkspaceConfig]) -> String {
    let mut out = String::from("// Written by NIWOE settings. Changes here are overwritten.\n");
    for workspace in list {
        let _ = writeln!(out, "workspace {}", kdl_string(&workspace.name));
    }
    for workspace in list {
        for app in &workspace.apps {
            let pattern = format!("(?i)^{}$", regex_escape(&app.app_id));
            let _ = write!(
                out,
                "window-rule {{\n    match app-id={}\n    open-on-workspace {}\n}}\n",
                kdl_string(&pattern),
                kdl_string(&workspace.name)
            );
        }
    }
    out
}

fn regex_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if "\\.+*?()|[]{}^$#&-~".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// Icon name of the first program given to the workspace called `name`.
pub(crate) fn icon_of(list: &[WorkspaceConfig], apps: &[DesktopApp], name: &str) -> Option<String> {
    let first = list.iter().find(|w| w.name == name)?.apps.first()?;
    apps.iter()
        .find(|app| app.desktop_id == first.desktop_id)?
        .icon_name
        .clone()
}

impl crate::wayland::NiwoeShell {
    /// Move the next misplaced named workspace into the page's order; the
    /// event niri sends back brings the next one. A move that did not take
    /// is not sent twice in a row.
    pub(crate) fn order_named_workspaces(&mut self) {
        let next = misplaced(
            &self.workspace_settings.config,
            &self.workspace_popup.state.entries,
        );
        if next.is_none() || next == self.workspace_settings.reorder_sent {
            self.workspace_settings.reorder_sent = next;
            return;
        }
        if let Some((name, index)) = &next {
            self.niri_move_workspace_to_index(name, *index);
        }
        self.workspace_settings.reorder_sent = next;
    }

    /// Give the bar's workspaces the symbols of their programs; true when
    /// one changed.
    pub(crate) fn refresh_workspace_icons(&mut self) -> bool {
        let mut changed = false;
        let views = self.compositor.views.iter_mut();
        for entry in views
            .flat_map(|view| &mut view.entries)
            .chain(&mut self.workspace_popup.state.entries)
        {
            let icon = icon_of(
                &self.workspace_settings.config,
                &self.launcher.state.apps,
                &entry.name,
            );
            if entry.icon != icon {
                entry.icon = icon;
                changed = true;
            }
        }
        if changed {
            self.warm_workspace_icons();
        }
        changed
    }

    /// Load the symbols of the bar's workspace tabs into the icon cache and
    /// redraw the bar. Also needed after the cache was rebuilt (a new
    /// design), when no symbol name changed.
    pub(crate) fn warm_workspace_icons(&mut self) {
        let names: Vec<&str> = self
            .compositor
            .views
            .iter()
            .flat_map(|view| &view.entries)
            .filter_map(|entry| entry.icon.as_deref())
            .collect();
        crate::output_scale::warm(
            &mut self.icon_cache,
            &names,
            niwoe_tokens::Panel::DEFAULT.tab_icon_size as u32,
        );
        self.invalidate_bars();
    }
}

/// The programs that can be given to workspace `index`: every program
/// with a `.desktop` file that is not on it already, by name.
pub(crate) fn candidates<'a>(
    list: &[WorkspaceConfig],
    index: usize,
    apps: &'a [DesktopApp],
) -> Vec<&'a DesktopApp> {
    let Some(workspace) = list.get(index) else {
        return Vec::new();
    };
    let mut out: Vec<&DesktopApp> = apps
        .iter()
        .filter(|app| !app.desktop_id.is_empty())
        .filter(|app| {
            !workspace
                .apps
                .iter()
                .any(|a| a.desktop_id == app.desktop_id)
        })
        .collect();
    out.sort_by_cached_key(|app| app.name.to_lowercase());
    out.dedup_by(|a, b| a.desktop_id == b.desktop_id);
    out.truncate(MAX_CANDIDATES);
    out
}

/// The workspace a program is given to, by name.
pub(crate) fn home_of<'a>(list: &'a [WorkspaceConfig], desktop_id: &str) -> Option<&'a str> {
    list.iter()
        .find(|w| w.apps.iter().any(|a| a.desktop_id == desktop_id))
        .map(|w| w.name.as_str())
}

/// The first named workspace out of the page's order, and the position
/// it belongs at. niri adds a workspace named while it runs at the front,
/// so the shell moves them into place one by one.
pub(crate) fn misplaced(
    list: &[WorkspaceConfig],
    entries: &[crate::wayland::WorkspaceEntry],
) -> Option<(String, u8)> {
    list.iter()
        .filter(|w| entries.iter().any(|e| e.name == w.name))
        .enumerate()
        .find_map(|(i, w)| {
            let want = i as u8 + 1;
            let at = entries.iter().find(|e| e.name == w.name)?.workspace;
            (at != want).then(|| (w.name.clone(), want))
        })
}

/// Save `list` to config.toml and niri.
pub(crate) fn save(list: &[WorkspaceConfig]) {
    niwoe_config::NiwoeConfig::save_workspaces(list);
    crate::niri_settings::write("workspaces", kdl(list));
}

/// Append a workspace with the first free name "Bereich N".
pub(crate) fn add(list: &mut Vec<WorkspaceConfig>) -> bool {
    if list.len() >= MAX {
        return false;
    }
    let name = (list.len() + 1..)
        .map(|n| format!("Bereich {n}"))
        .find(|name| !list.iter().any(|w| &w.name == name))
        .unwrap_or_default();
    list.push(WorkspaceConfig {
        name,
        apps: Vec::new(),
    });
    true
}

pub(crate) fn remove(list: &mut Vec<WorkspaceConfig>, index: usize) -> bool {
    if index >= list.len() {
        return false;
    }
    list.remove(index);
    true
}

/// Swap workspace `index` with the one before it.
pub(crate) fn move_up(list: &mut [WorkspaceConfig], index: usize) -> bool {
    if index == 0 || index >= list.len() {
        return false;
    }
    list.swap(index - 1, index);
    true
}

/// Rename workspace `index`. Names are trimmed, short and unique: niri
/// tells named workspaces apart by name. A bare number is refused, niri
/// would read it as a position.
pub(crate) fn rename(list: &mut [WorkspaceConfig], index: usize, name: &str) -> bool {
    let name: String = name.trim().chars().take(MAX_NAME).collect();
    if name.is_empty()
        || name.chars().all(|c| c.is_ascii_digit())
        || index >= list.len()
        || list
            .iter()
            .enumerate()
            .any(|(i, w)| i != index && w.name.eq_ignore_ascii_case(&name))
    {
        return false;
    }
    if list[index].name == name {
        return false;
    }
    list[index].name = name;
    true
}

/// Give `app` to workspace `index`; a program belongs to one workspace at
/// most, so it leaves any other.
pub(crate) fn assign(list: &mut [WorkspaceConfig], index: usize, app: &DesktopApp) -> bool {
    if index >= list.len() || list[index].apps.len() >= MAX_APPS {
        return false;
    }
    for workspace in list.iter_mut() {
        workspace.apps.retain(|a| a.desktop_id != app.desktop_id);
    }
    list[index].apps.push(WorkspaceApp {
        desktop_id: app.desktop_id.clone(),
        app_id: app_id_of(app),
    });
    true
}

/// Take program `app` off workspace `index`.
pub(crate) fn unassign(list: &mut [WorkspaceConfig], index: usize, app: usize) -> bool {
    match list.get_mut(index) {
        Some(workspace) if app < workspace.apps.len() => {
            workspace.apps.remove(app);
            true
        }
        _ => false,
    }
}

#[cfg(test)]
#[path = "workspace_settings_tests.rs"]
mod tests;

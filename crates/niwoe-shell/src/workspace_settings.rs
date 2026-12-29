//! The "Arbeitsflächen" page: named workspaces.
//!
//! niri keeps named workspaces (`workspace "…"`) even when they are empty,
//! in the order written, before its own dynamic ones. They land in
//! `generated/workspaces.kdl`; the list itself is kept in `config.toml`
//! (`[workspaces]`). No program is bound to one: it opens where the user is.

use std::fmt::Write as _;

use niwoe_config::WorkspaceConfig;
use niwoe_i18n::t;
use niwoe_niri::config::kdl_string;

/// The most workspaces the page manages (niri itself has no limit).
pub(crate) const MAX: usize = 9;
/// The longest name, in characters.
pub(crate) const MAX_NAME: usize = 24;

/// Widget ids of the page's rows.
pub(crate) const OPEN_PREFIX: &str = "workspace-open-";

/// A click on the "Arbeitsflächen" page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PageAction {
    Add,
    /// Show the details of a workspace.
    Open(usize),
    Back,
    Rename,
    /// Ask first; [`Self::DeleteNow`] does it, [`Self::Keep`] does not.
    Delete,
    DeleteNow,
    Keep,
}

/// The grips of the list; dragging one or its arrow keys move the row.
pub(crate) const GRIP_IDS: [&str; MAX] = [
    "workspace-grip-0",
    "workspace-grip-1",
    "workspace-grip-2",
    "workspace-grip-3",
    "workspace-grip-4",
    "workspace-grip-5",
    "workspace-grip-6",
    "workspace-grip-7",
    "workspace-grip-8",
];

pub(crate) fn gripped_by(id: &str) -> Option<usize> {
    GRIP_IDS.iter().position(|other| *other == id)
}

/// Workspace `from` at place `to`; the others close up.
pub(crate) fn move_to(list: &mut Vec<WorkspaceConfig>, from: usize, to: usize) -> bool {
    let to = to.min(list.len().saturating_sub(1));
    if from >= list.len() || from == to {
        return false;
    }
    let workspace = list.remove(from);
    list.insert(to, workspace);
    true
}

impl PageAction {
    pub(crate) fn parse(id: &str) -> Option<Self> {
        Some(match id {
            "workspace-add" => Self::Add,
            "workspace-back" => Self::Back,
            "workspace-rename" => Self::Rename,
            "workspace-delete" => Self::Delete,
            "workspace-delete-now" => Self::DeleteNow,
            "workspace-keep" => Self::Keep,
            _ => Self::Open(id.strip_prefix(OPEN_PREFIX)?.parse().ok()?),
        })
    }
}

/// `generated/workspaces.kdl` for `list`.
pub(crate) fn kdl(list: &[WorkspaceConfig]) -> String {
    let mut out = String::from("// Written by NIWOE settings. Changes here are overwritten.\n");
    for workspace in list {
        let _ = writeln!(out, "workspace {}", kdl_string(&workspace.name));
    }
    out
}

impl crate::wayland::NiwoeShell {
    /// Move the next misplaced named workspace into the page's order; the
    /// event niri sends back brings the next one. A move that did not take
    /// is not sent twice in a row.
    pub(crate) fn order_named_workspaces(&mut self) {
        // It takes names and order from config.toml.
        if crate::session_env::on_niwoe() {
            return;
        }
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

/// Append a workspace with the first free name "Workspace N".
pub(crate) fn add(list: &mut Vec<WorkspaceConfig>) -> bool {
    if list.len() >= MAX {
        return false;
    }
    let name = (list.len() + 1..)
        .map(|n| t!("Workspace {number}##name", number = n))
        .find(|name| !list.iter().any(|w| &w.name == name))
        .unwrap_or_default();
    list.push(WorkspaceConfig { name });
    true
}

pub(crate) fn remove(list: &mut Vec<WorkspaceConfig>, index: usize) -> bool {
    if index >= list.len() {
        return false;
    }
    list.remove(index);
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

#[cfg(test)]
#[path = "workspace_settings_tests.rs"]
mod tests;

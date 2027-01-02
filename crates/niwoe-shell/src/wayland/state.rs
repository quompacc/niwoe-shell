use niwoe_i18n::t;
use std::time::{Duration, Instant};

use super::shared_popup::{SharedPopup, TrayMenu};
use super::types::OutputWorkspaceState;
use smithay_client_toolkit::shell::wlr_layer::{Anchor, KeyboardInteractivity};
use smithay_client_toolkit::shell::WaylandSurface;
use tracing::{debug, info};
use wayland_client::QueueHandle;

use crate::{status_notifier, status_notifier_popup};

use super::{time, types::WindowInfo, ClickAction, CommitReason, NiwoeShell, Popup, RepaintReason};

fn panel_global_activation_point(
    pointer_position: (f64, f64),
    output_height: i32,
) -> status_notifier::ActivationPoint {
    status_notifier::ActivationPoint {
        x: pointer_position.0.round() as i32,
        y: pointer_position.1.round() as i32 + crate::bar_place::surface_top(output_height),
    }
}

fn normalize_workspace_1_based(workspace: usize) -> usize {
    workspace.min(niwoe_config::MAX_WORKSPACES)
}

fn select_panel_active_workspace(
    legacy_active_workspace: u8,
    output_workspace_state_available: bool,
    focused_output_id: Option<u32>,
    output_workspaces: &[OutputWorkspaceState],
) -> u8 {
    if !output_workspace_state_available || output_workspaces.is_empty() {
        return legacy_active_workspace.min(niwoe_config::MAX_WORKSPACES as u8);
    }

    if let Some(workspace) = focused_output_id.and_then(|id| {
        output_workspaces
            .iter()
            .find(|state| state.output_id == id)
            .map(|state| state.active_workspace)
    }) {
        return normalize_workspace_1_based(workspace) as u8;
    }

    if let Some(workspace) = output_workspaces
        .iter()
        .find(|state| state.focused)
        .map(|state| state.active_workspace)
    {
        return normalize_workspace_1_based(workspace) as u8;
    }

    if let Some(workspace) = output_workspaces
        .iter()
        .find(|state| state.primary)
        .map(|state| state.active_workspace)
    {
        return normalize_workspace_1_based(workspace) as u8;
    }

    if let Some(workspace) = output_workspaces
        .first()
        .map(|state| state.active_workspace)
    {
        return normalize_workspace_1_based(workspace) as u8;
    }

    legacy_active_workspace.min(niwoe_config::MAX_WORKSPACES as u8)
}

fn compute_occupied_workspaces(
    workspace_window_counts: &[u16; niwoe_config::MAX_WORKSPACES],
) -> [bool; niwoe_config::MAX_WORKSPACES] {
    let mut occupied = [false; niwoe_config::MAX_WORKSPACES];
    for (i, count) in workspace_window_counts.iter().enumerate() {
        occupied[i] = *count > 0;
    }
    occupied
}

/// The file dialog for "Eigenes Bild auswählen": zenity, if installed.
/// niwoe-file-picker from the old desktop does not exist in this repo.
pub(crate) const WALLPAPER_PICKER: &str = "/usr/bin/zenity";
pub(crate) fn wallpaper_picker_args() -> [&'static str; 5] {
    [
        "--file-selection",
        t!("--title=Choose wallpaper"),
        t!("--ok-label=Choose"),
        t!("--cancel-label=Cancel"),
        t!("--file-filter=Pictures | *.jpg *.jpeg *.png *.webp"),
    ]
}

/// Whether the picker exists; checked once, so the row is shown or not.
pub(crate) fn wallpaper_picker_available() -> bool {
    static AVAILABLE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *AVAILABLE.get_or_init(|| std::path::Path::new(WALLPAPER_PICKER).is_file())
}

fn app_matches_window(program_base: &str, label_lower: &str, w: &WindowInfo) -> bool {
    if let Some(ref app_id) = w.app_id {
        let aid = app_id.to_lowercase();
        aid == program_base
            || aid.ends_with(&format!(".{}", program_base))
            || aid == label_lower
            || aid.ends_with(&format!(".{}", label_lower))
    } else {
        let t = w.title.to_lowercase();
        (!program_base.is_empty() && t.contains(program_base))
            || (!label_lower.is_empty() && t.contains(label_lower))
    }
}
fn first_minimized_pinned_app_window_id(
    app: &crate::panel::PinnedApp,
    windows: &[WindowInfo],
    active_workspace: u8,
) -> Option<String> {
    let program_base = std::path::Path::new(&app.program)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(&app.program)
        .to_lowercase();
    let label_lower = app.label.to_lowercase();

    windows
        .iter()
        .find(|w| {
            w.workspace == active_workspace
                && w.minimized
                && app_matches_window(&program_base, &label_lower, w)
        })
        .map(|w| w.id.clone())
}

include!("state/timers.rs");
include!("state/notifications.rs");
include!("state/settings_refresh.rs");
include!("state/focused_title.rs");
mod access;
mod backup;
mod clock;
mod side_panel;
pub(crate) mod task_pointer;
mod task_preview;
mod tasks;
mod users;
mod weather;
include!("state/launcher_workers.rs");
include!("state/popups.rs");
include!("state/audio_and_network_popups.rs");
include!("state/shell_actions.rs");
include!("state/panel_actions.rs");

fn hidden_apps_path() -> String {
    niwoe_config::config_directory()
        .join("hidden_apps.txt")
        .to_string_lossy()
        .into_owned()
}

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;

include!("state/deck_actions.rs");
include!("state/brightness.rs");
include!("state/panel_form.rs");
include!("state/control_center.rs");
include!("state/store.rs");

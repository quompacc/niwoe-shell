use super::super::types::OutputWorkspaceState;

use super::{
    default_apps_change_closes_picker, panel_global_activation_point,
    select_panel_active_workspace, wallpaper_catalog_changed,
};

include!("state_tests/workspaces.rs");
include!("state_tests/output_events.rs");
include!("state_tests/settings_refresh.rs");

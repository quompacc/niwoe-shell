use smithay_client_toolkit::shell::WaylandSurface;
use tracing::info;

use super::super::{CommitReason, CommitSurfaceKind, NiwoeShell};

pub(super) fn commit_initial_surfaces(shell: &mut NiwoeShell) {
    commit_new_surfaces(shell);
    if crate::first_login::claim_first_login_hub() {
        shell.open_hub_on_first_login();
    }
}

/// The first commit of a new set of layer surfaces, at start or after a rebuild.
pub(crate) fn commit_new_surfaces(shell: &mut NiwoeShell) {
    shell.desktop_layer.commit();
    info!("Desktop background surface committed without input buffer");
    shell.desktop_menu_layer.commit();
    info!("Desktop menu surface created and committed");
    shell.commit_surface(CommitSurfaceKind::Panel, CommitReason::InitialCreate);
    info!("Panel surface created and committed");
    shell.commit_surface(CommitSurfaceKind::Launcher, CommitReason::InitialCreate);
    info!("Launcher surface created and committed");
    shell.calendar_layer.commit();
    info!("Calendar popup surface created and committed");
    shell.workspace_layer.commit();
    info!("Workspace popup surface created and committed");
    shell.network_layer.commit();
    info!("Network popup surface created and committed");
    shell.notification_layer.commit();
    info!("Notification surface created and committed");
    shell.wifi_modal_layer.commit();
    info!("Wi-Fi password modal surface initial commit");
}

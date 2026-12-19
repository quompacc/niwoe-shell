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
    shell.surfaces.desktop.layer.commit();
    info!("Desktop background surface committed without input buffer");
    shell.surfaces.desktop_menu.layer.commit();
    info!("Desktop menu surface created and committed");
    shell.commit_surface(CommitSurfaceKind::Panel, CommitReason::InitialCreate);
    info!("Panel surface created and committed");
    shell.commit_surface(CommitSurfaceKind::Launcher, CommitReason::InitialCreate);
    info!("Launcher surface created and committed");
    shell.surfaces.calendar.layer.commit();
    info!("Calendar popup surface created and committed");
    shell.surfaces.workspace.layer.commit();
    info!("Workspace popup surface created and committed");
    shell.surfaces.network.layer.commit();
    info!("Network popup surface created and committed");
    shell.surfaces.notification.layer.commit();
    info!("Notification surface created and committed");
    shell.surfaces.wifi_modal.layer.commit();
    info!("Wi-Fi password modal surface initial commit");
}

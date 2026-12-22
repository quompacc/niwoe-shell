//! The shell's layer surfaces: created at start and again after niri closed
//! them, which it does when their output goes away (a monitor switched off or
//! unplugged). The shell then waits for an output and builds a fresh set
//! instead of ending; windows are not affected either way.

use super::shared_popup::SharedPopup;
use tracing::{info, warn};
use wayland_client::QueueHandle;

use super::{layers::Layers, NiwoeShell, RepaintReason};

/// Rebuild attempts without the panel being configured once; after that the
/// shell waits for an output to appear instead of trying again.
const MAX_ATTEMPTS: u8 = 3;

/// Rebuild when the surfaces are lost, an output can take them, and the
/// last tries did not end closed again before the panel was configured.
fn should_rebuild(lost: bool, has_output: bool, attempts: u8) -> bool {
    lost && has_output && attempts < MAX_ATTEMPTS
}

impl super::layer_slot::Surfaces {
    /// niri closed the panel: its output is gone. Build a new set of
    /// surfaces after this dispatch, once an output is there.
    pub(crate) fn mark_lost(&mut self) {
        warn!("shell surfaces closed by the compositor; rebuilding them when an output is there");
        self.lost = true;
    }

    /// An output appeared: a lost set may try again.
    pub(crate) fn output_appeared(&mut self) {
        self.rebuild_attempts = 0;
    }

    /// The panel was configured: the current set works.
    pub(crate) fn working(&mut self) {
        self.rebuild_attempts = 0;
    }
}

impl NiwoeShell {
    /// Called after every dispatch. Rebuilds the surfaces when they were lost
    /// and an output exists to put them on.
    pub(crate) fn restore_surfaces(&mut self, qh: &QueueHandle<NiwoeShell>) {
        let has_output = self.output_state.outputs().next().is_some();
        if !should_rebuild(
            self.surfaces.lost,
            has_output,
            self.surfaces.rebuild_attempts,
        ) {
            return;
        }
        self.surfaces.lost = false;
        self.surfaces.rebuild_attempts += 1;
        info!(
            attempt = self.surfaces.rebuild_attempts,
            "rebuilding shell surfaces"
        );

        let layers = Layers::create(self.glass.compositor(), &self.layer_shell, &self.scales, qh);
        // The old blur objects go before the surfaces they belong to.
        self.glass_surfaces = self.glass.surfaces(&layers, qh);
        self.surfaces.replace_layers(layers);
        self.reset_surface_state();
        super::init::commit_new_surfaces(self);
        self.draw_panel(qh, RepaintReason::LayerConfigure);
    }

    /// Fresh surfaces know nothing: no size, no buffer, nothing open.
    fn reset_surface_state(&mut self) {
        self.surfaces.reset();
        self.desktop.mapped = false;
        self.desktop.wallpaper.forget();
        self.notifications.mapped = false;
        self.bar.last_signature = None;
        self.launcher.state.open = false;
        self.launcher.is_fullscreen = false;
        self.launcher.settings_open = false;
        self.store.open = false;
        self.launcher.hub_search_active = false;
        self.launcher.window_picker = None;
        self.launcher.dirty = true;
        self.calendar.open = false;
        self.calendar.dirty = true;
        self.workspace_popup.open = false;
        self.workspace_popup.hover_idx = None;
        self.workspace_popup.dirty = true;
        self.shared_popup = SharedPopup::None;
        self.audio.osd_hide_at = None;
        self.audio.volume_dragging = false;
        self.audio.quick_settings_volume_pending = None;
        self.network.dirty = true;
        self.audio.dirty = true;
        self.notifications.history_open = false;
        self.notifications.dirty = true;
        self.desktop_menu.open = false;
        self.desktop_menu.context = None;
        self.wifi_modal.open = false;
        self.wifi_modal.prompt = None;
        self.wifi_modal.input.clear();
        self.wifi_modal.hover = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lost_surfaces_wait_for_an_output() {
        assert!(!should_rebuild(true, false, 0));
        assert!(should_rebuild(true, true, 0));
        assert!(!should_rebuild(false, true, 0));
    }

    #[test]
    fn repeated_failures_stop_until_an_output_appears() {
        assert!(should_rebuild(true, true, MAX_ATTEMPTS - 1));
        assert!(!should_rebuild(true, true, MAX_ATTEMPTS));
    }
}

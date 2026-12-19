//! The shell's layer surfaces: created at start and again after niri closed
//! them, which it does when their output goes away (a monitor switched off or
//! unplugged). The shell then waits for an output and builds a fresh set
//! instead of ending; windows are not affected either way.

use super::shared_popup::SharedPopup;
use smithay_client_toolkit::{
    compositor::CompositorState,
    shell::{
        wlr_layer::{Anchor, KeyboardInteractivity, Layer, LayerShell, LayerSurface},
        WaylandSurface,
    },
};
use tracing::{debug, info, warn};
use wayland_client::QueueHandle;

use crate::{
    CALENDAR_POPUP_HEIGHT, CALENDAR_POPUP_WIDTH, LAUNCHER_HEIGHT, LAUNCHER_WIDTH,
    NETWORK_POPUP_HEIGHT, NETWORK_POPUP_RIGHT_MARGIN, NETWORK_POPUP_WIDTH,
    SHELL_POPUP_BOTTOM_MARGIN, WORKSPACE_POPUP_HEIGHT, WORKSPACE_POPUP_LEFT_MARGIN,
    WORKSPACE_POPUP_WIDTH,
};

use super::{glass::Glass, glass::GlassSurfaces, NiwoeShell, RepaintReason};

/// Rebuild attempts without the panel being configured once; after that the
/// shell waits for an output to appear instead of trying again.
const MAX_ATTEMPTS: u8 = 3;

/// Rebuild when the surfaces are lost, an output can take them, and the
/// last tries did not end closed again before the panel was configured.
fn should_rebuild(lost: bool, has_output: bool, attempts: u8) -> bool {
    lost && has_output && attempts < MAX_ATTEMPTS
}

/// Every layer surface of the shell.
pub(crate) struct Layers {
    pub(crate) desktop: LayerSurface,
    pub(crate) desktop_menu: LayerSurface,
    pub(crate) wifi_modal: LayerSurface,
    pub(crate) panel: LayerSurface,
    pub(crate) launcher: LayerSurface,
    pub(crate) calendar: LayerSurface,
    pub(crate) workspace: LayerSurface,
    pub(crate) network: LayerSurface,
    pub(crate) notification: LayerSurface,
}

impl Layers {
    pub(crate) fn create(
        compositor: &CompositorState,
        layer_shell: &LayerShell,
        qh: &QueueHandle<NiwoeShell>,
    ) -> Self {
        let desktop_layer = create_desktop(compositor, layer_shell, qh);
        let desktop_menu_layer = create_desktop_menu(compositor, layer_shell, qh);
        let wifi_modal_layer = create_wifi_modal(compositor, layer_shell, qh);
        let panel = create_panel(compositor, layer_shell, qh);
        let launcher_layer = create_launcher(compositor, layer_shell, qh);
        let calendar_layer = create_calendar(compositor, layer_shell, qh);
        let workspace_layer = create_workspace(compositor, layer_shell, qh);
        let network_layer = create_network(compositor, layer_shell, qh);
        let notification_layer = create_notification(compositor, layer_shell, qh);
        Self {
            desktop: desktop_layer,
            desktop_menu: desktop_menu_layer,
            wifi_modal: wifi_modal_layer,
            panel,
            launcher: launcher_layer,
            calendar: calendar_layer,
            workspace: workspace_layer,
            network: network_layer,
            notification: notification_layer,
        }
    }
}

fn create_desktop(
    compositor: &CompositorState,
    layer_shell: &LayerShell,
    qh: &QueueHandle<NiwoeShell>,
) -> LayerSurface {
    let desktop_surface = compositor.create_surface(qh);
    let desktop_layer = layer_shell.create_layer_surface(
        qh,
        desktop_surface,
        Layer::Background,
        Some("niwoe-desktop"),
        None,
    );
    desktop_layer.set_anchor(Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
    desktop_layer.set_size(0, 0);
    // -1: reach under the panel too, which is glass over the wallpaper.
    desktop_layer.set_exclusive_zone(-1);
    desktop_layer.set_keyboard_interactivity(KeyboardInteractivity::None);
    info!("Desktop background surface created");
    desktop_layer
}

fn create_desktop_menu(
    compositor: &CompositorState,
    layer_shell: &LayerShell,
    qh: &QueueHandle<NiwoeShell>,
) -> LayerSurface {
    let desktop_menu_surface = compositor.create_surface(qh);
    let desktop_menu_layer = layer_shell.create_layer_surface(
        qh,
        desktop_menu_surface,
        Layer::Overlay,
        Some("niwoe-desktop-menu"),
        None,
    );
    // While open the menu's layer covers the output (a click beside the
    // card closes it); the card is drawn at the click.
    desktop_menu_layer.set_anchor(Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
    desktop_menu_layer.set_size(0, 0);
    // Like the desktop it opens on: in screen coordinates, not below
    // the bar's reserved zone, so the menu opens at the click.
    desktop_menu_layer.set_exclusive_zone(-1);
    desktop_menu_layer.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
    info!("Desktop menu surface created");
    desktop_menu_layer
}

fn create_wifi_modal(
    compositor: &CompositorState,
    layer_shell: &LayerShell,
    qh: &QueueHandle<NiwoeShell>,
) -> LayerSurface {
    // Wi-Fi password modal: centered overlay, mapped only while the user is
    // entering a password.
    let wifi_modal_surface = compositor.create_surface(qh);
    let wifi_modal_layer = layer_shell.create_layer_surface(
        qh,
        wifi_modal_surface,
        Layer::Overlay,
        Some("niwoe-wifi-password"),
        None,
    );
    wifi_modal_layer.set_size(
        crate::wifi_password_modal::MODAL_WIDTH as u32,
        crate::wifi_password_modal::MODAL_HEIGHT as u32,
    );
    wifi_modal_layer.set_exclusive_zone(0);
    wifi_modal_layer.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
    info!("Wi-Fi password modal surface created");
    wifi_modal_layer
}

fn create_panel(
    compositor: &CompositorState,
    layer_shell: &LayerShell,
    qh: &QueueHandle<NiwoeShell>,
) -> LayerSurface {
    let panel_surface = compositor.create_surface(qh);
    let panel =
        layer_shell.create_layer_surface(qh, panel_surface, Layer::Top, Some("niwoe-panel"), None);
    panel.set_anchor(Anchor::TOP | Anchor::LEFT | Anchor::RIGHT);
    panel.set_size(0, crate::PANEL_SURFACE_HEIGHT);
    // Windows start below the islands; the shadow strip under them stays free.
    panel.set_exclusive_zone(niwoe_tokens::Panel::DEFAULT.window_reservation() as i32);
    panel.set_keyboard_interactivity(KeyboardInteractivity::None);
    info!("Panel surface created");
    panel
}

fn create_launcher(
    compositor: &CompositorState,
    layer_shell: &LayerShell,
    qh: &QueueHandle<NiwoeShell>,
) -> LayerSurface {
    let launcher_surface = compositor.create_surface(qh);
    let launcher_layer = layer_shell.create_layer_surface(
        qh,
        launcher_surface,
        Layer::Top,
        Some("niwoe-launcher"),
        None,
    );
    launcher_layer.set_anchor(Anchor::BOTTOM);
    launcher_layer.set_margin(crate::PANEL_POPUP_TOP_MARGIN, 0, 0, 0);
    launcher_layer.set_size(LAUNCHER_WIDTH, LAUNCHER_HEIGHT);
    launcher_layer.set_exclusive_zone(0);
    launcher_layer.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
    debug!(
        "Launcher surface created: namespace=niwoe-launcher layer=Top anchor=Bottom size={}x{} margin_bottom={} exclusive_zone=0 keyboard_interactivity=Exclusive",
        LAUNCHER_WIDTH,
        LAUNCHER_HEIGHT,
        SHELL_POPUP_BOTTOM_MARGIN
    );
    launcher_layer
}

fn create_calendar(
    compositor: &CompositorState,
    layer_shell: &LayerShell,
    qh: &QueueHandle<NiwoeShell>,
) -> LayerSurface {
    let calendar_surface = compositor.create_surface(qh);
    // Dedicated overlay namespace keeps compositor glass classification exact.
    let calendar_layer = layer_shell.create_layer_surface(
        qh,
        calendar_surface,
        Layer::Overlay,
        Some("niwoe-calendar-popup"),
        None,
    );
    calendar_layer.set_anchor(Anchor::TOP);
    let calendar_right = 0;
    calendar_layer.set_margin(crate::PANEL_POPUP_TOP_MARGIN, calendar_right, 0, 0);
    calendar_layer.set_size(
        crate::popup_surface_w(CALENDAR_POPUP_WIDTH),
        crate::popup_surface_h(CALENDAR_POPUP_HEIGHT),
    );
    calendar_layer.set_exclusive_zone(0);
    calendar_layer.set_keyboard_interactivity(KeyboardInteractivity::OnDemand);
    debug!(
        "Calendar popup surface created: namespace=niwoe-calendar-popup layer=Overlay anchor=Top size={}x{} margin_bottom={} margin_right={} exclusive_zone=0 keyboard_interactivity=OnDemand",
        CALENDAR_POPUP_WIDTH,
        CALENDAR_POPUP_HEIGHT,
        SHELL_POPUP_BOTTOM_MARGIN,
        calendar_right
    );
    calendar_layer
}

fn create_workspace(
    compositor: &CompositorState,
    layer_shell: &LayerShell,
    qh: &QueueHandle<NiwoeShell>,
) -> LayerSurface {
    let workspace_surface = compositor.create_surface(qh);
    let workspace_layer = layer_shell.create_layer_surface(
        qh,
        workspace_surface,
        Layer::Overlay,
        Some("niwoe-workspace-popup"),
        None,
    );
    workspace_layer.set_anchor(Anchor::TOP | Anchor::LEFT);
    let workspace_left = WORKSPACE_POPUP_LEFT_MARGIN;
    workspace_layer.set_margin(crate::PANEL_POPUP_TOP_MARGIN, 0, 0, workspace_left);
    workspace_layer.set_size(
        crate::popup_surface_w(WORKSPACE_POPUP_WIDTH),
        crate::popup_surface_h(WORKSPACE_POPUP_HEIGHT),
    );
    workspace_layer.set_exclusive_zone(0);
    workspace_layer.set_keyboard_interactivity(KeyboardInteractivity::OnDemand);
    debug!(
        "Workspace popup surface created: namespace=niwoe-workspace-popup layer=Overlay anchor=Top|Left size={}x{} margin_bottom={} margin_right={} exclusive_zone=0 keyboard_interactivity=OnDemand",
        WORKSPACE_POPUP_WIDTH,
        WORKSPACE_POPUP_HEIGHT,
        SHELL_POPUP_BOTTOM_MARGIN,
        WORKSPACE_POPUP_LEFT_MARGIN
    );
    workspace_layer
}

fn create_network(
    compositor: &CompositorState,
    layer_shell: &LayerShell,
    qh: &QueueHandle<NiwoeShell>,
) -> LayerSurface {
    let network_surface = compositor.create_surface(qh);
    let network_layer = layer_shell.create_layer_surface(
        qh,
        network_surface,
        Layer::Overlay,
        Some("niwoe-network-popup"),
        None,
    );
    network_layer.set_anchor(Anchor::TOP | Anchor::RIGHT);
    network_layer.set_margin(
        crate::PANEL_POPUP_TOP_MARGIN,
        NETWORK_POPUP_RIGHT_MARGIN,
        0,
        0,
    );
    network_layer.set_size(
        crate::popup_surface_w(NETWORK_POPUP_WIDTH),
        crate::popup_surface_h(NETWORK_POPUP_HEIGHT),
    );
    network_layer.set_exclusive_zone(0);
    network_layer.set_keyboard_interactivity(KeyboardInteractivity::OnDemand);
    debug!(
        "Network popup surface created: namespace=niwoe-network-popup layer=Overlay anchor=Top|Right size={}x{} margin_bottom={} margin_right={} exclusive_zone=0 keyboard_interactivity=OnDemand",
        NETWORK_POPUP_WIDTH,
        NETWORK_POPUP_HEIGHT,
        SHELL_POPUP_BOTTOM_MARGIN,
        NETWORK_POPUP_RIGHT_MARGIN
    );
    network_layer
}

fn create_notification(
    compositor: &CompositorState,
    layer_shell: &LayerShell,
    qh: &QueueHandle<NiwoeShell>,
) -> LayerSurface {
    // Phase A1.3: notification popup, anchored top-right, no keyboard
    // input (purely informational). Stays unmapped (1x1 commit) when
    // the notification queue is empty.
    let notification_surface = compositor.create_surface(qh);
    let notification_layer = layer_shell.create_layer_surface(
        qh,
        notification_surface,
        Layer::Overlay,
        Some("niwoe-notification"),
        None,
    );
    super::render::configure_notification_layer(&notification_layer);
    notification_layer.set_keyboard_interactivity(KeyboardInteractivity::None);
    debug!(
        "Notification surface created: namespace=niwoe-notification layer=Overlay anchor=Top|Right size={}x{} margin_top={} margin_right={} exclusive_zone=0 keyboard_interactivity=None",
        crate::NOTIFICATION_WIDTH,
        crate::NOTIFICATION_HEIGHT,
        crate::NOTIFICATION_TOP_MARGIN,
        crate::NOTIFICATION_RIGHT_MARGIN
    );
    notification_layer
}

impl Glass {
    /// The blur objects for a set of layers.
    pub(crate) fn surfaces(&self, layers: &Layers, qh: &QueueHandle<NiwoeShell>) -> GlassSurfaces {
        use super::glass::Input::{Everywhere, GlassOnly};
        // The notifications set their own input region (cards and buttons).
        GlassSurfaces {
            panel: self.surface(layers.panel.wl_surface(), qh, GlassOnly),
            launcher: self.surface(layers.launcher.wl_surface(), qh, Everywhere),
            calendar: self.surface(layers.calendar.wl_surface(), qh, GlassOnly),
            workspace: self.surface(layers.workspace.wl_surface(), qh, GlassOnly),
            network: self.surface(layers.network.wl_surface(), qh, GlassOnly),
            notification: self.surface(layers.notification.wl_surface(), qh, Everywhere),
            // The open menu covers the output: a click beside it closes it.
            desktop_menu: self.surface(layers.desktop_menu.wl_surface(), qh, Everywhere),
            wifi_modal: self.surface(layers.wifi_modal.wl_surface(), qh, Everywhere),
        }
    }
}

impl NiwoeShell {
    /// niri closed the panel: its output is gone. Build a new set of
    /// surfaces after this dispatch, once an output is there.
    pub(crate) fn surfaces_lost(&mut self) {
        warn!("shell surfaces closed by the compositor; rebuilding them when an output is there");
        self.surfaces.lost = true;
    }

    /// An output appeared: a lost set may try again.
    pub(crate) fn output_appeared(&mut self) {
        self.surfaces.rebuild_attempts = 0;
    }

    /// The panel was configured: the current set works.
    pub(crate) fn surfaces_working(&mut self) {
        self.surfaces.rebuild_attempts = 0;
    }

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

        let layers = Layers::create(self.glass.compositor(), &self.layer_shell, qh);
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

//! Creating the shell's layer surfaces: namespace, layer, anchor, size and
//! keyboard mode of each, and the blur objects that go with them.

use niwoe_sys::hidpi::{ScaleManager, SurfaceScale};
use smithay_client_toolkit::{
    compositor::CompositorState,
    shell::{
        wlr_layer::{Anchor, KeyboardInteractivity, Layer, LayerShell, LayerSurface},
        WaylandSurface,
    },
};
use tracing::{debug, info};
use wayland_client::QueueHandle;

use crate::{
    CALENDAR_POPUP_HEIGHT, CALENDAR_POPUP_WIDTH, LAUNCHER_HEIGHT, LAUNCHER_WIDTH,
    NETWORK_POPUP_HEIGHT, NETWORK_POPUP_RIGHT_MARGIN, NETWORK_POPUP_WIDTH,
    SHELL_POPUP_BOTTOM_MARGIN, WORKSPACE_POPUP_HEIGHT, WORKSPACE_POPUP_LEFT_MARGIN,
    WORKSPACE_POPUP_WIDTH,
};

use super::{glass::Glass, glass::GlassSurfaces, NiwoeShell};

/// A layer surface and the scale of its output.
pub(crate) struct ScaledLayer {
    pub(crate) scale: SurfaceScale,
    pub(crate) layer: LayerSurface,
}

/// Every layer surface of the shell.
pub(crate) struct Layers {
    pub(crate) desktop: ScaledLayer,
    pub(crate) desktop_menu: ScaledLayer,
    pub(crate) wifi_modal: ScaledLayer,
    pub(crate) panel: ScaledLayer,
    pub(crate) launcher: ScaledLayer,
    pub(crate) calendar: ScaledLayer,
    pub(crate) workspace: ScaledLayer,
    pub(crate) network: ScaledLayer,
    pub(crate) notification: ScaledLayer,
}

impl Layers {
    pub(crate) fn create(
        compositor: &CompositorState,
        layer_shell: &LayerShell,
        scales: &ScaleManager,
        qh: &QueueHandle<NiwoeShell>,
    ) -> Self {
        let scaled = |layer: LayerSurface| ScaledLayer {
            scale: scales.surface(layer.wl_surface(), qh),
            layer,
        };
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
            desktop: scaled(desktop_layer),
            desktop_menu: scaled(desktop_menu_layer),
            wifi_modal: scaled(wifi_modal_layer),
            panel: scaled(panel),
            launcher: scaled(launcher_layer),
            calendar: scaled(calendar_layer),
            workspace: scaled(workspace_layer),
            network: scaled(network_layer),
            notification: scaled(notification_layer),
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
            panel: self.surface(layers.panel.layer.wl_surface(), qh, GlassOnly),
            launcher: self.surface(layers.launcher.layer.wl_surface(), qh, Everywhere),
            calendar: self.surface(layers.calendar.layer.wl_surface(), qh, GlassOnly),
            workspace: self.surface(layers.workspace.layer.wl_surface(), qh, GlassOnly),
            network: self.surface(layers.network.layer.wl_surface(), qh, GlassOnly),
            notification: self.surface(layers.notification.layer.wl_surface(), qh, Everywhere),
            // The open menu covers the output: a click beside it closes it.
            desktop_menu: self.surface(layers.desktop_menu.layer.wl_surface(), qh, Everywhere),
            wifi_modal: self.surface(layers.wifi_modal.layer.wl_surface(), qh, Everywhere),
        }
    }
}

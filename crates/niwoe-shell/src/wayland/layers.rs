//! Creating the shell's layer surfaces: namespace, layer, anchor, size and
//! keyboard mode of each.

use niwoe_sys::hidpi::{ScaleManager, SurfaceScale};
use smithay_client_toolkit::{
    compositor::CompositorState,
    shell::{
        wlr_layer::{Anchor, KeyboardInteractivity, Layer, LayerShell},
        WaylandSurface,
    },
};
use wayland_client::{protocol::wl_output::WlOutput, QueueHandle};

use crate::{
    CALENDAR_POPUP_HEIGHT, CALENDAR_POPUP_WIDTH, LAUNCHER_HEIGHT, LAUNCHER_WIDTH,
    NETWORK_POPUP_HEIGHT, NETWORK_POPUP_RIGHT_MARGIN, NETWORK_POPUP_WIDTH, WORKSPACE_POPUP_HEIGHT,
    WORKSPACE_POPUP_LEFT_MARGIN, WORKSPACE_POPUP_WIDTH,
};

use super::{glass::Input, zoomed_layer::ZoomedLayer, NiwoeShell};

/// A layer surface and the scale of its output.
pub(crate) struct ScaledLayer {
    pub(crate) scale: SurfaceScale,
    pub(crate) layer: ZoomedLayer,
}

/// Follow the scale of `layer`'s output.
pub(crate) fn scaled(
    layer: ZoomedLayer,
    scales: &ScaleManager,
    qh: &QueueHandle<NiwoeShell>,
) -> ScaledLayer {
    ScaledLayer {
        scale: scales.surface(layer.wl_surface(), qh),
        layer,
    }
}

/// The windows of the shell that exist once and open on one monitor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Popup {
    /// The Hub and the Control Center.
    Launcher,
    Calendar,
    Workspace,
    /// The shared popup layer (`shared_popup.rs`).
    Shared,
    Notification,
    DesktopMenu,
    WifiModal,
}

impl Popup {
    /// Where the surface takes pointer input.
    pub(crate) fn input(self) -> Input {
        match self {
            Self::Calendar | Self::Workspace | Self::Shared => Input::GlassOnly,
            // The Hub and the open menu cover the output: a click beside
            // them closes them. The notifications set their own region
            // (cards and buttons).
            Self::Launcher | Self::Notification | Self::DesktopMenu | Self::WifiModal => {
                Input::Everywhere
            }
        }
    }
}

/// The layer surface of `popup` on `output`; without one niri picks.
pub(crate) fn create(
    popup: Popup,
    compositor: &CompositorState,
    layer_shell: &LayerShell,
    qh: &QueueHandle<NiwoeShell>,
    output: Option<&WlOutput>,
) -> ZoomedLayer {
    let create = match popup {
        Popup::Launcher => create_launcher,
        Popup::Calendar => create_calendar,
        Popup::Workspace => create_workspace,
        Popup::Shared => create_network,
        Popup::Notification => create_notification,
        Popup::DesktopMenu => create_desktop_menu,
        Popup::WifiModal => create_wifi_modal,
    };
    create(compositor, layer_shell, qh, output)
}

pub(crate) fn create_desktop(
    compositor: &CompositorState,
    layer_shell: &LayerShell,
    qh: &QueueHandle<NiwoeShell>,
    output: &WlOutput,
) -> ZoomedLayer {
    let desktop_surface = compositor.create_surface(qh);
    let desktop_layer = ZoomedLayer::new(layer_shell.create_layer_surface(
        qh,
        desktop_surface,
        Layer::Background,
        Some("niwoe-desktop"),
        Some(output),
    ));
    desktop_layer.set_anchor(Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
    desktop_layer.set_size(0, 0);
    // -1: reach under the panel too, which is glass over the wallpaper.
    desktop_layer.set_exclusive_zone(-1);
    desktop_layer.set_keyboard_interactivity(KeyboardInteractivity::None);
    desktop_layer
}

fn create_desktop_menu(
    compositor: &CompositorState,
    layer_shell: &LayerShell,
    qh: &QueueHandle<NiwoeShell>,
    output: Option<&WlOutput>,
) -> ZoomedLayer {
    let desktop_menu_surface = compositor.create_surface(qh);
    let desktop_menu_layer = ZoomedLayer::new(layer_shell.create_layer_surface(
        qh,
        desktop_menu_surface,
        Layer::Overlay,
        Some("niwoe-desktop-menu"),
        output,
    ));
    // While open the menu's layer covers the output (a click beside the
    // card closes it); the card is drawn at the click.
    desktop_menu_layer.set_anchor(Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
    desktop_menu_layer.set_size(0, 0);
    // Like the desktop it opens on: in screen coordinates, not below
    // the bar's reserved zone, so the menu opens at the click.
    desktop_menu_layer.set_exclusive_zone(-1);
    desktop_menu_layer.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
    desktop_menu_layer
}

fn create_wifi_modal(
    compositor: &CompositorState,
    layer_shell: &LayerShell,
    qh: &QueueHandle<NiwoeShell>,
    output: Option<&WlOutput>,
) -> ZoomedLayer {
    // Wi-Fi password modal: centered overlay, mapped only while the user is
    // entering a password.
    let wifi_modal_surface = compositor.create_surface(qh);
    let wifi_modal_layer = ZoomedLayer::new(layer_shell.create_layer_surface(
        qh,
        wifi_modal_surface,
        Layer::Overlay,
        Some("niwoe-wifi-password"),
        output,
    ));
    wifi_modal_layer.set_size(
        crate::wifi_password_modal::MODAL_WIDTH as u32,
        crate::wifi_password_modal::MODAL_HEIGHT as u32,
    );
    wifi_modal_layer.set_exclusive_zone(0);
    wifi_modal_layer.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
    wifi_modal_layer
}

pub(crate) fn create_panel(
    compositor: &CompositorState,
    layer_shell: &LayerShell,
    qh: &QueueHandle<NiwoeShell>,
    output: &WlOutput,
) -> ZoomedLayer {
    let panel_surface = compositor.create_surface(qh);
    let panel = ZoomedLayer::new(layer_shell.create_layer_surface(
        qh,
        panel_surface,
        Layer::Top,
        Some("niwoe-panel"),
        Some(output),
    ));
    panel.set_anchor(Anchor::TOP | Anchor::LEFT | Anchor::RIGHT);
    size_panel(&panel);
    panel.set_keyboard_interactivity(KeyboardInteractivity::None);
    panel
}

/// The bar's height and the strip it keeps free of windows.
pub(crate) fn size_panel(panel: &ZoomedLayer) {
    panel.set_size(0, crate::PANEL_SURFACE_HEIGHT);
    // Windows start below the islands; the shadow strip under them stays free.
    panel.set_exclusive_zone(niwoe_tokens::Panel::DEFAULT.window_reservation() as i32);
}

fn create_launcher(
    compositor: &CompositorState,
    layer_shell: &LayerShell,
    qh: &QueueHandle<NiwoeShell>,
    output: Option<&WlOutput>,
) -> ZoomedLayer {
    let launcher_surface = compositor.create_surface(qh);
    let launcher_layer = ZoomedLayer::new(layer_shell.create_layer_surface(
        qh,
        launcher_surface,
        Layer::Top,
        Some("niwoe-launcher"),
        output,
    ));
    launcher_layer.set_anchor(Anchor::BOTTOM);
    launcher_layer.set_margin(crate::PANEL_POPUP_TOP_MARGIN, 0, 0, 0);
    launcher_layer.set_size(LAUNCHER_WIDTH, LAUNCHER_HEIGHT);
    launcher_layer.set_exclusive_zone(0);
    launcher_layer.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
    launcher_layer
}

fn create_calendar(
    compositor: &CompositorState,
    layer_shell: &LayerShell,
    qh: &QueueHandle<NiwoeShell>,
    output: Option<&WlOutput>,
) -> ZoomedLayer {
    let calendar_surface = compositor.create_surface(qh);
    // Dedicated overlay namespace keeps compositor glass classification exact.
    let calendar_layer = ZoomedLayer::new(layer_shell.create_layer_surface(
        qh,
        calendar_surface,
        Layer::Overlay,
        Some("niwoe-calendar-popup"),
        output,
    ));
    calendar_layer.set_anchor(Anchor::TOP);
    let calendar_right = 0;
    calendar_layer.set_margin(crate::PANEL_POPUP_TOP_MARGIN, calendar_right, 0, 0);
    calendar_layer.set_size(
        crate::popup_surface_w(CALENDAR_POPUP_WIDTH),
        crate::popup_surface_h(CALENDAR_POPUP_HEIGHT),
    );
    calendar_layer.set_exclusive_zone(0);
    calendar_layer.set_keyboard_interactivity(KeyboardInteractivity::OnDemand);
    calendar_layer
}

fn create_workspace(
    compositor: &CompositorState,
    layer_shell: &LayerShell,
    qh: &QueueHandle<NiwoeShell>,
    output: Option<&WlOutput>,
) -> ZoomedLayer {
    let workspace_surface = compositor.create_surface(qh);
    let workspace_layer = ZoomedLayer::new(layer_shell.create_layer_surface(
        qh,
        workspace_surface,
        Layer::Overlay,
        Some("niwoe-workspace-popup"),
        output,
    ));
    workspace_layer.set_anchor(Anchor::TOP | Anchor::LEFT);
    let workspace_left = WORKSPACE_POPUP_LEFT_MARGIN;
    workspace_layer.set_margin(crate::PANEL_POPUP_TOP_MARGIN, 0, 0, workspace_left);
    workspace_layer.set_size(
        crate::popup_surface_w(WORKSPACE_POPUP_WIDTH),
        crate::popup_surface_h(WORKSPACE_POPUP_HEIGHT),
    );
    workspace_layer.set_exclusive_zone(0);
    workspace_layer.set_keyboard_interactivity(KeyboardInteractivity::OnDemand);
    workspace_layer
}

fn create_network(
    compositor: &CompositorState,
    layer_shell: &LayerShell,
    qh: &QueueHandle<NiwoeShell>,
    output: Option<&WlOutput>,
) -> ZoomedLayer {
    let network_surface = compositor.create_surface(qh);
    let network_layer = ZoomedLayer::new(layer_shell.create_layer_surface(
        qh,
        network_surface,
        Layer::Overlay,
        Some("niwoe-network-popup"),
        output,
    ));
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
    network_layer
}

fn create_notification(
    compositor: &CompositorState,
    layer_shell: &LayerShell,
    qh: &QueueHandle<NiwoeShell>,
    output: Option<&WlOutput>,
) -> ZoomedLayer {
    // Phase A1.3: notification popup, anchored top-right, no keyboard
    // input (purely informational). Stays unmapped (1x1 commit) when
    // the notification queue is empty.
    let notification_surface = compositor.create_surface(qh);
    let notification_layer = ZoomedLayer::new(layer_shell.create_layer_surface(
        qh,
        notification_surface,
        Layer::Overlay,
        Some("niwoe-notification"),
        output,
    ));
    super::render::configure_notification_layer(&notification_layer);
    notification_layer.set_keyboard_interactivity(KeyboardInteractivity::None);
    notification_layer
}

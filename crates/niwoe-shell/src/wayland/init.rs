use std::{cell::RefCell, time::Instant};
pub(super) mod assets;
mod commit;
pub(super) use commit::commit_new_surfaces;
mod flags;
use niwoe_config::{NiwoeConfig, ThemeManager};
use smithay_client_toolkit::{
    compositor::CompositorState,
    output::OutputState,
    reexports::{calloop::EventLoop, calloop_wayland_source::WaylandSource},
    registry::RegistryState,
    seat::SeatState,
    shell::wlr_layer::LayerShell,
    shm::{slot::SlotPool, Shm},
};
use tracing::{info, warn};
use wayland_client::{globals::registry_queue_init, Connection, QueueHandle};

use crate::{
    default_pinned_apps, launcher, network::NetworkController, panel, TextRenderer,
    AUDIO_POPUP_HEIGHT, AUDIO_POPUP_WIDTH, CALENDAR_POPUP_HEIGHT, CALENDAR_POPUP_WIDTH,
    LAUNCHER_HEIGHT, LAUNCHER_WIDTH, NETWORK_POPUP_HEIGHT, NETWORK_POPUP_WIDTH,
    WORKSPACE_POPUP_HEIGHT, WORKSPACE_POPUP_WIDTH,
};

use super::{calendar::CalendarDisplayPolicy, CommitStats, NiwoeShell, SurfaceKind};

pub(crate) fn initialize(
    event_loop: &mut EventLoop<'_, NiwoeShell>,
) -> Result<(NiwoeShell, QueueHandle<NiwoeShell>, Connection), Box<dyn std::error::Error>> {
    let conn = Connection::connect_to_env()?;
    info!("Connected to Wayland display");
    let (globals, event_queue) = registry_queue_init(&conn)?;
    info!("Registry initialized");
    let qh = event_queue.handle();
    WaylandSource::new(conn.clone(), event_queue).insert(event_loop.handle())?;

    let compositor = CompositorState::bind(&globals, &qh).expect("wl_compositor is not available");
    let layer_shell = LayerShell::bind(&globals, &qh).expect("wlr layer shell is not available");
    info!("Layer shell protocol bound");
    let shm = Shm::bind(&globals, &qh).expect("wl_shm is not available");

    let layers = super::surfaces::Layers::create(&compositor, &layer_shell, &qh);
    let glass = super::glass::Glass::bind(&globals, &qh, compositor);
    let glass_surfaces = glass.surfaces(&layers, &qh);
    let super::surfaces::Layers {
        desktop: desktop_layer,
        desktop_menu: desktop_menu_layer,
        wifi_modal: wifi_modal_layer,
        panel,
        launcher: launcher_layer,
        calendar: calendar_layer,
        workspace: workspace_layer,
        network: network_layer,
        notification: notification_layer,
    } = layers;

    let niwoe_config = NiwoeConfig::load();
    let mut theme_manager = ThemeManager::new();
    // The saved mode; an old or unknown name falls back to dark.
    let mode = crate::settings_view::THEME_MODES
        [crate::settings_view::theme_mode_index(&niwoe_config.general.theme)]
    .0;
    if let Err(err) = theme_manager.set_theme(mode) {
        warn!("theme {mode:?} could not be loaded: {err}");
    }
    let available_themes = theme_manager.available_themes();
    let theme = theme_manager.current().config.clone();
    info!("Theme loaded");

    if let Err(err) = conn.flush() {
        warn!("Failed to flush Wayland connection: {}", err);
    }
    info!("Wayland connection flushed, entering event loop");

    let font = TextRenderer::new(&theme.fonts.ui, 13);
    crate::font_resolve::apply_theme_ui_font(&theme);
    // The bar and the small popups; it grows on demand. The full-screen
    // surfaces have pools of their own (surface_memory.rs).
    let pool = SlotPool::new(1024 * 1024 * 4, &shm)?;
    let launcher_apps = launcher::DesktopApp::load_system();

    let pinned_apps: Vec<panel::PinnedApp> = if niwoe_config.panel.pinned.is_empty() {
        default_pinned_apps()
    } else {
        niwoe_config
            .panel
            .pinned
            .iter()
            .map(|app| panel::PinnedApp {
                label: app.label.clone(),
                program: app.program.clone(),
                args: vec![],
                terminal: false,
                icon_name: app.icon.clone(),
            })
            .collect()
    };
    let icon_cache = assets::build_icon_cache(&theme, &pinned_apps);
    // No child process runs before the first frame: the bar starts with
    // empty snapshots and request_startup_snapshots fills them off-thread
    // (nmcli monitor's first event reads the network state).
    let network_controller = NetworkController::new();
    let printer_snapshot = crate::printers::PrinterSnapshot::unknown();
    let audio_snapshot = crate::audio::AudioSnapshot::unavailable();
    let audio_settled = false;
    let power_profile_init = None;
    let available_wallpapers = niwoe_config::NiwoeConfig::scan_wallpaper_dirs();
    let network_profiles = Vec::new();
    let system_info = crate::sysinfo::SystemInfo::gather();
    let (settings_refresh_tx, settings_refresh_rx) = std::sync::mpsc::channel();

    let commit_stats_enabled = flags::enabled("NIWOE_SHELL_COMMIT_STATS");
    let render_stats_enabled = flags::enabled("NIWOE_SHELL_RENDER_STATS");

    let mut shell = include!("init/shell_state.rs");
    commit::commit_initial_surfaces(&mut shell);
    Ok((shell, qh, conn))
}

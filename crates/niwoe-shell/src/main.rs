use smithay_client_toolkit::reexports::calloop::EventLoop;
use tracing_subscriber::EnvFilter;

mod audio;
mod audio_popup;
mod autostart;
mod bluetooth;
mod buffer;
mod context_menu;
mod control;
mod control_center;
mod cursor;
mod dbus_retry;
mod deck_mutation;
mod default_apps;
mod display_settings;
mod display_trial;
mod draw;
mod first_login;
mod font_resolve;
mod glass_card;
mod glass_kit;
mod guard;
mod hub_state;
mod hub_view;
mod icons;
mod idle;
mod input_settings;
mod instance;
mod launcher;
mod network;
mod network_popup;
mod network_watch;
mod niri_settings;
mod notification_view;
mod notifications;
mod panel;
mod panel_view;
mod popup_card;
mod power_profile;
mod printers;
mod process;
mod quick_settings_popup;
mod render_scratch;
mod session_env;
mod settings_refresh;
mod settings_view;
mod spawn;
mod status_notifier;
mod status_notifier_popup;
mod surface_memory;
mod sysinfo;
mod system_power;
mod theme_export;
mod ui;
mod updates;
mod users;
mod wake;
mod wallpaper_render;
mod wayland;
mod widget_action;
mod widget_traversal;
mod wifi_password_modal;
mod window_picker;
mod workspace_settings;
mod workspaces;

use panel::PinnedApp;

pub use draw::{Painter, TextRenderer};
pub use wayland::{ClickAction, ClickZone, Rect};
use wayland::{CommitReason, RepaintReason};

pub const PANEL_HEIGHT: u32 = niwoe_tokens::Panel::DEFAULT.height;
/// Floating island panel: gap below the island (toward the screen edge) and
/// horizontal inset on each side. The layer surface spans the full bottom
/// strip (PANEL_SURFACE_HEIGHT) but only the inset island is painted.
pub const PANEL_BOTTOM_GAP: u32 = niwoe_tokens::Panel::DEFAULT.bottom_gap;
pub const PANEL_SIDE_MARGIN: u32 = niwoe_tokens::Panel::DEFAULT.side_margin;
/// Space above the island so the panel can cast a soft shadow upward onto the
/// desktop (the island is positioned PANEL_TOP_SHADOW below the surface top).
pub const PANEL_TOP_SHADOW: u32 = niwoe_tokens::Panel::DEFAULT.top_shadow;
pub const PANEL_SURFACE_HEIGHT: u32 = niwoe_tokens::Panel::DEFAULT.surface_height();
pub const LAUNCHER_WIDTH: u32 = niwoe_tokens::Launcher::DEFAULT.width as u32;
pub const LAUNCHER_HEIGHT: u32 = niwoe_tokens::Launcher::DEFAULT.height as u32;
pub const CALENDAR_POPUP_WIDTH: u32 = niwoe_tokens::Calendar::DEFAULT.width as u32;
pub const CALENDAR_POPUP_HEIGHT: u32 = niwoe_tokens::Calendar::DEFAULT.height as u32;
pub const WORKSPACE_POPUP_WIDTH: u32 = niwoe_tokens::WorkspaceSwitcher::DEFAULT.width as u32;
pub const WORKSPACE_POPUP_HEIGHT: u32 = niwoe_tokens::WorkspaceSwitcher::DEFAULT.height as u32;
pub const NETWORK_POPUP_WIDTH: u32 = niwoe_tokens::QuickSettings::DEFAULT.width as u32;
// The quick-settings overview and network detail share one fixed layer surface.
pub const NETWORK_POPUP_HEIGHT: u32 = niwoe_tokens::QuickSettings::DEFAULT.height as u32;
pub const AUDIO_POPUP_WIDTH: u32 = 280;
/// Text size of the bar and the small popups.
pub const SHELL_FONT_PX: u32 = 13;
pub const AUDIO_POPUP_HEIGHT: u32 = 200;
pub const AUDIO_POPUP_RIGHT_MARGIN: i32 = 126;
/// Compact volume OSD shown (centred, bottom) when the volume keys are pressed
/// or while dragging the volume slider.
pub const VOLUME_OSD_WIDTH: u32 = 280;
pub const VOLUME_OSD_HEIGHT: u32 = 64;
/// How far above the panel the OSD floats, and how long it stays before fading.
pub const VOLUME_OSD_BOTTOM_MARGIN: i32 = 96;
pub const VOLUME_OSD_VISIBLE_MS: u64 = 1800;
pub const SNI_MENU_RIGHT_MARGIN: i32 = 8;
pub const SHELL_POPUP_BOTTOM_MARGIN: i32 = niwoe_tokens::Launcher::DEFAULT.panel_gap;
/// Padding around every tray popup that leaves space for the soft drop
/// shadow. Layer surfaces are sized `card + 2*PAD` and the card is drawn
/// at `(PAD, PAD)` inside; the popup's anchor-margin is reduced by PAD so
/// the visible card stays exactly where it was before shadows landed.
/// Transparent margin around a popup card: room for its drop shadow.
pub const POPUP_SHADOW_PAD: i32 = niwoe_tokens::Elevation::CARD.outer_extent();
/// Layer-shell already excludes the top panel; align the visible card below it.
pub const PANEL_POPUP_TOP_MARGIN: i32 = SHELL_POPUP_BOTTOM_MARGIN - POPUP_SHADOW_PAD;

/// Top and left margin of a popup surface whose card corner sits at
/// `(x, y)`. Negative near the screen edge: the shadow margin may hang
/// off-screen, the card stays where it was asked for.
pub const fn popup_margin_at(x: i32, y: i32) -> (i32, i32) {
    let x = if x < 0 { 0 } else { x };
    let y = if y < 0 { 0 } else { y };
    (y - POPUP_SHADOW_PAD, x - POPUP_SHADOW_PAD)
}

/// Layer-shell surface width that fits a card of `card_w` plus the shadow pad.
pub const fn popup_surface_w(card_w: u32) -> u32 {
    card_w + 2 * POPUP_SHADOW_PAD as u32
}
/// Layer-shell surface height that fits a card of `card_h` plus the shadow pad.
pub const fn popup_surface_h(card_h: u32) -> u32 {
    card_h + 2 * POPUP_SHADOW_PAD as u32
}
// The layer includes transparent shadow padding. Subtract that padding so the
// visible card edge aligns with the panel island's tokenized right edge.
pub const NETWORK_POPUP_RIGHT_MARGIN: i32 = PANEL_SIDE_MARGIN as i32 - POPUP_SHADOW_PAD;
pub const CALENDAR_POPUP_RIGHT_MARGIN: i32 = NETWORK_POPUP_RIGHT_MARGIN;
pub const WORKSPACE_POPUP_LEFT_MARGIN: i32 =
    PANEL_SIDE_MARGIN as i32 + niwoe_tokens::Panel::DEFAULT.control_width as i32 - POPUP_SHADOW_PAD;
/// The notification surface: as wide as a card, tall enough for the
/// history, below the right island (it avoids the bar's exclusive zone).
pub const NOTIFICATION_WIDTH: u32 = niwoe_tokens::Notifications::DEFAULT.width as u32;
pub const NOTIFICATION_HEIGHT: u32 = niwoe_tokens::Notifications::DEFAULT.surface_height() as u32;
pub const NOTIFICATION_TOP_MARGIN: i32 = niwoe_tokens::Notifications::DEFAULT.edge_gap;
pub const NOTIFICATION_RIGHT_MARGIN: i32 = niwoe_tokens::Notifications::DEFAULT.edge_gap;
pub const POWER_ARM_TIMEOUT_MS: u128 = 4000;

const DEFAULT_PINNED_PROGRAMS: [(&str, &str, &str); 3] = [
    ("Terminal", "foot", "utilities-terminal"),
    ("Browser", "chromium", "chromium"),
    ("Dateien", "nemo", "system-file-manager"),
];

pub(crate) fn default_pinned_apps() -> Vec<PinnedApp> {
    DEFAULT_PINNED_PROGRAMS
        .into_iter()
        .map(|(label, program, icon)| PinnedApp {
            label: label.to_string(),
            program: program.to_string(),
            args: vec![],
            terminal: false,
            icon_name: Some(icon.to_string()),
        })
        .collect()
}

fn install_panic_logger() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let backtrace = std::backtrace::Backtrace::capture();
        let payload = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "<unknown panic>".to_string());
        let loc = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "<unknown location>".to_string());
        let pid = std::process::id();
        let line = format!(
            "[{}] niwoe-shell panic pid={}\n  at: {}\n  msg: {}\n  trace: {:?}\n\n",
            chrono_now(),
            pid,
            loc,
            payload,
            backtrace
        );
        niwoe_sys::panic_log::append("shell-panic.log", &line);
        default_hook(info);
    }));
}

fn chrono_now() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("{}", secs)
}

fn main() -> std::process::ExitCode {
    let env_filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info"))
        .add_directive("usvg=error".parse().expect("static directive parses"));
    // A stdout that went away (a closed terminal) must not panic the shell.
    tracing_subscriber::fmt()
        .with_env_filter(env_filter)
        .with_writer(niwoe_sys::stdio::QuietStdout::default)
        .log_internal_errors(false)
        .init();

    install_panic_logger();
    if !niwoe_sys::heap::release_large_frees() {
        tracing::warn!("mallopt refused: freed wallpapers may stay resident");
    }
    // Before the guard: its restarted shells share this lock.
    let instance::Instance::First(_session_lock) = instance::take() else {
        return std::process::ExitCode::from(instance::ALREADY_RUNNING);
    };
    niwoe_guard::run("niwoe-shell", run_shell, guard::decide)
}

/// The shell itself, in the guard's child. Returns its exit code.
fn run_shell() -> u8 {
    match shell_loop() {
        Ok(()) => 0,
        Err(error) => {
            tracing::error!("shell ended: {error}");
            if compositor_gone() {
                tracing::info!("no Wayland compositor any more; not starting the shell again");
                guard::NO_COMPOSITOR
            } else {
                1
            }
        }
    }
}

/// Whether no compositor takes connections any more: niri has ended (the
/// session is over), so starting the shell again would only spin.
fn compositor_gone() -> bool {
    wayland_client::Connection::connect_to_env().is_err()
}

fn shell_loop() -> Result<(), Box<dyn std::error::Error>> {
    let mut event_loop = EventLoop::try_new()?;
    let (mut shell, qh, conn) = wayland::initialize(&mut event_loop)?;
    niwoe_guard::report();
    activate_user_session();
    niri_settings::sync_from_config(&niwoe_config::NiwoeConfig::load());
    niri_settings::write("environment", session_env::niri_kdl(session_env::vars()));
    shell.power.idle.install(event_loop.handle());
    shell
        .power
        .idle
        .set(shell.power.idle_timeout_secs, shell.power.lock_on_idle);
    theme_export::export_theme(&shell.theme, shell.cursor());
    if niwoe_guard::restarted() {
        tracing::warn!("shell restarted after a crash; autostart is not run again");
    } else {
        autostart::launch_autostart_apps();
    }

    control::insert_source(&mut event_loop, qh.clone());
    // A display preview an earlier shell left running goes back now.
    display_trial::restore_after_crash();
    wayland::niri::insert_niri_source(&mut event_loop, qh.clone());
    shell.install_tick(event_loop.handle(), qh.clone());
    network_watch::insert_source(&mut event_loop, qh.clone())?;
    insert_notifications_source(&mut event_loop, qh.clone())?;
    shell.tray.tx = insert_status_notifier_source(&mut event_loop, qh.clone())?;
    wake::insert_source(&mut event_loop, qh.clone())?;
    shell.request_startup_snapshots();

    while !shell.exit {
        event_loop.dispatch(None, &mut shell)?;
        // After a protocol error niri has dropped the connection; the shell
        // would keep running without a bar. End it instead.
        if let Some(error) = conn.protocol_error() {
            tracing::error!("Wayland protocol error, ending the shell: {error}");
            return Err(error.into());
        }
        shell.restore_surfaces(&qh);
    }

    Ok(())
}

/// Hand the Wayland session environment to D-Bus activation, so services
/// it starts on demand (xdg-desktop-portal, notification clients) find the
/// display and read NIWOE's GTK settings (see `session_env`). Void runs
/// runit and elogind, with no systemd --user manager, so this is the only
/// step. Best-effort: without the tool nothing happens.
fn activate_user_session() {
    const VARS: &[&str] = &["WAYLAND_DISPLAY", "XDG_CURRENT_DESKTOP", "XDG_SESSION_TYPE"];
    let mut command = std::process::Command::new("dbus-update-activation-environment");
    command
        .args(VARS)
        .args(session_env::assignments(session_env::vars()));
    // A wedged bus must not keep the bar from appearing.
    if process::output_with_timeout(&mut command, std::time::Duration::from_secs(5)).is_none() {
        tracing::warn!("dbus-update-activation-environment did not run or timed out");
    }
}

pub(crate) fn redraw_after_ipc(
    shell: &mut wayland::NiwoeShell,
    qh: &wayland_client::QueueHandle<wayland::NiwoeShell>,
) {
    if shell.audio.osd_pending {
        shell.show_volume_osd(qh);
        shell.audio.osd_pending = false;
    }
    shell.draw_panel(qh, RepaintReason::Ipc);
    if shell.launcher.state.open {
        shell.draw_launcher(qh, RepaintReason::Ipc);
    } else if shell.launcher.dirty {
        shell.unmap_launcher(CommitReason::EventLoopTick);
        shell.launcher.dirty = false;
    }
    if shell.calendar.open {
        shell.draw_calendar_popup(qh, RepaintReason::Ipc);
    }
    if shell.workspace_popup.open {
        shell.draw_workspace_popup(qh, RepaintReason::Ipc);
    }
    if shell.shared_popup.is_network() {
        shell.draw_network_popup(qh, RepaintReason::Ipc);
    }
    if shell.shared_popup.is_audio() {
        shell.draw_audio_popup(qh, RepaintReason::Ipc);
    }
    if shell.desktop_menu.open {
        shell.draw_desktop_menu(qh, RepaintReason::Ipc);
    }
}

fn insert_status_notifier_source(
    event_loop: &mut EventLoop<'_, wayland::NiwoeShell>,
    qh: wayland_client::QueueHandle<wayland::NiwoeShell>,
) -> Result<
    Option<smithay_client_toolkit::reexports::calloop::channel::Sender<status_notifier::DbusEvent>>,
    Box<dyn std::error::Error>,
> {
    let source = match status_notifier::spawn() {
        Ok(source) => source,
        Err(e) => {
            tracing::warn!(error = %e, "status-notifier: failed to spawn dbus thread");
            return Ok(None);
        }
    };
    let tx = source.tx.clone();
    event_loop
        .handle()
        .insert_source(source.rx, move |event, _, shell| {
            use smithay_client_toolkit::reexports::calloop::channel::Event as ChEvent;
            match event {
                ChEvent::Msg(status_notifier::DbusEvent::ItemsChanged(items)) => {
                    tracing::info!(count = items.len(), "status-notifier: items changed");
                    panel_view::warm_status_notifier_icons(&mut shell.icon_cache, &items);
                    shell.tray.items = items;
                    shell.close_orphaned_status_notifier_menu();
                    shell.draw_panel(&qh, wayland::RepaintReason::Ipc);
                }
                ChEvent::Msg(status_notifier::DbusEvent::MenuLayout(menu_state)) => {
                    tracing::info!(
                        service = %menu_state.service,
                        menu_path = %menu_state.menu_path,
                        x = menu_state.point.x,
                        y = menu_state.point.y,
                        visible_items = menu_state.menu.visible_item_count(),
                        actionable_items = menu_state.menu.actionable_item_count(),
                        "status-notifier: dbusmenu layout ready for shell"
                    );
                    shell.open_status_notifier_menu(&qh, menu_state);
                }
                ChEvent::Closed => {
                    tracing::warn!("status-notifier: dbus channel closed");
                }
            }
        })?;
    Ok(Some(tx))
}

/// Spawn the freedesktop notification daemon dbus thread and register
/// its calloop channel with the shell event loop. Best-effort: if the
/// daemon fails to start we log and continue — the panel + launcher
/// still work without notifications.
fn insert_notifications_source(
    event_loop: &mut EventLoop<'_, wayland::NiwoeShell>,
    qh: wayland_client::QueueHandle<wayland::NiwoeShell>,
) -> Result<(), Box<dyn std::error::Error>> {
    let rx = match notifications::spawn() {
        Ok(rx) => rx,
        Err(e) => {
            tracing::warn!(error = %e, "notifications: failed to spawn dbus thread");
            return Ok(());
        }
    };
    event_loop
        .handle()
        .insert_source(rx, move |event, _, shell| {
            use smithay_client_toolkit::reexports::calloop::channel::Event as ChEvent;
            match event {
                ChEvent::Msg(notifications::DbusEvent::Notify(n)) => {
                    tracing::info!(
                        id = n.id,
                        app_len = n.app.len(),
                        title_len = n.title.len(),
                        body_len = n.body.len(),
                        urgency = ?n.urgency,
                        "notifications: incoming"
                    );
                    shell.notification_arrived(&qh, n);
                }
                ChEvent::Msg(notifications::DbusEvent::Close(id)) => {
                    tracing::info!(id, "notifications: close request");
                    shell.notification_closed(&qh, id);
                }
                ChEvent::Closed => {
                    tracing::warn!("notifications: dbus channel closed");
                }
            }
        })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{default_pinned_apps, NETWORK_POPUP_RIGHT_MARGIN, WORKSPACE_POPUP_LEFT_MARGIN};

    #[test]
    fn workspace_and_quick_settings_align_below_their_panel_groups() {
        let side = super::PANEL_SIDE_MARGIN as i32;
        assert_eq!(
            WORKSPACE_POPUP_LEFT_MARGIN + super::POPUP_SHADOW_PAD,
            side + niwoe_tokens::Panel::DEFAULT.control_width as i32
        );
        // The quick settings card ends where the right island ends.
        assert_eq!(NETWORK_POPUP_RIGHT_MARGIN + super::POPUP_SHADOW_PAD, side);
    }

    #[test]
    fn default_pinned_apps_contains_expected_entries() {
        let pinned = default_pinned_apps();
        assert_eq!(pinned.len(), 3);
        assert_eq!(pinned[0].label, "Terminal");
        assert_eq!(pinned[0].icon_name.as_deref(), Some("utilities-terminal"));
        assert_eq!(pinned[1].label, "Browser");
        assert_eq!(pinned[2].label, "Dateien");
        assert_eq!(pinned[2].icon_name.as_deref(), Some("system-file-manager"));

        assert_eq!(
            pinned
                .iter()
                .map(|app| app.program.as_str())
                .collect::<Vec<_>>(),
            ["foot", "chromium", "nemo"]
        );
    }
}

use niwoe_i18n::mark;
use smithay_client_toolkit::reexports::calloop::EventLoop;
use tracing_subscriber::EnvFilter;

mod audio;
mod audio_popup;
mod autostart;
mod backup;
mod bar_place;
mod bluetooth;
mod bluetooth_watch;
mod buffer;
mod capture;
mod card_parts;
mod clipboard;
mod clock_settings;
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
mod flathub;
mod font_resolve;
mod glass_card;
mod glass_kit;
mod guard;
mod hub_state;
mod hub_view;
use niwoe_icons as icons;
mod access_settings;
mod idle;
mod input_settings;
mod instance;
mod keycaps;
mod launcher;
mod login_look;
mod menu_card;
mod mirror;
mod network;
mod network_watch;
mod niri_settings;
mod notification_parts;
mod notification_view;
mod notifications;
mod open_with;
mod output_layout;
mod output_scale;
mod panel;
mod panel_view;
mod popup_card;
mod power_profile;
mod printers;
mod process;
mod render_scratch;
mod restart_required;
mod session_env;
mod session_menu;
mod settings_refresh;
mod settings_view;
mod shortcuts;
mod side_panel;
#[cfg(test)]
mod small_cards_tests;
mod spawn;
mod start_menu;
mod start_view;
mod status_notifier;
mod status_notifier_icon;
mod status_notifier_popup;
mod store;
mod store_view;
mod surface_memory;
mod sysinfo;
mod system_power;
mod task_preview;
mod tasks;
mod theme_export;
mod ui;
mod ui_zoom;
mod updates;
mod users;
mod volume_osd;
mod wake;
mod wallpaper_render;
mod way;
mod wayland;
mod welcome_view;
mod widget_action;
mod widget_traversal;
mod wifi_password_modal;
mod window_picker;
mod workspace_settings;
mod workspaces;

use default_apps::DefaultAppCategory;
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
pub const NETWORK_POPUP_HEIGHT: u32 = niwoe_tokens::QuickSettings::DEFAULT.height as u32;
pub const AUDIO_POPUP_WIDTH: u32 = niwoe_tokens::Popup::DEFAULT.audio_width as u32;
/// Text size of the bar and the small popups.
pub const SHELL_FONT_PX: u32 = niwoe_tokens::Typography::DEFAULT.body_size as u32;
pub const AUDIO_POPUP_HEIGHT: u32 = niwoe_tokens::Popup::DEFAULT.audio_height as u32;
pub const AUDIO_POPUP_RIGHT_MARGIN: i32 = niwoe_tokens::Popup::DEFAULT.audio_right;
/// The display of the volume or a power profile, over the lower edge.
pub const VOLUME_OSD_WIDTH: u32 = niwoe_tokens::Osd::DEFAULT.width as u32;
pub const VOLUME_OSD_HEIGHT: u32 = niwoe_tokens::Osd::DEFAULT.height as u32;
pub const VOLUME_OSD_BOTTOM_MARGIN: i32 = niwoe_tokens::Osd::DEFAULT.bottom_gap - POPUP_SHADOW_PAD;
pub const VOLUME_OSD_VISIBLE_MS: u64 = niwoe_tokens::Osd::DEFAULT.visible_ms;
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

/// The Hub's tiles when the user pinned nothing: the terminal, then the
/// default browser and file manager (`default_apps`, as Super+B and Super+E).
const DEFAULT_PINNED: [(&str, Option<DefaultAppCategory>, &str); 3] = [
    // The terminal NIWOE starts (`launcher::terminal_program`): `$TERMINAL` or kitty.
    (mark!("Terminal"), None, "utilities-terminal"),
    (
        mark!("Browser"),
        Some(DefaultAppCategory::WebBrowser),
        "web-browser",
    ),
    (
        mark!("Files"),
        Some(DefaultAppCategory::FileManager),
        "system-file-manager",
    ),
];

/// The default tiles for the installed `apps`. A browser or file manager
/// that is not installed keeps its tile with no program; a click then says
/// "Programm fehlt".
pub(crate) fn default_pinned_apps(apps: &[launcher::DesktopApp]) -> Vec<PinnedApp> {
    pinned_from_defaults(|category| default_apps::installed_default(category, apps))
}

fn pinned_from_defaults<'a>(
    installed: impl Fn(DefaultAppCategory) -> Option<&'a launcher::DesktopApp>,
) -> Vec<PinnedApp> {
    DEFAULT_PINNED
        .into_iter()
        .map(|(label, category, icon)| {
            let (program, args, icon) = match category {
                None => (
                    launcher::terminal_program().unwrap_or_else(|| launcher::TERMINAL.to_string()),
                    Vec::new(),
                    icon.to_string(),
                ),
                Some(category) => match installed(category) {
                    Some(app) => (
                        app.program.clone(),
                        app.args.clone(),
                        app.icon_name.clone().unwrap_or_else(|| icon.to_string()),
                    ),
                    None => (String::new(), Vec::new(), icon.to_string()),
                },
            };
            PinnedApp {
                label: niwoe_i18n::tr(label).to_string(),
                program,
                args,
                terminal: false,
                icon_name: Some(icon),
            }
        })
        .collect()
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

    niwoe_sys::panic_log::install("niwoe-shell", "shell-panic.log");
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

/// `niwoe-session` went on with niri since NIWOE's own compositor did not
/// start: the user should know, or it would stay unnoticed.
fn tell_fallback(
    shell: &mut wayland::NiwoeShell,
    qh: &wayland_client::QueueHandle<wayland::NiwoeShell>,
) {
    if std::env::var_os("NIWOE_FALLBACK").is_none() {
        return;
    }
    let file = "~/.local/state/niwoe/compositor.log";
    let text = niwoe_i18n::t!("NIWOE's own compositor did not start. Everything works, windows behave a little differently. Its log: {file}", file = file);
    shell.shell_notice(qh, (niwoe_i18n::t!("NIWOE started with niri"), &text));
}

fn shell_loop() -> Result<(), Box<dyn std::error::Error>> {
    let mut event_loop = EventLoop::try_new()?;
    let (mut shell, qh, conn) = wayland::initialize(&mut event_loop)?;
    niwoe_guard::report();
    activate_user_session();
    niri_settings::sync_from_config(&niwoe_config::NiwoeConfig::load());
    niri_settings::sync_appearance(&shell.theme);
    niri_settings::write("environment", session_env::niri_kdl(session_env::vars()));
    shell.mirrors.install(event_loop.handle());
    shell.sync_outputs_kdl();
    shell.power.idle.install(event_loop.handle());
    shell.capture.install(event_loop.handle(), qh.clone());
    shell
        .power
        .idle
        .set(shell.power.idle_timeout_secs, shell.power.lock_on_idle);
    theme_export::export_theme(&shell.theme, shell.cursor());
    shell.export_terminal();
    if niwoe_guard::restarted() {
        tracing::warn!("shell restarted after a crash; autostart is not run again");
    } else {
        autostart::launch_autostart_apps();
        tell_fallback(&mut shell, &qh);
    }

    control::insert_source(&mut event_loop, qh.clone());
    // A display preview an earlier shell left running goes back now.
    display_trial::restore_after_crash();
    wayland::niri::insert_niri_source(&mut event_loop, qh.clone());
    shell.install_tick(event_loop.handle(), qh.clone());
    network_watch::insert_source(&mut event_loop, qh.clone())?;
    shell.notifications.link = insert_notifications_source(&mut event_loop, qh.clone())?;
    shell.tray.tx = insert_status_notifier_source(&mut event_loop, qh.clone())?;
    wake::insert_source(&mut event_loop, qh.clone())?;
    bluetooth_watch::start();
    audio::watch::start();
    shell.request_startup_snapshots();

    while !shell.exit {
        event_loop.dispatch(None, &mut shell)?;
        // After a protocol error niri has dropped the connection; the shell
        // would keep running without a bar. End it instead.
        if let Some(error) = conn.protocol_error() {
            tracing::error!("Wayland protocol error, ending the shell: {error}");
            return Err(error.into());
        }
        shell.restore_screens();
        shell.open_due_hub();
        shell.sync_catchers();
    }

    Ok(())
}

/// Hand the Wayland session environment to D-Bus activation, so services
/// it starts on demand (xdg-desktop-portal, notification clients) find the
/// display and read NIWOE's GTK settings (see `session_env`). On
/// Void (runit, elogind) there is no systemd --user manager and this is the
/// only step. Best-effort: without the tool nothing happens.
fn activate_user_session() {
    // XDG_CURRENT_DESKTOP comes with the session's own variables.
    const VARS: &[&str] = &["WAYLAND_DISPLAY", "XDG_SESSION_TYPE"];
    let mut command = std::process::Command::new("dbus-update-activation-environment");
    // Programs started by the user's systemd need it too.
    if niwoe_sys::local_time::on_systemd() {
        command.arg("--systemd");
    }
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
    shell.tend_preview();
    if shell.launcher.state.open {
        shell.draw_launcher(qh, RepaintReason::Ipc);
    } else if shell.launcher.dirty {
        shell.unmap_launcher(CommitReason::EventLoopTick);
        shell.launcher.dirty = false;
    }
    if shell.page_shows_niri() {
        shell.draw_settings(qh, RepaintReason::Ipc);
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
) -> Result<Option<notifications::Link>, Box<dyn std::error::Error>> {
    let (rx, link) = match notifications::spawn() {
        Ok(spawned) => spawned,
        Err(e) => {
            tracing::warn!(error = %e, "notifications: failed to spawn dbus thread");
            return Ok(None);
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
    Ok(Some(link))
}

#[cfg(test)]
mod tests {
    use super::{pinned_from_defaults, NETWORK_POPUP_RIGHT_MARGIN, WORKSPACE_POPUP_LEFT_MARGIN};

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
    fn default_pinned_apps_follow_the_installed_defaults() {
        let app = |id: &str, exec: &str, icon: &str| {
            let raw = format!(
                "[Desktop Entry]\nType=Application\nName={id}\nExec={exec} %u\nIcon={icon}\n"
            );
            let mut app = crate::launcher::DesktopApp::parse(&raw).unwrap();
            app.desktop_id = format!("{id}.desktop");
            app
        };
        let apps = [
            app("chromium", "chromium", "chromium"),
            app("firefox", "/usr/lib/firefox/firefox", "firefox"),
            app("thunar", "thunar", "org.xfce.thunar"),
        ];
        // As without a mimeapps.list: the first installed of each list.
        let pinned = pinned_from_defaults(|category| {
            category
                .preferred_desktop_ids()
                .iter()
                .find_map(|id| apps.iter().find(|app| app.desktop_id == *id))
        });
        assert_eq!(pinned.len(), 3);
        assert_eq!(pinned[0].label, "Terminal");
        assert_eq!(pinned[0].icon_name.as_deref(), Some("utilities-terminal"));
        assert!(!pinned[0].program.is_empty());
        // Firefox comes before Chromium in the browser list.
        assert_eq!(pinned[1].label, "Browser");
        assert_eq!(pinned[1].program, "/usr/lib/firefox/firefox");
        assert_eq!(pinned[1].icon_name.as_deref(), Some("firefox"));
        assert_eq!(pinned[2].label, "Dateien");
        assert_eq!(pinned[2].program, "thunar");
        assert_eq!(pinned[2].icon_name.as_deref(), Some("org.xfce.thunar"));

        // Nothing installed: the tiles stay, without a program.
        let none = pinned_from_defaults(|_| None);
        assert_eq!(none[1].program, "");
        assert_eq!(none[1].icon_name.as_deref(), Some("web-browser"));
        assert_eq!(none[2].icon_name.as_deref(), Some("system-file-manager"));
    }
}

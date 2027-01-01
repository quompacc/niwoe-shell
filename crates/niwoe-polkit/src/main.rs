// niwoe-polkit-agent — polkit authentication agent for the NIWOE
// desktop. Long-lived daemon, registers with polkitd at startup,
// presents a layer-shell popup whenever a privileged action needs
// auth, runs PAM in a worker thread, and reports the result back.

mod ask;
mod auth;
mod dbus;
mod details;
mod exchange;
mod pinentry;
mod prompter;
mod singleton;
mod ui;
mod wayland;
mod wording;

use niwoe_config::{NiwoeConfig, ThemeManager};
use smithay_client_toolkit::reexports::calloop::{
    channel::{channel as cchannel, Channel, Event as ChannelEvent},
    EventLoop,
};
use smithay_client_toolkit::reexports::calloop_wayland_source::WaylandSource;
use tracing::{info, warn};
use tracing_subscriber::EnvFilter;

use crate::wayland::{AppState, PamResult};

type Failure = Box<dyn std::error::Error>;

fn main() -> Result<(), Failure> {
    // Passwords are typed here.
    if let Err(error) = niwoe_sys::limits::keep_to_itself() {
        eprintln!("niwoe-polkit-agent: {error}");
    }
    let called = std::env::args_os().next().unwrap_or_default();
    if std::path::Path::new(&called).ends_with("niwoe-pinentry") {
        // Without a word on stdout: gpg-agent reads there.
        let shown = dialogs(|| Ok(pinentry::listen()));
        if shown.is_err() {
            pinentry::give_way();
        }
        return Ok(());
    }
    let env_filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    // A stdout that went away (a closed terminal) must not panic the agent.
    tracing_subscriber::fmt()
        .with_env_filter(env_filter)
        .with_writer(niwoe_sys::stdio::QuietStdout::default)
        .log_internal_errors(false)
        .init();
    niwoe_sys::panic_log::install_silent("niwoe-polkit-agent", "polkit-panic.log");
    let Some(_agent_lock) = singleton::acquire()? else {
        info!("NIWOE Polkit agent is already running; leaving it registered");
        return Ok(());
    };

    let Some(session_id) = std::env::var("XDG_SESSION_ID")
        .ok()
        .filter(|value| !value.is_empty())
    else {
        return Err("XDG_SESSION_ID is not set (no elogind session?)".into());
    };
    let locale = std::env::var("LANG").unwrap_or_else(|_| "en_US.UTF-8".to_string());

    info!(
        session_id = %session_id,
        locale = %locale,
        "niwoe-polkit-agent starting"
    );

    dialogs(|| {
        let (tx, rx) = dbus::spawn(session_id, locale)?;
        prompter::spawn(tx);
        Ok(rx)
    })
}

/// Shows the dialog for everything that comes out of what `start` returns.
/// `start` is called once the screen is there.
fn dialogs(
    start: impl FnOnce() -> Result<Channel<dbus::DbusEvent>, Failure>,
) -> Result<(), Failure> {
    // Pull the active theme from ~/.config/niwoe/config.toml. If the
    // user switches themes at runtime, the agent keeps the old palette
    // until restart — fine for v1, the dbus thread can later observe
    // config changes and trigger a re-render.
    //
    // ThemeManager::new() loads the literal "default" theme by name;
    // the user's configured choice lives in NiwoeConfig.general.theme.
    // Apply it explicitly, same dance as niwoe-shell/init.rs.
    let niwoe_config = NiwoeConfig::load();
    niwoe_config.apply();
    let mut theme_manager = ThemeManager::new().for_access(niwoe_config.general.access);
    if !niwoe_config.general.theme.is_empty()
        && niwoe_config.general.theme != theme_manager.current().name
    {
        if let Err(err) = theme_manager.set_theme(&niwoe_config.general.theme) {
            warn!(
                "failed to load configured theme {:?}: {} (using built-in default)",
                niwoe_config.general.theme, err
            );
        }
    }
    let theme = theme_manager.current().config.clone();
    info!(theme = %theme_manager.current().name, "theme loaded");
    // The UI face (Inter) like the shell and the lock; the agent lives for
    // the whole session, so it loads once here. Without it the built-in
    // face draws.
    if !niwoe_scene::fonts::load(&theme.fonts.ui) {
        warn!(font = %theme.fonts.ui, "UI font not found; using the built-in face");
    }

    // PAM worker threads send their results back via this channel.
    let (pam_tx, pam_rx) = cchannel::<PamResult>();

    // Wayland setup. AppState holds the wayland globals (filled in by the
    // registry callback) plus all UI state.
    let (conn, mut event_queue) = wayland::connect()?;
    let qh = event_queue.handle();
    let mut state = AppState::new(theme, pam_tx);
    event_queue.roundtrip(&mut state)?;
    event_queue.roundtrip(&mut state)?;
    state.ensure_required_globals()?;

    let mut event_loop: EventLoop<'static, AppState> = EventLoop::try_new()?;
    let loop_handle = event_loop.handle();

    WaylandSource::new(conn, event_queue)
        .insert(loop_handle.clone())
        .map_err(|e| format!("calloop wayland source: {e}"))?;

    let dbus_rx = start()?;
    let qh_dbus = qh.clone();
    loop_handle
        .insert_source(dbus_rx, move |ev, _, state| {
            if let ChannelEvent::Msg(msg) = ev {
                match msg {
                    dbus::DbusEvent::BeginAuth(req) => state.on_auth_request(req, &qh_dbus),
                    dbus::DbusEvent::Ask(question) => state.on_question(question, &qh_dbus),
                    dbus::DbusEvent::Cancel { cookie } => {
                        state.on_cancel_from_polkit(cookie, &qh_dbus)
                    }
                }
            }
        })
        .map_err(|e| format!("calloop dbus source: {e:?}"))?;

    let qh_pam = qh.clone();
    loop_handle
        .insert_source(pam_rx, move |ev, _, state| {
            if let ChannelEvent::Msg(result) = ev {
                state.on_pam_result(result, &qh_pam);
                state.draw(&qh_pam);
            }
        })
        .map_err(|e| format!("calloop pam source: {e:?}"))?;

    info!("niwoe-polkit-agent event loop ready");
    while state.running {
        // Block until an event arrives: Wayland, D-Bus or a PAM result.
        // Nothing here needs a periodic wakeup.
        event_loop.dispatch(None, &mut state)?;
    }
    Ok(())
}

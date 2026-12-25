//! xdg-desktop-portal-niwoe – the NIWOE portal backend.
//!
//! xdg-desktop-portal hands file dialogs (FileChooser) and "Öffnen mit"
//! (AppChooser) to this process when `niri-portals.conf` names `niwoe`.
//! D-Bus starts it on the session bus as the user, without any privilege;
//! it ends a minute after the last dialog closed. A crash ends only the
//! dialog: the frontend reports an error to the app, the app keeps running.
//! Plan: `~/Projekte/niwoe-entwuerfe/dateidialog/PLAN.md`.
//!
//! Two threads: the D-Bus side (`dbus.rs`, tokio) and the window side on
//! the main thread (calloop), joined by a channel of [`portal::ToUi`].

mod activity;
mod dbus;
use niwoe_folder as files;
mod portal;
mod remember;
mod ui;

use smithay_client_toolkit::reexports::calloop::{
    channel::{channel, Event},
    EventLoop,
};

use portal::ToUi;

const LOG_FILE: &str = "portal.log";

fn main() {
    init_logging();
    niwoe_sys::panic_log::install("xdg-desktop-portal-niwoe", "portal-panic.log");
    let (to_ui, from_dbus) = channel::<ToUi>();
    let activity = std::sync::Arc::new(activity::Activity::default());
    let calls = activity.clone();
    let dbus = std::thread::Builder::new()
        .name("portal-dbus".into())
        .spawn(move || dbus::run(to_ui, calls));
    if let Err(e) = dbus {
        tracing::error!("D-Bus thread: {e}");
        std::process::exit(1);
    }
    let mut event_loop: EventLoop<'static, ui::Ui> = match EventLoop::try_new() {
        Ok(event_loop) => event_loop,
        Err(e) => {
            tracing::error!("event loop: {e}");
            std::process::exit(1);
        }
    };
    let inserted = event_loop
        .handle()
        .insert_source(from_dbus, |event, _, ui| match event {
            Event::Msg(message) => ui.handle(message),
            Event::Closed => ui.handle(ToUi::Quit),
        });
    if let Err(e) = inserted {
        tracing::error!("event loop: {e}");
        std::process::exit(1);
    }
    let mut ui = ui::Ui::new(event_loop.handle(), activity);
    // Sleeps until a request or a Wayland event arrives; nothing polls.
    while ui.running {
        if let Err(e) = event_loop.dispatch(None, &mut ui) {
            tracing::error!("event loop: {e}");
            break;
        }
    }
}

/// Log to `~/.local/state/niwoe/portal.log` (D-Bus activation leaves the
/// output of a service wherever the bus daemon's goes).
fn init_logging() {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    let builder = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_ansi(false)
        .log_internal_errors(false);
    match niwoe_sys::panic_log::open_private(LOG_FILE) {
        Some(file) => {
            if file
                .metadata()
                .is_ok_and(|m| m.len() > niwoe_sys::stdio::MAX_LOG_LEN)
            {
                let _ = file.set_len(0);
            }
            builder.with_writer(std::sync::Mutex::new(file)).init();
        }
        None => builder
            .with_writer(niwoe_sys::stdio::QuietStdout::default)
            .init(),
    }
}

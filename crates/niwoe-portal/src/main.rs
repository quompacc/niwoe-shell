//! xdg-desktop-portal-niwoe – the NIWOE portal backend.
//!
//! xdg-desktop-portal hands "Öffnen mit" (AppChooser) to this process when
//! `niri-portals.conf` names `niwoe`; it offers the store's programs when
//! none fits. File dialogs it passes on to GNOME's file manager.
//! D-Bus starts it on the session bus as the user, without any privilege;
//! it ends a minute after the last dialog closed. A crash ends only the
//! dialog: the frontend reports an error to the app, the app keeps running.
//!
//! Two threads: the D-Bus side (`dbus.rs`, tokio) and the window side on
//! the main thread (calloop), joined by a channel of [`portal::ToUi`].

mod activity;
mod choices;
mod dbus;
mod files;
mod icons;
mod install;
mod portal;
mod remember;
mod ui;
mod worker;

use smithay_client_toolkit::reexports::calloop::{
    channel::{channel, Event},
    EventLoop,
};

use portal::ToUi;

fn main() {
    niwoe_client::start::log("portal.log");
    niwoe_sys::panic_log::install("xdg-desktop-portal-niwoe", "portal-panic.log");
    let (to_ui, from_dbus) = channel::<ToUi>();
    let activity = std::sync::Arc::new(activity::Activity::default());
    let dbus = std::thread::Builder::new()
        .name("portal-dbus".into())
        .spawn(move || dbus::run(to_ui, activity));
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
    let mut ui = ui::Ui::new(event_loop.handle());
    // Sleeps until a request or a Wayland event arrives; nothing polls.
    while ui.running {
        if let Err(e) = event_loop.dispatch(None, &mut ui) {
            tracing::error!("event loop: {e}");
            break;
        }
    }
}

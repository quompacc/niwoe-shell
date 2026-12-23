//! niwoe-viewer – NIWOE's image viewer. `niwoe-viewer FILE...` shows a
//! picture as a floating window without a frame; the arrows step through
//! its folder. Without a file it opens the user's pictures. Docs: `docs/bildvorschau.md`.

mod actions;
mod app;
mod controls;
mod convert;
mod decode;
mod folder;
mod keys;
mod paint;
mod pointer;
mod raster;
mod surface;
mod view;
mod wl;
mod worker;

use std::path::PathBuf;

use smithay_client_toolkit::reexports::calloop::channel::{channel, Event};
use smithay_client_toolkit::reexports::calloop::EventLoop;
use smithay_client_toolkit::reexports::calloop_wayland_source::WaylandSource;

const LOG_FILE: &str = "viewer.log";

fn main() {
    let mut files: Vec<PathBuf> = std::env::args_os()
        .skip(1)
        .filter(|a| a != "--")
        .map(folder::argument)
        .collect();
    if files.is_empty() {
        files.push(folder::pictures());
    }
    init_logging();
    niwoe_sys::panic_log::install("niwoe-viewer", "viewer-panic.log");
    if let Err(e) = run(files) {
        tracing::error!("{e}");
        eprintln!("niwoe-viewer: {e}");
        std::process::exit(1);
    }
}

fn run(files: Vec<PathBuf>) -> Result<(), String> {
    let config = niwoe_config::NiwoeConfig::load();
    config.apply_language();
    let look = {
        let general = &config.general;
        let (style, font) = niwoe_scene::Style::load_with_font(&general.theme, general.access);
        niwoe_scene::fonts::load(&font);
        let square = general.layout == niwoe_config::DesktopLayout::Compact;
        (style, square)
    };
    let mut event_loop: EventLoop<'static, app::App> =
        EventLoop::try_new().map_err(|e| format!("event loop: {e}"))?;
    let handle = event_loop.handle();
    let (done, results) = channel();
    let worker = worker::Worker::spawn(done).map_err(|e| format!("thread: {e}"))?;
    handle
        .insert_source(results, |event, _, app: &mut app::App| {
            if let Event::Msg(done) = event {
                app.done(done);
            }
        })
        .map_err(|e| format!("event loop: {e}"))?;
    let (wl, queue) = wl::Wl::connect()?;
    let conn = wl.conn.clone();
    let mut app = app::App::new(handle.clone(), wl, worker, look, files);
    WaylandSource::new(conn, queue)
        .insert(handle)
        .map_err(|e| format!("event source: {e}"))?;
    // Sleeps until something happens; the source flushes before it does.
    while app.running {
        event_loop
            .dispatch(None, &mut app)
            .map_err(|e| format!("event loop: {e}"))?;
    }
    Ok(())
}

/// Log to `~/.local/state/niwoe/viewer.log`.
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

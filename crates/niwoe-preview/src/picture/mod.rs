//! The preview's window for pictures. Unlike the other windows it is the
//! picture itself: the compositor scales it, nothing is drawn while it is
//! moved, resized or zoomed. The arrows step through its folder. Docs:
//! `docs/bildvorschau.md`.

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

use std::path::{Path, PathBuf};

use smithay_client_toolkit::reexports::calloop::channel::{channel, Event};
use smithay_client_toolkit::reexports::calloop::EventLoop;
use smithay_client_toolkit::reexports::calloop_wayland_source::WaylandSource;

use crate::faces::Faces;

/// `path` belongs in this window: a picture by its content or its name, or
/// a folder of pictures.
pub fn is(path: &Path) -> bool {
    path.is_dir() || folder::is_picture(path) || decode::is(path)
}

/// Where the user's newest picture lies.
pub fn newest() -> PathBuf {
    folder::pictures()
}

pub fn run(files: Vec<PathBuf>) -> Result<(), String> {
    let config = niwoe_config::NiwoeConfig::load();
    config.apply();
    let general = &config.general;
    let (style, font) = niwoe_scene::Style::load_with_font(&general.theme, general.access);
    niwoe_scene::fonts::load(&font);
    let faces = Faces::load(&font).ok_or("no font")?;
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
    let mut app = app::App::new(handle.clone(), wl, worker, (style, faces), files);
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

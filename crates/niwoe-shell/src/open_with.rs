//! "Öffnen mit" for a file the shell cannot open (a notice's file without
//! a program for its type): the portal's `OpenFile` with `ask`, which
//! shows NIWOE's chooser (board 07) with the way to the store. The call
//! runs on a short thread; only a failure comes back to the event loop.

use std::os::fd::AsFd;
use std::path::PathBuf;

use smithay_client_toolkit::reexports::calloop::channel::{channel, Event};
use smithay_client_toolkit::reexports::calloop::LoopHandle;
use zbus::zvariant::{Fd, Value};

use crate::wayland::NiwoeShell;

/// Ask the portal to choose a program for `file`; `failed` runs on the
/// event loop when the portal cannot be asked. False: nothing started.
pub(crate) fn ask(
    handle: &LoopHandle<'static, NiwoeShell>,
    file: PathBuf,
    failed: impl FnOnce(&mut NiwoeShell) + 'static,
) -> bool {
    let (tx, rx) = channel::<String>();
    let mut failed = Some(failed);
    let inserted = handle.insert_source(rx, move |event, _, shell| {
        if let Event::Msg(error) = event {
            tracing::warn!("Öffnen mit: {error}");
            if let Some(failed) = failed.take() {
                failed(shell);
            }
        }
    });
    if inserted.is_err() {
        return false;
    }
    std::thread::Builder::new()
        .name("open-with".into())
        .spawn(move || {
            if let Err(error) = call(&file) {
                let _ = tx.send(error);
            }
        })
        .is_ok()
}

fn call(file: &std::path::Path) -> Result<(), String> {
    let opened = std::fs::File::open(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    runtime.block_on(async {
        let conn = zbus::Connection::session()
            .await
            .map_err(|e| e.to_string())?;
        let mut options = std::collections::HashMap::<&str, Value<'_>>::new();
        options.insert("ask", Value::from(true));
        conn.call_method(
            Some("org.freedesktop.portal.Desktop"),
            "/org/freedesktop/portal/desktop",
            Some("org.freedesktop.portal.OpenURI"),
            "OpenFile",
            &("", Fd::from(opened.as_fd()), options),
        )
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
    })
}

//! Questions for NIWOE's own dialogs, asked over the portal on a thread:
//! a folder to copy to, a program to open a file with.

use std::collections::HashMap;
use std::os::fd::AsFd;
use std::path::{Path, PathBuf};

use niwoe_client::dialog::{self, block_on, PATH, PORTAL};
use niwoe_i18n::t;
use smithay_client_toolkit::reexports::calloop::channel::Sender;
use zbus::zvariant::{Fd, Value};

use super::errand::{in_thread, Got};
use super::work::Picking;

/// Ask for a folder to put `items` in.
pub fn folder(what: Picking, items: Vec<PathBuf>, start: PathBuf, got: Sender<Got>) {
    in_thread("folder", move || match ask_folder(what, &start) {
        Ok(Some(to)) => drop(got.send(Got::Picked(what, items, to))),
        Ok(None) => {}
        Err(e) => {
            tracing::warn!("folder dialog: {e}");
            let _ = got.send(Got::Failed(e.to_string()));
        }
    });
}

fn ask_folder(what: Picking, start: &Path) -> zbus::Result<Option<PathBuf>> {
    let (title, accept) = match what {
        Picking::Copy => (t!("Copy to"), t!("Copy here")),
        Picking::Move => (t!("Move to"), t!("Move here")),
        Picking::Extract => (t!("Extract to"), t!("Extract here")),
    };
    dialog::folder(title, Some(accept), Some(start))
}

/// Let the user choose the program for `file`: NIWOE's "Öffnen mit".
pub fn program(file: PathBuf, got: Sender<Got>) {
    in_thread("open-with", move || {
        let asked = std::fs::File::open(&file)
            .map_err(|e| e.to_string())
            .and_then(|opened| block_on(ask_program(&opened)).map_err(|e| e.to_string()));
        if let Err(e) = asked {
            let _ = got.send(Got::Failed(e));
        }
    });
}

async fn ask_program(file: &std::fs::File) -> zbus::Result<()> {
    let bus = zbus::Connection::session().await?;
    let options = HashMap::from([("ask", Value::from(true))]);
    bus.call_method(
        Some(PORTAL),
        PATH,
        Some("org.freedesktop.portal.OpenURI"),
        "OpenFile",
        &("", Fd::from(file.as_fd()), options),
    )
    .await?;
    Ok(())
}

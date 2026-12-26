//! Printing: the portal shows its dialog with printer, pages and copies
//! and hands the file on, opened by us, to the print service.

use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};

use niwoe_client::dialog;
use zbus::zvariant::{Fd, Value};

pub fn file(path: PathBuf, title: String, then: impl FnOnce(Result<(), String>) + Send + 'static) {
    super::in_thread("print", move || {
        let done = dialog::block_on(ask(&path, &title)).map_err(|e| e.to_string());
        if let Err(e) = &done {
            tracing::warn!("print: {e}");
        }
        then(done);
    });
}

async fn ask(path: &Path, title: &str) -> zbus::Result<()> {
    let file = File::open(path).map_err(|e| zbus::Error::InputOutput(e.into()))?;
    let options: HashMap<&str, Value> = HashMap::new();
    let body = ("", title, Fd::from(&file), options);
    dialog::ask("Print", "Print", &body).await?;
    Ok(())
}

//! Under which name to save: NIWOE's file dialog, on a thread.

use std::path::{Path, PathBuf};

use niwoe_client::dialog;
use niwoe_i18n::t;

type Picked = Result<Option<PathBuf>, String>;

/// Ask for a place; `path` is where the text is now.
pub fn name(path: Option<PathBuf>, name: String, then: impl FnOnce(Picked) + Send + 'static) {
    super::in_thread("save-as", move || {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let dir = path.as_deref().and_then(Path::parent).map(Path::to_owned);
        let name = match path {
            Some(_) => name,
            None => format!("{name}.txt"),
        };
        let dir = dir.or(home).unwrap_or_else(|| "/".into());
        let asked = dialog::save(t!("Save as"), &dir, &name).map_err(|e| e.to_string());
        if let Err(e) = &asked {
            tracing::warn!("save dialog: {e}");
        }
        then(asked);
    });
}

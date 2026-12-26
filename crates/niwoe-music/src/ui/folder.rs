//! Choosing a music folder in NIWOE's file dialog, on a thread of its own.

use std::path::PathBuf;

use niwoe_client::dialog;
use niwoe_i18n::t;
use smithay_client_toolkit::reexports::calloop::channel::Sender;

/// Ask; the answer comes over `out`, `None` when nothing was chosen.
pub fn pick(out: Sender<Option<PathBuf>>) -> bool {
    std::thread::Builder::new()
        .name("folder".into())
        .spawn(move || {
            let chosen = dialog::folder(t!("Choose a music folder"), None, None);
            let _ = out.send(chosen.unwrap_or_else(|e| {
                tracing::warn!("folder dialog: {e}");
                None
            }));
        })
        .is_ok()
}

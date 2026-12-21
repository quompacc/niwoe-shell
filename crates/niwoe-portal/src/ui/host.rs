//! The window that asked, as niri sees it: the focused window when the
//! dialog opens (the app's, the user just pressed Ctrl+O there). Its
//! width decides where the dialog stands, its app ID names the program
//! when the portal frontend did not. One request over niri's socket per
//! dialog, with the crate's timeouts.

/// The asking window.
#[derive(Debug, Clone, PartialEq)]
pub struct Host {
    pub app_id: Option<String>,
    /// The window's tile width in logical pixels.
    pub width: f64,
}

/// The focused window, preferring one of `app_id` when given.
pub fn find(app_id: &str) -> Option<Host> {
    let path = niwoe_niri::socket_path().ok()?;
    let windows = match niwoe_niri::windows(&path) {
        Ok(w) => w,
        Err(e) => {
            tracing::debug!("niri windows: {e}");
            return None;
        }
    };
    let focused = windows.iter().filter(|w| w.is_focused);
    let window = focused
        .clone()
        .find(|w| !app_id.is_empty() && w.app_id.as_deref() == Some(app_id))
        .or_else(|| focused.clone().next())?;
    Some(Host {
        app_id: window.app_id.clone().filter(|a| !a.is_empty()),
        width: window.layout.tile_size.0,
    })
}

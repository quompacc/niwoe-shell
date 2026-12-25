//! The Hub (launcher) surface: apps, search, window picker, hover and the
//! workers that fill it.

use crate::launcher;

pub(crate) struct LauncherUi {
    /// To open once the monitors are known, so it opens beside the bar.
    pub(crate) due: bool,
    /// The very first login asks for the layout.
    pub(crate) welcome: Option<crate::wayland::welcome::Welcome>,
    pub(crate) is_fullscreen: bool,
    pub(crate) visual_x: i32,
    pub(crate) visual_y: i32,
    /// Launcher grid app-icons are warmed lazily on first open (keeps startup
    /// fast); this flips true once they have been warmed.
    pub(crate) icons_warmed: bool,
    pub(crate) state: launcher::LauncherState,
    /// In-flight background rescan of the desktop-entry app list (LAUNCH-2). The
    /// worker thread sends the freshly-scanned apps here; `tick()` swaps them in.
    pub(crate) apps_rx: Option<std::sync::mpsc::Receiver<Vec<launcher::DesktopApp>>>,
    /// In-flight off-thread warm of the launcher grid icons (LAUNCH-3). The
    /// worker decodes icons and posts ready buffers here; `tick()` inserts them
    /// into the cache. Replaces the old synchronous warm that froze on open.
    #[allow(clippy::type_complexity)]
    pub(crate) icons_rx:
        Option<std::sync::mpsc::Receiver<Vec<(String, u32, Option<crate::icons::IconImage>)>>>,
    pub(crate) dirty: bool,
    /// For redraws that follow the pointer.
    pub(crate) pace: crate::wayland::frame_pace::FramePace,
    pub(crate) hub_hovered: Option<usize>,
    pub(crate) hovered_power_btn: Option<usize>,
    pub(crate) settings_open: bool,
    /// The last left press landed on the visible Hub.
    pub(crate) hub_press_armed: bool,
    pub(crate) context_menu: Option<crate::context_menu::ContextMenuState>,
    pub(crate) hidden_execs: std::collections::HashSet<String>,
    pub(crate) search_query: String,
    pub(crate) hub_search_active: bool,
    /// The Hub's device card, read on its first open.
    pub(crate) hub_hardware: Option<crate::sysinfo::hardware::Hardware>,
    /// The start menu of the compact layout.
    pub(crate) start: crate::start_menu::StartMenu,
    pub(crate) window_picker: Option<crate::window_picker::Picker>,
}

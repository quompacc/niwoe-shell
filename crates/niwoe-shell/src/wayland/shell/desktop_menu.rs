//! The desktop's right-click menu: whether it is open and what it shows.

pub(crate) struct DesktopMenu {
    pub(crate) open: bool,
    pub(crate) opened_at: Option<std::time::Instant>,
    /// The menu's layer while open: the whole output, so a click beside
    /// the card (also into a window) closes the menu.
    pub(crate) full: (u32, u32),
    pub(crate) context: Option<crate::context_menu::DesktopContextMenuState>,
}

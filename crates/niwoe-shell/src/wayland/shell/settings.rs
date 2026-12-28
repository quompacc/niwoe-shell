//! The Control Center's settings pages: navigation, search, background refresh
//! and the data the pages show.

pub(crate) struct SettingsUi {
    /// The window shows them (`page_window.rs`).
    pub(crate) open: bool,
    pub(crate) category: crate::settings_view::SettingsCategory,
    pub(crate) pinned_adding: bool,
    pub(crate) system_info: crate::sysinfo::SystemInfo,
    pub(crate) user_accounts: crate::users::UserState,
    /// The detail being typed on the page "Benutzer".
    pub(crate) user_edit: Option<crate::users::Edit>,
    pub(crate) clock_state: crate::clock_settings::ClockState,
    /// The line being typed on the page "Date and time".
    pub(crate) clock_edit: Option<crate::clock_settings::Edit>,
    pub(crate) refresh_tx: std::sync::mpsc::Sender<crate::settings_refresh::SettingsRefreshResult>,
    pub(crate) refresh_rx:
        std::sync::mpsc::Receiver<crate::settings_refresh::SettingsRefreshResult>,
    pub(crate) refresh_inflight: std::collections::HashSet<crate::settings_view::SettingsCategory>,
    pub(crate) printers: crate::printers::PrinterSnapshot,
    pub(crate) input_config: niwoe_config::InputConfig,
    pub(crate) display_trial: Option<crate::display_settings::Trial>,
    pub(crate) display_pages: crate::settings_view::DisplayPages,
    pub(crate) form: crate::settings_view::FormView,
    /// The volume slider being dragged: where it is, and its value.
    /// A part of the panel being dragged to another place.
    pub(crate) panel_drag: Option<crate::control_center::panel_modules::PanelDrag>,
    pub(crate) volume_drag: Option<(crate::audio::Flow, niwoe_ui::Rect, u8)>,
    pub(crate) preview_widget_state: Option<(niwoe_ui::WidgetPath, niwoe_ui::WidgetState)>,
    /// Leiste page of the Control Center (module order and draft).
    pub(crate) panel_settings: crate::control_center::panel_modules::PanelUi,
    pub(crate) control_center_nav: crate::control_center::Navigation,
    pub(crate) search: String,
    /// niri's key bindings for the page "Tastenkürzel" and the Hub search.
    pub(crate) shortcuts: crate::shortcuts::ShortcutList,
    /// The language chosen; `None` follows the system.
    pub(crate) language: Option<niwoe_i18n::Language>,
    /// Read them again when the Hub next opens (first open, niri reloaded).
    pub(crate) shortcuts_stale: bool,
    /// What the page "Updates" shows, copied from `crate::updates`.
    pub(crate) updates: crate::updates::View,
    /// What the page "Datensicherung" shows, copied from `crate::backup`.
    pub(crate) backup: crate::backup::View,
}

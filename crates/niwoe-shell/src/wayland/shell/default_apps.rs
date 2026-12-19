//! Settings -> Standard-Apps: the installed handlers, the current choices and
//! the picker.

pub(crate) struct DefaultAppsPage {
    // Settings -> Standard-Apps page state.
    pub(crate) index: Option<crate::default_apps::MimeAppIndex>,
    pub(crate) current: std::collections::HashMap<crate::default_apps::DefaultAppCategory, String>,
    pub(crate) picker_open: Option<crate::default_apps::DefaultAppCategory>,
    pub(crate) status: crate::default_apps::refresh::UiState,
    pub(crate) page: usize,
}

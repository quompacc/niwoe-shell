//! The Wi-Fi password modal: a centered overlay that grabs the keyboard while
//! shown, so the typed password never reaches type-to-search.

pub(crate) struct WifiModal {
    pub(crate) open: bool,
    pub(crate) hover: Option<crate::wifi_password_modal::ModalButton>,
    /// The network awaiting a password entry, if the WLAN password prompt is
    /// open; `None` otherwise. Shared by the centered Wi-Fi password modal.
    pub(crate) prompt: Option<crate::network::WifiNetwork>,
    /// Accumulated password characters for the open prompt.
    pub(crate) input: String,
}

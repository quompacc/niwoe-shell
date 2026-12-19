//! What the one shared popup layer (`network_layer`) shows.
//!
//! The status menu, the audio popup, the tray menu and the OSD all live on
//! the same layer surface. One value says which of them is up, so opening
//! one replaces the other and a reset is a single assignment.

use crate::status_notifier::{DbusMenuEntry, StatusNotifierMenuState};

/// A tray item's menu as shown on the shared layer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TrayMenu {
    pub(crate) state: StatusNotifierMenuState,
    pub(crate) entries: Vec<DbusMenuEntry>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) enum SharedPopup {
    #[default]
    None,
    /// The status/session menu: Quick Settings, Wi-Fi and Bluetooth tabs.
    Network,
    /// The display-only audio popup of the status button.
    Audio,
    /// A tray item's D-Bus menu.
    StatusNotifierMenu(Box<TrayMenu>),
    /// The volume OSD above the bottom edge.
    VolumeOsd,
    /// The same OSD showing a power profile's name.
    PowerProfileOsd(String),
}

impl SharedPopup {
    pub(crate) fn is_network(&self) -> bool {
        matches!(self, Self::Network)
    }

    pub(crate) fn is_audio(&self) -> bool {
        matches!(self, Self::Audio)
    }

    pub(crate) fn is_osd(&self) -> bool {
        matches!(self, Self::VolumeOsd | Self::PowerProfileOsd(_))
    }

    pub(crate) fn status_notifier_menu(&self) -> Option<&TrayMenu> {
        match self {
            Self::StatusNotifierMenu(menu) => Some(menu),
            _ => None,
        }
    }

    pub(crate) fn is_status_notifier_menu(&self) -> bool {
        self.status_notifier_menu().is_some()
    }

    /// The power profile name the OSD shows instead of the volume.
    pub(crate) fn osd_label(&self) -> Option<&str> {
        match self {
            Self::PowerProfileOsd(label) => Some(label),
            _ => None,
        }
    }

    /// Popups that repaint on frame callbacks; the OSD draws on demand.
    pub(crate) fn wants_frame_callbacks(&self) -> bool {
        matches!(
            self,
            Self::Network | Self::Audio | Self::StatusNotifierMenu(_)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_open_by_default() {
        let popup = SharedPopup::default();
        assert!(!popup.is_network() && !popup.is_audio() && !popup.is_osd());
        assert!(!popup.is_status_notifier_menu());
    }

    #[test]
    fn both_osd_kinds_are_the_osd() {
        assert!(SharedPopup::VolumeOsd.is_osd());
        assert_eq!(SharedPopup::VolumeOsd.osd_label(), None);
        let profile = SharedPopup::PowerProfileOsd("Eco".into());
        assert!(profile.is_osd());
        assert_eq!(profile.osd_label(), Some("Eco"));
        assert!(!profile.wants_frame_callbacks());
    }
}

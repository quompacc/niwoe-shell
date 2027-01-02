//! What the one shared popup layer (`network_layer`) shows.
//!
//! The status menu, the weather, the tray menu and the OSD all live on
//! the same layer surface. One value says which of them is up, so opening
//! one replaces the other and a reset is a single assignment.

use crate::bar_place::Along;
use crate::panel::PinnedApp;
use crate::status_notifier::DbusMenuEntry;
use crate::task_preview::TaskPreview;

/// Whose menu it is and what its entries do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum MenuOf {
    /// A tray item's: the entry goes to its program.
    Tray { service: String, menu_path: String },
    /// A program's in the taskbar, by the entry's id.
    Task(Vec<TaskChoice>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TaskChoice {
    Focus(String),
    Start(PinnedApp),
    Pin(PinnedApp),
    /// The place among the pinned programs.
    Unpin(usize),
    Close(Vec<String>),
    Minimize(Vec<String>),
    Maximize(String),
}

/// The menu of a tray item or of a program in the taskbar, as shown on the
/// shared layer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TrayMenu {
    pub(crate) of: MenuOf,
    pub(crate) title: String,
    pub(crate) entries: Vec<DbusMenuEntry>,
    pub(crate) along: Along,
    /// The entry under the pointer.
    pub(crate) hovered: Option<i32>,
}

impl TrayMenu {
    /// Move the highlight to the next or previous entry that can be chosen.
    pub(crate) fn step(&mut self, down: bool) {
        let ids: Vec<i32> = self
            .entries
            .iter()
            .filter(|entry| entry.enabled && !entry.separator)
            .map(|entry| entry.id)
            .collect();
        let now = ids.iter().position(|id| Some(*id) == self.hovered);
        let next = match (now, down) {
            (None, true) => 0,
            (None, false) => ids.len().saturating_sub(1),
            (Some(at), true) => (at + 1) % ids.len(),
            (Some(at), false) => (at + ids.len() - 1) % ids.len(),
        };
        self.hovered = ids.get(next).copied();
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Hint {
    pub(crate) label: String,
    /// The card's width.
    pub(crate) width: u32,
    pub(crate) along: Along,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) enum SharedPopup {
    #[default]
    None,
    /// The status/session menu: Quick Settings, Wi-Fi and Bluetooth tabs.
    Network,
    /// The weather, over its button in the bar.
    Weather(Along),
    /// A tray item's D-Bus menu, or a program's in the taskbar.
    StatusNotifierMenu(Box<TrayMenu>),
    /// The name of the button under the pointer.
    Hint(Hint),
    /// The windows of the program under the pointer, as small pictures.
    Preview(Box<TaskPreview>),
    /// The volume OSD above the bottom edge.
    VolumeOsd,
    /// The same OSD after the microphone was switched off or on.
    MicrophoneOsd,
    /// The same OSD with the light of the built-in screen.
    BrightnessOsd,
    /// The same OSD showing a power profile's name.
    PowerProfileOsd(String),
}

impl SharedPopup {
    pub(crate) fn is_network(&self) -> bool {
        matches!(self, Self::Network)
    }

    pub(crate) fn is_weather(&self) -> bool {
        matches!(self, Self::Weather(_))
    }

    pub(crate) fn is_hint(&self) -> bool {
        matches!(self, Self::Hint(_))
    }

    pub(crate) fn preview(&self) -> Option<&TaskPreview> {
        match self {
            Self::Preview(preview) => Some(preview),
            _ => None,
        }
    }

    pub(crate) fn is_osd(&self) -> bool {
        matches!(
            self,
            Self::VolumeOsd | Self::MicrophoneOsd | Self::BrightnessOsd | Self::PowerProfileOsd(_)
        )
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

    /// Popups that repaint on frame callbacks; the OSD and a hint draw on demand.
    pub(crate) fn wants_frame_callbacks(&self) -> bool {
        matches!(self, Self::Network | Self::StatusNotifierMenu(_))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_open_by_default() {
        let popup = SharedPopup::default();
        assert!(!popup.is_network() && !popup.is_weather() && !popup.is_osd());
        assert!(!popup.is_status_notifier_menu());
    }

    #[test]
    fn both_osd_kinds_are_the_osd() {
        assert!(SharedPopup::VolumeOsd.is_osd());
        assert_eq!(SharedPopup::VolumeOsd.osd_label(), None);
        assert!(SharedPopup::MicrophoneOsd.is_osd());
        assert!(SharedPopup::BrightnessOsd.is_osd());
        let profile = SharedPopup::PowerProfileOsd("Eco".into());
        assert!(profile.is_osd());
        assert_eq!(profile.osd_label(), Some("Eco"));
        assert!(!profile.wants_frame_callbacks());
    }
}

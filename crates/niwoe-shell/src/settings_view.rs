// settings_view.rs — the pages of the settings.

use niwoe_i18n::{mark, t, Language};
use niwoe_tokens::{Interaction, Settings, Typography, WindowBar};
use niwoe_ui::{
    effect::{paint_border, paint_fill, paint_text, rounded_rect_path},
    style::Color,
    ui_length,
    widget::form::{FormButton, FormCard, FormRow, FormValue, Segments, Switch},
    widget::form_list::{DropDown, ListOption},
    widget::form_scroll::ScrollArea,
    widget::form_slider::{Grip, Slider},
    widget::{Button, Container, Widget},
    FlexDirection, Rect, TaffyRect, Theme, UiSize, WidgetState, WidgetStyle,
};
use tiny_skia::{Pixmap, PixmapMut};

use niwoe_ui::window::{Button as WindowButton, Buttons};

use crate::audio::{mic_test::MicTest, AudioDevice, AudioServiceState, AudioSnapshot, Flow};
use crate::control_center::Area;
use crate::icons::IconCache;
use crate::launcher::DesktopApp;
use crate::panel::PinnedApp;

use crate::bluetooth::BluetoothSnapshot;
use crate::network::{ConnectionProfile, NetworkState, WifiNetwork};
use crate::printers::{PrinterInfo, PrinterNotice, PrinterServiceState, PrinterSnapshot};
use crate::sysinfo::SystemInfo;
use crate::wayland::{OutputModeState, OutputWorkspaceState};
use niwoe_config::{ThemeConfig, WallpaperEntry, WallpaperMode};

// Settings-local design constants. Shared design values live in `niwoe_tokens`;
// these are single-purpose to this view (named once instead of inline magic).
// ─── SettingsCategory ────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum SettingsCategory {
    Theme,
    Layout,
    Accessibility,
    #[default]
    Cursor,
    Display,
    PinnedApps,
    DefaultApps,
    Workspaces,
    SystemOverview,
    Network,
    Bluetooth,
    Sound,
    Input,
    Shortcuts,
    Printers,
    Power,
    Users,
    Backup,
    Restore,
    Language,
    Clock,
    /// The pages of a group ([`crate::control_center::GROUPS`]), or of all.
    Overview(Option<u8>),
}

impl SettingsCategory {
    pub const PERSONAL: &'static [SettingsCategory] = &[
        SettingsCategory::Theme,
        SettingsCategory::Layout,
        SettingsCategory::Workspaces,
        SettingsCategory::DefaultApps,
        SettingsCategory::Language,
        SettingsCategory::Clock,
    ];

    pub const DEVICES: &'static [SettingsCategory] = &[
        SettingsCategory::Display,
        SettingsCategory::Sound,
        SettingsCategory::Input,
        SettingsCategory::Shortcuts,
        SettingsCategory::Cursor,
        SettingsCategory::Printers,
    ];

    pub const CONNECTIONS: &'static [SettingsCategory] =
        &[SettingsCategory::Network, SettingsCategory::Bluetooth];

    pub const SYSTEM: &'static [SettingsCategory] = &[
        SettingsCategory::Accessibility,
        SettingsCategory::Power,
        SettingsCategory::Users,
        SettingsCategory::Backup,
        SettingsCategory::Restore,
        SettingsCategory::SystemOverview,
    ];

    pub const ALL: &'static [&'static [SettingsCategory]] = &[
        Self::PERSONAL,
        Self::DEVICES,
        Self::CONNECTIONS,
        Self::SYSTEM,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            SettingsCategory::Theme => t!("Appearance"),
            SettingsCategory::Cursor => t!("Mouse and touchpad"),
            SettingsCategory::Layout => t!("Desktop##page"),
            SettingsCategory::Accessibility => t!("Accessibility"),
            SettingsCategory::Display => t!("Displays"),
            SettingsCategory::PinnedApps => t!("Pinned"),
            SettingsCategory::DefaultApps => t!("Default apps"),
            SettingsCategory::Workspaces => t!("Workspaces"),
            SettingsCategory::SystemOverview => t!("About this device"),
            SettingsCategory::Network => t!("Network"),
            SettingsCategory::Bluetooth => t!("Bluetooth"),
            SettingsCategory::Sound => t!("Sound"),
            SettingsCategory::Input => t!("Keyboard"),
            SettingsCategory::Shortcuts => t!("Shortcuts"),
            SettingsCategory::Printers => t!("Printers"),
            SettingsCategory::Power => t!("Power"),
            SettingsCategory::Users => t!("Users"),
            SettingsCategory::Backup => t!("Backup"),
            SettingsCategory::Restore => t!("Snapshots"),
            SettingsCategory::Language => t!("Language"),
            SettingsCategory::Clock => t!("Date and time"),
            SettingsCategory::Overview(group) => crate::control_center::group_name(*group),
        }
    }

    pub fn chip_id(&self) -> &'static str {
        match self {
            SettingsCategory::Theme => "settings-cat-theme",
            SettingsCategory::Cursor => "settings-cat-cursor",
            SettingsCategory::Layout => "settings-cat-layout",
            SettingsCategory::Accessibility => "settings-cat-accessibility",
            SettingsCategory::Display => "settings-cat-display",
            SettingsCategory::PinnedApps => "settings-cat-pinned",
            SettingsCategory::DefaultApps => "settings-cat-default-apps",
            SettingsCategory::Workspaces => "settings-cat-workspaces",
            SettingsCategory::SystemOverview => "settings-cat-system-overview",
            SettingsCategory::Network => "settings-cat-network",
            SettingsCategory::Bluetooth => "settings-cat-bluetooth",
            SettingsCategory::Sound => "settings-cat-sound",
            SettingsCategory::Input => "settings-cat-input",
            SettingsCategory::Shortcuts => "settings-cat-shortcuts",
            SettingsCategory::Printers => "settings-cat-printers",
            SettingsCategory::Power => "settings-cat-power",
            SettingsCategory::Users => "settings-cat-users",
            SettingsCategory::Backup => "settings-cat-backup",
            SettingsCategory::Restore => "settings-cat-restore",
            SettingsCategory::Language => "settings-cat-language",
            SettingsCategory::Clock => "settings-cat-clock",
            SettingsCategory::Overview(None) => "settings-overview",
            SettingsCategory::Overview(Some(0)) => "settings-overview-personal",
            SettingsCategory::Overview(Some(1)) => "settings-overview-devices",
            SettingsCategory::Overview(Some(2)) => "settings-overview-connections",
            SettingsCategory::Overview(Some(_)) => "settings-overview-system",
        }
    }
}

// ─── Widget-based launcher sub-page ─────────────────────────────────────────

const SETTINGS_CHROME: Settings = Settings::DEFAULT;
const PINNED_ROW_H: i32 = 44;
/// Edge of the program icon in such a row.
const PINNED_ICON: i32 = 24;
const PINNED_BTN_W: i32 = 30;
const PINNED_MAX: usize = 16;
const DISPLAY_MODE_OPTION_MAX: usize = 256;
const DISPLAY_OUTPUT_MAX: usize = 16;

/// Selectable idle screen-blank timeouts for the Power page, each paired with
/// its static widget id and chip label. `None` = off; the numeric ids carry
/// the timeout in seconds. The ids are matched by
/// `widget_action::action_for_id` (`idle-timeout-off` and the `idle-timeout-`
/// prefix), so they must stay in sync with that parser.
pub(crate) const IDLE_TIMEOUT_OPTIONS: &[(Option<u64>, &str, &str)] = &[
    (None, "idle-timeout-off", mark!("Never")),
    (Some(60), "idle-timeout-60", "1 min"),
    (Some(300), "idle-timeout-300", "5 min"),
    (Some(600), "idle-timeout-600", "10 min"),
    (Some(900), "idle-timeout-900", "15 min"),
    (Some(1800), "idle-timeout-1800", "30 min"),
];

/// After how much time without input the computer suspends by itself; the ids
/// are matched like those above (`idle-suspend-`).
pub(crate) const SUSPEND_OPTIONS: &[(Option<u64>, &str, &str)] = &[
    (None, "idle-suspend-off", mark!("Never")),
    (Some(900), "idle-suspend-900", "15 min"),
    (Some(1800), "idle-suspend-1800", "30 min"),
    (Some(3600), "idle-suspend-3600", "1 h"),
    (Some(7200), "idle-suspend-7200", "2 h"),
];

/// The power profiles on the Power page, as in `PowerProfile::ALL`.
pub(crate) const PROFILE_IDS: [&str; 3] = ["power-profile-0", "power-profile-1", "power-profile-2"];

/// What the Power page shows beside the screen's own settings.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct PowerPage {
    /// `None` while the service for it is missing.
    pub(crate) profile: Option<crate::power_profile::PowerProfile>,
    pub(crate) can_suspend: bool,
    pub(crate) suspend_after: Option<u64>,
}

/// "Sperren im Leerlauf" on the Power page: lock the session before idle
/// blanking turns the monitors off. The ids are matched by
/// `widget_action::action_for_id`.
/// The chips "Auch beim Anmelden" on the Hintergrund page: id, whether
/// the login shows the own wallpaper, label.
pub(crate) const WALLPAPER_ON_LOGIN_OPTIONS: [(&str, bool, &str); 2] = [
    ("wallpaper-login-on", true, mark!("On")),
    ("wallpaper-login-off", false, mark!("Off")),
];

pub(crate) const LOCK_ON_IDLE_OPTIONS: [(&str, bool, &str); 2] = [
    ("idle-lock-on", true, mark!("On")),
    ("idle-lock-off", false, mark!("Off")),
];

/// The languages on the Appearance page: id, choice, label. A language is
/// named in itself, so everybody finds their own.
pub(crate) const LANGUAGE_OPTIONS: [(&str, Option<Language>, &str); 3] = [
    ("language-system", None, mark!("System##language")),
    (
        "language-de",
        Some(Language::German),
        Language::German.name(),
    ),
    (
        "language-en",
        Some(Language::English),
        Language::English.name(),
    ),
];

/// The session actions of the status menu and the Power page, in the order
/// both show them: widget id (matched by `widget_action::action_for_id`),
/// label and symbol. Both run them through the same dispatcher.
pub(crate) const SESSION_ACTIONS: [(&str, &str, niwoe_ui::effect::Symbol); 5] = [
    ("power-lock", mark!("Lock"), niwoe_ui::effect::Symbol::Lock),
    (
        "power-sleep",
        mark!("Sleep"),
        niwoe_ui::effect::Symbol::Sleep,
    ),
    (
        "power-logout",
        mark!("Log out"),
        niwoe_ui::effect::Symbol::Logout,
    ),
    (
        "power-restart",
        mark!("Restart"),
        niwoe_ui::effect::Symbol::Refresh,
    ),
    (
        "power-off",
        mark!("Shut down"),
        niwoe_ui::effect::Symbol::Power,
    ),
];

/// Static widget ids for the output (sink) device rows, indexed by position in
/// the snapshot. A click makes that device the default. Matched by
/// `widget_action::action_for_id` (the `audio-default-out-` prefix); length
/// matches SOUND_MAX so every shown row has an id.
pub(crate) const AUDIO_OUTPUT_IDS: &[&str] = &[
    "audio-default-out-0",
    "audio-default-out-1",
    "audio-default-out-2",
    "audio-default-out-3",
    "audio-default-out-4",
    "audio-default-out-5",
    "audio-default-out-6",
    "audio-default-out-7",
];

/// Static widget ids for the input (source) device rows; see AUDIO_OUTPUT_IDS.
/// Matched by the `audio-default-in-` prefix.
pub(crate) const AUDIO_INPUT_IDS: &[&str] = &[
    "audio-default-in-0",
    "audio-default-in-1",
    "audio-default-in-2",
    "audio-default-in-3",
    "audio-default-in-4",
    "audio-default-in-5",
    "audio-default-in-6",
    "audio-default-in-7",
];

/// Static widget ids for saved network-profile rows, indexed by position. A
/// click activates that profile. Matched by `widget_action::action_for_id`
/// (the `net-connect-` prefix). Length bounds how many profiles are shown.
pub(crate) const NETWORK_PROFILE_IDS: &[&str] = &[
    "net-connect-0",
    "net-connect-1",
    "net-connect-2",
    "net-connect-3",
    "net-connect-4",
    "net-connect-5",
    "net-connect-6",
    "net-connect-7",
];

/// Static widget ids for scanned Wi-Fi rows, indexed by position. A click
/// connects (or opens the password prompt). Matched by
/// `widget_action::action_for_id` (the `wifi-connect-` prefix). Length bounds
/// how many networks are shown.
pub(crate) const WIFI_NETWORK_IDS: &[&str] = &[
    "wifi-connect-0",
    "wifi-connect-1",
    "wifi-connect-2",
    "wifi-connect-3",
    "wifi-connect-4",
    "wifi-connect-5",
    "wifi-connect-6",
    "wifi-connect-7",
    "wifi-connect-8",
    "wifi-connect-9",
];

/// Static widget ids for Bluetooth device rows, indexed by position. A click
/// pairs (or connects, if already paired) that device. Matched by
/// `widget_action::action_for_id` (the `bt-device-` prefix). Length bounds how
/// many devices are shown.
pub(crate) const PRINTER_DEFAULT_IDS: &[&str] = &[
    "printer-default-0",
    "printer-default-1",
    "printer-default-2",
    "printer-default-3",
    "printer-default-4",
    "printer-default-5",
    "printer-default-6",
    "printer-default-7",
];
pub(crate) const PRINTER_REMOVE_IDS: &[&str] = &[
    "printer-remove-0",
    "printer-remove-1",
    "printer-remove-2",
    "printer-remove-3",
    "printer-remove-4",
    "printer-remove-5",
    "printer-remove-6",
    "printer-remove-7",
];
pub(crate) const PRINTER_SET_UP_IDS: &[&str] = &[
    "printer-setup-0",
    "printer-setup-1",
    "printer-setup-2",
    "printer-setup-3",
    "printer-setup-4",
    "printer-setup-5",
    "printer-setup-6",
    "printer-setup-7",
];

pub(crate) const BT_DEVICE_IDS: &[&str] = &[
    "bt-device-0",
    "bt-device-1",
    "bt-device-2",
    "bt-device-3",
    "bt-device-4",
    "bt-device-5",
    "bt-device-6",
    "bt-device-7",
];

/// The two modes of the one design language (`docs/DESIGN.md`): theme
/// directory name and label. The option at index i has id
/// `THEME_WIDGET_IDS[i]`.
pub(crate) const THEME_MODES: &[(&str, &str)] =
    &[("dark", mark!("Dark")), ("light", mark!("Light"))];

/// The mode a theme name belongs to; unknown or old names count as dark,
/// like the theme manager's fallback.
pub(crate) fn theme_mode_index(name: &str) -> usize {
    THEME_MODES
        .iter()
        .position(|(mode, _)| *mode == name)
        .unwrap_or(0)
}

pub(crate) const THEME_WIDGET_IDS: &[&str] = &[
    "settings-theme-0",
    "settings-theme-1",
    "settings-theme-2",
    "settings-theme-3",
    "settings-theme-4",
    "settings-theme-5",
    "settings-theme-6",
    "settings-theme-7",
    "settings-theme-8",
    "settings-theme-9",
    "settings-theme-10",
    "settings-theme-11",
    "settings-theme-12",
    "settings-theme-13",
    "settings-theme-14",
    "settings-theme-15",
    "settings-theme-16",
    "settings-theme-17",
    "settings-theme-18",
    "settings-theme-19",
];

pub(crate) const WALLPAPER_WIDGET_IDS: &[&str] = &[
    "settings-wallpaper-0",
    "settings-wallpaper-1",
    "settings-wallpaper-2",
    "settings-wallpaper-3",
    "settings-wallpaper-4",
    "settings-wallpaper-5",
    "settings-wallpaper-6",
    "settings-wallpaper-7",
    "settings-wallpaper-8",
    "settings-wallpaper-9",
    "settings-wallpaper-10",
    "settings-wallpaper-11",
    "settings-wallpaper-12",
    "settings-wallpaper-13",
    "settings-wallpaper-14",
    "settings-wallpaper-15",
    "settings-wallpaper-16",
    "settings-wallpaper-17",
    "settings-wallpaper-18",
    "settings-wallpaper-19",
    "settings-wallpaper-20",
    "settings-wallpaper-21",
    "settings-wallpaper-22",
    "settings-wallpaper-23",
    "settings-wallpaper-24",
    "settings-wallpaper-25",
    "settings-wallpaper-26",
    "settings-wallpaper-27",
    "settings-wallpaper-28",
    "settings-wallpaper-29",
    "settings-wallpaper-30",
    "settings-wallpaper-31",
    "settings-wallpaper-32",
    "settings-wallpaper-33",
    "settings-wallpaper-34",
    "settings-wallpaper-35",
    "settings-wallpaper-36",
    "settings-wallpaper-37",
    "settings-wallpaper-38",
    "settings-wallpaper-39",
];

include!("settings_view/keywords.rs");
include!("settings_view/ids.rs");
include!("settings_view/basic_widgets.rs");
include!("settings_view/page_head.rs");
include!("settings_view/group_widgets.rs");
include!("settings_view/appearance_widgets.rs");
include!("settings_view/option_widgets.rs");
include!("settings_view/form_page.rs");
include!("settings_view/wallpaper_widgets.rs");
include!("settings_view/default_apps_ids.rs");
include!("settings_view/fact_rows.rs");
include!("settings_view/display_widgets.rs");
include!("settings_view/display_controls.rs");
include!("settings_view/display_paging.rs");
include!("settings_view/display_map.rs");
include!("settings_view/navigation.rs");
include!("settings_view/content_builders.rs");
include!("settings_view/draw.rs");

#[cfg(test)]
#[path = "settings_view/head_tests.rs"]
mod head_tests;
#[cfg(test)]
#[path = "settings_view/layout_tests.rs"]
mod layout_tests;

#[cfg(test)]
#[path = "settings_view/about_tests.rs"]
pub(crate) mod about_tests;

#[cfg(test)]
#[path = "settings_view/card_tests.rs"]
mod card_tests;

#[cfg(test)]
#[path = "settings_view/provider_tests.rs"]
mod provider_tests;

#[cfg(test)]
#[path = "settings_view/backup_tests.rs"]
mod backup_tests;
#[cfg(test)]
#[path = "settings_view/clock_tests.rs"]
mod clock_tests;
#[cfg(test)]
#[path = "settings_view/default_apps_tests.rs"]
mod default_apps_tests;
#[cfg(test)]
#[path = "settings_view/display_map_tests.rs"]
mod display_map_tests;
#[cfg(test)]
#[path = "settings_view/printers_tests.rs"]
mod printers_tests;
#[cfg(test)]
#[path = "settings_view/restore_tests.rs"]
mod restore_tests;
#[cfg(test)]
#[path = "settings_view/shortcut_tests.rs"]
pub(crate) mod shortcut_tests;
#[cfg(test)]
#[path = "settings_view/users_tests.rs"]
mod users_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_navigation_contains_every_category_once() {
        let categories: Vec<_> = SettingsCategory::ALL
            .iter()
            .flat_map(|group| group.iter().copied())
            .collect();
        let unique: std::collections::HashSet<_> = categories.iter().copied().collect();

        assert_eq!(categories.len(), 20);
        assert!(categories.contains(&SettingsCategory::Theme));
        assert!(!categories.contains(&SettingsCategory::PinnedApps));
        assert!(categories.contains(&SettingsCategory::Cursor));
        assert_eq!(unique.len(), categories.len());
    }
}

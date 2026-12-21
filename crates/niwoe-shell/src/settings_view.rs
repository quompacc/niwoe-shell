// settings_view.rs — widget-based settings sub-page for the launcher.

use niwoe_tokens::{Interaction, Settings, Typography};
use niwoe_ui::{
    effect::{paint_border, paint_fill, paint_text, rounded_rect_path},
    style::Color,
    ui_length,
    widget::{Button, Container, Widget},
    FlexDirection, Rect, TaffyRect, Theme, UiSize, WidgetState, WidgetStyle,
};
use tiny_skia::{Pixmap, PixmapMut, PixmapPaint, Transform};

use crate::audio::{AudioDevice, AudioServiceState, AudioSnapshot};
use crate::icons::{icon_image_to_pixmap, IconCache};
use crate::launcher::DesktopApp;
use crate::panel::PinnedApp;

use crate::bluetooth::BluetoothSnapshot;
use crate::network::{ConnectionProfile, NetworkState, WifiNetwork};
use crate::printers::{PrinterInfo, PrinterServiceState, PrinterSnapshot};
use crate::sysinfo::SystemInfo;
use crate::wayland::{OutputModeState, OutputWorkspaceState};
use niwoe_config::{ThemeConfig, WallpaperEntry, WallpaperMode};

// Settings-local design constants. Shared design values live in `niwoe_tokens`;
// these are single-purpose to this view (named once instead of inline magic).
// ─── SettingsCategory ────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum SettingsCategory {
    Theme,
    #[default]
    Cursor,
    Display,
    Wallpaper,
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
    Updates,
}

impl SettingsCategory {
    pub const APPEARANCE: &'static [SettingsCategory] = &[
        SettingsCategory::Theme,
        SettingsCategory::Wallpaper,
        SettingsCategory::Cursor,
    ];

    pub const DESKTOP_APPS: &'static [SettingsCategory] =
        &[SettingsCategory::DefaultApps, SettingsCategory::Workspaces];

    pub const DEVICES: &'static [SettingsCategory] = &[
        SettingsCategory::Display,
        SettingsCategory::Network,
        SettingsCategory::Bluetooth,
        SettingsCategory::Sound,
        SettingsCategory::Input,
        SettingsCategory::Shortcuts,
        SettingsCategory::Printers,
    ];

    pub const SYSTEM: &'static [SettingsCategory] = &[
        SettingsCategory::Power,
        SettingsCategory::Users,
        SettingsCategory::Updates,
        SettingsCategory::SystemOverview,
    ];

    pub const ALL: &'static [&'static [SettingsCategory]] = &[
        Self::APPEARANCE,
        Self::DESKTOP_APPS,
        Self::DEVICES,
        Self::SYSTEM,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            SettingsCategory::Theme => "Design",
            SettingsCategory::Cursor => "Mauszeiger",
            SettingsCategory::Display => "Anzeige",
            SettingsCategory::Wallpaper => "Hintergrund",
            SettingsCategory::PinnedApps => "Angeheftet",
            SettingsCategory::DefaultApps => "Standard-Apps",
            SettingsCategory::Workspaces => "Arbeitsbereiche",
            SettingsCategory::SystemOverview => "Übersicht",
            SettingsCategory::Network => "Netzwerk",
            SettingsCategory::Bluetooth => "Bluetooth",
            SettingsCategory::Sound => "Audio",
            SettingsCategory::Input => "Eingabe",
            SettingsCategory::Shortcuts => "Tastenkürzel",
            SettingsCategory::Printers => "Drucker",
            SettingsCategory::Power => "Energie",
            SettingsCategory::Users => "Benutzer",
            SettingsCategory::Updates => "Updates",
        }
    }

    pub fn chip_id(&self) -> &'static str {
        match self {
            SettingsCategory::Theme => "settings-cat-theme",
            SettingsCategory::Cursor => "settings-cat-cursor",
            SettingsCategory::Display => "settings-cat-display",
            SettingsCategory::Wallpaper => "settings-cat-wallpaper",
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
            SettingsCategory::Updates => "settings-cat-updates",
        }
    }

    /// Extra German search terms so the settings search matches intent, not
    /// just the visible category label (e.g. "wlan" -> Netzwerk, "akku" -> Energie).
    pub fn search_keywords(&self) -> &'static [&'static str] {
        match self {
            SettingsCategory::Theme => &[
                "theme",
                "erscheinungsbild",
                "farbe",
                "farben",
                "dunkel",
                "hell",
                "dark",
                "light",
                "akzent",
                "palette",
                "stil",
            ],
            SettingsCategory::Cursor => &["cursor", "zeiger", "maus", "pointer", "größe"],
            SettingsCategory::Wallpaper => &[
                "wallpaper",
                "hintergrund",
                "bild",
                "tapete",
                "desktop",
                "foto",
            ],
            SettingsCategory::PinnedApps => &[
                "pinned",
                "angeheftet",
                "favoriten",
                "panel",
                "dock",
                "verknüpfung",
                "apps",
            ],
            SettingsCategory::DefaultApps => &[
                "standard",
                "default",
                "öffnen",
                "öffnen mit",
                "mime",
                "dateityp",
                "browser",
                "webbrowser",
                "e-mail",
                "mail",
                "texteditor",
                "editor",
                "bilder",
                "video",
                "audio",
                "musik",
                "pdf",
                "archiv",
                "dateimanager",
                "explorer",
            ],
            SettingsCategory::Workspaces => &[
                "arbeitsbereich",
                "arbeitsbereiche",
                "workspace",
                "workspaces",
                "bereich",
                "desktop",
                "zuweisen",
            ],
            SettingsCategory::SystemOverview => &[
                "übersicht",
                "overview",
                "system",
                "info",
                "version",
                "gerät",
                "status",
            ],
            SettingsCategory::Display => &[
                "anzeige",
                "display",
                "monitor",
                "auflösung",
                "bildschirm",
                "skalierung",
                "helligkeit",
                "ausgabe",
            ],
            SettingsCategory::Network => &[
                "netzwerk",
                "network",
                "wlan",
                "wifi",
                "w-lan",
                "ethernet",
                "vpn",
                "dns",
                "internet",
                "verbindung",
                "lan",
            ],
            SettingsCategory::Bluetooth => &[
                "bluetooth",
                "funk",
                "kopfhörer",
                "gerät",
                "pairing",
                "koppeln",
                "headset",
            ],
            SettingsCategory::Sound => &[
                "audio",
                "sound",
                "ton",
                "lautstärke",
                "lautsprecher",
                "mikrofon",
                "pipewire",
                "wiedergabe",
            ],
            SettingsCategory::Printers => &["drucker", "printer", "cups", "drucken", "scan"],
            SettingsCategory::Input => &[
                "tastatur",
                "keyboard",
                "layout",
                "tastenwiederholung",
                "maus",
                "mouse",
                "touchpad",
                "zeigergeschwindigkeit",
                "scrollen",
            ],
            SettingsCategory::Shortcuts => &[
                "tastenkürzel",
                "kürzel",
                "tastenkombination",
                "shortcut",
                "hotkey",
                "keybind",
            ],
            SettingsCategory::Power => &[
                "energie",
                "power",
                "akku",
                "batterie",
                "ruhezustand",
                "suspend",
                "standby",
                "helligkeit",
                "sparmodus",
            ],
            SettingsCategory::Users => &[
                "benutzer",
                "user",
                "konto",
                "anmeldung",
                "login",
                "passwort",
                "yubikey",
                "authentifizierung",
                "account",
            ],
            SettingsCategory::Updates => &[
                "updates",
                "aktualisierung",
                "paket",
                "upgrade",
                "wartung",
                "version",
            ],
        }
    }
}

// ─── Widget-based launcher sub-page ─────────────────────────────────────────

const SETTINGS_CHROME: Settings = Settings::DEFAULT;
const PINNED_ROW_H: i32 = 44;
const PINNED_BTN_W: i32 = 30;
const PINNED_MAX: usize = 16;
const DISPLAY_MODE_OPTION_MAX: usize = 256;
const DISPLAY_OUTPUT_MAX: usize = 16;
const PRINTER_MAX: usize = 8;
const SOUND_MAX: usize = 8;

/// Selectable idle screen-blank timeouts for the Power page, each paired with
/// its static widget id and chip label. `None` = off; the numeric ids carry
/// the timeout in seconds. The ids are matched by
/// `widget_action::action_for_id` (`idle-timeout-off` and the `idle-timeout-`
/// prefix), so they must stay in sync with that parser.
pub(crate) const IDLE_TIMEOUT_OPTIONS: &[(Option<u64>, &str, &str)] = &[
    (None, "idle-timeout-off", "Aus"),
    (Some(60), "idle-timeout-60", "1 min"),
    (Some(300), "idle-timeout-300", "5 min"),
    (Some(600), "idle-timeout-600", "10 min"),
    (Some(900), "idle-timeout-900", "15 min"),
    (Some(1800), "idle-timeout-1800", "30 min"),
];

/// "Sperren im Leerlauf" on the Power page: lock the session before idle
/// blanking turns the monitors off. The ids are matched by
/// `widget_action::action_for_id`.
/// The chips "Auch beim Anmelden" on the Hintergrund page: id, whether
/// the login shows the own wallpaper, label.
pub(crate) const WALLPAPER_ON_LOGIN_OPTIONS: [(&str, bool, &str); 2] = [
    ("wallpaper-login-on", true, "An"),
    ("wallpaper-login-off", false, "Aus"),
];

pub(crate) const LOCK_ON_IDLE_OPTIONS: [(&str, bool, &str); 2] = [
    ("idle-lock-on", true, "An"),
    ("idle-lock-off", false, "Aus"),
];

/// The session actions of the status menu and the Power page, in the order
/// both show them: widget id (matched by `widget_action::action_for_id`),
/// label and symbol. Both run them through the same dispatcher.
pub(crate) const SESSION_ACTIONS: [(&str, &str, niwoe_ui::effect::Symbol); 5] = [
    ("power-lock", "Sperren", niwoe_ui::effect::Symbol::Lock),
    (
        "power-sleep",
        "Bereitschaft",
        niwoe_ui::effect::Symbol::Sleep,
    ),
    ("power-logout", "Abmelden", niwoe_ui::effect::Symbol::Logout),
    (
        "power-restart",
        "Neu starten",
        niwoe_ui::effect::Symbol::Refresh,
    ),
    ("power-off", "Ausschalten", niwoe_ui::effect::Symbol::Power),
];

/// Volume preset chips for the default output on the Sound page, paired with
/// their static widget id and label. The ids are matched by
/// `widget_action::action_for_id` (the `vol-set-` prefix), so they must stay
/// in sync with that parser.
pub(crate) const VOLUME_PRESET_OPTIONS: &[(u8, &str, &str)] = &[
    (0, "vol-set-0", "0%"),
    (25, "vol-set-25", "25%"),
    (50, "vol-set-50", "50%"),
    (75, "vol-set-75", "75%"),
    (100, "vol-set-100", "100%"),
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
pub(crate) const THEME_MODES: &[(&str, &str)] = &[("dark", "Dunkel"), ("light", "Hell")];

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

include!("settings_view/ids.rs");
include!("settings_view/basic_widgets.rs");
include!("settings_view/group_widgets.rs");
include!("settings_view/appearance_widgets.rs");
include!("settings_view/option_widgets.rs");
include!("settings_view/wallpaper_widgets.rs");
include!("settings_view/audio_system_widgets.rs");
include!("settings_view/default_apps_widgets.rs");
include!("settings_view/network_device_widgets.rs");
include!("settings_view/display_widgets.rs");
include!("settings_view/update_widgets.rs");
include!("settings_view/display_controls.rs");
include!("settings_view/display_paging.rs");
include!("settings_view/provider_paging.rs");
include!("settings_view/navigation.rs");
include!("settings_view/content_builders.rs");
include!("settings_view/draw.rs");

#[cfg(test)]
#[path = "settings_view/layout_tests.rs"]
mod layout_tests;

#[cfg(test)]
#[path = "settings_view/about_tests.rs"]
mod about_tests;

#[cfg(test)]
#[path = "settings_view/card_tests.rs"]
mod card_tests;

#[cfg(test)]
#[path = "settings_view/network_tests.rs"]
mod network_tests;

#[cfg(test)]
#[path = "settings_view/provider_tests.rs"]
mod provider_tests;

#[cfg(test)]
#[path = "settings_view/shortcut_tests.rs"]
mod shortcut_tests;

#[cfg(test)]
#[path = "settings_view/update_tests.rs"]
mod update_tests;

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

        assert_eq!(categories.len(), 16);
        assert!(categories.contains(&SettingsCategory::Theme));
        assert!(!categories.contains(&SettingsCategory::PinnedApps));
        assert!(categories.contains(&SettingsCategory::Cursor));
        assert!(categories.contains(&SettingsCategory::Wallpaper));
        assert_eq!(unique.len(), categories.len());
    }
}

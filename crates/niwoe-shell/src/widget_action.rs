const LOOK_WORLD_PREFIX: &str = "look-world-";
const SETTINGS_WALLPAPER_PREFIX: &str = "settings-wallpaper-";
const CURSOR_SIZE_PREFIX: &str = "cursor-size-";
const CURSOR_THEME_PREFIX: &str = "cursor-theme-";
const IDLE_TIMEOUT_PREFIX: &str = "idle-timeout-";
const SUSPEND_PREFIX: &str = "idle-suspend-";
const PROFILE_PREFIX: &str = "power-profile-";
const AUDIO_DEFAULT_OUT_PREFIX: &str = "audio-default-out-";
const AUDIO_DEFAULT_IN_PREFIX: &str = "audio-default-in-";
const NET_CONNECT_PREFIX: &str = "net-connect-";
const WIFI_CONNECT_PREFIX: &str = "wifi-connect-";
const BT_DEVICE_PREFIX: &str = "bt-device-";
const PRINTER_DEFAULT_PREFIX: &str = "printer-default-";
const PRINTER_REMOVE_PREFIX: &str = "printer-remove-";
const PRINTER_SET_UP_PREFIX: &str = "printer-setup-";
const RESTORE_ASK_PREFIX: &str = "restore-ask-";
const PINNED_MOVE_UP_PREFIX: &str = "pinned-move-up-";
const PINNED_MOVE_DOWN_PREFIX: &str = "pinned-move-dn-";
const PINNED_REMOVE_PREFIX: &str = "pinned-remove-";
const PINNED_ADD_APP_PREFIX: &str = "pinned-add-app-";
const DISPLAY_PRIMARY_PREFIX: &str = "display-primary-";
const DISPLAY_SELECT_PREFIX: &str = "display-select-";
const DISPLAY_MODE_SELECT_PREFIX: &str = "display-mode-select-";

use crate::updates::restore::Action as RestoreAction;
use niwoe_config::DesktopLayout;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum WidgetAction {
    /// Open or close a list of choices on a settings page.
    ToggleList(&'static str),
    /// A button or item of the store "Programme".
    Store(crate::store_view::ids::StoreAction),
    ToggleCalendar,
    ToggleNetworkPopup,
    ToggleWorkspacePopup,
    PowerOff,
    PowerRestart,
    PowerSleep,
    PowerLock,
    PowerLogout,
    ToggleSettings,
    /// "‹ Hub" on the Hub's wide pages: back to its start page.
    /// A button of the window of the settings or the store.
    PageWindow(crate::control_center::Area, niwoe_ui::window::Button),
    OpenControlCenter(crate::control_center::Page),
    /// Back through the settings' pages, or forward again.
    StepSettings {
        forward: bool,
    },
    /// The dark or the light side of the colour world.
    SetLookLight(bool),
    SetWorld(usize),
    ApplyWallpaperByIndex(usize),
    SetWallpaperMode(niwoe_config::WallpaperMode),
    /// Show the own wallpaper (blurred) on the login screen too.
    SetWallpaperOnLogin(bool),
    SetCursorSize(u32),
    ApplyCursorThemeByIndex(usize),
    SetIdleTimeout(Option<u64>),
    SetLockOnIdle(bool),
    SetSuspendAfter(Option<u64>),
    /// By its place in `PowerProfile::ALL`.
    SetPowerProfile(usize),
    Access(crate::access_settings::AccessAction),
    SetLayout(DesktopLayout),
    /// Windows on top of each other, or side by side.
    SetFreeWindows(bool),
    /// `None` follows the system.
    SetLanguage(Option<niwoe_i18n::Language>),
    SetInput(crate::input_settings::InputChange),
    KeepOutputChange,
    RevertOutputChange,
    ToggleMute(crate::audio::Flow),
    TestMicrophone,
    SetDefaultAudioOutput(usize),
    SetDefaultAudioInput(usize),
    ActivateConnection(usize),
    WifiConnect(usize),
    ToggleBluetoothPower,
    ToggleBluetoothScan,
    BluetoothDevice(usize),
    SetDefaultPrinter(usize),
    SetUpPrinter(usize),
    RemovePrinter(usize),
    PrintTestPage,
    SearchPrinters,
    /// Set up an old printer with a driver, in its own program.
    PrinterWithDriver,
    BrowseWallpaper,
    PinnedMoveUp(usize),
    PinnedMoveDown(usize),
    PinnedRemove(usize),
    PinnedOpenAdd,
    PinnedCloseAdd,
    PinnedAddApp(usize),
    Workspace(crate::workspace_settings::PageAction),
    SetPrimaryOutput(usize),
    SetDisplayUse(niwoe_config::DisplayUse),
    /// Choose the output the display page changes.
    SelectOutput(usize),
    /// Put the chosen output on this side of the others.
    ArrangeOutput(crate::output_layout::Side),
    /// Scale the chosen output, in thousandths.
    SetOutputScale(u32),
    /// Turn the chosen output.
    SetOutputTransform(&'static str),
    SetOutputMode {
        output_index: usize,
        mode_index: usize,
    },
    /// Standard-Apps: open or close the programs of the category at this
    /// index of `DefaultAppCategory::ALL`.
    DefaultAppsToggleGroup(usize),
    /// Open or close the programs of a single type (sub page).
    DefaultAppsToggleType(usize),
    /// Choose the program at this index of the open category or type.
    DefaultAppsPick(usize),
    /// The store, searched for programs of the category at this index.
    DefaultAppsStore(usize),
    /// The sub page "Alle Dateitypen einzeln".
    DefaultAppsTypes,
    /// "Auf Vorgaben zurücksetzen".
    DefaultAppsReset,
    /// Close the open programs, else the sub page.
    DefaultAppsClosePicker,
    /// Show or hide a part of the panel.
    PanelPart(niwoe_config::panel_preferences::PanelModule),
    /// The "Updates" page: check again, install all, cancel, log.
    Updates(UpdatesAction),
    /// The page "Wiederherstellung".
    Restore(crate::updates::restore::Action),
    /// The page "Datensicherung".
    Backup(crate::backup::Action),
    User(crate::users::Action),
    Clock(crate::clock_settings::Action),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UpdatesAction {
    Check,
    Install,
    Cancel,
    ToggleLog,
}

pub(crate) const DEFAULT_APPS_GROUP_PREFIX: &str = "default-apps-group-";
pub(crate) const DEFAULT_APPS_TYPE_PREFIX: &str = "default-apps-type-";
pub(crate) const DEFAULT_APPS_CHOICE_PREFIX: &str = "default-apps-choice-";
pub(crate) const DEFAULT_APPS_STORE_PREFIX: &str = "default-apps-store-";

pub(crate) fn action_for_id(id: &str) -> Option<WidgetAction> {
    exact_action_for_id(id)
        .or_else(|| {
            let (area, button) = crate::settings_view::head_button(id)?;
            Some(WidgetAction::PageWindow(area, button))
        })
        .or_else(|| crate::settings_view::list_for_id(id).map(WidgetAction::ToggleList))
        .or_else(|| crate::store_view::ids::action_for_id(id).map(WidgetAction::Store))
        .or_else(|| crate::input_settings::change_for_id(id).map(WidgetAction::SetInput))
        .or_else(|| crate::workspace_settings::PageAction::parse(id).map(WidgetAction::Workspace))
        .or_else(|| {
            crate::control_center::all_pages()
                .find(|page| page.id() == id)
                .or_else(|| crate::control_center::page_of_link(id))
                .map(WidgetAction::OpenControlCenter)
        })
        .or_else(|| parse_indexed_action(id, LOOK_WORLD_PREFIX, WidgetAction::SetWorld))
        .or_else(|| {
            parse_indexed_action(
                id,
                SETTINGS_WALLPAPER_PREFIX,
                WidgetAction::ApplyWallpaperByIndex,
            )
        })
        .or_else(|| {
            parse_indexed_action(id, CURSOR_SIZE_PREFIX, |n| {
                WidgetAction::SetCursorSize(n as u32)
            })
        })
        .or_else(|| {
            parse_indexed_action(
                id,
                CURSOR_THEME_PREFIX,
                WidgetAction::ApplyCursorThemeByIndex,
            )
        })
        .or_else(|| {
            parse_indexed_action(id, IDLE_TIMEOUT_PREFIX, |n| {
                WidgetAction::SetIdleTimeout(Some(n as u64))
            })
        })
        .or_else(|| {
            parse_indexed_action(id, SUSPEND_PREFIX, |n| {
                WidgetAction::SetSuspendAfter(Some(n as u64))
            })
        })
        .or_else(|| parse_indexed_action(id, PROFILE_PREFIX, WidgetAction::SetPowerProfile))
        .or_else(|| {
            parse_indexed_action(
                id,
                AUDIO_DEFAULT_OUT_PREFIX,
                WidgetAction::SetDefaultAudioOutput,
            )
        })
        .or_else(|| {
            parse_indexed_action(
                id,
                AUDIO_DEFAULT_IN_PREFIX,
                WidgetAction::SetDefaultAudioInput,
            )
        })
        .or_else(|| parse_indexed_action(id, NET_CONNECT_PREFIX, WidgetAction::ActivateConnection))
        .or_else(|| parse_indexed_action(id, WIFI_CONNECT_PREFIX, WidgetAction::WifiConnect))
        .or_else(|| {
            parse_indexed_action(id, RESTORE_ASK_PREFIX, |i| {
                WidgetAction::Restore(RestoreAction::Ask(i))
            })
        })
        .or_else(|| crate::backup::Action::parse(id).map(WidgetAction::Backup))
        .or_else(|| crate::users::Action::parse(id).map(WidgetAction::User))
        .or_else(|| crate::clock_settings::Action::parse(id).map(WidgetAction::Clock))
        .or_else(|| parse_indexed_action(id, BT_DEVICE_PREFIX, WidgetAction::BluetoothDevice))
        .or_else(|| {
            parse_indexed_action(id, PRINTER_DEFAULT_PREFIX, WidgetAction::SetDefaultPrinter)
        })
        .or_else(|| parse_indexed_action(id, PRINTER_SET_UP_PREFIX, WidgetAction::SetUpPrinter))
        .or_else(|| parse_indexed_action(id, PRINTER_REMOVE_PREFIX, WidgetAction::RemovePrinter))
        .or_else(|| parse_indexed_action(id, PINNED_MOVE_UP_PREFIX, WidgetAction::PinnedMoveUp))
        .or_else(|| parse_indexed_action(id, PINNED_MOVE_DOWN_PREFIX, WidgetAction::PinnedMoveDown))
        .or_else(|| parse_indexed_action(id, PINNED_REMOVE_PREFIX, WidgetAction::PinnedRemove))
        .or_else(|| parse_indexed_action(id, PINNED_ADD_APP_PREFIX, WidgetAction::PinnedAddApp))
        .or_else(|| {
            parse_indexed_action(id, DISPLAY_PRIMARY_PREFIX, WidgetAction::SetPrimaryOutput)
        })
        .or_else(|| parse_indexed_action(id, DISPLAY_SELECT_PREFIX, WidgetAction::SelectOutput))
        .or_else(|| crate::settings_view::display_action_for_id(id))
        .or_else(|| {
            crate::control_center::panel_modules::switched_by(id).map(WidgetAction::PanelPart)
        })
        .or_else(|| parse_display_mode_select_action(id))
        .or_else(|| {
            parse_indexed_action(
                id,
                DEFAULT_APPS_GROUP_PREFIX,
                WidgetAction::DefaultAppsToggleGroup,
            )
        })
        .or_else(|| {
            parse_indexed_action(
                id,
                DEFAULT_APPS_TYPE_PREFIX,
                WidgetAction::DefaultAppsToggleType,
            )
        })
        .or_else(|| {
            parse_indexed_action(
                id,
                DEFAULT_APPS_CHOICE_PREFIX,
                WidgetAction::DefaultAppsPick,
            )
        })
        .or_else(|| {
            parse_indexed_action(
                id,
                DEFAULT_APPS_STORE_PREFIX,
                WidgetAction::DefaultAppsStore,
            )
        })
}

fn exact_action_for_id(id: &str) -> Option<WidgetAction> {
    match id {
        "panel-launcher" => Some(WidgetAction::ToggleSettings), // panel button now opens settings directly? no — keep as toggle
        crate::settings_view::SETTINGS_BACK => Some(WidgetAction::StepSettings { forward: false }),
        crate::settings_view::SETTINGS_FORWARD => {
            Some(WidgetAction::StepSettings { forward: true })
        }
        "panel-network" => Some(WidgetAction::ToggleNetworkPopup),
        "panel-workspace" => Some(WidgetAction::ToggleWorkspacePopup),
        "panel-clock" => Some(WidgetAction::ToggleCalendar),
        "power-off" => Some(WidgetAction::PowerOff),
        "power-restart" => Some(WidgetAction::PowerRestart),
        "power-sleep" => Some(WidgetAction::PowerSleep),
        "power-lock" => Some(WidgetAction::PowerLock),
        "power-logout" => Some(WidgetAction::PowerLogout),
        "launcher-settings" => Some(WidgetAction::ToggleSettings),
        "default-apps-types" => Some(WidgetAction::DefaultAppsTypes),
        "default-apps-reset" => Some(WidgetAction::DefaultAppsReset),
        "restore-go" => Some(WidgetAction::Restore(RestoreAction::Go)),
        "restore-no" => Some(WidgetAction::Restore(RestoreAction::Back)),
        "updates-check" => Some(WidgetAction::Updates(UpdatesAction::Check)),
        "updates-install" => Some(WidgetAction::Updates(UpdatesAction::Install)),
        "updates-cancel" => Some(WidgetAction::Updates(UpdatesAction::Cancel)),
        "updates-log" => Some(WidgetAction::Updates(UpdatesAction::ToggleLog)),
        "default-apps-back" => Some(WidgetAction::DefaultAppsClosePicker),
        "wallpaper-mode-fill" => Some(WidgetAction::SetWallpaperMode(
            niwoe_config::WallpaperMode::Fill,
        )),
        "wallpaper-mode-fit" => Some(WidgetAction::SetWallpaperMode(
            niwoe_config::WallpaperMode::Fit,
        )),
        "wallpaper-mode-center" => Some(WidgetAction::SetWallpaperMode(
            niwoe_config::WallpaperMode::Center,
        )),
        "wallpaper-mode-tile" => Some(WidgetAction::SetWallpaperMode(
            niwoe_config::WallpaperMode::Tile,
        )),
        "wallpaper-browse" => Some(WidgetAction::BrowseWallpaper),
        "wallpaper-login-on" => Some(WidgetAction::SetWallpaperOnLogin(true)),
        "wallpaper-login-off" => Some(WidgetAction::SetWallpaperOnLogin(false)),
        "pinned-add-open" => Some(WidgetAction::PinnedOpenAdd),
        "pinned-add-close" => Some(WidgetAction::PinnedCloseAdd),
        "idle-timeout-off" => Some(WidgetAction::SetIdleTimeout(None)),
        "idle-suspend-off" => Some(WidgetAction::SetSuspendAfter(None)),
        "language-system" => Some(WidgetAction::SetLanguage(None)),
        "language-de" => Some(WidgetAction::SetLanguage(Some(
            niwoe_i18n::Language::German,
        ))),
        "language-en" => Some(WidgetAction::SetLanguage(Some(
            niwoe_i18n::Language::English,
        ))),
        "layout-floating" => Some(WidgetAction::SetLayout(DesktopLayout::Floating)),
        "layout-free" => Some(WidgetAction::SetFreeWindows(true)),
        "layout-tiled" => Some(WidgetAction::SetFreeWindows(false)),
        "layout-compact" => Some(WidgetAction::SetLayout(DesktopLayout::Compact)),
        id if id.starts_with("access-") => {
            crate::access_settings::action_for_id(id).map(WidgetAction::Access)
        }
        "idle-lock-on" => Some(WidgetAction::SetLockOnIdle(true)),
        "idle-lock-off" => Some(WidgetAction::SetLockOnIdle(false)),
        "display-side-left" => Some(WidgetAction::ArrangeOutput(
            crate::output_layout::Side::Left,
        )),
        "display-side-right" => Some(WidgetAction::ArrangeOutput(
            crate::output_layout::Side::Right,
        )),
        "display-side-above" => Some(WidgetAction::ArrangeOutput(
            crate::output_layout::Side::Above,
        )),
        "display-side-below" => Some(WidgetAction::ArrangeOutput(
            crate::output_layout::Side::Below,
        )),
        "display-extend" => Some(WidgetAction::SetDisplayUse(
            niwoe_config::DisplayUse::Extend,
        )),
        "display-mirror" => Some(WidgetAction::SetDisplayUse(
            niwoe_config::DisplayUse::Mirror,
        )),
        "display-keep" => Some(WidgetAction::KeepOutputChange),
        "display-revert" => Some(WidgetAction::RevertOutputChange),
        "mute-toggle" => Some(WidgetAction::ToggleMute(crate::audio::Flow::Out)),
        "input-mute-toggle" => Some(WidgetAction::ToggleMute(crate::audio::Flow::In)),
        "mic-test" => Some(WidgetAction::TestMicrophone),
        "bt-power-toggle" => Some(WidgetAction::ToggleBluetoothPower),
        "bt-scan-toggle" => Some(WidgetAction::ToggleBluetoothScan),
        "look-dark" => Some(WidgetAction::SetLookLight(false)),
        "look-light" => Some(WidgetAction::SetLookLight(true)),
        "printer-test" => Some(WidgetAction::PrintTestPage),
        "printer-search" => Some(WidgetAction::SearchPrinters),
        "printer-driver" => Some(WidgetAction::PrinterWithDriver),
        _ => None,
    }
}

fn parse_indexed_action(
    id: &str,
    prefix: &str,
    action: impl FnOnce(usize) -> WidgetAction,
) -> Option<WidgetAction> {
    id.strip_prefix(prefix)?.parse::<usize>().ok().map(action)
}

fn parse_display_mode_select_action(id: &str) -> Option<WidgetAction> {
    let rest = id.strip_prefix(DISPLAY_MODE_SELECT_PREFIX)?;
    let (output, mode) = rest.split_once('-')?;
    Some(WidgetAction::SetOutputMode {
        output_index: output.parse().ok()?,
        mode_index: mode.parse().ok()?,
    })
}

#[cfg(test)]
mod tests {
    use super::{action_for_id, WidgetAction};

    #[test]
    fn action_for_id_power_off() {
        assert_eq!(action_for_id("power-off"), Some(WidgetAction::PowerOff));
    }

    #[test]
    fn action_for_id_power_logout() {
        assert_eq!(
            action_for_id("power-logout"),
            Some(WidgetAction::PowerLogout)
        );
    }

    #[test]
    fn action_for_id_settings_category() {
        assert_eq!(
            action_for_id("settings-cat-display"),
            Some(WidgetAction::OpenControlCenter(
                crate::control_center::Page::Settings(
                    crate::settings_view::SettingsCategory::Display
                )
            ))
        );
        assert_eq!(
            action_for_id("settings-cat-theme"),
            Some(WidgetAction::OpenControlCenter(
                crate::control_center::Page::Settings(
                    crate::settings_view::SettingsCategory::Theme
                )
            ))
        );
    }

    #[test]
    fn action_for_id_indexed_ids() {
        assert_eq!(
            action_for_id("look-world-3"),
            Some(WidgetAction::SetWorld(3))
        );
        assert_eq!(
            action_for_id("pinned-remove-8"),
            Some(WidgetAction::PinnedRemove(8))
        );
        assert_eq!(
            action_for_id("display-mode-select-1-3"),
            Some(WidgetAction::SetOutputMode {
                output_index: 1,
                mode_index: 3
            })
        );
        assert_eq!(
            action_for_id("display-zoom-150"),
            Some(WidgetAction::SetOutputScale(1500))
        );
        assert_eq!(
            action_for_id("display-turn-90"),
            Some(WidgetAction::SetOutputTransform("90"))
        );
    }

    #[test]
    fn action_for_id_cursor_size() {
        assert_eq!(
            action_for_id("cursor-size-32"),
            Some(WidgetAction::SetCursorSize(32))
        );
        assert_eq!(action_for_id("cursor-size-"), None);
        assert_eq!(action_for_id("cursor-size-big"), None);
    }

    #[test]
    fn action_for_id_cursor_theme() {
        assert_eq!(
            action_for_id("cursor-theme-3"),
            Some(WidgetAction::ApplyCursorThemeByIndex(3))
        );
        // cursor-size and cursor-theme share the "cursor-" stem but route apart.
        assert_eq!(
            action_for_id("cursor-size-24"),
            Some(WidgetAction::SetCursorSize(24))
        );
        assert_eq!(action_for_id("cursor-theme-"), None);
        assert_eq!(action_for_id("cursor-theme-x"), None);
    }

    #[test]
    fn action_for_id_idle_timeout() {
        assert_eq!(
            action_for_id("idle-timeout-300"),
            Some(WidgetAction::SetIdleTimeout(Some(300)))
        );
        assert_eq!(
            action_for_id("idle-timeout-off"),
            Some(WidgetAction::SetIdleTimeout(None))
        );
        assert_eq!(action_for_id("idle-timeout-"), None);
        assert_eq!(action_for_id("idle-timeout-nope"), None);
    }

    #[test]
    fn action_for_id_lock_on_idle_matches_the_power_page_chips() {
        for (id, lock, _) in crate::settings_view::LOCK_ON_IDLE_OPTIONS {
            assert_eq!(action_for_id(id), Some(WidgetAction::SetLockOnIdle(lock)));
        }
    }

    #[test]
    fn action_for_id_language_matches_the_chips() {
        for (id, language, _) in crate::settings_view::LANGUAGE_OPTIONS {
            assert_eq!(action_for_id(id), Some(WidgetAction::SetLanguage(language)));
        }
    }

    #[test]
    fn mute_has_an_action_and_the_slider_none() {
        assert_eq!(
            action_for_id("mute-toggle"),
            Some(WidgetAction::ToggleMute(crate::audio::Flow::Out))
        );
        // Set by dragging, not by a click.
        assert_eq!(action_for_id(crate::settings_view::VOLUME_SLIDER), None);
    }

    #[test]
    fn action_for_id_default_audio_device() {
        assert_eq!(
            action_for_id("audio-default-out-2"),
            Some(WidgetAction::SetDefaultAudioOutput(2))
        );
        assert_eq!(
            action_for_id("audio-default-in-0"),
            Some(WidgetAction::SetDefaultAudioInput(0))
        );
        assert_eq!(action_for_id("audio-default-out-"), None);
        assert_eq!(action_for_id("audio-default-in-x"), None);
    }

    #[test]
    fn action_for_id_activate_connection() {
        assert_eq!(
            action_for_id("net-connect-1"),
            Some(WidgetAction::ActivateConnection(1))
        );
        assert_eq!(action_for_id("net-connect-"), None);
        assert_eq!(action_for_id("net-connect-x"), None);
    }

    #[test]
    fn action_for_id_wifi_connect() {
        assert_eq!(
            action_for_id("wifi-connect-3"),
            Some(WidgetAction::WifiConnect(3))
        );
        assert_eq!(action_for_id("wifi-connect-"), None);
        assert_eq!(action_for_id("wifi-connect-x"), None);
    }

    #[test]
    fn action_for_id_bluetooth() {
        assert_eq!(
            action_for_id("bt-power-toggle"),
            Some(WidgetAction::ToggleBluetoothPower)
        );
        assert_eq!(
            action_for_id("bt-scan-toggle"),
            Some(WidgetAction::ToggleBluetoothScan)
        );
        assert_eq!(
            action_for_id("bt-device-2"),
            Some(WidgetAction::BluetoothDevice(2))
        );
        assert_eq!(action_for_id("bt-device-"), None);
        assert_eq!(action_for_id("bt-device-x"), None);
    }

    #[test]
    fn action_for_id_indexed_ids_reject_malformed_suffixes() {
        assert_eq!(action_for_id("look-world-"), None);
        assert_eq!(action_for_id("look-world-abc"), None);
    }

    #[test]
    fn action_for_id_unknown() {
        assert_eq!(action_for_id("unknown-id"), None);
        assert_eq!(action_for_id(""), None);
    }

    #[test]
    fn every_choice_of_the_power_page_does_something() {
        for (secs, id, _) in crate::settings_view::SUSPEND_OPTIONS {
            assert_eq!(
                action_for_id(id),
                Some(WidgetAction::SetSuspendAfter(*secs))
            );
        }
        for (i, id) in crate::settings_view::PROFILE_IDS.into_iter().enumerate() {
            assert_eq!(action_for_id(id), Some(WidgetAction::SetPowerProfile(i)));
        }
    }
}

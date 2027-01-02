use super::*;

fn tree(width: u32, height: u32, category: SettingsCategory, form: FormView) -> Box<dyn Widget> {
    tree_with(
        width,
        height,
        category,
        form,
        &super::layout_tests::SHIPPED_SHORTCUTS,
        &ThemeConfig::default(),
    )
}

/// Full provider lists, the given shortcuts, drawn for `config`.
pub(super) fn tree_with(
    width: u32,
    height: u32,
    category: SettingsCategory,
    form: FormView,
    shortcuts: &crate::shortcuts::ShortcutList,
    config: &ThemeConfig,
) -> Box<dyn Widget> {
    let size = (width, height);
    let users = (&crate::users::UserState::default(), None);
    let clock = (&crate::clock_settings::ClockState::default(), None);
    tree_with_state(size, category, form, shortcuts, config, users, clock)
}

pub(super) type UsersOf<'a> = (&'a crate::users::UserState, Option<&'a crate::users::Edit>);
/// The weather is on, with a place.
fn weather_chosen() -> &'static niwoe_config::Weather {
    static CHOSEN: std::sync::OnceLock<niwoe_config::Weather> = std::sync::OnceLock::new();
    CHOSEN.get_or_init(|| niwoe_config::Weather {
        on: true,
        place: niwoe_config::WeatherPlace::new("Hamburg", 5355, 999),
    })
}

pub(super) type ClockOf<'a> = (
    &'a crate::clock_settings::ClockState,
    Option<&'a crate::clock_settings::Edit>,
);

pub(super) fn tree_with_state(
    (width, height): (u32, u32),
    category: SettingsCategory,
    form: FormView,
    shortcuts: &crate::shortcuts::ShortcutList,
    config: &ThemeConfig,
    (user_accounts, user_edit): UsersOf<'_>,
    (clock_state, clock_edit): ClockOf<'_>,
) -> Box<dyn Widget> {
    let devices: Vec<_> = (0..8)
        .map(|i| AudioDevice {
            id: 5000 + i,
            name: format!("Gerät {i} {}", "Langer Gerätename ".repeat(20)),
            volume_percent: Some(84),
            muted: false,
            is_default: i == 0,
        })
        .collect();
    let audio = AudioSnapshot {
        mic_test: Default::default(),
        service: AudioServiceState::Running,
        default_output: Some(devices[0].clone()),
        default_input: Some(devices[0].clone()),
        outputs: devices.clone(),
        inputs: devices,
        listening: vec!["Firefox".into()],
    };
    let profiles: Vec<_> = (0..8)
        .map(|i| ConnectionProfile {
            name: format!("Profil {i} {}", "Langer Profilname ".repeat(20)),
            type_label: "Ethernet".into(),
            active: i == 0,
        })
        .collect();
    let wifi: Vec<_> = (0..10)
        .map(|i| WifiNetwork {
            ssid: format!("WLAN {i} {}", "Langer WLANname ".repeat(20)),
            signal: 99,
            secured: true,
            in_use: i == 0,
            bssid: String::new(),
        })
        .collect();
    let bluetooth = BluetoothSnapshot {
        adapter_present: true,
        powered: true,
        scanning: false,
        device_status_available: true,
        devices: (0..8)
            .map(|i| crate::bluetooth::BluetoothDevice {
                address: format!("AA:BB:CC:DD:EE:{i:02}"),
                name: "Langer Bluetoothname ".repeat(20),
                paired: true,
                connected: i == 0,
                battery: None,
            })
            .collect(),
    };
    build_settings_widget_tree(
        width,
        height,
        &SettingsState {
            window: Default::default(),
            selected: category,
            search: "",
            form,
            volume: None,
            brightness: None,
            panel: &Default::default(),
            glass_border: crate::ui::tokens::glass_border_from_config(config),
            way: [false; 2],
            current_theme: &super::theme_tests::theme_name_of(config),
            available_wallpapers: &[],
            wallpaper_thumbnails: &[],
            current_wallpaper: None,
            wallpaper_mode: WallpaperMode::Fill,
            wallpaper_on_login: false,
            access: Default::default(),
            shell_percent: 100,
            cursor_size: 24,
            cursor_previews: &crate::cursor::preview::CursorPreviews::default(),
            available_cursor_themes: &[],
            current_cursor_theme: "",
            idle_timeout_secs: None,
            lock_on_idle: true,
            power: PowerPage {
                profile: Some(crate::power_profile::PowerProfile::Standard),
                can_suspend: true,
                suspend_after: None,
            },
            language: None,
            input: &niwoe_config::InputConfig::default(),
            touchpad_present: false,
            display_trial_seconds: None,
            mirrored: Some(false),
            output_workspaces: &[],
            display_pages: DisplayPages::default(),
            printer_snapshot: &super::printers_tests::snapshot(8),
            audio_snapshot: &audio,
            system_info: &SystemInfo::default(),
            user_accounts,
            user_edit,
            clock_state,
            clock_edit,
            clock_style: Default::default(),
            weather: weather_chosen(),
            network_state: &NetworkState::Connected {
                kind: crate::network::ConnectionKind::Wifi { signal: Some(99) },
                connection_name: "Langer aktiver Verbindungsname ".repeat(20),
            },
            network_profiles: &profiles,
            network_list_status: crate::network::ListStatus {
                profiles_available: true,
                wifi_available: true,
            },
            bluetooth_snapshot: &bluetooth,
            wifi_networks: &wifi,
            armed_power: None,
            default_apps: &crate::default_apps::PageState::default(),
            workspaces: Default::default(),
            shortcuts,
            updates: &crate::updates::View::default(),
            backup: &crate::backup::View::default(),
        },
        &crate::ui::tokens::theme_from_config(config),
    )
}

#[test]
fn every_device_can_be_reached_and_the_one_in_use_does_nothing() {
    let viewport = niwoe_ui::PixelSize {
        width: 1040,
        height: 700,
    };
    for (category, open, ids) in [
        (SettingsCategory::Network, None, NETWORK_PROFILE_IDS),
        (SettingsCategory::Network, None, WIFI_NETWORK_IDS),
        (SettingsCategory::Bluetooth, None, BT_DEVICE_IDS),
        (
            SettingsCategory::Sound,
            Some(LIST_SOUND_OUTPUT),
            AUDIO_OUTPUT_IDS,
        ),
        (
            SettingsCategory::Sound,
            Some(LIST_SOUND_INPUT),
            AUDIO_INPUT_IDS,
        ),
    ] {
        let root = tree(1040, 700, category, FormView { scroll: 0, open });
        let layout = niwoe_ui::compute_layout(root.as_ref(), viewport).unwrap();
        let targets = crate::widget_traversal::reachable_targets(root.as_ref(), &layout, viewport);
        for (index, id) in ids.iter().enumerate() {
            let there = targets.iter().any(|(other, _)| other == id);
            // A list shows also what is chosen.
            assert_eq!(there, index > 0 || open.is_some(), "{id}");
            assert!(crate::widget_action::action_for_id(id).is_some(), "{id}");
        }
    }
}

#[test]
fn bluetooth_is_searched_only_when_on_and_not_searching_already() {
    for (powered, scanning) in [(false, false), (true, false), (true, true)] {
        let row = bluetooth_search_row(&BluetoothSnapshot {
            adapter_present: true,
            powered,
            scanning,
            device_status_available: true,
            devices: Vec::new(),
        });
        let id = row.children()[0].id();
        assert_eq!(id.is_some(), powered && !scanning);
    }
}

#[test]
fn print_jobs_are_counted_in_words() {
    assert_eq!(printer_job_count_label(1), "1 Druckauftrag");
    assert_eq!(printer_job_count_label(3), "3 Druckaufträge");
}

#[test]
fn what_is_dragged_can_be_reached_too() {
    let viewport = niwoe_ui::PixelSize {
        width: 1040,
        height: 700,
    };
    let shown = crate::control_center::panel_modules::PanelUi::default().modules;
    for (category, count) in [
        (SettingsCategory::Sound, 2),
        (SettingsCategory::Layout, shown.len()),
    ] {
        let root = tree(1040, 700, category, FormView::default());
        let layout = niwoe_ui::compute_layout(root.as_ref(), viewport).unwrap();
        let targets = crate::widget_traversal::focus_targets(root.as_ref(), &layout, viewport);
        let dragged = targets.iter().filter(|(id, _)| is_dragged(id)).count();
        assert_eq!(dragged, count, "{category:?}");
    }
}

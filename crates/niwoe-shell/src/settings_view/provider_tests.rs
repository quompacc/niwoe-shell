use super::*;

fn tree(width: u32, height: u32, category: SettingsCategory, page: usize) -> Box<dyn Widget> {
    tree_with(
        width,
        height,
        category,
        page,
        &super::layout_tests::SHIPPED_SHORTCUTS,
        &ThemeConfig::default(),
    )
}

/// Full provider lists, the given shortcuts, drawn for `config`.
pub(super) fn tree_with(
    width: u32,
    height: u32,
    category: SettingsCategory,
    page: usize,
    shortcuts: &crate::shortcuts::ShortcutList,
    config: &ThemeConfig,
) -> Box<dyn Widget> {
    tree_with_updates(
        width,
        height,
        category,
        page,
        shortcuts,
        config,
        &crate::updates::View::default(),
    )
}

pub(super) fn tree_with_updates(
    width: u32,
    height: u32,
    category: SettingsCategory,
    page: usize,
    shortcuts: &crate::shortcuts::ShortcutList,
    config: &ThemeConfig,
    updates: &crate::updates::View,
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
        service: AudioServiceState::Running,
        default_output: Some(devices[0].clone()),
        default_input: Some(devices[0].clone()),
        outputs: devices.clone(),
        inputs: devices,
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
            })
            .collect(),
    };
    build_settings_widget_tree(
        width,
        height,
        &SettingsState {
            selected: category,
            search: "",
            glass_border: crate::ui::tokens::glass_border_from_config(config),
            place: "",
            available_themes: &[],
            current_theme: "",
            available_wallpapers: &[],
            wallpaper_thumbnails: &[],
            wallpaper_page: 0,
            current_wallpaper: None,
            wallpaper_mode: WallpaperMode::Fill,
            wallpaper_on_login: false,
            cursor_size: 24,
            cursor_previews: &crate::cursor::preview::CursorPreviews::default(),
            available_cursor_themes: &[],
            current_cursor_theme: "",
            idle_timeout_secs: None,
            lock_on_idle: true,
            input: &niwoe_config::InputConfig::default(),
            touchpad_present: false,
            display_trial_seconds: None,
            pinned_apps: &[],
            output_workspaces: &[],
            display_mode_dropdown_open: None,
            display_pages: DisplayPages::default(),
            provider_page: page,
            printer_snapshot: &PrinterSnapshot {
                service: PrinterServiceState::Unavailable,
                default_printer: None,
                list_available: false,
                default_available: false,
                printers: Vec::new(),
                job_count: None,
            },
            audio_snapshot: &audio,
            system_info: &SystemInfo::default(),
            user_accounts: &crate::users::UserState::default(),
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
            pinned_adding: false,
            all_apps: &[],
            icon_cache: &IconCache::new(),
            armed_power: None,
            can_suspend: true,
            restart_pending: false,
            default_apps_index: None,
            default_apps_current: &std::collections::HashMap::new(),
            default_apps_picker_open: None,
            default_apps_page: 0,
            default_apps_status: &crate::default_apps::refresh::UiState::default(),
            workspaces: Default::default(),
            shortcuts,
            updates,
        },
        &crate::ui::tokens::theme_from_config(config),
    )
}

#[test]
fn full_provider_lists_keep_every_original_action_visible_and_reachable_on_every_page() {
    for (width, height) in [(1200, 820), (1040, 700)] {
        for (category, groups) in [
            (
                SettingsCategory::Network,
                vec![NETWORK_PROFILE_IDS, WIFI_NETWORK_IDS],
            ),
            (
                SettingsCategory::Sound,
                vec![AUDIO_OUTPUT_IDS, AUDIO_INPUT_IDS],
            ),
            (SettingsCategory::Bluetooth, vec![BT_DEVICE_IDS]),
        ] {
            let viewport = niwoe_ui::PixelSize { width, height };
            let body = page_body_height(height);
            let slots = provider_page_size(category, body);
            let count = groups.iter().map(|ids| ids.len()).max().unwrap();
            let pages = count.div_ceil(slots);
            let mut reached = std::collections::BTreeSet::new();
            for page in 0..pages {
                let root = tree(width, height, category, page);
                let layout = niwoe_ui::compute_layout(root.as_ref(), viewport).unwrap();
                super::card_tests::assert_card_holds_content(
                    root.as_ref(),
                    &layout,
                    "provider_tests.rs",
                );
                let targets =
                    crate::widget_traversal::focus_targets(root.as_ref(), &layout, viewport);
                for ids in &groups {
                    for index in provider_page_range(page, slots, count).filter(|i| *i < ids.len())
                    {
                        // Existing connected/default entries deliberately have no action.
                        if index == 0 {
                            assert!(!targets.iter().any(|(id, _)| *id == ids[0]));
                            continue;
                        }
                        let id = ids[index];
                        let (_, area) = targets
                            .iter()
                            .find(|(target, _)| *target == id)
                            .unwrap_or_else(|| {
                                panic!("{id} clipped at {width}x{height} page {page}")
                            });
                        assert!(area.x >= 0 && area.y >= 0);
                        assert!(
                            area.x + area.width <= width as i32
                                && area.y + area.height <= height as i32
                        );
                        let path = niwoe_ui::hit_test(
                            &layout,
                            niwoe_ui::PointerPosition {
                                x: area.x + area.width / 2,
                                y: area.y + area.height / 2,
                            },
                        )
                        .unwrap();
                        assert_eq!(
                            crate::widget_traversal::find_widget_at_path(root.as_ref(), &path)
                                .and_then(|w| w.id()),
                            Some(id)
                        );
                        assert!(crate::widget_action::action_for_id(id).is_some());
                        reached.insert(id);
                    }
                }
                assert_eq!(
                    targets
                        .iter()
                        .any(|(id, _)| *id == "provider-page-previous"),
                    page > 0
                );
                assert_eq!(
                    targets.iter().any(|(id, _)| *id == "provider-page-next"),
                    page + 1 < pages
                );
            }
            assert_eq!(
                reached.len(),
                groups.iter().map(|ids| ids.len() - 1).sum::<usize>()
            );
        }
    }
}

#[test]
fn paging_clamps_after_provider_refresh_and_counts_disclose_existing_caps() {
    assert_eq!(printer_job_count_label(Some(0)), "0 Druckaufträge");
    assert_eq!(printer_job_count_label(Some(1)), "1 Druckauftrag");
    assert_eq!(
        printer_job_count_label(None),
        "Druckaufträge nicht verfügbar"
    );
    assert_eq!(provider_page_range(999, 4, 8), 4..8);
    assert_eq!(provider_page_range(999, 4, 3), 0..3);
    assert_eq!(provider_page_range(999, 4, 0), 0..0);
    assert_eq!(provider_count_label(8, 12, "Geräte"), "8 von 12 Geräte");
    assert_eq!(provider_count_label(8, 8, "Geräte"), "8 Geräte");
    assert!(matches!(
        crate::widget_action::action_for_id("provider-page-next"),
        Some(crate::widget_action::WidgetAction::PageProviders { forward: true })
    ));
}

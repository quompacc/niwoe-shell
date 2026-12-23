use super::*;

#[test]
fn all_power_and_idle_actions_fit_and_are_reachable_on_the_minimum_canvas() {
    for (width, height) in [(1200, 820), (1040, 700)] {
        let viewport = niwoe_ui::PixelSize { width, height };
        let root = test_tree(width, height, SettingsCategory::Power, &[], 0);
        let layout = niwoe_ui::compute_layout(root.as_ref(), viewport).unwrap();
        let targets = crate::widget_traversal::focus_targets(root.as_ref(), &layout, viewport);
        let lock_ids = LOCK_ON_IDLE_OPTIONS.iter().map(|(id, _, _)| *id);
        for id in IDLE_TIMEOUT_OPTIONS
            .iter()
            .map(|(_, id, _)| *id)
            .chain(lock_ids)
            .chain([
                "power-sleep",
                "power-lock",
                "power-logout",
                "power-restart",
                "power-off",
            ])
        {
            let (_, area) = targets
                .iter()
                .find(|(target, _)| *target == id)
                .unwrap_or_else(|| panic!("{id} is clipped at {width}x{height}"));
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
                    .and_then(|widget| widget.id()),
                Some(id)
            );
        }
    }
}

#[test]
fn power_action_subtitles_fit_their_column_on_the_minimum_canvas() {
    let cc = niwoe_tokens::ControlCenter::DEFAULT;
    let content_w = cc.canvas_min_width - cc.sidebar_width as u32;
    let cell_w = (settings_group_inner_width(content_w) - SETTINGS_CHROME.option_gap) / 2;
    let s = niwoe_tokens::Spacing::DEFAULT;
    // Both icons: the leading symbol and, while armed, the trailing check.
    let text_w = cell_w - 2 * s.lg - 2 * (s.xl + s.md);
    let size = niwoe_tokens::Typography::DEFAULT.body_size as f32;
    for subtitle in [
        "Zweimal wählen zum Ausführen",
        "Erneut wählen zum Bestätigen",
    ] {
        let (measured, _) = niwoe_ui::effect::measure_text(subtitle, size);
        assert!(measured <= text_w, "{subtitle}: {measured} > {text_w}");
    }
}

#[test]
fn lock_runs_at_once_the_other_actions_ask_twice() {
    assert_eq!(power_subtitle("power-lock", false, false), "Sperrt sofort");
    assert_eq!(power_subtitle("power-lock", true, true), "Sperrt sofort");
    for id in ["power-sleep", "power-logout", "power-off"] {
        assert_eq!(
            power_subtitle(id, false, false),
            "Zweimal wählen zum Ausführen"
        );
        assert_eq!(
            power_subtitle(id, true, false),
            "Erneut wählen zum Bestätigen"
        );
    }
    assert_eq!(
        power_subtitle("power-restart", false, true),
        "Ein Neustart steht aus"
    );
}

#[test]
fn display_modes_keep_original_indices_and_all_targets_fit_every_page() {
    let outputs: Vec<_> = (0..16)
        .map(|output| OutputWorkspaceState {
            output_id: output + 1,
            output_name: Some(format!("connector-{output}")),
            primary: output == 0,
            modes: (0..64)
                .map(|mode| OutputModeState {
                    width: if mode == 3 { 0 } else { 1920 + mode },
                    height: 1080,
                    refresh_millihz: Some(60000),
                    current: mode == 0,
                    preferred: mode == 1,
                })
                .collect(),
            ..Default::default()
        })
        .collect();
    for (width, height) in [(1200, 820), (1040, 700)] {
        let viewport = niwoe_ui::PixelSize { width, height };
        let content_height = page_body_height(height);
        let slots = display_mode_page_size(content_height);
        for output in 0..outputs.len() {
            let indices = display_mode_indices(&outputs[output]);
            assert!(!indices.contains(&3));
            let pages = indices.len().div_ceil(slots);
            let mut reached = std::collections::BTreeSet::new();
            for page in 0..pages {
                let root = test_tree_with_display(
                    width,
                    height,
                    SettingsCategory::Display,
                    &[],
                    0,
                    &outputs,
                    Some(output),
                    DisplayPages {
                        output,
                        modes: page,
                        ..Default::default()
                    },
                    None,
                );
                let layout = niwoe_ui::compute_layout(root.as_ref(), viewport).unwrap();
                super::card_tests::assert_card_holds_content(
                    root.as_ref(),
                    &layout,
                    "layout_tests.rs",
                );
                let targets =
                    crate::widget_traversal::focus_targets(root.as_ref(), &layout, viewport);
                for &mode in indices.iter().skip(page * slots).take(slots) {
                    let id = display_mode_option_id(output, mode).unwrap();
                    let (_, area) = targets
                        .iter()
                        .find(|(target, _)| *target == id)
                        .unwrap_or_else(|| {
                            panic!("{id} is clipped at {width}x{height}, page {page}")
                        });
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
                            .and_then(|widget| widget.id()),
                        Some(id)
                    );
                    assert_eq!(
                        crate::widget_action::action_for_id(id),
                        Some(crate::widget_action::WidgetAction::SetOutputMode {
                            output_index: output,
                            mode_index: mode
                        })
                    );
                    reached.insert(mode);
                }
                for (id, enabled) in [
                    ("display-modes-previous", page > 0),
                    ("display-modes-next", page + 1 < pages),
                    ("display-outputs-previous", output > 0),
                    ("display-outputs-next", output + 1 < outputs.len()),
                ] {
                    assert_eq!(
                        targets.iter().any(|(target, _)| *target == id),
                        enabled,
                        "{id} output={output}, page={page}, {width}x{height}"
                    );
                }
            }
            assert_eq!(reached.into_iter().collect::<Vec<_>>(), indices);
        }
    }
}

#[test]
fn empty_display_snapshot_and_oversized_page_positions_are_safe() {
    for outputs in [Vec::new(), vec![OutputWorkspaceState::default()]] {
        let root = test_tree_with_display(
            1366,
            720,
            SettingsCategory::Display,
            &[],
            0,
            &outputs,
            Some(usize::MAX),
            DisplayPages {
                output: usize::MAX,
                modes: usize::MAX,
                ..Default::default()
            },
            None,
        );
        let viewport = niwoe_ui::PixelSize {
            width: 1366,
            height: 720,
        };
        let layout = niwoe_ui::compute_layout(root.as_ref(), viewport).unwrap();
        let targets = crate::widget_traversal::focus_targets(root.as_ref(), &layout, viewport);
        assert!(!targets
            .iter()
            .any(|(id, _)| id.starts_with("display-mode-")));
    }
}

#[test]
fn app_categories_and_twelve_cursor_themes_are_visible_and_pointer_reachable() {
    for category in [SettingsCategory::DefaultApps, SettingsCategory::Cursor] {
        for (width, height) in [(1200, 820), (1040, 700)] {
            let viewport = niwoe_ui::PixelSize { width, height };
            let root = test_tree(width, height, category, &[], 0);
            let layout = niwoe_ui::compute_layout(root.as_ref(), viewport).unwrap();
            let targets = crate::widget_traversal::focus_targets(root.as_ref(), &layout, viewport);
            let ids: Vec<_> = if category == SettingsCategory::Cursor {
                crate::cursor::CURSOR_THEME_WIDGET_IDS.to_vec()
            } else {
                // Archives have no program: their store pill is the target.
                (0..crate::default_apps::DefaultAppCategory::ALL.len())
                    .map(|i| {
                        if crate::default_apps::DefaultAppCategory::ALL[i]
                            == crate::default_apps::DefaultAppCategory::Archive
                        {
                            default_apps_store_id(i).unwrap()
                        } else {
                            default_apps_group_id(i).unwrap()
                        }
                    })
                    .collect()
            };
            for id in ids {
                let (_, area) = targets
                    .iter()
                    .find(|(target, _)| *target == id)
                    .unwrap_or_else(|| panic!("{id} is clipped at {width}x{height}"));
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
                        .and_then(|widget| widget.id()),
                    Some(id),
                );
            }
        }
    }
}

pub(super) fn test_tree(
    width: u32,
    height: u32,
    category: SettingsCategory,
    wallpapers: &[WallpaperEntry],
    page: usize,
) -> Box<dyn Widget> {
    test_tree_with_display(
        width,
        height,
        category,
        wallpapers,
        page,
        &[],
        None,
        DisplayPages::default(),
        None,
    )
}

/// The shortcut page shows NIWOE's shipped bindings.
pub(super) static SHIPPED_SHORTCUTS: std::sync::LazyLock<crate::shortcuts::ShortcutList> =
    std::sync::LazyLock::new(|| {
        crate::shortcuts::ShortcutList::Ready(crate::shortcuts::tests::shipped())
    });

#[allow(clippy::too_many_arguments)] // Fixture for the existing flat settings-state boundary.
pub(super) fn test_tree_with_display(
    width: u32,
    height: u32,
    category: SettingsCategory,
    wallpapers: &[WallpaperEntry],
    page: usize,
    outputs: &[OutputWorkspaceState],
    dropdown: Option<usize>,
    display_pages: DisplayPages,
    apps: Option<&crate::default_apps::PageState>,
) -> Box<dyn Widget> {
    test_tree_with_config(
        (width, height),
        category,
        (wallpapers, page),
        (outputs, dropdown, display_pages),
        apps,
        &ThemeConfig::default(),
    )
}

/// The page "Standard-Apps" with `apps`, drawn with `config`.
pub(super) fn test_tree_with_apps(
    width: u32,
    height: u32,
    apps: &crate::default_apps::PageState,
    config: &ThemeConfig,
) -> Box<dyn Widget> {
    test_tree_with_config(
        (width, height),
        SettingsCategory::DefaultApps,
        (&[], 0),
        (&[], None, DisplayPages::default()),
        Some(apps),
        config,
    )
}

fn test_tree_with_config(
    (width, height): (u32, u32),
    category: SettingsCategory,
    (wallpapers, page): (&[WallpaperEntry], usize),
    (outputs, dropdown, display_pages): (&[OutputWorkspaceState], Option<usize>, DisplayPages),
    apps: Option<&crate::default_apps::PageState>,
    config: &ThemeConfig,
) -> Box<dyn Widget> {
    let printer = PrinterSnapshot {
        service: PrinterServiceState::Unavailable,
        default_printer: None,
        list_available: false,
        default_available: false,
        printers: Vec::new(),
        job_count: None,
        notice: Default::default(),
    };
    let audio = AudioSnapshot::unavailable();
    let system = SystemInfo::default();
    let network = NetworkState::Disconnected;
    let bluetooth = BluetoothSnapshot::default();
    let icons = IconCache::new();
    let board = crate::default_apps::fixture::board();
    let apps = apps.unwrap_or(&board);
    let theme = crate::ui::tokens::theme_from_config(config);
    let cursor_themes = (0..12).map(|i| format!("Theme {i}")).collect::<Vec<_>>();
    build_settings_widget_tree(
        width,
        height,
        &SettingsState {
            selected: category,
            search: "",
            glass_border: niwoe_ui::style::Color::rgba(0, 0, 0, 0), // guard:allow: test state
            place: "",
            available_themes: &[],
            current_theme: "",
            available_wallpapers: wallpapers,
            wallpaper_thumbnails: &[],
            wallpaper_page: page,
            current_wallpaper: None,
            wallpaper_mode: WallpaperMode::Fill,
            wallpaper_on_login: false,
            access: Default::default(),
            shell_percent: 100,
            cursor_size: 24,
            cursor_previews: &crate::cursor::preview::CursorPreviews::default(),
            available_cursor_themes: &cursor_themes,
            current_cursor_theme: "",
            idle_timeout_secs: None,
            lock_on_idle: true,
            language: None,
            input: &niwoe_config::InputConfig::default(),
            touchpad_present: false,
            display_trial_seconds: display_pages.trial_in_tests,
            pinned_apps: &[],
            output_workspaces: outputs,
            display_mode_dropdown_open: dropdown,
            display_pages,
            provider_page: 0,
            printer_snapshot: &printer,
            audio_snapshot: &audio,
            system_info: &system,
            user_accounts: &crate::users::UserState::default(),
            network_state: &network,
            network_profiles: &[],
            network_list_status: crate::network::ListStatus::default(),
            bluetooth_snapshot: &bluetooth,
            wifi_networks: &[],
            pinned_adding: false,
            all_apps: &[],
            icon_cache: &icons,
            armed_power: None,
            can_suspend: true,
            restart_pending: false,
            default_apps: apps,
            workspaces: Default::default(),
            shortcuts: &SHIPPED_SHORTCUTS,
            updates: &crate::updates::View::default(),
        },
        &theme,
    )
}

#[test]
fn all_forty_wallpapers_have_pointer_and_keyboard_targets_across_pages() {
    let wallpapers: Vec<_> = (0..40)
        .map(|index| WallpaperEntry {
            display_name: format!("Bild {index:02} mit langem Katalognamen"),
            apply_path: format!("/test/{index}.png"),
            thumbnail_path: format!("/test/{index}.png"),
        })
        .collect();
    for (width, height) in [(1200, 820), (1040, 700)] {
        let viewport = niwoe_ui::PixelSize { width, height };
        let body_height = page_body_height(height);
        let slots = wallpaper_page_size(body_height);
        let mut reached = std::collections::BTreeSet::new();
        for page in 0..wallpapers.len().div_ceil(slots) {
            let root = test_tree(
                width,
                height,
                SettingsCategory::Wallpaper,
                &wallpapers,
                page,
            );
            let layout = niwoe_ui::compute_layout(root.as_ref(), viewport).unwrap();
            super::card_tests::assert_card_holds_content(root.as_ref(), &layout, "layout_tests.rs");
            let targets = crate::widget_traversal::focus_targets(root.as_ref(), &layout, viewport);
            for (index, &id) in WALLPAPER_WIDGET_IDS
                .iter()
                .enumerate()
                .take(((page + 1) * slots).min(wallpapers.len()))
                .skip(page * slots)
            {
                let (_, area) = targets
                    .iter()
                    .find(|(target, _)| *target == id)
                    .unwrap_or_else(|| panic!("{id} is clipped at {width}x{height}, page {page}"));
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
                        .and_then(|widget| widget.id()),
                    Some(id)
                );
                reached.insert(index);
            }
            for (id, _, _) in WALLPAPER_ON_LOGIN_OPTIONS {
                let (_, area) = targets
                    .iter()
                    .find(|(target, _)| *target == id)
                    .unwrap_or_else(|| panic!("{id} is clipped at {width}x{height}"));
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
                        .and_then(|widget| widget.id()),
                    Some(id)
                );
                assert_eq!(
                    crate::widget_action::action_for_id(id),
                    Some(crate::widget_action::WidgetAction::SetWallpaperOnLogin(
                        id == "wallpaper-login-on"
                    ))
                );
            }
            assert_eq!(
                targets
                    .iter()
                    .any(|(id, _)| *id == "wallpaper-page-previous"),
                page > 0
            );
            assert_eq!(
                targets.iter().any(|(id, _)| *id == "wallpaper-page-next"),
                (page + 1) * slots < wallpapers.len()
            );
        }
        assert_eq!(reached.len(), wallpapers.len());
    }
}

/// A longer English text must not push a control off the page.
#[test]
fn every_page_offers_the_same_controls_in_every_language() {
    for (width, height) in [(1200, 820), (1040, 700)] {
        for category in SettingsCategory::ALL.iter().flat_map(|group| group.iter()) {
            let ids = |language| {
                niwoe_i18n::with_language(language, || {
                    let viewport = niwoe_ui::PixelSize { width, height };
                    let root = test_tree(width, height, *category, &[], 0);
                    let layout = niwoe_ui::compute_layout(root.as_ref(), viewport).unwrap();
                    crate::widget_traversal::focus_targets(root.as_ref(), &layout, viewport)
                        .into_iter()
                        .map(|(id, _)| id)
                        .collect::<Vec<_>>()
                })
            };
            assert_eq!(
                ids(Language::English),
                ids(Language::German),
                "{category:?} at {width}x{height}"
            );
        }
    }
}

/// Every page as a picture in both languages, for a look at the texts:
/// `NIWOE_SETTINGS_PREVIEW=<dir> cargo test -p niwoe-shell`.
#[test]
fn every_page_as_a_picture_in_every_language() {
    let Some(dir) = std::env::var("NIWOE_SETTINGS_PREVIEW").ok() else {
        return;
    };
    let config = niwoe_config::ThemeConfig::default();
    for language in Language::ALL {
        niwoe_i18n::with_language(language, || {
            for category in SettingsCategory::ALL.iter().flat_map(|group| group.iter()) {
                let root = test_tree(1040, 700, *category, &[], 0);
                super::about_tests::paint(root.as_ref(), 1040, 700, &config)
                    .save_png(format!("{dir}/page-{}-{category:?}.png", language.code()))
                    .unwrap();
            }
        });
    }
}

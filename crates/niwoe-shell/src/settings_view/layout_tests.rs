use super::*;

/// The ids of a page and its scroll view, `form` as it is while open.
fn form_targets(
    (width, height): (u32, u32),
    category: SettingsCategory,
    form: FormView,
) -> (
    Vec<(&'static str, Rect)>,
    crate::widget_traversal::ScrollView,
) {
    let viewport = niwoe_ui::PixelSize { width, height };
    let root = test_form(width, height, category, form);
    let layout = niwoe_ui::compute_layout(root.as_ref(), viewport).unwrap();
    (
        crate::widget_traversal::reachable_targets(root.as_ref(), &layout, viewport),
        crate::widget_traversal::scroll_view(root.as_ref(), &layout).unwrap(),
    )
}

#[test]
fn a_list_shows_its_choices_only_while_it_is_open() {
    let ids = |open| {
        let form = FormView { scroll: 0, open };
        let (targets, _) = form_targets((1040, 700), SettingsCategory::Power, form);
        targets.into_iter().map(|(id, _)| id).collect::<Vec<_>>()
    };
    let closed = ids(None);
    let open = ids(Some(LIST_IDLE));
    for (_, id, _) in IDLE_TIMEOUT_OPTIONS {
        assert!(!closed.contains(id), "{id}");
        assert!(open.contains(id), "{id}");
    }
    // On: the switch turns it off.
    assert!(closed.contains(&"idle-lock-off") && !closed.contains(&"idle-lock-on"));
    for list in LISTS {
        assert_eq!(
            crate::widget_action::action_for_id(list),
            Some(crate::widget_action::WidgetAction::ToggleList(list))
        );
    }
}

#[test]
fn the_keyboard_scrolls_every_control_of_a_page_into_view() {
    for size in [(1200, 820), (1040, 700)] {
        for category in every_page() {
            let (targets, view) = form_targets(size, category, FormView::default());
            for (id, area) in targets
                .iter()
                // The head stays where it is.
                .filter(|(_, a)| a.x > view.area.x && a.y >= BAR.height)
            {
                let form = FormView {
                    scroll: view.showing(0, *area),
                    open: None,
                };
                let (now, _) = form_targets(size, category, form);
                let (_, area) = now.iter().find(|(other, _)| other == id).unwrap();
                assert!(
                    area.y >= view.area.y && area.y + area.height <= view.area.y + view.area.height,
                    "{id} of {category:?} at {size:?}"
                );
            }
        }
    }
}

#[test]
fn every_mode_of_every_display_is_in_the_open_list() {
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
    let viewport = niwoe_ui::PixelSize {
        width: 1040,
        height: 700,
    };
    for output in 0..outputs.len() {
        let page = |open| {
            let pages = DisplayPages {
                output,
                ..Default::default()
            };
            let before = FORM.replace(FormView { scroll: 0, open });
            let category = SettingsCategory::Display;
            let root = test_tree_with_display(1040, 700, category, &[], 0, &outputs, pages, None);
            FORM.set(before);
            let layout = niwoe_ui::compute_layout(root.as_ref(), viewport).unwrap();
            crate::widget_traversal::reachable_targets(root.as_ref(), &layout, viewport)
                .into_iter()
                .map(|(id, _)| id)
                .collect::<Vec<_>>()
        };
        let (list, displays) = (page(Some(LIST_DISPLAY_MODE)), page(Some(LIST_DISPLAY)));
        for mode in 0..64 {
            let id = display_mode_option_id(output, mode).unwrap();
            // Mode 3 has no size.
            assert_eq!(list.contains(&id), mode != 3, "{id}");
            assert!(!displays.contains(&id), "{id}");
            assert_eq!(
                crate::widget_action::action_for_id(id),
                Some(crate::widget_action::WidgetAction::SetOutputMode {
                    output_index: output,
                    mode_index: mode
                })
            );
        }
        // None of them has a place: they are chosen by name.
        assert!(DISPLAY_SELECT_IDS.iter().all(|id| displays.contains(id)));
    }
}

thread_local! {
    static BRIGHTNESS: std::cell::Cell<Option<u8>> = const { std::cell::Cell::new(None) };
}

#[test]
fn only_a_built_in_screen_with_a_light_has_the_slider() {
    let viewport = niwoe_ui::PixelSize {
        width: 1040,
        height: 700,
    };
    for (name, light, expected) in [
        ("eDP-1", Some(40), true),
        ("LVDS-1", Some(40), true),
        ("eDP-1", None, false),
        ("HDMI-A-1", Some(40), false),
    ] {
        let outputs = [OutputWorkspaceState {
            output_name: Some(name.into()),
            ..Default::default()
        }];
        BRIGHTNESS.set(light);
        let category = SettingsCategory::Display;
        let pages = DisplayPages::default();
        let root = test_tree_with_display(1040, 700, category, &[], 0, &outputs, pages, None);
        BRIGHTNESS.set(None);
        let layout = niwoe_ui::compute_layout(root.as_ref(), viewport).unwrap();
        let targets = crate::widget_traversal::reachable_targets(root.as_ref(), &layout, viewport);
        let found = targets.iter().any(|(id, _)| *id == BRIGHTNESS_SLIDER);
        assert_eq!(found, expected, "{name} {light:?}");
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
            DisplayPages {
                output: usize::MAX,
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
fn app_categories_are_reachable_and_hit_where_they_are_drawn() {
    for category in [SettingsCategory::DefaultApps] {
        for (width, height) in [(1200, 820), (1040, 700)] {
            let viewport = niwoe_ui::PixelSize { width, height };
            let root = test_tree(width, height, category, &[], 0);
            let layout = niwoe_ui::compute_layout(root.as_ref(), viewport).unwrap();
            let targets = crate::widget_traversal::focus_targets(root.as_ref(), &layout, viewport);
            // Archives have no program: their store pill is the target.
            let ids: Vec<_> = (0..crate::default_apps::DefaultAppCategory::ALL.len())
                .map(|i| {
                    if crate::default_apps::DefaultAppCategory::ALL[i]
                        == crate::default_apps::DefaultAppCategory::Archive
                    {
                        default_apps_store_id(i).unwrap()
                    } else {
                        default_apps_group_id(i).unwrap()
                    }
                })
                .collect();
            let reachable =
                crate::widget_traversal::reachable_targets(root.as_ref(), &layout, viewport);
            for id in ids {
                let there = reachable.iter().any(|(target, _)| *target == id);
                assert!(there, "{id} is missing at {width}x{height}");
                // One further down has to be scrolled to first.
                let Some((_, area)) = targets.iter().find(|(target, _)| *target == id) else {
                    continue;
                };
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

/// Every page of the navigation.
pub(super) fn every_page() -> impl Iterator<Item = SettingsCategory> {
    SettingsCategory::ALL
        .iter()
        .flat_map(|group| group.iter().copied())
}

thread_local! {
    static FORM: std::cell::Cell<FormView> = const {
        std::cell::Cell::new(FormView { scroll: 0, open: None })
    };
}

fn test_form(
    width: u32,
    height: u32,
    category: SettingsCategory,
    form: FormView,
) -> Box<dyn Widget> {
    let before = FORM.replace(form);
    let tree = test_tree(width, height, category, &[], 0);
    FORM.set(before);
    tree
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
    _page: usize,
    outputs: &[OutputWorkspaceState],
    display_pages: DisplayPages,
    apps: Option<&crate::default_apps::PageState>,
) -> Box<dyn Widget> {
    test_tree_with_config(
        (width, height),
        category,
        wallpapers,
        (outputs, display_pages),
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
        &[],
        (&[], DisplayPages::default()),
        Some(apps),
        config,
    )
}

fn test_tree_with_config(
    (width, height): (u32, u32),
    category: SettingsCategory,
    wallpapers: &[WallpaperEntry],
    (outputs, display_pages): (&[OutputWorkspaceState], DisplayPages),
    apps: Option<&crate::default_apps::PageState>,
    config: &ThemeConfig,
) -> Box<dyn Widget> {
    let printer = PrinterSnapshot {
        with_driver: false,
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
    let board = crate::default_apps::fixture::board();
    let apps = apps.unwrap_or(&board);
    let theme = crate::ui::tokens::theme_from_config(config);
    let cursor_themes = (0..12).map(|i| format!("Theme {i}")).collect::<Vec<_>>();
    build_settings_widget_tree(
        width,
        height,
        &SettingsState {
            window: Default::default(),
            selected: category,
            search: "",
            form: FORM.get(),
            volume: None,
            brightness: BRIGHTNESS.get(),
            panel: &Default::default(),
            glass_border: niwoe_ui::style::Color::rgba(0, 0, 0, 0), // guard:allow: test state
            way: [false; 2],
            current_theme: &super::theme_tests::theme_name_of(config),
            available_wallpapers: wallpapers,
            wallpaper_thumbnails: &[],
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
            power: PowerPage {
                profile: Some(crate::power_profile::PowerProfile::Standard),
                can_suspend: true,
                suspend_after: None,
            },
            language: None,
            input: &niwoe_config::InputConfig::default(),
            touchpad_present: false,
            display_trial_seconds: display_pages.trial_in_tests,
            mirrored: display_pages.mirrored_in_tests,
            output_workspaces: outputs,
            display_pages,
            printer_snapshot: &printer,
            audio_snapshot: &audio,
            system_info: &system,
            user_accounts: &crate::users::UserState::default(),
            user_edit: None,
            clock_state: &Default::default(),
            clock_edit: None,
            clock_style: Default::default(),
            weather: &Default::default(),
            network_state: &network,
            network_profiles: &[],
            network_list_status: crate::network::ListStatus::default(),
            bluetooth_snapshot: &bluetooth,
            wifi_networks: &[],
            armed_power: None,
            default_apps: apps,
            workspaces: Default::default(),
            shortcuts: &SHIPPED_SHORTCUTS,
            updates: &crate::updates::View::default(),
            backup: &crate::backup::View::default(),
        },
        &theme,
    )
}

#[test]
fn all_forty_wallpapers_can_be_scrolled_to_and_clicked() {
    let wallpapers: Vec<_> = (0..40)
        .map(|index| WallpaperEntry {
            display_name: format!("Bild {index:02} mit langem Katalognamen"),
            apply_path: format!("/test/{index}.png"),
            thumbnail_path: format!("/test/{index}.png"),
        })
        .collect();
    let viewport = niwoe_ui::PixelSize {
        width: 1040,
        height: 700,
    };
    let page = |scroll| {
        let before = FORM.replace(FormView { scroll, open: None });
        let root = test_tree(1040, 700, SettingsCategory::Theme, &wallpapers, 0);
        FORM.set(before);
        let layout = niwoe_ui::compute_layout(root.as_ref(), viewport).unwrap();
        (root, layout)
    };
    let (root, layout) = page(0);
    let view = crate::widget_traversal::scroll_view(root.as_ref(), &layout).unwrap();
    let all = crate::widget_traversal::reachable_targets(root.as_ref(), &layout, viewport);
    for id in WALLPAPER_WIDGET_IDS {
        let (_, area) = all.iter().find(|(other, _)| other == id).unwrap();
        let (root, layout) = page(view.showing(0, *area));
        let shown = crate::widget_traversal::focus_targets(root.as_ref(), &layout, viewport);
        let (_, area) = shown.iter().find(|(other, _)| other == id).unwrap();
        let middle = niwoe_ui::PointerPosition {
            x: area.x + area.width / 2,
            y: area.y + area.height / 2,
        };
        let path = niwoe_ui::hit_test(&layout, middle).unwrap();
        let hit = crate::widget_traversal::find_widget_at_path(root.as_ref(), &path);
        assert_eq!(hit.and_then(|widget| widget.id()), Some(*id));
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

include!("content/theme.rs");
include!("content/wallpaper.rs");
include!("content/display.rs");
include!("content/pinned_apps.rs");
include!("content/default_apps.rs");
include!("content/system_overview.rs");
include!("content/network.rs");
include!("content/power.rs");
include!("content/users.rs");
include!("content/bluetooth.rs");
include!("content/updates.rs");
include!("content/sound.rs");
include!("content/printers.rs");
include!("content/cursor.rs");
include!("content/input.rs");

/// Everything the settings pages show, borrowed from the shell. Built once
/// per draw by `NiwoeShell::settings_state`.
pub(crate) struct SettingsState<'a> {
    pub(crate) selected: SettingsCategory,
    pub(crate) search: &'a str,
    pub(crate) back_to_panel: bool,
    pub(crate) available_themes: &'a [String],
    pub(crate) current_theme: &'a str,
    pub(crate) available_wallpapers: &'a [WallpaperEntry],
    pub(crate) wallpaper_thumbnails: &'a [crate::settings_refresh::wallpaper::WallpaperPreview],
    pub(crate) wallpaper_page: usize,
    pub(crate) current_wallpaper: Option<&'a str>,
    pub(crate) wallpaper_mode: WallpaperMode,
    pub(crate) cursor_size: u32,
    pub(crate) cursor_previews: &'a crate::cursor::preview::CursorPreviews,
    pub(crate) available_cursor_themes: &'a [String],
    pub(crate) current_cursor_theme: &'a str,
    pub(crate) idle_timeout_secs: Option<u64>,
    pub(crate) input: &'a niwoe_config::InputConfig,
    pub(crate) touchpad_present: bool,
    /// Seconds until an unconfirmed monitor change is undone.
    pub(crate) display_trial_seconds: Option<u64>,
    pub(crate) pinned_apps: &'a [PinnedApp],
    pub(crate) output_workspaces: &'a [OutputWorkspaceState],
    pub(crate) display_mode_dropdown_open: Option<usize>,
    pub(crate) display_pages: DisplayPages,
    pub(crate) provider_page: usize,
    pub(crate) printer_snapshot: &'a PrinterSnapshot,
    pub(crate) audio_snapshot: &'a AudioSnapshot,
    pub(crate) system_info: &'a SystemInfo,
    pub(crate) user_accounts: &'a crate::users::UserState,
    pub(crate) armed_power: Option<(&'a str, f32)>,
    pub(crate) network_state: &'a NetworkState,
    pub(crate) network_profiles: &'a [ConnectionProfile],
    pub(crate) network_list_status: crate::network::ListStatus,
    pub(crate) bluetooth_snapshot: &'a BluetoothSnapshot,
    pub(crate) wifi_networks: &'a [WifiNetwork],
    pub(crate) pinned_adding: bool,
    pub(crate) all_apps: &'a [DesktopApp],
    pub(crate) icon_cache: &'a IconCache,
    pub(crate) default_apps_index: Option<&'a crate::default_apps::MimeAppIndex>,
    pub(crate) default_apps_current:
        &'a std::collections::HashMap<crate::default_apps::DefaultAppCategory, String>,
    pub(crate) default_apps_picker_open: Option<crate::default_apps::DefaultAppCategory>,
    pub(crate) default_apps_page: usize,
    pub(crate) default_apps_status: &'a crate::default_apps::refresh::UiState,
}

/// What a page builder gets: the shell's state plus the page's geometry.
struct SettingsContentContext<'a> {
    content_h: u32,
    content_w: u32,
    query: &'a str,
    pal: &'a niwoe_ui::style::Palette,
    state: &'a SettingsState<'a>,
}

impl<'a> std::ops::Deref for SettingsContentContext<'a> {
    type Target = SettingsState<'a>;
    fn deref(&self) -> &SettingsState<'a> {
        self.state
    }
}

pub(crate) fn build_settings_widget_tree(
    width: u32,
    height: u32,
    state: &SettingsState<'_>,
    theme: &Theme,
) -> Box<dyn Widget> {
    let pal = theme.palette;

    let c = niwoe_tokens::ControlCenter::DEFAULT;
    let content_w = width.saturating_sub(c.sidebar_width as u32);
    let query = state.search.trim().to_lowercase();
    let effective_selected = effective_settings_category(
        state.selected,
        state.search,
        state.available_themes,
        state.available_wallpapers,
    );
    let page = crate::control_center::Page::for_settings(effective_selected);
    let content_h = height.saturating_sub(
        (SETTINGS_CHROME.header_height + category_navigation_height(effective_selected)) as u32,
    );
    let sidebar = Box::new(crate::control_center::Sidebar::new(
        height,
        page,
        if state.back_to_panel {
            "‹ Zurück"
        } else {
            "‹ Zurück zum Hub"
        },
    )) as Box<dyn Widget>;
    let content_ctx = SettingsContentContext {
        content_h,
        content_w,
        query: &query,
        pal: &pal,
        state,
    };

    let content: Box<dyn Widget> = match effective_selected {
        SettingsCategory::Theme => build_theme_content(&content_ctx),
        SettingsCategory::Wallpaper => build_wallpaper_content(&content_ctx),
        SettingsCategory::Display => build_display_content(&content_ctx),
        SettingsCategory::PinnedApps => build_pinned_apps_content(&content_ctx),
        SettingsCategory::DefaultApps => build_default_apps_content(&content_ctx),
        SettingsCategory::SystemOverview => build_system_overview_content(&content_ctx),
        SettingsCategory::Network => build_network_content(&content_ctx),
        SettingsCategory::Power => build_power_content(&content_ctx),
        SettingsCategory::Users => build_users_content(&content_ctx),
        SettingsCategory::Bluetooth => build_bluetooth_content(&content_ctx),
        SettingsCategory::Updates => build_updates_content(&content_ctx),
        SettingsCategory::Sound => build_sound_content(&content_ctx),
        SettingsCategory::Printers => build_printers_content(&content_ctx),
        SettingsCategory::Cursor => build_cursor_content(&content_ctx),
        SettingsCategory::Input => build_input_content(&content_ctx),
    };

    let title_width = content_w as i32
        - SETTINGS_CHROME.header_pad * 2
        - SETTINGS_CHROME.search_width
        - SETTINGS_CHROME.header_gap;
    let header = Box::new(SettingsHeaderBar {
        width: content_w as i32,
        children: vec![
            Box::new(SettingsTitle {
                width: title_width,
                label: page.label().into(),
            }) as Box<dyn Widget>,
            Box::new(SettingsSearchField {
                width: SETTINGS_CHROME.search_width,
                query: state.search.into(),
            }) as Box<dyn Widget>,
        ],
    }) as Box<dyn Widget>;
    let navigation = build_category_navigation(content_w, effective_selected);
    let content_column = Box::new(Container::new(
        WidgetStyle {
            flex_direction: FlexDirection::Column,
            flex_shrink: 0.0,
            size: UiSize {
                width: ui_length(content_w as f32),
                height: ui_length(height as f32),
            },
            ..Default::default()
        },
        vec![header, navigation, content],
    )) as Box<dyn Widget>;
    Box::new(Container::new(
        WidgetStyle {
            flex_direction: FlexDirection::Row,
            size: UiSize {
                width: ui_length(width as f32),
                height: ui_length(height as f32),
            },
            ..Default::default()
        },
        vec![sidebar, content_column],
    ))
}

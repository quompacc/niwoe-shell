include!("content/overview.rs");
include!("content/theme.rs");
include!("content/language.rs");
include!("content/accessibility.rs");
include!("content/layout.rs");
include!("content/wallpaper.rs");
include!("content/display.rs");
include!("content/pinned_apps.rs");
include!("content/default_apps.rs");
include!("content/workspaces.rs");
include!("content/system_overview.rs");
include!("content/network.rs");
include!("content/power.rs");
include!("content/users.rs");
include!("content/clock.rs");
include!("content/restore.rs");
include!("content/backup.rs");
include!("content/backup_home.rs");
include!("content/backup_which.rs");
include!("content/bluetooth.rs");
include!("content/sound.rs");
include!("content/printers.rs");
include!("content/cursor.rs");
include!("content/input.rs");
include!("content/shortcuts.rs");

/// Everything the settings pages show, borrowed from the shell. Built once
/// per draw by `NiwoeShell::settings_state`.
pub(crate) struct SettingsState<'a> {
    /// The buttons of its window.
    pub(crate) window: Buttons,
    pub(crate) selected: SettingsCategory,
    pub(crate) search: &'a str,
    pub(crate) form: FormView,
    /// What the panel shows.
    pub(crate) panel: &'a crate::control_center::panel_modules::PanelUi,
    /// The volume being set, before the sound server confirms it.
    pub(crate) volume: Option<(Flow, u8)>,
    /// The glass rim colour of the card (from the theme's decorations).
    pub(crate) glass_border: Color,
    /// Whether there is a page to go back to, and one to go forward to.
    pub(crate) way: [bool; 2],
    pub(crate) available_themes: &'a [String],
    pub(crate) current_theme: &'a str,
    pub(crate) access: niwoe_config::Access,
    /// The size the shell shows itself at; less than the text size on a
    /// small monitor.
    pub(crate) shell_percent: u32,
    pub(crate) available_wallpapers: &'a [WallpaperEntry],
    pub(crate) wallpaper_thumbnails: &'a [crate::settings_refresh::wallpaper::WallpaperPreview],
    pub(crate) current_wallpaper: Option<&'a str>,
    pub(crate) wallpaper_mode: WallpaperMode,
    pub(crate) wallpaper_on_login: bool,
    pub(crate) cursor_size: u32,
    pub(crate) cursor_previews: &'a crate::cursor::preview::CursorPreviews,
    pub(crate) available_cursor_themes: &'a [String],
    pub(crate) current_cursor_theme: &'a str,
    pub(crate) idle_timeout_secs: Option<u64>,
    pub(crate) lock_on_idle: bool,
    pub(crate) power: PowerPage,
    /// The language chosen; `None` follows the system.
    pub(crate) language: Option<niwoe_i18n::Language>,
    pub(crate) input: &'a niwoe_config::InputConfig,
    pub(crate) touchpad_present: bool,
    /// Seconds until an unconfirmed monitor change is undone.
    pub(crate) display_trial_seconds: Option<u64>,
    /// `None` while the program for mirroring is missing.
    pub(crate) mirrored: Option<bool>,
    pub(crate) pinned_apps: &'a [PinnedApp],
    pub(crate) output_workspaces: &'a [OutputWorkspaceState],
    pub(crate) display_pages: DisplayPages,
    pub(crate) printer_snapshot: &'a PrinterSnapshot,
    pub(crate) audio_snapshot: &'a AudioSnapshot,
    pub(crate) system_info: &'a SystemInfo,
    pub(crate) user_accounts: &'a crate::users::UserState,
    pub(crate) user_edit: Option<&'a crate::users::Edit>,
    pub(crate) clock_state: &'a crate::clock_settings::ClockState,
    pub(crate) clock_edit: Option<&'a crate::clock_settings::Edit>,
    pub(crate) clock_style: niwoe_config::ClockStyle,
    pub(crate) armed_power: Option<(&'a str, f32)>,
    pub(crate) network_state: &'a NetworkState,
    pub(crate) network_profiles: &'a [ConnectionProfile],
    pub(crate) network_list_status: crate::network::ListStatus,
    pub(crate) bluetooth_snapshot: &'a BluetoothSnapshot,
    pub(crate) wifi_networks: &'a [WifiNetwork],
    pub(crate) pinned_adding: bool,
    pub(crate) all_apps: &'a [DesktopApp],
    pub(crate) icon_cache: &'a IconCache,
    pub(crate) default_apps: &'a crate::default_apps::PageState,
    pub(crate) workspaces: WorkspacesView<'a>,
    pub(crate) shortcuts: &'a crate::shortcuts::ShortcutList,
    /// The package service: its snapshots and a running return.
    pub(crate) updates: &'a crate::updates::View,
    /// The backups of this account.
    pub(crate) backup: &'a crate::backup::View,
}

/// What the "Arbeitsflächen" page shows.
#[derive(Clone, Copy, Default)]
pub(crate) struct WorkspacesView<'a> {
    pub(crate) list: &'a [niwoe_config::WorkspaceConfig],
    /// The workspace whose details are open.
    pub(crate) open: Option<usize>,
    /// The new name while it is typed.
    pub(crate) rename: Option<&'a str>,
    /// Asks whether the open workspace is to go.
    pub(crate) deleting: bool,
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
    let content_h = page_body_height(height);
    let sidebar = Box::new(crate::control_center::Sidebar::new(height, page)) as Box<dyn Widget>;
    let content_ctx = SettingsContentContext {
        content_h,
        content_w,
        query: &query,
        pal: &pal,
        state,
    };

    let content: Box<dyn Widget> = match effective_selected {
        SettingsCategory::Theme => build_theme_content(&content_ctx),
        SettingsCategory::Language => build_language_content(&content_ctx),
        SettingsCategory::Clock => build_clock_content(&content_ctx),
        SettingsCategory::Layout => build_layout_content(&content_ctx),
        SettingsCategory::Accessibility => build_accessibility_content(&content_ctx),
        SettingsCategory::Display => build_display_content(&content_ctx),
        SettingsCategory::PinnedApps => build_pinned_apps_content(&content_ctx),
        SettingsCategory::DefaultApps => build_default_apps_content(&content_ctx),
        SettingsCategory::Workspaces => build_workspaces_content(&content_ctx),
        SettingsCategory::SystemOverview => build_system_overview_content(&content_ctx),
        SettingsCategory::Network => build_network_content(&content_ctx),
        SettingsCategory::Power => build_power_content(&content_ctx),
        SettingsCategory::Users => build_users_content(&content_ctx),
        SettingsCategory::Backup => build_backup_content(&content_ctx),
        SettingsCategory::Restore => build_restore_content(&content_ctx),
        SettingsCategory::Bluetooth => build_bluetooth_content(&content_ctx),
        SettingsCategory::Sound => build_sound_content(&content_ctx),
        SettingsCategory::Printers => build_printers_content(&content_ctx),
        SettingsCategory::Cursor => build_cursor_content(&content_ctx),
        SettingsCategory::Input => build_input_content(&content_ctx),
        SettingsCategory::Shortcuts => build_shortcuts_content(&content_ctx),
        SettingsCategory::Overview(group) => build_overview_content(&content_ctx, group),
    };

    let header = PageHead::new(
        (Area::Settings, state.window),
        content_w as i32,
        (crate::control_center::place_line(page), page.label()),
        (state.search, t!("Search settings")),
        state.glass_border,
    );
    let [back, forward] = state.way;
    let header = Box::new(header.with_way(
        &crate::control_center::steps_to(page),
        [(SETTINGS_BACK, back), (SETTINGS_FORWARD, forward)],
    )) as Box<dyn Widget>;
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
        vec![header, content],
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

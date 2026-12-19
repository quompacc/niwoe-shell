use std::{cell::RefCell, time::Instant};

use super::types::OutputWorkspaceState;
use niwoe_config::ThemeConfig;
use smithay_client_toolkit::{
    output::OutputState,
    reexports::calloop::channel as cchannel,
    registry::RegistryState,
    seat::SeatState,
    shell::wlr_layer::LayerSurface,
    shm::{
        slot::{Buffer, SlotPool},
        Shm,
    },
};
use wayland_client::protocol::{wl_keyboard, wl_pointer};

use crate::{
    icons::IconCache, launcher, network::NetworkController, panel, panel::PanelWindowEntry,
    panel::PinnedApp, workspaces::WorkspacePopupState, TextRenderer,
};

use super::{calendar::CalendarDisplayPolicy, types::WindowInfo, SurfaceKind};

#[derive(Clone, Copy, Debug)]
pub(crate) enum RepaintReason {
    Ipc,
    Clock,
    LayerConfigure,
    Pointer,
    Keyboard,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum CommitSurfaceKind {
    Panel,
    Launcher,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum CommitReason {
    InitialCreate,
    ConfigureAck,
    DrawPanel,
    DrawLauncher,
    EventLoopTick,
    Input,
    UnknownOther,
}

#[derive(Default)]
pub(crate) struct CommitReasonCounts {
    pub(crate) initial_create: u64,
    pub(crate) configure_ack: u64,
    pub(crate) draw_panel: u64,
    pub(crate) draw_launcher: u64,
    pub(crate) event_loop_tick: u64,
    pub(crate) input: u64,
    pub(crate) unknown_other: u64,
}

impl CommitReasonCounts {
    pub(crate) fn record(&mut self, reason: CommitReason) {
        match reason {
            CommitReason::InitialCreate => self.initial_create += 1,
            CommitReason::ConfigureAck => self.configure_ack += 1,
            CommitReason::DrawPanel => self.draw_panel += 1,
            CommitReason::DrawLauncher => self.draw_launcher += 1,
            CommitReason::EventLoopTick => self.event_loop_tick += 1,
            CommitReason::Input => self.input += 1,
            CommitReason::UnknownOther => self.unknown_other += 1,
        }
    }

    pub(crate) fn total(&self) -> u64 {
        self.initial_create
            + self.configure_ack
            + self.draw_panel
            + self.draw_launcher
            + self.event_loop_tick
            + self.input
            + self.unknown_other
    }
}

#[derive(Default)]
pub(crate) struct CommitStats {
    pub(crate) panel: CommitReasonCounts,
    pub(crate) launcher: CommitReasonCounts,
}

impl CommitStats {
    pub(crate) fn record(&mut self, surface_kind: CommitSurfaceKind, reason: CommitReason) {
        match surface_kind {
            CommitSurfaceKind::Panel => self.panel.record(reason),
            CommitSurfaceKind::Launcher => self.launcher.record(reason),
        }
    }

    pub(crate) fn total(&self) -> u64 {
        self.panel.total() + self.launcher.total()
    }

    pub(crate) fn has_activity(&self) -> bool {
        self.total() > 0
    }

    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }
}

#[derive(Default)]
pub(crate) struct RepaintStats {
    pub(crate) panel_draws: u64,
    pub(crate) launcher_draws: u64,
    pub(crate) panel_ipc: u64,
    pub(crate) panel_clock: u64,
    pub(crate) panel_layer_configure: u64,
    pub(crate) panel_pointer: u64,
    pub(crate) panel_keyboard: u64,
    pub(crate) panel_compositor_frame: u64,
    pub(crate) panel_other: u64,
    pub(crate) launcher_ipc: u64,
    pub(crate) launcher_layer_configure: u64,
    pub(crate) launcher_pointer: u64,
    pub(crate) launcher_keyboard: u64,
    pub(crate) launcher_toggle: u64,
    pub(crate) launcher_compositor_frame: u64,
    pub(crate) launcher_other: u64,
}

impl RepaintStats {
    pub(crate) fn record_panel(&mut self, reason: RepaintReason) {
        self.panel_draws += 1;
        match reason {
            RepaintReason::Ipc => self.panel_ipc += 1,
            RepaintReason::Clock => self.panel_clock += 1,
            RepaintReason::LayerConfigure => self.panel_layer_configure += 1,
            RepaintReason::Pointer => self.panel_pointer += 1,
            RepaintReason::Keyboard => self.panel_keyboard += 1,
        }
    }

    pub(crate) fn record_launcher(&mut self, reason: RepaintReason) {
        self.launcher_draws += 1;
        match reason {
            RepaintReason::Ipc => self.launcher_ipc += 1,
            RepaintReason::LayerConfigure => self.launcher_layer_configure += 1,
            RepaintReason::Pointer => self.launcher_pointer += 1,
            RepaintReason::Keyboard => self.launcher_keyboard += 1,
            RepaintReason::Clock => self.launcher_other += 1,
        }
    }

    pub(crate) fn has_activity(&self) -> bool {
        self.panel_draws > 0 || self.launcher_draws > 0
    }

    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct ThemeRenderSignature {
    pub(crate) font_ui: String,
    pub(crate) colors: [u8; 44],
    /// The glass cover follows the wallpaper; a new cover needs a redraw.
    pub(crate) glass_cover: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct PanelRenderSignature {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) active_workspace: u8,
    pub(crate) occupied_state_available: bool,
    pub(crate) workspace_window_counts: [u16; niwoe_config::MAX_WORKSPACES],
    /// Unread count, "Nicht stören", history open.
    pub(crate) bell: (usize, bool, bool),
    pub(crate) focused_title: Option<String>,
    pub(crate) window_entries: Vec<PanelWindowEntry>,
    pub(crate) clock: String,
    pub(crate) network_icon: &'static str,
    pub(crate) audio_label: String,
    pub(crate) audio_icon: &'static str,
    pub(crate) status_notifier_items: Vec<String>,
    pub(crate) network_popup_open: bool,
    pub(crate) audio_popup_open: bool,
    /// The control under the pointer and whether it is pressed.
    pub(crate) hover_widget: Option<(Vec<usize>, niwoe_ui::WidgetState)>,
    pub(crate) open: crate::panel_view::OpenButtons,
    pub(crate) theme: ThemeRenderSignature,
    pub(crate) pinned_apps: Vec<String>,
}

#[derive(Default)]
pub(crate) struct SurfaceRenderStats {
    pub(crate) renders: u64,
    pub(crate) skips: u64,
    pub(crate) commits: u64,
}

#[derive(Default)]
pub(crate) struct ShellRenderStats {
    pub(crate) panel: SurfaceRenderStats,
    pub(crate) launcher: SurfaceRenderStats,
}

impl ShellRenderStats {
    pub(crate) fn has_activity(&self) -> bool {
        self.panel.renders > 0
            || self.panel.skips > 0
            || self.panel.commits > 0
            || self.launcher.renders > 0
            || self.launcher.skips > 0
            || self.launcher.commits > 0
    }

    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }
}

pub(crate) struct NiwoeShell {
    pub(crate) registry_state: RegistryState,
    pub(crate) seat_state: SeatState,
    pub(crate) output_state: OutputState,
    pub(crate) shm: Shm,
    pub(crate) desktop_layer: LayerSurface,
    pub(crate) desktop_menu_layer: LayerSurface,
    pub(crate) panel: LayerSurface,
    pub(crate) launcher_layer: LayerSurface,
    pub(crate) calendar_layer: LayerSurface,
    pub(crate) workspace_layer: LayerSurface,
    pub(crate) network_layer: LayerSurface,
    pub(crate) notification_layer: LayerSurface,
    pub(crate) desktop_configured: bool,
    pub(crate) desktop_menu_configured: bool,
    pub(crate) panel_configured: bool,
    pub(crate) launcher_configured: bool,
    pub(crate) calendar_configured: bool,
    pub(crate) workspace_configured: bool,
    pub(crate) network_configured: bool,
    pub(crate) notification_configured: bool,
    pub(crate) desktop_menu_open: bool,
    pub(crate) desktop_menu_opened_at: Option<std::time::Instant>,
    // Wi-Fi password modal: centered overlay. Grabs
    // the keyboard while shown so the typed password never leaks to type-to-
    // search. The SSID + typed characters live in `wifi_password_prompt` /
    // `wifi_password_input`.
    pub(crate) wifi_modal_layer: LayerSurface,
    pub(crate) wifi_modal_configured: bool,
    pub(crate) wifi_modal_buffer: Option<Buffer>,
    pub(crate) wifi_modal_open: bool,
    pub(crate) wifi_modal_hover: Option<crate::wifi_password_modal::ModalButton>,
    // Settings -> Standard-Apps page state.
    pub(crate) default_apps_index: Option<crate::default_apps::MimeAppIndex>,
    pub(crate) default_apps_current:
        std::collections::HashMap<crate::default_apps::DefaultAppCategory, String>,
    pub(crate) default_apps_picker_open: Option<crate::default_apps::DefaultAppCategory>,
    pub(crate) default_apps_status: crate::default_apps::refresh::UiState,
    pub(crate) default_apps_page: usize,
    pub(crate) panel_buffer: Option<Buffer>,
    pub(crate) desktop_menu_buffer: Option<Buffer>,
    pub(crate) launcher_buffer: Option<Buffer>,
    pub(crate) calendar_buffer: Option<Buffer>,
    pub(crate) workspace_buffer: Option<Buffer>,
    pub(crate) network_buffer: Option<Buffer>,
    pub(crate) desktop_buffer: Option<Buffer>,
    pub(crate) wallpaper: crate::wallpaper_render::Renderer,
    /// Blur behind the glass surfaces, and what lies behind it.
    pub(crate) glass: super::glass::Glass,
    pub(crate) glass_surfaces: super::glass::GlassSurfaces,
    /// To create the layer surfaces again after niri closed them.
    pub(crate) layer_shell: smithay_client_toolkit::shell::wlr_layer::LayerShell,
    /// niri closed the surfaces; rebuild after this dispatch (`surfaces.rs`).
    pub(crate) surfaces_lost: bool,
    pub(crate) surface_rebuild_attempts: u8,
    pub(crate) backdrop: niwoe_tokens::Backdrop,
    pub(crate) bar_backdrop: niwoe_tokens::Backdrop,
    pub(crate) notification_buffer: Option<Buffer>,
    pub(crate) pool: SlotPool,
    pub(crate) width: u32,
    pub(crate) desktop_width: u32,
    pub(crate) desktop_height: u32,
    /// The menu card with its shadow pad (the part that is drawn).
    pub(crate) desktop_menu_width: u32,
    pub(crate) desktop_menu_height: u32,
    /// The menu's layer while open: the whole output, so a click beside
    /// the card (also into a window) closes the menu.
    pub(crate) desktop_menu_full: (u32, u32),
    /// The named workspaces of the "Arbeitsbereiche" page.
    pub(crate) workspace_config: Vec<niwoe_config::WorkspaceConfig>,
    /// The last move sent to put the named workspaces in order.
    pub(crate) workspace_reorder_sent: Option<(String, u8)>,
    /// "Arbeitsbereiche" page: open workspace, program page, typed name.
    pub(crate) settings_workspace_open: Option<usize>,
    pub(crate) settings_workspace_page: usize,
    pub(crate) settings_workspace_rename: Option<String>,
    pub(crate) launcher_width: u32,
    pub(crate) launcher_height: u32,
    pub(crate) launcher_is_fullscreen: bool,
    pub(crate) launcher_visual_x: i32,
    pub(crate) launcher_visual_y: i32,
    pub(crate) calendar_width: u32,
    pub(crate) calendar_height: u32,
    pub(crate) workspace_width: u32,
    pub(crate) workspace_height: u32,
    pub(crate) network_width: u32,
    pub(crate) network_height: u32,
    pub(crate) audio_width: u32,
    pub(crate) audio_height: u32,
    /// True while the pointer is dragging the volume slider in the volume OSD, so
    /// motion events keep updating the level until the button is released.
    pub(crate) audio_volume_dragging: bool,
    /// Latest locally-previewed Quick Settings volume while the pointer is
    /// dragging. The mixer is updated once on release to keep motion smooth.
    pub(crate) quick_settings_volume_pending: Option<u8>,
    /// Compact volume OSD (centred, bottom) shown on volume-key activity. Shares
    /// the network_layer surface with the network/audio popups.
    pub(crate) volume_osd_open: bool,
    /// Set by the IPC handler when a volume key arrives; the redraw pass (which
    /// has a QueueHandle) opens/refreshes the OSD surface.
    pub(crate) volume_osd_pending: bool,
    /// When the OSD should auto-hide; reset on every volume change.
    pub(crate) volume_osd_hide_at: Option<Instant>,
    pub(crate) volume_osd_width: u32,
    pub(crate) volume_osd_height: u32,
    /// When set, the OSD shows this power-profile name (Eco/Standard/Full)
    /// instead of the volume row — reuses the same OSD surface.
    pub(crate) osd_power_profile: Option<String>,
    pub(crate) status_notifier_menu_width: u32,
    pub(crate) status_notifier_menu_height: u32,
    pub(crate) notification_width: u32,
    pub(crate) notification_height: u32,
    // Hover tracking
    // Current popup window IDs (ordered for display)
    // Cache: window_id -> (width, height, xrgb8888 bytes)
    // Icon center x for the currently open popup, used to recenter on resize
    // Power-button arming for confirm-twice destructive actions.
    // Stores button id + arm timestamp. None = no button is armed.
    pub(crate) armed_power: Option<(String, std::time::Instant)>,
    /// Toasts, history, unread entries and "Nicht stören".
    pub(crate) notification_center: crate::notifications::NotificationCenter,
    pub(crate) notification_history_open: bool,
    /// Whether the notification surface carries a buffer.
    pub(crate) notification_mapped: bool,
    /// Click targets of the notification surface, surface-local.
    pub(crate) notification_hits: Vec<(crate::Rect, crate::notification_view::NoteHit)>,
    pub(crate) notification_dirty: bool,
    pub(crate) status_notifier_items: Vec<crate::status_notifier::StatusNotifierItem>,
    pub(crate) status_notifier_tx: Option<cchannel::Sender<crate::status_notifier::DbusEvent>>,
    pub(crate) status_notifier_menu: Option<crate::status_notifier::StatusNotifierMenuState>,
    pub(crate) status_notifier_menu_open: bool,
    pub(crate) status_notifier_menu_entries: Vec<crate::status_notifier::DbusMenuEntry>,
    pub(crate) settings_category: crate::settings_view::SettingsCategory,
    pub(crate) settings_pinned_adding: bool,
    pub(crate) system_info: crate::sysinfo::SystemInfo,
    pub(crate) user_accounts: crate::users::UserState,
    pub(crate) settings_refresh_tx:
        std::sync::mpsc::Sender<crate::settings_refresh::SettingsRefreshResult>,
    pub(crate) settings_refresh_rx:
        std::sync::mpsc::Receiver<crate::settings_refresh::SettingsRefreshResult>,
    pub(crate) settings_refresh_inflight:
        std::collections::HashSet<crate::settings_view::SettingsCategory>,
    pub(crate) printer_snapshot: crate::printers::PrinterSnapshot,
    pub(crate) deck_mutation: crate::deck_mutation::DeckMutation,
    pub(crate) audio_snapshot: crate::audio::AudioSnapshot,
    /// Once true, the audio stack has settled (running + default sink) and the
    /// startup re-poll stops. Until then `tick()` re-polls audio every second so
    /// a late PipeWire/WirePlumber no longer leaves a stale muted icon (AUDIO-1).
    pub(crate) audio_settled: bool,
    /// Deadline after which the startup audio re-poll gives up, bounding `wpctl`
    /// spawns on machines that never expose a sink (e.g. no audio hardware).
    pub(crate) audio_poll_until: Instant,
    pub(crate) battery_snapshot: niwoe_sysfs::BatterySnapshot,
    /// Active power profile (Eco/Standard/Full), used to tint the battery icon.
    pub(crate) power_profile: Option<crate::power_profile::PowerProfile>,
    /// Launcher grid app-icons are warmed lazily on first open (keeps startup
    /// fast); this flips true once they have been warmed.
    pub(crate) launcher_icons_warmed: bool,
    pub(crate) keyboard: Option<wl_keyboard::WlKeyboard>,
    pub(crate) keyboard_focus: SurfaceKind,
    pub(crate) pointer: Option<wl_pointer::WlPointer>,
    pub(crate) pointer_position: (f64, f64),
    pub(crate) pointer_surface: SurfaceKind,
    pub(crate) available_themes: Vec<String>,
    pub(crate) theme_name: String,
    pub(crate) available_wallpapers: Vec<niwoe_config::WallpaperEntry>,
    pub(crate) wallpaper_thumbnails: Vec<crate::settings_refresh::wallpaper::WallpaperPreview>,
    pub(crate) wallpaper_page: usize,
    pub(crate) wallpaper_picker_rx: Option<std::sync::mpsc::Receiver<String>>,
    pub(crate) wallpaper_path: Option<String>,
    pub(crate) wallpaper_mode: niwoe_config::WallpaperMode,
    pub(crate) cursor_size: u32,
    pub(crate) cursor_previews: crate::cursor::preview::CursorPreviews,
    pub(crate) available_cursor_themes: Vec<String>,
    pub(crate) cursor_theme: String,
    pub(crate) idle_timeout_secs: Option<u64>,
    /// Lock the session when idle blanking powers the monitors off.
    pub(crate) lock_on_idle: bool,
    pub(crate) idle: crate::idle::Idle,
    pub(crate) input_config: niwoe_config::InputConfig,
    pub(crate) display_trial: Option<crate::display_settings::Trial>,
    pub(crate) theme: ThemeConfig,
    pub(crate) font: RefCell<Option<TextRenderer>>,
    pub(crate) icon_cache: IconCache,
    pub(crate) network_controller: NetworkController,
    pub(crate) network_profiles: Vec<crate::network::ConnectionProfile>,
    pub(crate) network_list_status: crate::network::ListStatus,
    pub(crate) wifi_networks: Vec<crate::network::WifiNetwork>,
    /// SSID currently awaiting a password entry, if the WLAN password prompt is
    /// open; `None` otherwise. Shared by the centered Wi-Fi password modal.
    pub(crate) wifi_password_prompt: Option<String>,
    /// Accumulated password characters for the open prompt.
    pub(crate) wifi_password_input: String,
    /// Which tab the network tray popup is showing (Status / WLAN list).
    pub(crate) network_popup_tab: crate::network_popup::NetworkTab,
    pub(crate) bluetooth_snapshot: crate::bluetooth::BluetoothSnapshot,
    pub(crate) panel_state: panel::PanelState,
    pub(crate) pinned_apps: Vec<PinnedApp>,
    pub(crate) launcher_state: launcher::LauncherState,
    /// In-flight background rescan of the desktop-entry app list (LAUNCH-2). The
    /// worker thread sends the freshly-scanned apps here; `tick()` swaps them in.
    pub(crate) launcher_apps_rx: Option<std::sync::mpsc::Receiver<Vec<launcher::DesktopApp>>>,
    /// In-flight off-thread warm of the launcher grid icons (LAUNCH-3). The
    /// worker decodes icons and posts ready buffers here; `tick()` inserts them
    /// into the cache. Replaces the old synchronous warm that froze on open.
    #[allow(clippy::type_complexity)]
    pub(crate) launcher_icons_rx:
        Option<std::sync::mpsc::Receiver<Vec<(String, u32, Option<crate::icons::IconImage>)>>>,
    pub(crate) workspace_state: WorkspacePopupState,
    pub(crate) workspace_hover_idx: Option<usize>,
    pub(crate) focused_window_id: Option<String>,
    /// niri's workspaces and windows from its event stream.
    pub(crate) niri: niwoe_niri::Model,
    pub(crate) focused_title: Option<String>,
    pub(crate) windows: Vec<WindowInfo>,
    pub(crate) active_workspace: u8,
    pub(crate) focused_output_id: Option<u32>,
    pub(crate) output_workspaces: Vec<OutputWorkspaceState>,
    pub(crate) output_workspace_state_available: bool,
    pub(crate) display_mode_dropdown_open: Option<usize>,
    pub(crate) display_pages: crate::settings_view::DisplayPages,
    pub(crate) provider_page: usize,
    pub(crate) workspace_window_counts: [u16; niwoe_config::MAX_WORKSPACES],
    pub(crate) occupied_workspaces: [bool; niwoe_config::MAX_WORKSPACES],
    pub(crate) occupied_state_available: bool,
    pub(crate) workspace_state_received: bool,
    pub(crate) workspace_indicator_dirty: bool,
    pub(crate) occupied_unavailable_logged: bool,
    pub(crate) launcher_dirty: bool,
    pub(crate) ui_preview_widget_state: Option<(niwoe_ui::WidgetPath, niwoe_ui::WidgetState)>,
    pub(crate) panel_widget_state: Option<(niwoe_ui::WidgetPath, niwoe_ui::WidgetState)>,
    pub(crate) hub_hovered: Option<usize>,
    pub(crate) settings_hovered: bool,
    pub(crate) hovered_power_btn: Option<usize>,
    pub(crate) launcher_settings_open: bool,
    /// The last left press landed on the visible Hub.
    pub(crate) hub_press_armed: bool,
    /// Leiste page of the Control Center (module order and draft).
    pub(crate) panel_settings: crate::control_center::panel_modules::PanelUi,
    /// Settings were opened from the Leiste page; closing them returns there.
    pub(crate) settings_return_to_panel: bool,
    pub(crate) control_center_nav: crate::control_center::Navigation,
    pub(crate) context_menu: Option<crate::context_menu::ContextMenuState>,
    pub(crate) desktop_context_menu: Option<crate::context_menu::DesktopContextMenuState>,
    pub(crate) hidden_execs: std::collections::HashSet<String>,
    pub(crate) search_query: String,
    pub(crate) hub_search_active: bool,
    pub(crate) hub: crate::hub_state::HubState,
    /// The Hub's device card, read on its first open.
    pub(crate) hub_hardware: Option<crate::sysinfo::hardware::Hardware>,
    pub(crate) window_picker: Option<crate::window_picker::Picker>,
    pub(crate) settings_search: String,
    pub(crate) calendar_dirty: bool,
    pub(crate) workspace_dirty: bool,
    pub(crate) network_dirty: bool,
    pub(crate) audio_dirty: bool,
    pub(crate) calendar_popup_open: bool,
    pub(crate) workspace_popup_open: bool,
    pub(crate) network_popup_open: bool,
    pub(crate) audio_popup_open: bool,
    /// The status menu was opened from the session button, which then
    /// shows it as open instead of the status button.
    pub(crate) status_menu_from_session: bool,
    /// What the bar last showed as open, to redraw it when that changes.
    pub(crate) panel_drawn_open: crate::panel_view::OpenButtons,
    pub(crate) calendar_display_policy: CalendarDisplayPolicy,
    pub(crate) panel_last_signature: Option<PanelRenderSignature>,
    pub(crate) panel_preview: super::panel_preview::PanelPreviewCache,
    pub(crate) panel_click_zones_snapshot: Option<String>,
    pub(crate) repaint_stats: RepaintStats,
    pub(crate) repaint_stats_enabled: bool,
    pub(crate) last_repaint_stats_log: Instant,
    pub(crate) commit_stats: CommitStats,
    pub(crate) commit_stats_enabled: bool,
    pub(crate) last_commit_stats_log: Instant,
    pub(crate) render_stats: ShellRenderStats,
    pub(crate) render_stats_enabled: bool,
    pub(crate) last_render_stats_log: Instant,
    pub(crate) commit_info_until: Instant,
    pub(crate) last_clock: String,
    pub(crate) tick_timer: super::tick::TickTimer,
    pub(crate) network_polled_at: Instant,
    pub(crate) exit: bool,
}

use std::cell::RefCell;

use niwoe_config::ThemeConfig;
use smithay_client_toolkit::{
    output::OutputState,
    registry::RegistryState,
    seat::SeatState,
    shm::{slot::SlotPool, Shm},
};

use crate::{icons::IconCache, panel::PanelWindowEntry, TextRenderer};

mod desktop_menu;
pub(crate) use desktop_menu::DesktopMenu;

mod wifi_modal;
pub(crate) use wifi_modal::{Prompt, WifiModal};

mod workspace_settings;
pub(crate) use workspace_settings::WorkspaceSettings;

mod tray;
pub(crate) use tray::Tray;

mod notifications;
pub(crate) use notifications::NotificationUi;

mod power;
pub(crate) use power::PowerState;

mod seat;
pub(crate) use seat::SeatInput;

mod network;
pub(crate) use network::NetworkUi;

mod audio;
pub(crate) use audio::AudioUi;

mod stats;
pub(crate) use stats::Diagnostics;

mod appearance;
pub(crate) use appearance::Appearance;

mod compositor;
pub(crate) use compositor::CompositorView;

mod calendar;
pub(crate) use calendar::CalendarPopup;

mod workspace_popup;
pub(crate) use workspace_popup::WorkspacePopup;

mod desktop;
pub(crate) use desktop::Desktop;

mod launcher;
pub(crate) use launcher::LauncherUi;

mod settings;
pub(crate) use settings::SettingsUi;

mod bar;
pub(crate) use bar::BarUi;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
    ConfigureAck,
    DrawPanel,
    DrawLauncher,
    EventLoopTick,
    Input,
    UnknownOther,
}

#[derive(Default)]
pub(crate) struct CommitReasonCounts {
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
            CommitReason::ConfigureAck => self.configure_ack += 1,
            CommitReason::DrawPanel => self.draw_panel += 1,
            CommitReason::DrawLauncher => self.draw_launcher += 1,
            CommitReason::EventLoopTick => self.event_loop_tick += 1,
            CommitReason::Input => self.input += 1,
            CommitReason::UnknownOther => self.unknown_other += 1,
        }
    }

    pub(crate) fn total(&self) -> u64 {
        self.configure_ack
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
    pub(crate) bell: (usize, bool),
    /// The dot on the session button.
    pub(crate) restart_pending: bool,
    /// The symbol for waiting updates.
    pub(crate) updates: bool,
    pub(crate) focused_title: Option<String>,
    pub(crate) window_entries: Vec<PanelWindowEntry>,
    pub(crate) clock: String,
    pub(crate) network_icon: &'static str,
    pub(crate) audio_label: String,
    pub(crate) audio_icon: &'static str,
    pub(crate) status_notifier_items: Vec<String>,
    pub(crate) network_popup_open: bool,
    pub(crate) weather: Option<(niwoe_ui::effect::Symbol, String)>,
    /// The control under the pointer and whether it is pressed.
    pub(crate) hover_widget: Option<(Vec<usize>, niwoe_ui::WidgetState)>,
    pub(crate) open: crate::panel_view::OpenButtons,
    pub(crate) theme: ThemeRenderSignature,
    pub(crate) pinned_apps: Vec<String>,
    pub(crate) tasks: Vec<crate::tasks::Task>,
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
    pub(crate) desktop_menu: DesktopMenu,
    pub(crate) registry_state: RegistryState,
    pub(crate) seat_state: SeatState,
    pub(crate) output_state: OutputState,
    pub(crate) shm: Shm,
    /// The layer surfaces with their buffers, sizes and configure state.
    pub(crate) surfaces: super::layer_slot::Surfaces,
    /// The monitors, each with its bar and wallpaper.
    pub(crate) screens: Vec<super::screens::Screen>,
    pub(crate) desktop: Desktop,
    pub(crate) wifi_modal: WifiModal,
    /// Settings -> Standard-Apps.
    pub(crate) default_apps: crate::default_apps::PageState,
    /// Blur behind the glass surfaces, and what lies behind it.
    pub(crate) glass: super::glass::Glass,
    pub(crate) glass_surfaces: super::glass::GlassSurfaces,
    /// To create layer surfaces while running: monitors come and go.
    pub(crate) qh: wayland_client::QueueHandle<NiwoeShell>,
    pub(crate) layer_shell: smithay_client_toolkit::shell::wlr_layer::LayerShell,
    /// Fractional output scales, or the whole ones without the protocol.
    pub(crate) scales: niwoe_sys::hidpi::ScaleManager,
    pub(crate) pool: SlotPool,
    /// Take the click beside an open menu of the bar.
    pub(crate) catchers: Vec<super::catcher::Catcher>,
    pub(crate) workspace_settings: WorkspaceSettings,
    pub(crate) launcher: LauncherUi,
    pub(crate) audio: AudioUi,
    pub(crate) tray: Tray,
    pub(crate) power: PowerState,
    /// The main monitor's picture on the others.
    pub(crate) mirrors: crate::mirror::Mirrors,
    pub(crate) notifications: NotificationUi,
    pub(crate) side: crate::side_panel::PanelUi,
    pub(crate) settings: SettingsUi,
    /// The windows of the settings and the store.
    pub(crate) page: super::page_window::PageUi,
    /// The store "Programme".
    pub(crate) store: crate::store::StoreUi,
    pub(crate) deck_mutation: crate::deck_mutation::DeckMutation,
    pub(crate) seat: SeatInput,
    pub(crate) appearance: Appearance,
    pub(crate) theme: ThemeConfig,
    pub(crate) font: RefCell<Option<TextRenderer>>,
    pub(crate) icon_cache: IconCache,
    pub(crate) network: NetworkUi,
    pub(crate) bar: BarUi,
    pub(crate) weather: crate::weather::WeatherUi,
    pub(crate) workspace_popup: WorkspacePopup,
    pub(crate) compositor: CompositorView,
    pub(crate) hub: crate::hub_state::HubState,
    pub(crate) clipboard: super::clipboard::Clipboard,
    pub(crate) calendar: CalendarPopup,
    /// Which popup the shared `network_layer` shows, if any.
    pub(crate) shared_popup: super::shared_popup::SharedPopup,
    pub(crate) stats: Diagnostics,
    pub(crate) tick_timer: super::tick::TickTimer,
    /// The screenshot tool and the screen recording.
    pub(crate) capture: crate::capture::Capture,
    pub(crate) exit: bool,
}

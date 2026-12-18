#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SurfaceKind {
    None,
    Desktop,
    DesktopMenu,
    Panel,
    Launcher,
    Calendar,
    WorkspacePopup,
    NetworkPopup,
    ThumbnailPopup,
}

/// One workspace as the panel and pickers show it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct WorkspaceEntry {
    /// One-based index on its output, as niri numbers it.
    pub(crate) workspace: u8,
    /// niri's workspace name, or the number when it has none.
    pub(crate) name: String,
}

#[derive(Debug, Clone)]
pub(crate) struct WindowInfo {
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) workspace: u8,
    pub(crate) minimized: bool,
    pub(crate) app_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoomEditAction {
    Name,
    Save,
    Cancel,
    Left,
    Right,
    Delete,
    Target,
}

#[derive(Debug, Clone)]
pub enum ClickAction {
    WorkspacePage(i8),
    EditRoom(RoomEditAction),
    SwitchWorkspace(u8),
    FocusWindow(String),
    LaunchPinnedApp(usize),
    ToggleLauncher,
    OpenHubSearch,
    ToggleWorkspacePopup,
    ToggleNetworkPopup,
    ToggleAudioPopup,
    OpenSoundSettings,
    OpenNetworkSettings,
    ActivateStatusNotifierItem(usize),
    CloseStatusNotifierMenu,
    Clock,
    TakeScreenshot,
    ToggleSettings,
    CyclePowerProfile,
}

impl ClickAction {
    pub(crate) fn test_name(&self) -> String {
        match self {
            ClickAction::WorkspacePage(step) => format!("workspace-page-{step}"),
            ClickAction::EditRoom(action) => format!("room-edit-{action:?}"),
            ClickAction::SwitchWorkspace(workspace) => format!("switch-workspace-{workspace}"),
            ClickAction::FocusWindow(id) => format!("focus-window-{id}"),
            ClickAction::LaunchPinnedApp(idx) => format!("launch-pinned-app-{idx}"),
            ClickAction::ToggleLauncher => "toggle-launcher".to_string(),
            ClickAction::OpenHubSearch => "open-hub-search".to_string(),
            ClickAction::ToggleWorkspacePopup => "toggle-workspace-popup".to_string(),
            ClickAction::ToggleNetworkPopup => "toggle-network-popup".to_string(),
            ClickAction::ToggleAudioPopup => "toggle-audio-popup".to_string(),
            ClickAction::OpenSoundSettings => "open-sound-settings".to_string(),
            ClickAction::OpenNetworkSettings => "open-network-settings".to_string(),
            ClickAction::ActivateStatusNotifierItem(idx) => {
                format!("activate-status-notifier-item-{idx}")
            }
            ClickAction::CloseStatusNotifierMenu => "close-status-notifier-menu".to_string(),
            ClickAction::Clock => "clock".to_string(),
            ClickAction::TakeScreenshot => "take-screenshot".to_string(),
            ClickAction::ToggleSettings => "toggle-settings".to_string(),
            ClickAction::CyclePowerProfile => "cycle-power-profile".to_string(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ClickZone {
    pub id: Option<String>,
    pub rect: Rect,
    pub action: ClickAction,
}

#[derive(Debug, Clone, Copy)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn contains(self, x: f64, y: f64) -> bool {
        x >= self.x as f64
            && y >= self.y as f64
            && x < (self.x + self.w) as f64
            && y < (self.y + self.h) as f64
    }
}

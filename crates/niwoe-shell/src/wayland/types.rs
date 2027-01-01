#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SurfaceKind {
    None,
    Desktop,
    DesktopMenu,
    Panel,
    Launcher,
    /// The window of the settings or of the store.
    Page(crate::control_center::Area),
    Calendar,
    WorkspacePopup,
    NetworkPopup,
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
    /// The monitor its workspace is on.
    pub output: Option<String>,
    /// The name niri gives that workspace, if it has one.
    pub workspace_name: Option<String>,
    pub(crate) minimized: bool,
    /// It opened while the user was busy elsewhere, and was not seen yet.
    pub(crate) waiting: bool,
    pub(crate) app_id: Option<String>,
}

#[derive(Debug, Clone)]
pub enum ClickAction {
    WorkspacePage(i8),
    SwitchWorkspace(u8),
    /// A program in the taskbar, by its place in what was drawn.
    Task(usize),
    LaunchPinnedApp(usize),
    ToggleLauncher,
    ToggleWorkspacePopup,
    ToggleNetworkPopup,
    /// The session button: the same menu as the status button, lit on the
    /// session button.
    ToggleSessionMenu,
    ToggleWeather,
    ActivateStatusNotifierItem(usize),
    CloseStatusNotifierMenu,
    Clock,
    TakeScreenshot,
    /// The mark that others see the screen: they no longer do.
    StopSharing,
    /// The symbol for waiting updates: the store's page.
    OpenUpdates,
    ToggleSettings,
    CyclePowerProfile,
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

/// One display mode of an output, for the display settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OutputModeState {
    pub width: i32,
    pub height: i32,
    pub refresh_millihz: Option<i32>,
    pub current: bool,
    pub preferred: bool,
}

/// The workspaces of one monitor, as its bar shows them.
#[derive(Debug, Clone)]
pub(crate) struct OutputView {
    pub output: String,
    /// The workspace shown on it, by its number; zero before niri reports.
    pub active: u8,
    pub entries: Vec<WorkspaceEntry>,
    pub counts: [u16; niwoe_config::MAX_WORKSPACES],
}

impl OutputView {
    /// A monitor niri has not reported yet.
    pub(crate) const NONE: Self = Self {
        output: String::new(),
        active: 0,
        entries: Vec::new(),
        counts: [0; niwoe_config::MAX_WORKSPACES],
    };
}

/// An output with its active workspace and display settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OutputWorkspaceState {
    pub output_id: u32,
    pub output_name: Option<String>,
    /// One-based workspace number; zero means none is known yet.
    pub active_workspace: usize,
    pub primary: bool,
    pub focused: bool,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub scale_millis: u32,
    pub transform: Option<String>,
    pub refresh_millihz: Option<i32>,
    pub modes: Vec<OutputModeState>,
}

impl Default for OutputWorkspaceState {
    fn default() -> Self {
        Self {
            output_id: 0,
            output_name: None,
            active_workspace: 1,
            primary: false,
            focused: false,
            x: 0,
            y: 0,
            width: 0,
            height: 0,
            scale_millis: 1000,
            transform: None,
            refresh_millihz: None,
            modes: Vec::new(),
        }
    }
}

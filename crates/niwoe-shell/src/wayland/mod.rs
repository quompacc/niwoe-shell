mod band;
pub(crate) mod calendar;
mod catcher;
pub(crate) mod clipboard;
pub(crate) mod displays;
pub(crate) mod frame_pace;
pub(crate) mod free_windows;
mod glass;
mod handlers;
mod hub;
mod init;
mod layer_slot;
mod layers;
pub(crate) mod minimize;
mod minute_timer;
pub(crate) mod niri;
mod orders;
mod page_window;
mod popup_placement;
mod quiet;
mod render;
mod screens;
mod shared_popup;
mod shell;
mod start_menu;
mod state;
mod tend_band;
mod tick;
mod time;
mod types;
mod welcome;
mod window_picker;
pub(crate) mod zoomed_layer;

pub use types::{ClickAction, ClickZone, Rect};

pub(crate) use init::initialize;
pub(crate) use layers::Popup;
pub(crate) use shell::{CommitReason, CommitStats, CommitSurfaceKind, NiwoeShell, RepaintReason};
pub(crate) use state::wallpaper_picker_available;
pub(crate) use types::{
    OutputModeState, OutputWorkspaceState, SurfaceKind, WindowInfo, WorkspaceEntry,
};

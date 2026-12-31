use niwoe_config::ThemeSurface;
use niwoe_tokens::{Brand, BrandColors, Interaction, Panel as PanelTokens, Typography};
use niwoe_ui::{
    compute_layout,
    effect::{
        measure_strong, measure_text, paint_fill, paint_icon, paint_strong, paint_text,
        rounded_rect_path,
    },
    paint::{LayoutNode, Rect},
    render,
    style::Color,
    ui_length,
    widget::{Container, Widget},
    AlignItems, FlexDirection, JustifyContent, PixelSize, TaffyRect, Theme, UiSize, WidgetState,
    WidgetStyle,
};
use tiny_skia::{Pixmap, PixmapMut, Transform};

use crate::ui::tokens::glass_theme_from_config;
use crate::{
    audio::AudioSnapshot, icons::IconCache, network::NetworkState, panel::PanelWindowEntry,
    status_notifier::StatusNotifierItem, ClickAction, ClickZone, Rect as ShellRect,
    PANEL_BOTTOM_GAP, PANEL_HEIGHT, PANEL_SIDE_MARGIN, PANEL_SURFACE_HEIGHT, PANEL_TOP_SHADOW,
};

const CHIP_H: i32 = PanelTokens::DEFAULT.control_height as i32;
const TRAY_W: i32 = PanelTokens::DEFAULT.control_width as i32 * 4 / 5;
const SNI_W: i32 = TRAY_W;
const WS_W: i32 = PanelTokens::DEFAULT.workspace_overflow_width as i32;
const STATUS_ICON_SIZE: u32 = PanelTokens::DEFAULT.status_icon_size as u32;
const PANEL_H: i32 = PANEL_HEIGHT as i32;

const HUB_BUTTON: i32 = PanelTokens::DEFAULT.hub_button_size;
/// Space between the islands' tracks and between the items of an island.
const ISLAND_GAP: i32 = niwoe_tokens::Spacing::DEFAULT.sm;
const ISLAND_ITEM_GAP: i32 = niwoe_tokens::Spacing::DEFAULT.xs;
/// A title narrower than this is left out.
const MIN_TITLE_W: i32 = PanelTokens::DEFAULT.control_width as i32;
const TITLE_SIZE: f32 = Typography::DEFAULT.caption_size as f32;
const CLOCK_TIME_SIZE: f32 = PanelTokens::DEFAULT.clock_size as f32;
const CLOCK_GAP: i32 = PanelTokens::DEFAULT.clock_gap;
/// The unread count on the bell: smaller than a caption, it sits in a
/// badge of `Notifications::badge_size`.
const BADGE_TEXT: f32 = niwoe_tokens::Notifications::DEFAULT.badge_size as f32 * 5.0 / 8.0;
/// Room after a status label and at both ends of the status button.
const STATUS_LABEL_PAD: i32 = niwoe_tokens::Spacing::DEFAULT.xs;

// Panel taskbar-indicator opacities. The colour is ALWAYS a theme colour; only
// these fixed contrast values live here (the taskbar's "active app" design
// language, manifest §9). Named once instead of inline magic.
/// Segment divider hairline (over the theme text colour).
const SEGMENT_DIVIDER_OPACITY: u8 = PanelTokens::DEFAULT.divider_alpha;

// Floating island
const SIDE_MARGIN: i32 = PANEL_SIDE_MARGIN as i32;
const BOTTOM_GAP: i32 = PANEL_BOTTOM_GAP as i32;
const SURFACE_H: i32 = PANEL_SURFACE_HEIGHT as i32;
const ISLAND_TOP: i32 = PANEL_TOP_SHADOW as i32;
// Segment divider chrome
const DIVIDER_W: i32 = niwoe_ui::style::Spacing::DEFAULT.md + 1;

const FONT_SIZE: f32 = Typography::DEFAULT.caption_size as f32;
/// The figure of a workspace, in the heavier cut.
const TAB_SIZE: f32 = Typography::DEFAULT.body_size as f32;
/// Tabs shown from the start: niri always keeps one empty workspace after
/// the used ones, so the second would else appear with the first window.
const MIN_TABS: usize = 2;
const ACCENT_LINE_H: i32 = niwoe_tokens::Controls::FOCUS_WIDTH;

#[path = "panel_view/status_symbols.rs"]
pub(crate) mod status_symbols;

fn action_for_id_as_click(id: &str) -> Option<ClickAction> {
    if let Some(workspace) = id
        .strip_prefix("panel-workspace-")
        .and_then(|s| s.parse::<u8>().ok())
    {
        return Some(ClickAction::SwitchWorkspace(workspace));
    }
    if let Some(idx) = id
        .strip_prefix("panel-sni-")
        .and_then(|value| value.parse::<usize>().ok())
    {
        return Some(ClickAction::ActivateStatusNotifierItem(idx));
    }
    match id {
        "panel-launcher" | "panel-more" => Some(ClickAction::ToggleLauncher),
        "panel-status" => Some(ClickAction::ToggleNetworkPopup),
        "panel-session" => Some(ClickAction::ToggleSessionMenu),
        "panel-workspace" => Some(ClickAction::ToggleWorkspacePopup),
        "panel-updates" => Some(ClickAction::OpenUpdates),
        "panel-screenshot" => Some(ClickAction::TakeScreenshot),
        "panel-sharing" => Some(ClickAction::StopSharing),
        "panel-clock" => Some(ClickAction::Clock),
        "panel-weather" => Some(ClickAction::ToggleWeather),
        _ => None,
    }
}

fn status_notifier_label(item: &StatusNotifierItem) -> String {
    let source = item
        .title
        .as_deref()
        .filter(|value| !value.trim().is_empty())
        .or_else(|| {
            item.icon_name
                .as_deref()
                .filter(|value| !value.trim().is_empty())
        })
        .or_else(|| item.name())
        .unwrap_or("TR");
    let label: String = source
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .take(2)
        .map(|ch| ch.to_ascii_uppercase())
        .collect();
    if label.is_empty() {
        "TR".to_string()
    } else {
        label
    }
}

pub(crate) fn warm_status_notifier_icons(icon_cache: &mut IconCache, items: &[StatusNotifierItem]) {
    let names: Vec<&str> = items
        .iter()
        .filter_map(|item| item.icon_name.as_deref())
        .filter(|name| !name.is_empty())
        .collect();
    if !names.is_empty() {
        crate::output_scale::warm(icon_cache, &names, STATUS_ICON_SIZE);
    }
}

/// Everything the panel shows, gathered once per draw or hit test.
pub(crate) struct PanelInputs<'a> {
    pub width: u32,
    pub window_entries: &'a [PanelWindowEntry],
    pub network_state: &'a NetworkState,
    pub audio_snapshot: &'a AudioSnapshot,
    pub status_notifier_items: &'a [StatusNotifierItem],
    pub battery: &'a niwoe_sysfs::BatterySnapshot,
    pub active_workspace: u8,
    pub workspaces: &'a [crate::wayland::WorkspaceEntry],
    /// Windows per workspace, indexed like `workspace - 1`.
    pub window_counts: &'a [u16; niwoe_config::MAX_WORKSPACES],
    pub clock: &'a str,
    /// Symbol and temperature, when the weather is on and known.
    pub weather: Option<&'a (niwoe_ui::effect::Symbol, String)>,
    pub icon_cache: &'a IconCache,
    pub modules: &'a [niwoe_config::panel_preferences::PanelModule],
    /// The bell in the status button: unread entries and "Nicht stören".
    pub unread: usize,
    pub dnd: bool,
    /// A restart finishes an update: a dot on the session button.
    pub restart_pending: bool,
    /// Updates wait: a symbol of its own, else nothing.
    pub updates: bool,
    pub open: OpenButtons,
    /// The programs of the taskbar; the floating bar has none.
    pub tasks: &'a [crate::tasks::Task],
}

/// Which bar buttons have their window open right now; those show the
/// accent (DESIGN.md, "Leiste").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct OpenButtons {
    pub hub: bool,
    pub clock: bool,
    pub weather: bool,
    pub status: bool,
    pub session: bool,
    /// A screen recording runs since this many seconds: the camera
    /// becomes the recording mark, which ends it.
    pub recording: Option<u32>,
    /// The screen or a window is shown to others.
    pub sharing: bool,
}

const SNI_PANEL_IDS: [&str; 8] = [
    "panel-sni-0",
    "panel-sni-1",
    "panel-sni-2",
    "panel-sni-3",
    "panel-sni-4",
    "panel-sni-5",
    "panel-sni-6",
    "panel-sni-7",
];

// ── PanelChip ───────────────────────────────────────────────────────────────

// Thin vertical hairline that separates logical groups (segments) within a
// cluster. Purely decorative — no id, so it is never a click target.

include!("panel_view/taskbar.rs");
include!("panel_view/chips.rs");
include!("panel_view/recording.rs");
include!("panel_view/workspace_tabs.rs");
include!("panel_view/islands.rs");
include!("panel_view/layout.rs");
include!("panel_view/render.rs");

#[cfg(test)]
#[path = "panel_view_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "panel_view/session_dot_tests.rs"]
mod session_dot_tests;

#[cfg(test)]
#[path = "panel_view/taskbar_tests.rs"]
mod taskbar_tests;

#[cfg(test)]
#[path = "panel_view/hub_mark_tests.rs"]
mod hub_mark_tests;

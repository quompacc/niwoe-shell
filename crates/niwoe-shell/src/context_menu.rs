//! The menu of the desktop, with the flyout of its settings.
use niwoe_config::ThemeConfig;
use niwoe_i18n::t;
use niwoe_ui::effect::Symbol;
use tiny_skia::Pixmap;

use crate::menu_card::{plan, Ground, Line, Plan, Row};

pub(crate) const MENU_WIDTH: i32 = niwoe_tokens::spacing::ContextMenu::WIDTH;
pub(crate) const SUBMENU_GAP: i32 = niwoe_tokens::spacing::ContextMenu::SUBMENU_GAP;
pub(crate) const SUBMENU_WIDTH: i32 = niwoe_tokens::spacing::ContextMenu::SUBMENU_WIDTH;
/// Index of the "Einstellungen ▸" item in desktop_item_list().
pub(crate) const SETTINGS_ITEM_IDX: usize = 3;

/// Total surface width depending on whether the settings flyout is open.
pub(crate) fn total_menu_width(submenu_open: bool) -> i32 {
    if submenu_open {
        MENU_WIDTH + SUBMENU_GAP + SUBMENU_WIDTH
    } else {
        MENU_WIDTH
    }
}

fn desktop_lines() -> Vec<Line<'static>> {
    let items = desktop_item_list();
    let last = items.len() - 1;
    let mut lines = Vec::new();
    for (i, (label, action)) in items.into_iter().enumerate() {
        if i == last {
            lines.push(Line::Rule);
        }
        let row = Row::new(Some(icon_for_desktop(action)), label);
        let more = i == SETTINGS_ITEM_IDX;
        lines.push(Line::Row(Row { more, ..row }));
    }
    lines
}

fn submenu_lines() -> Vec<Line<'static>> {
    let row = |(label, _)| Line::Row(Row::new(None, label));
    submenu_items().into_iter().map(row).collect()
}

fn desktop_plan() -> Plan {
    plan(&desktop_lines(), Some(MENU_WIDTH), i32::MAX)
}

fn submenu_plan() -> Plan {
    plan(&submenu_lines(), Some(SUBMENU_WIDTH), i32::MAX)
}

/// The line of the menu's item `item`: the last stands under a rule.
fn line_of(item: usize) -> usize {
    item + usize::from(item + 1 == desktop_item_list().len())
}

pub(crate) fn menu_height() -> i32 {
    desktop_plan().height
}

pub(crate) fn submenu_height() -> i32 {
    submenu_plan().height
}

/// Height of the surface, with the flyout or without.
pub(crate) fn surface_height(submenu_open: bool) -> i32 {
    match submenu_open {
        true => menu_height().max(submenu_height()),
        false => menu_height(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DesktopContextMenuAction {
    Terminal,
    Launcher,
    FileManager,
    Settings,
    LockScreen,
}

/// Sub-actions for the "Einstellungen ▸" flyout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SettingsSubAction {
    Display,
    Wallpaper,
    Theme,
    Sound,
    Network,
    Power,
}

pub(crate) struct DesktopContextMenuState {
    /// Menu top-left in desktop-surface pixels.
    pub x: i32,
    pub y: i32,
    pub hover_idx: Option<usize>,
    /// Whether the settings flyout is currently shown.
    pub submenu_open: bool,
    pub submenu_hover_idx: Option<usize>,
}

pub(crate) fn desktop_item_list() -> Vec<(&'static str, DesktopContextMenuAction)> {
    vec![
        (t!("Open terminal"), DesktopContextMenuAction::Terminal),
        (t!("Open Hub"), DesktopContextMenuAction::Launcher),
        (
            t!("Open file manager"),
            DesktopContextMenuAction::FileManager,
        ),
        (t!("Settings"), DesktopContextMenuAction::Settings),
        (t!("Lock screen"), DesktopContextMenuAction::LockScreen),
    ]
}

pub(crate) fn submenu_items() -> Vec<(&'static str, SettingsSubAction)> {
    vec![
        (t!("Displays"), SettingsSubAction::Display),
        (t!("Background"), SettingsSubAction::Wallpaper),
        (t!("Mouse pointer"), SettingsSubAction::Theme),
        (t!("Sound"), SettingsSubAction::Sound),
        (t!("Network"), SettingsSubAction::Network),
        (t!("Power"), SettingsSubAction::Power),
    ]
}

/// The menu's place, within the desktop.
pub(crate) fn desktop_clamp_position(x: i32, y: i32, width: i32, height: i32) -> (i32, i32) {
    crate::menu_card::within((x, y), (MENU_WIDTH, menu_height()), (width, height))
}

/// The item under a place in the menu.
pub(crate) fn desktop_hit_item_local(px: f64, py: f64) -> Option<usize> {
    let line = desktop_plan().hit(&desktop_lines(), px, py)?;
    (0..desktop_item_list().len()).find(|item| line_of(*item) == line)
}

/// True when `px` falls inside the settings flyout column (surface-local
/// coords) — this is the click hit-test (gap excluded; clicks in the gap
/// must not trigger flyout items).
pub(crate) fn is_in_submenu_area(px: f64) -> bool {
    let lx = px as i32;
    (MENU_WIDTH + SUBMENU_GAP..MENU_WIDTH + SUBMENU_GAP + SUBMENU_WIDTH).contains(&lx)
}

/// True while the cursor is anywhere right of the main menu and not past
/// the flyout — including the small visual gap between them. Used by the
/// hover state so a cursor traversing main-menu → gap → flyout doesn't
/// momentarily lose the submenu hover (closing it + shrinking the surface).
pub(crate) fn is_in_submenu_hover_region(px: f64) -> bool {
    let lx = px as i32;
    (MENU_WIDTH..MENU_WIDTH + SUBMENU_GAP + SUBMENU_WIDTH).contains(&lx)
}

/// The flyout's item under a place in the menu.
pub(crate) fn submenu_hit_item_local(px: f64, py: f64) -> Option<usize> {
    let x = px - f64::from(MENU_WIDTH + SUBMENU_GAP);
    submenu_plan().hit(&submenu_lines(), x, py)
}

fn icon_for_desktop(action: DesktopContextMenuAction) -> Symbol {
    match action {
        DesktopContextMenuAction::Terminal => Symbol::Terminal,
        DesktopContextMenuAction::Launcher => Symbol::Grid,
        DesktopContextMenuAction::FileManager => Symbol::Folder,
        DesktopContextMenuAction::Settings => Symbol::Settings,
        DesktopContextMenuAction::LockScreen => Symbol::Lock,
    }
}

include!("context_menu/overlays.rs");

#[cfg(test)]
#[path = "context_menu_tests.rs"]
mod tests;

include!("context_menu/selection.rs");

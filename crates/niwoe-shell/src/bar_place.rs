//! Where the bar is and what follows from it: its height, the side the
//! popups open from, the room for the cards. The bar floats at the top or
//! lies flat at the bottom (`DesktopLayout`); everything that depends on
//! that asks here.

use std::sync::atomic::{AtomicU8, Ordering};

use niwoe_config::DesktopLayout;
use niwoe_tokens::{ControlCenter, Launcher, Panel, Taskbar};
use smithay_client_toolkit::shell::wlr_layer::Anchor;

use crate::wayland::zoomed_layer::ZoomedLayer;

/// Place of the layout in `DesktopLayout::ALL`.
static LAYOUT: AtomicU8 = AtomicU8::new(0);

#[cfg(test)]
thread_local! {
    static OVERRIDE: std::cell::Cell<Option<DesktopLayout>> = const { std::cell::Cell::new(None) };
}

/// The layout in use.
pub(crate) fn layout() -> DesktopLayout {
    #[cfg(test)]
    if let Some(layout) = OVERRIDE.get() {
        return layout;
    }
    let index = usize::from(LAYOUT.load(Ordering::Relaxed));
    DesktopLayout::ALL.get(index).copied().unwrap_or_default()
}

pub(crate) fn compact() -> bool {
    layout().is_compact()
}

/// Windows lie free instead of side by side.
pub(crate) fn free_windows() -> bool {
    layout() == DesktopLayout::CompactFree
}

/// Use `layout` from now on; true when it is another one.
pub(crate) fn set(layout: DesktopLayout) -> bool {
    let index = DesktopLayout::ALL.iter().position(|one| *one == layout);
    let index = index.unwrap_or(0) as u8;
    LAYOUT.swap(index, Ordering::Relaxed) != index
}

/// Run `body` in `layout` on this thread only (tests run side by side).
#[cfg(test)]
pub(crate) fn with_layout<T>(layout: DesktopLayout, body: impl FnOnce() -> T) -> T {
    let before = OVERRIDE.replace(Some(layout));
    let result = body();
    OVERRIDE.set(before);
    result
}

/// The corners of the card on the bar's button: the start menu stands
/// square on the taskbar, the Hub and every settings card are `round`.
pub(crate) fn hub_radius(round: i32) -> i32 {
    if compact() {
        0
    } else {
        round
    }
}

/// Height of the bar's surface, shadow included.
pub(crate) fn surface_height() -> u32 {
    if compact() {
        Taskbar::DEFAULT.height as u32
    } else {
        Panel::DEFAULT.surface_height()
    }
}

/// The strip windows leave free.
pub(crate) fn reservation() -> u32 {
    if compact() {
        Taskbar::DEFAULT.height as u32
    } else {
        Panel::DEFAULT.window_reservation()
    }
}

pub(crate) fn anchor() -> Anchor {
    edge() | Anchor::LEFT | Anchor::RIGHT
}

fn edge() -> Anchor {
    if compact() {
        Anchor::BOTTOM
    } else {
        Anchor::TOP
    }
}

/// Where the bar's surface starts on a monitor of this height.
pub(crate) fn surface_top(output_height: i32) -> i32 {
    if compact() {
        output_height - surface_height() as i32
    } else {
        0
    }
}

/// Along the bar: the surface's margin to that end of the monitor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Along {
    Left(i32),
    Middle,
    Right(i32),
}

/// The clock's own place: the middle of the floating bar, the end of the
/// taskbar.
pub(crate) fn at_clock() -> Along {
    if compact() {
        Along::Right(crate::CALENDAR_POPUP_RIGHT_MARGIN)
    } else {
        Along::Middle
    }
}

/// Anchor and margins (top, right, bottom, left) of a surface next to the
/// bar. A card drawn from the surface's top may leave `unused` pixels under
/// it: at the bottom the surface then hangs down by them, so the card and
/// not the empty rest meets the bar.
fn beside(along: Along, gap: i32, unused: i32) -> (Anchor, [i32; 4]) {
    let (top, bottom) = if compact() {
        (0, gap - unused)
    } else {
        (gap, 0)
    };
    match along {
        Along::Left(left) => (edge() | Anchor::LEFT, [top, 0, bottom, left]),
        Along::Middle => (edge(), [top, 0, bottom, 0]),
        Along::Right(right) => (edge() | Anchor::RIGHT, [top, right, bottom, 0]),
    }
}

fn place(layer: &ZoomedLayer, (anchor, [top, right, bottom, left]): (Anchor, [i32; 4])) {
    layer.set_anchor(anchor);
    layer.set_margin(top, right, bottom, left);
}

/// Put a popup next to the bar. Sent before every map and with each
/// configure; takes effect with the next commit.
pub(crate) fn popup(layer: &ZoomedLayer, along: Along) {
    popup_with_rest(layer, along, 0);
}

/// [`popup`] for a card that leaves `unused` pixels of its surface free.
pub(crate) fn popup_with_rest(layer: &ZoomedLayer, along: Along, unused: i32) {
    let gap = if compact() {
        Taskbar::DEFAULT.card_gap - crate::POPUP_SHADOW_PAD
    } else {
        crate::PANEL_POPUP_TOP_MARGIN
    };
    place(layer, beside(along, gap, unused));
}

/// The notifications' surface: cards without a shadow margin.
pub(crate) fn notifications(layer: &ZoomedLayer, unused: i32) {
    let along = Along::Right(crate::NOTIFICATION_RIGHT_MARGIN);
    place(layer, beside(along, crate::NOTIFICATION_TOP_MARGIN, unused));
}

/// The side panel: at the right edge over the whole height beside the bar.
/// It lies flush in the compact layout and floats like the bar else.
pub(crate) fn side_panel(layer: &ZoomedLayer) {
    let gap = if compact() {
        0
    } else {
        crate::NOTIFICATION_RIGHT_MARGIN
    };
    let anchor = Anchor::TOP | Anchor::BOTTOM | Anchor::RIGHT;
    place(layer, (anchor, [gap, gap, gap, 0]));
}

pub(crate) fn side_panel_radius() -> i32 {
    hub_radius(niwoe_tokens::Notifications::DEFAULT.card_radius)
}

/// The Hub's card on a monitor: x, y, w, h.
pub(crate) fn hub_rect(width: u32, height: u32) -> (i32, i32, u32, u32) {
    if compact() {
        Taskbar::DEFAULT.hub_rect(width, height)
    } else {
        Launcher::HUB.fitted_rect(width, height)
    }
}

/// The card of the settings and the store.
pub(crate) fn settings_rect(width: u32, height: u32) -> (i32, i32, u32, u32) {
    if compact() {
        Taskbar::DEFAULT.settings_rect(width, height)
    } else {
        ControlCenter::DEFAULT.card_rect(width, height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_floating_bar_keeps_its_place() {
        with_layout(DesktopLayout::Floating, || {
            assert_eq!((surface_height(), reservation()), (86, 54));
            assert_eq!(surface_top(1080), 0);
            assert_eq!(at_clock(), Along::Middle);
            let right = beside(Along::Right(7), 5, 40);
            assert_eq!(right, (Anchor::TOP | Anchor::RIGHT, [5, 7, 0, 0]));
        });
    }

    #[test]
    fn popups_of_the_taskbar_open_upwards_and_touch_it() {
        with_layout(DesktopLayout::Compact, || {
            assert_eq!((surface_height(), reservation()), (44, 44));
            assert_eq!(surface_top(1080), 1036);
            assert_eq!(anchor(), Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
            let left = beside(Along::Left(7), 5, 40);
            assert_eq!(left, (Anchor::BOTTOM | Anchor::LEFT, [0, 0, -35, 7]));
            assert!(matches!(at_clock(), Along::Right(_)));
        });
    }
}

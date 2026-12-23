//! How large the shell shows itself (`niwoe_ui::zoom`): one factor for all
//! its surfaces. Sizes are turned into the compositor's in
//! `wayland/zoomed_layer.rs` (sizes and margins), `LayerSlot::show`
//! (buffers), `glass.rs` (regions) and the handlers for configure and
//! pointer events.

use std::sync::atomic::{AtomicU32, Ordering};

use niwoe_config::Access;
pub(crate) use niwoe_ui::Zoom;

static PERCENT: AtomicU32 = AtomicU32::new(100);

/// The factor in use.
pub(crate) fn current() -> Zoom {
    let percent = PERCENT.load(Ordering::Relaxed);
    Zoom::fitting(percent, &Access::TEXT_SIZES, (0, 0), std::iter::empty())
}

/// Use `zoom` from now on; true when it is another one.
pub(crate) fn set(zoom: Zoom) -> bool {
    PERCENT.swap(zoom.percent(), Ordering::Relaxed) != zoom.percent()
}

/// The user's text size, or the next smaller one at which the settings
/// still fit on every monitor (`outputs`, logical sizes).
pub(crate) fn wanted(percent: u32, outputs: &[(i32, i32)]) -> Zoom {
    let c = niwoe_tokens::ControlCenter::DEFAULT;
    Zoom::fitting(
        percent,
        &Access::TEXT_SIZES,
        (c.canvas_min_width, c.canvas_min_height),
        outputs
            .iter()
            .map(|(w, h)| ((*w).max(0) as u32, (*h).max(0) as u32)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_settings_need_their_room() {
        assert_eq!(wanted(150, &[(1920, 1080)]).percent(), 150);
        assert_eq!(wanted(150, &[(1280, 800)]).percent(), 100);
    }
}

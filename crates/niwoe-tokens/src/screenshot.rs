//! The screenshot tool (approved draft "NIWOE Bildschirmfoto", 20.12.2026):
//! a frozen picture of the screen under a veil, the selection lying free,
//! the control bar as a glass pill at the bottom and small glass pills for
//! hints and measures. All sizes in logical pixels.

use crate::{Mask, Notifications, Spacing};

const S: Spacing = Spacing::DEFAULT;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Screenshot {
    /// The control bar: a pill this high, this far above the lower edge.
    pub bar_height: i32,
    pub bar_bottom: i32,
    /// Room inside the bar at its ends and between its parts.
    pub bar_padding: i32,
    pub bar_gap: i32,
    /// Every button of the bar, whatever it does.
    pub button_height: i32,
    pub button_pad: i32,
    /// Between symbol, label and switch inside a button.
    pub item_gap: i32,
    pub symbol_size: u32,
    /// The pointer and sound switches, like the one in the notification
    /// history.
    pub switch_width: i32,
    pub switch_height: i32,
    pub switch_knob_inset: i32,
    /// Hint pill above the bar and the label pills (measure, window name).
    pub pill_height: i32,
    pub pill_padding: i32,
    pub pill_gap: i32,
    /// Between the bar and the hint pill above it.
    pub hint_gap: i32,
    /// The measure pill's distance below the selection.
    pub measure_gap: i32,
    /// The selection's frame and its round handles.
    pub frame_width: i32,
    pub handle_size: i32,
    pub handle_ring: i32,
    /// A press this close to a handle takes it.
    pub handle_grab: i32,
    /// The frame around a window lies this far outside it.
    pub window_frame_gap: i32,
    /// Corner radius of that frame (the windows' corners).
    pub window_frame_radius: i32,
    /// The frame along the edge of a chosen screen.
    pub screen_frame_width: i32,
    /// A new selection smaller than this on either side counts as a click.
    pub min_selection: i32,
    /// Arrow keys move or resize by this much, with Ctrl by the larger step.
    pub key_step: i32,
    pub key_step_large: i32,
    /// The first selection, centred, as a share of the screen (per mille).
    pub initial_share: i32,
    /// The veil over everything that is not chosen: the dark mode's
    /// background at this cover, in either mode.
    pub veil_alpha_dark: u8,
    /// Lighter in the light mode, so the bright screen stays recognisable.
    pub veil_alpha_light: u8,
    /// The video shutter and the recording mark: the error colour at this
    /// opacity behind the mark's text.
    pub record_soft_alpha: u8,
    /// The recording mark in the bar: red dot, the stop square, the room
    /// at its ends and between dot, time and square.
    pub record_dot: i32,
    pub record_stop: i32,
    pub record_pad: i32,
    pub record_gap: i32,
}

impl Screenshot {
    pub const DEFAULT: Screenshot = Screenshot {
        bar_height: 44 + 2 * S.sm,
        bar_bottom: S.xxl,
        bar_padding: S.sm,
        bar_gap: S.sm,
        button_height: 44,
        button_pad: 14,
        item_gap: S.sm,
        symbol_size: 18,
        switch_width: Notifications::DEFAULT.switch_width,
        switch_height: Notifications::DEFAULT.switch_height,
        switch_knob_inset: 3,
        pill_height: S.xxl,
        pill_padding: 14,
        pill_gap: 10,
        hint_gap: S.lg,
        measure_gap: 14,
        frame_width: 2,
        handle_size: 14,
        handle_ring: 2,
        handle_grab: 12,
        window_frame_gap: S.xs,
        window_frame_radius: 12,
        screen_frame_width: 3,
        min_selection: S.sm,
        key_step: 1,
        key_step_large: 10,
        initial_share: 400,
        veil_alpha_dark: Mask::DEFAULT.dim_alpha,
        veil_alpha_light: 128,
        record_soft_alpha: 41,
        record_dot: 8,
        record_stop: 10,
        record_pad: 12,
        record_gap: 8,
    };

    /// The veil's cover for the mode.
    pub const fn veil_alpha(self, light: bool) -> u8 {
        if light {
            self.veil_alpha_light
        } else {
            self.veil_alpha_dark
        }
    }
}

impl Default for Screenshot {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::Screenshot;

    #[test]
    fn parts_fit_the_bar() {
        let t = Screenshot::DEFAULT;
        assert!(t.button_height + 2 * t.bar_padding <= t.bar_height);
        assert!(t.switch_height < t.button_height);
        assert!(t.handle_grab >= t.handle_size / 2);
        assert!(t.veil_alpha_light < t.veil_alpha_dark);
        assert!(t.key_step < t.key_step_large);
    }
}

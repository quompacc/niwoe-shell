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
    /// The quiet group behind the segments: inset and gap of its buttons.
    pub group_inset: i32,
    pub group_gap: i32,
    /// A segment (Bereich, Bildschirm, Fenster) and the cancel button.
    pub segment_height: i32,
    pub segment_pad_left: i32,
    pub segment_pad_right: i32,
    /// Between symbol, label and key cap inside a button.
    pub item_gap: i32,
    pub symbol_size: u32,
    /// The thin line between the bar's parts.
    pub divider_height: i32,
    /// The shutter button ("Foto aufnehmen"), in the accent.
    pub shutter_height: i32,
    pub shutter_pad_left: i32,
    pub shutter_pad_right: i32,
    pub shutter_gap: i32,
    /// The pointer and sound switches, like the one in the notification
    /// history.
    pub switch_width: i32,
    pub switch_height: i32,
    pub switch_knob_inset: i32,
    /// The cancel button's padding left of its symbol.
    pub cancel_pad_left: i32,
    /// Hint pill above the bar and the label pills (measure, window name).
    pub pill_height: i32,
    pub pill_padding: i32,
    pub pill_gap: i32,
    /// Between the bar and the hint pill above it.
    pub hint_gap: i32,
    /// Between the hint pill's items.
    pub hint_item_gap: i32,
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
    /// Below this screen width the segments show only symbols and caps.
    pub compact_below: i32,
    /// The veil over everything that is not chosen: the dark mode's
    /// background at this cover, in either mode.
    pub veil_alpha_dark: u8,
    /// Lighter in the light mode, so the bright screen stays recognisable.
    pub veil_alpha_light: u8,
    /// The video shutter and the recording mark: the error colour at this
    /// opacity behind the mark's text.
    pub record_soft_alpha: u8,
    /// The key caps on a filled button: its text colour at this opacity.
    pub cap_on_fill_alpha: u8,
    /// The recording mark in the bar: red dot, the stop square, the room
    /// at its ends and between dot, time and square.
    pub record_dot: i32,
    pub record_stop: i32,
    pub record_pad: i32,
    pub record_gap: i32,
}

impl Screenshot {
    pub const DEFAULT: Screenshot = Screenshot {
        bar_height: 64,
        bar_bottom: S.xxl,
        bar_padding: S.sm,
        bar_gap: S.sm,
        group_inset: 2,
        group_gap: 2,
        segment_height: 44,
        segment_pad_left: 14,
        segment_pad_right: S.sm,
        item_gap: S.sm,
        symbol_size: 18,
        divider_height: 28,
        shutter_height: 48,
        shutter_pad_left: 18,
        shutter_pad_right: S.sm,
        shutter_gap: 10,
        switch_width: Notifications::DEFAULT.switch_width,
        switch_height: Notifications::DEFAULT.switch_height,
        switch_knob_inset: 2,
        cancel_pad_left: S.md,
        pill_height: S.xxl,
        pill_padding: 14,
        pill_gap: 10,
        hint_gap: S.lg,
        hint_item_gap: S.lg,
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
        compact_below: 1600,
        veil_alpha_dark: Mask::DEFAULT.dim_alpha,
        veil_alpha_light: 128,
        record_soft_alpha: 41,
        cap_on_fill_alpha: 56,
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
        assert!(t.segment_height + 2 * t.group_inset <= t.bar_height);
        assert!(t.shutter_height < t.bar_height);
        assert!(t.switch_height < t.segment_height);
        assert!(t.divider_height < t.segment_height);
        assert!(t.handle_grab >= t.handle_size / 2);
        assert!(t.veil_alpha_light < t.veil_alpha_dark);
        assert!(t.key_step < t.key_step_large);
    }
}

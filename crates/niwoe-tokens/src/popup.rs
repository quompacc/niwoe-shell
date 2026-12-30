//! The shell's small cards: what a click on the bar opens, the menu of a
//! tray icon, and the question for a Wi-Fi password. Corners, glass and
//! shadow are those of every card ([`crate::glass`], [`crate::Elevation`]).

use crate::{Controls, Spacing};

const S: Spacing = Spacing::DEFAULT;

/// The rows of a small card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Popup {
    pub pad_x: i32,
    pub pad_top: i32,
    pub pad_bottom: i32,
    /// From the upper padding: the title's baseline, the line under it, and
    /// where the rows begin.
    pub title_baseline: i32,
    pub title_rule: i32,
    pub body: i32,
    pub row_height: i32,
    pub row_baseline: i32,
    pub status_dot: i32,
    pub link_height: i32,
    pub volume_bar: i32,
    /// The card of the sound, and its distance from the screen's edge.
    pub audio_width: i32,
    pub audio_height: i32,
    pub audio_right: i32,
}

impl Popup {
    pub const DEFAULT: Popup = Popup {
        pad_x: S.lg,
        pad_top: 14,
        pad_bottom: 14,
        title_baseline: 14,
        title_rule: 22,
        body: 38,
        row_height: 26,
        row_baseline: 17,
        status_dot: S.sm,
        link_height: 28,
        volume_bar: S.xs,
        audio_width: 280,
        audio_height: 200,
        audio_right: 126,
    };
}

/// The menu a tray icon hands over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrayMenu {
    pub width: i32,
    pub min_height: i32,
    pub max_height: i32,
    pub pad_x: i32,
    pub title_top: i32,
    pub title_height: i32,
    /// Above the first row and under the last.
    pub body_pad: i32,
    pub row_height: i32,
    /// How far a row of a deeper level is moved in.
    pub indent: i32,
}

impl TrayMenu {
    pub const DEFAULT: TrayMenu = TrayMenu {
        width: 280,
        min_height: 56,
        max_height: 360,
        pad_x: S.md,
        title_top: 10,
        title_height: 24,
        body_pad: S.sm,
        row_height: 28,
        indent: 14,
    };
}

/// The question for a Wi-Fi password.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WifiQuestion {
    pub width: i32,
    pub height: i32,
    pub pad: i32,
    pub title_height: i32,
    pub note_height: i32,
    pub field_height: i32,
    pub button_width: i32,
    pub button_height: i32,
    pub gap: i32,
}

impl WifiQuestion {
    pub const DEFAULT: WifiQuestion = WifiQuestion {
        width: 460,
        height: 230,
        pad: 28,
        title_height: 24,
        note_height: 24,
        field_height: Controls::MIN_HEIGHT,
        button_width: 180,
        button_height: Controls::MIN_HEIGHT,
        gap: S.lg,
    };
}

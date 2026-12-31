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
    };
}

/// The card of the weather; paddings and lines are those of the session's
/// ([`crate::QuickSettings`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WeatherCard {
    pub width: i32,
    /// The row that says how it is now, and its symbol.
    pub now_height: i32,
    pub now_symbol: i32,
}

impl WeatherCard {
    pub const DEFAULT: WeatherCard = WeatherCard {
        width: 380,
        now_height: 48,
        now_symbol: 40,
    };

    /// A field for one day: its name, its symbol, two temperatures.
    pub const fn day_height(self) -> i32 {
        let q = crate::QuickSettings::DEFAULT;
        2 * q.tile_padding + 3 * q.label_height + q.icon_size + 3 * (q.tile_gap / 2)
    }

    pub const fn height(self) -> i32 {
        let q = crate::QuickSettings::DEFAULT;
        let lines = 2 * (q.label_height + q.label_gap);
        2 * q.padding + lines + self.now_height + q.label_gap + self.day_height()
    }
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

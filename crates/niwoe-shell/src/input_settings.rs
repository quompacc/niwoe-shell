//! The "Tastatur und Maus" page: choices, their widget ids, and how a
//! choice changes the stored [`InputConfig`].
//!
//! niri applies the result from `generated/input.kdl` (see
//! `niri_settings::input_kdl`). Values not chosen here stay as the user's
//! own niri config has them; for display, niri's defaults stand in.

use niwoe_config::InputConfig;
use niwoe_i18n::mark;

/// xkb layouts offered, with their German names.
pub(crate) const LAYOUTS: &[(&str, &str, &str)] = &[
    ("input-layout-de", "de", mark!("German")),
    ("input-layout-ch", "ch", mark!("Swiss")),
    ("input-layout-us", "us", mark!("English (US)")),
    ("input-layout-fr", "fr", mark!("French")),
];

/// Delay before a held key repeats, in ms. niri's default is 600.
pub(crate) const REPEAT_DELAYS: &[(&str, u32, &str)] = &[
    ("input-delay-250", 250, mark!("Short")),
    ("input-delay-400", 400, mark!("Medium")),
    ("input-delay-600", 600, mark!("Long")),
];
pub(crate) const DEFAULT_REPEAT_DELAY: u32 = 600;

/// Repeats per second. niri's default is 25.
pub(crate) const REPEAT_RATES: &[(&str, u32, &str)] = &[
    ("input-rate-25", 25, mark!("Slow")),
    ("input-rate-35", 35, mark!("Medium")),
    ("input-rate-50", 50, mark!("Fast")),
];
pub(crate) const DEFAULT_REPEAT_RATE: u32 = 25;

/// libinput acceleration. niri's default is 0.
pub(crate) const MOUSE_SPEEDS: &[(&str, f64, &str)] = &[
    ("input-mouse-slow", -0.5, mark!("Slow")),
    ("input-mouse-normal", 0.0, mark!("Normal")),
    ("input-mouse-fast", 0.5, mark!("Fast")),
];
pub(crate) const TOUCHPAD_SPEEDS: &[(&str, f64, &str)] = &[
    ("input-touchpad-slow", -0.5, mark!("Slow")),
    ("input-touchpad-normal", 0.0, mark!("Normal")),
    ("input-touchpad-fast", 0.5, mark!("Fast")),
];

/// Switches with an on and an off chip.
pub(crate) const TAP: [(&str, bool, &str); 2] = [
    ("input-tap-on", true, mark!("On")),
    ("input-tap-off", false, mark!("Off")),
];
pub(crate) const NATURAL_SCROLL: [(&str, bool, &str); 2] = [
    ("input-natural-on", true, mark!("On")),
    ("input-natural-off", false, mark!("Off")),
];

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum InputChange {
    Layout(&'static str),
    RepeatDelay(u32),
    RepeatRate(u32),
    MouseSpeed(f64),
    TouchpadSpeed(f64),
    Tap(bool),
    NaturalScroll(bool),
}

pub(crate) fn change_for_id(id: &str) -> Option<InputChange> {
    fn find<T: Copy>(table: &[(&str, T, &str)], id: &str) -> Option<T> {
        table.iter().find(|(i, _, _)| *i == id).map(|(_, v, _)| *v)
    }
    find(LAYOUTS, id)
        .map(InputChange::Layout)
        .or_else(|| find(REPEAT_DELAYS, id).map(InputChange::RepeatDelay))
        .or_else(|| find(REPEAT_RATES, id).map(InputChange::RepeatRate))
        .or_else(|| find(MOUSE_SPEEDS, id).map(InputChange::MouseSpeed))
        .or_else(|| find(TOUCHPAD_SPEEDS, id).map(InputChange::TouchpadSpeed))
        .or_else(|| find(&TAP, id).map(InputChange::Tap))
        .or_else(|| find(&NATURAL_SCROLL, id).map(InputChange::NaturalScroll))
}

/// Apply a change; false if it changed nothing.
pub(crate) fn apply(change: &InputChange, input: &mut InputConfig) -> bool {
    let before = input.clone();
    match change {
        // The layout in use keeps its variant; another one has none of that name.
        InputChange::Layout(layout) if input.keyboard_layout.as_deref() != Some(*layout) => {
            input.keyboard_layout = Some((*layout).to_string());
            input.keyboard_variant = None;
        }
        InputChange::Layout(_) => {}
        InputChange::RepeatDelay(ms) => input.repeat_delay = Some(*ms),
        InputChange::RepeatRate(rate) => input.repeat_rate = Some(*rate),
        InputChange::MouseSpeed(speed) => input.mouse_speed = Some(*speed),
        InputChange::TouchpadSpeed(speed) => input.touchpad_speed = Some(*speed),
        InputChange::Tap(on) => input.touchpad_tap = Some(*on),
        InputChange::NaturalScroll(on) => input.touchpad_natural_scroll = Some(*on),
    }
    *input != before
}

/// Whether a speed chip shows the current value.
pub(crate) fn same_speed(current: Option<f64>, chip: f64) -> bool {
    (current.unwrap_or(0.0) - chip).abs() < 0.01
}

/// Whether the kernel lists a touchpad. Read once: the touchpad section is
/// shown only on machines that have one.
pub(crate) fn touchpad_present() -> bool {
    static PRESENT: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *PRESENT.get_or_init(|| {
        std::fs::read_to_string("/proc/bus/input/devices")
            .map(|devices| lists_touchpad(&devices))
            .unwrap_or(false)
    })
}

fn lists_touchpad(devices: &str) -> bool {
    devices
        .lines()
        .filter_map(|line| line.strip_prefix("N: Name="))
        .any(|name| name.to_lowercase().contains("touchpad"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_chip_id_maps_to_its_change() {
        assert_eq!(
            change_for_id("input-layout-ch"),
            Some(InputChange::Layout("ch"))
        );
        assert_eq!(
            change_for_id("input-delay-400"),
            Some(InputChange::RepeatDelay(400))
        );
        assert_eq!(
            change_for_id("input-mouse-fast"),
            Some(InputChange::MouseSpeed(0.5))
        );
        assert_eq!(
            change_for_id("input-tap-off"),
            Some(InputChange::Tap(false))
        );
        assert_eq!(change_for_id("input-nope"), None);
    }

    #[test]
    fn apply_reports_whether_anything_changed() {
        let mut input = InputConfig::default();
        assert!(apply(&InputChange::RepeatRate(35), &mut input));
        assert!(!apply(&InputChange::RepeatRate(35), &mut input));
        assert_eq!(input.repeat_rate, Some(35));
    }

    #[test]
    fn another_layout_drops_the_variant_of_the_last() {
        let mut input = InputConfig {
            keyboard_layout: Some("de".into()),
            keyboard_variant: Some("nodeadkeys".into()),
            ..Default::default()
        };
        assert!(!apply(&InputChange::Layout("de"), &mut input));
        assert_eq!(input.keyboard_variant.as_deref(), Some("nodeadkeys"));
        assert!(apply(&InputChange::Layout("us"), &mut input));
        assert_eq!(input.keyboard_variant, None);
    }

    #[test]
    fn touchpads_are_found_by_name() {
        let devices = "I: Bus=0011\nN: Name=\"SynPS/2 Synaptics TouchPad\"\n";
        assert!(lists_touchpad(devices));
        assert!(!lists_touchpad(
            "N: Name=\"ImExPS/2 Generic Explorer Mouse\"\n"
        ));
    }
}

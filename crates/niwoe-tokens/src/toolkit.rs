//! How the palette is mixed for other toolkits (GTK, Qt, KDE), which need
//! more shades than NIWOE draws itself. Each factor moves one theme colour
//! towards another; none is a colour of its own.

/// Mixing factors for the GTK and Qt files the shell writes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Toolkit {
    /// Control under the pointer: `surface_alt` this far towards `text`.
    pub control_hover: f32,
    /// Pressed or checked control, same direction.
    pub control_pressed: f32,
    /// Knob of a switch or slider under the pointer: towards `accent`.
    pub knob_hover: f32,
    /// Scrollbar slider: `surface` this far towards `text`.
    pub scroll: f32,
    /// Scrollbar slider under the pointer.
    pub scroll_hover: f32,
    /// Qt `Light` and `Midlight`: the control colour towards `text`.
    pub qt_light: f32,
    pub qt_midlight: f32,
    /// Qt `Dark` (border towards background) and `Shadow` (border towards text).
    pub qt_dark: f32,
    pub qt_shadow: f32,
    /// Selection in a disabled widget: accent towards background.
    pub disabled_highlight: f32,
    /// Terminal (kitty): the bright ANSI colours, each normal one this far
    /// towards `text`.
    pub term_bright: f32,
    /// Terminal cyan and magenta, which the palette lacks: the accent's hue
    /// turned by these many degrees (cyan towards green, magenta past blue).
    pub term_cyan_hue: f32,
    pub term_magenta_hue: f32,
    /// Terminal "bright black" (comments, hints): `text_dim` this far
    /// towards `background`, kept at 3:1 at least.
    pub term_dim: f32,
    /// The terminal's font size in points at 100 % text, as in
    /// `system/kitty/kitty.conf`.
    pub term_font_size: f32,
    /// The contrast every ANSI text colour keeps on the terminal's
    /// background, and the one of "bright black".
    pub term_text_contrast: f32,
    pub term_dim_contrast: f32,
}

impl Toolkit {
    pub const DEFAULT: Toolkit = Toolkit {
        control_hover: 0.06,
        control_pressed: 0.12,
        knob_hover: 0.2,
        scroll: 0.3,
        scroll_hover: 0.45,
        qt_light: 0.2,
        qt_midlight: 0.1,
        qt_dark: 0.5,
        qt_shadow: 0.5,
        disabled_highlight: 0.5,
        term_bright: 0.25,
        term_cyan_hue: -35.0,
        term_magenta_hue: 75.0,
        term_dim: 0.35,
        term_font_size: 11.0,
        term_text_contrast: 4.5,
        term_dim_contrast: 3.0,
    };
}

#[cfg(test)]
mod tests {
    use super::Toolkit;

    #[test]
    fn steps_grow_in_order() {
        let t = Toolkit::DEFAULT;
        assert!(t.control_hover < t.control_pressed);
        assert!(t.scroll < t.scroll_hover);
        assert!(t.qt_midlight < t.qt_light);
    }
}

//! Rows of settings: name and explanation on the left, the control on the
//! right, always at the same edge (docs/DESIGN.md, "Einstellungen").

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Form {
    pub row_height: i32,
    /// Between the card's edge and what a row shows, and between a row's
    /// text and its control.
    pub row_pad: i32,
    pub heading_height: i32,
    pub section_gap: i32,
    /// Two to four choices side by side, lists and sliders: all as wide.
    pub segments_width: i32,
    pub segments_height: i32,
    pub segments_inset: i32,
    /// Buttons.
    pub control_width: i32,
    /// The number beside a slider, and the gap to it.
    pub slider_value_width: i32,
    /// Between the edge of a list and its text or symbol.
    pub list_pad: i32,
    pub option_height: i32,
    pub switch_width: i32,
    pub switch_height: i32,
    pub switch_inset: i32,
    /// One notch of the wheel.
    pub scroll_step: i32,
    pub scrollbar_width: i32,
    pub scrollbar_min: i32,
}

impl Form {
    pub const DEFAULT: Form = Form {
        row_height: 52,
        row_pad: 16,
        heading_height: 32,
        section_gap: 8,
        segments_width: 300,
        segments_height: crate::Controls::SMALL_BUTTON,
        segments_inset: 2,
        control_width: 168,
        slider_value_width: 52,
        list_pad: 14,
        option_height: crate::Controls::SMALL_BUTTON,
        switch_width: 36,
        switch_height: 20,
        switch_inset: 3,
        scroll_step: 60,
        scrollbar_width: 4,
        scrollbar_min: 32,
    };
}

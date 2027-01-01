//! The side panel behind the bar's status button (DESIGN.md, "Seitenleiste";
//! approved draft of 24.12.2026): quick settings, sound and the
//! notifications, from the bar to the far edge of the monitor.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SidePanel {
    pub width: i32,
    pub padding: i32,
    /// The date and the way to the settings; on a page its name.
    pub header_height: i32,
    /// A square button in the header.
    pub button_size: i32,
    pub tile_height: i32,
    pub gap: i32,
    pub section_gap: i32,
    /// The arrow of a tile that opens a page.
    pub more_width: i32,
    pub more_size: i32,
    /// The chosen output and each one in its list.
    pub output_height: i32,
    /// Outputs listed at most.
    pub max_outputs: usize,
    /// A network, a device.
    pub row_height: i32,
    /// "Verbinden", "Koppeln".
    pub action_height: i32,
    pub action_padding: i32,
    /// The slider's value ("100 %").
    pub value_width: i32,
}

impl SidePanel {
    pub const DEFAULT: SidePanel = SidePanel {
        width: 380,
        padding: 16,
        header_height: 56,
        button_size: 32,
        tile_height: 60,
        gap: 8,
        section_gap: 20,
        more_width: 32,
        more_size: 16,
        output_height: 40,
        max_outputs: 6,
        row_height: 56,
        action_height: crate::Controls::SMALL_BUTTON,
        action_padding: 16,
        value_width: 52,
    };
}

impl Default for SidePanel {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::SidePanel;

    #[test]
    fn a_tile_has_room_beside_its_symbol_and_arrow() {
        let p = SidePanel::DEFAULT;
        let q = crate::QuickSettings::DEFAULT;
        let tile = (p.width - 2 * p.padding - p.gap) / 2;
        assert!(tile - p.more_width - q.icon_box_size - 2 * q.tile_padding >= 72);
        assert!(p.tile_height > q.icon_box_size && p.row_height > p.action_height);
    }
}

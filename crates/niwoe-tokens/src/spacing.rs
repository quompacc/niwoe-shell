//! Shared logical spacing and control geometry, identical in both themes.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spacing {
    pub xs: i32,
    pub sm: i32,
    pub md: i32,
    pub lg: i32,
    pub xl: i32,
    pub xxl: i32,
}

impl Spacing {
    pub const DEFAULT: Self = Self {
        xs: 4,
        sm: 8,
        md: 12,
        lg: 16,
        xl: 24,
        xxl: 32,
    };
}

/// Shared component sizes. Width is supplied by the containing layout.
pub struct Controls;
impl Controls {
    pub const MIN_HEIGHT: i32 = 40;
    pub const FORM_HEIGHT: i32 = 44;
    pub const TEXT_ROW_HEIGHT: i32 = 48;
    /// Two text roles plus the shared keyboard-focus inset fit without overlap.
    pub const TEXT_PAIR_HEIGHT: i32 = 56;
    pub const SYMBOL_SIZE: u32 = 16;
    pub const SYMBOL_CACHE_ENTRIES: usize = 32;
    pub const SYMBOL_MAX_SIZE: u32 = 96;
    pub const BORDER: i32 = 1;
    pub const FOCUS_WIDTH: i32 = 2;
    pub const FOCUS_INSET: i32 = 4;
    pub const TRACK_HEIGHT: i32 = 4;
    pub const THUMB_SIZE: i32 = 14;
    pub const CARD_HEIGHT: i32 = 72;
    /// Existing icon footer geometry; retained while the panel/launcher layout
    /// is migrated in later phases.
    pub const ICON_BUTTON_SIZE: i32 = 48;
    pub const ICON_LABEL_PADDING: i32 = Spacing::DEFAULT.sm;
    pub const ICON_LABEL_BASELINE: i32 = Spacing::DEFAULT.sm;
    pub const ARMED_LABEL_BASELINE_OFFSET: i32 = 2;
    pub const TILE_BASE_SIZE: i32 = 96;
    pub const TILE_LABEL_BASELINE: i32 = Spacing::DEFAULT.md;
    pub const TILE_ICON_CENTER_FRACTION: f32 = 0.35;
    pub const PROGRESS_RING_INSET: i32 = 3;
    pub const PROGRESS_RING_WIDTH: f32 = 3.0;
    pub const PROGRESS_RING_SEGMENTS: usize = 64;
}
/// The menus of the shell, with the rows of those in the programs
/// ([`crate::Files`]); painting and hit testing use it.
pub struct ContextMenu;
impl ContextMenu {
    pub const WIDTH: i32 = 236;
    pub const SUBMENU_WIDTH: i32 = 188;
    pub const SUBMENU_GAP: i32 = 6;
    pub const ROW_HEIGHT: i32 = crate::Files::DEFAULT.context_row;
    /// The room of the line between two groups.
    pub const RULE: i32 = 2 * crate::Files::DEFAULT.menu_pad + 1;
    /// Between the lit row and the rim, on every side.
    pub const VERTICAL_PAD: i32 = crate::Files::DEFAULT.menu_pad;
    pub const HORIZONTAL_PAD: i32 = 14;
    /// How far a row of a deeper level is moved in.
    pub const INDENT: i32 = 14;
    /// A menu as wide as its text stays between these.
    pub const LEAST: i32 = 160;
    pub const MOST: i32 = 320;
    /// The highest menu of the bar.
    pub const HIGHEST: i32 = 420;
}

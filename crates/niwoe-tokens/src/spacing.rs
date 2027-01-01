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
    /// Every button with a word is a pill ([`Controls::pill`]) of one of two
    /// heights: this one on its own, the small one within a row or card.
    pub const BUTTON: i32 = 36;
    pub const SMALL_BUTTON: i32 = 32;
    pub const FORM_HEIGHT: i32 = 44;
    pub const SYMBOL_SIZE: u32 = 16;
    pub const SYMBOL_CACHE_ENTRIES: usize = 32;
    pub const SYMBOL_MAX_SIZE: u32 = 96;
    pub const BORDER: i32 = 1;
    pub const FOCUS_WIDTH: i32 = 2;
    pub const FOCUS_INSET: i32 = 4;
    pub const TRACK_HEIGHT: i32 = 4;
    pub const THUMB_SIZE: i32 = 14;

    /// The radius of a button so high.
    pub const fn pill(height: i32) -> i32 {
        height / 2
    }
}
/// The menus of the shell, with the rows of those in the programs
/// ([`crate::Menu`]); painting and hit testing use it.
pub struct ContextMenu;
impl ContextMenu {
    pub const WIDTH: i32 = 236;
    pub const SUBMENU_WIDTH: i32 = 188;
    pub const SUBMENU_GAP: i32 = 6;
    pub const ROW_HEIGHT: i32 = crate::Menu::DEFAULT.row;
    /// The room of the line between two groups.
    pub const RULE: i32 = 2 * crate::Menu::DEFAULT.pad + 1;
    /// Between the lit row and the rim, on every side.
    pub const VERTICAL_PAD: i32 = crate::Menu::DEFAULT.pad;
    pub const HORIZONTAL_PAD: i32 = 14;
    /// How far a row of a deeper level is moved in.
    pub const INDENT: i32 = 14;
    /// A menu as wide as its text stays between these.
    pub const LEAST: i32 = 160;
    pub const MOST: i32 = 320;
    /// The highest menu of the bar.
    pub const HIGHEST: i32 = 420;
}

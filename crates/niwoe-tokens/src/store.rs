//! The store "Programme" in its window (approved draft "NIWOE Store
//! im Hub", 20.12.2026): tiles of the recommended programs, two columns of
//! rows, a page per program. Fills, rims and the icon squares come from
//! the Hub's tokens; only the store's own geometry is here.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Store {
    /// Tiles of "Empfohlen": columns and height.
    pub tile_columns: i32,
    pub tile_height: i32,
    /// Inner padding of tiles, rows and the facts of a program's page.
    pub item_pad: i32,
    /// The letter square of a tile; rows use the Hub's icon box.
    pub tile_icon_size: i32,
    /// Lists: columns, row height, the gap between columns and rows.
    pub list_columns: i32,
    pub row_height: i32,
    pub item_gap: i32,
    pub row_gap: i32,
    /// A section's caps heading and the room below it.
    pub label_height: i32,
    pub label_gap: i32,
    /// Between two sections of a page.
    pub section_gap: i32,
    /// The pill of "Installieren": height and side padding.
    pub action_height: i32,
    pub action_pad: i32,
    /// The program's page: its icon square, the main action's height (as
    /// in the draft), the facts' column and the height of one fact.
    pub detail_icon_size: i32,
    pub main_action_height: i32,
    pub facts_width: i32,
    pub fact_row_height: i32,
    /// Extra room between the lines and the paragraphs of a description.
    pub line_gap: i32,
    pub paragraph_gap: i32,
    /// The count beside "Aktualisierungen" in the sidebar.
    pub badge_size: i32,
}

impl Store {
    pub const DEFAULT: Store = Store {
        tile_columns: 4,
        tile_height: 168,
        item_pad: 16,
        tile_icon_size: 48,
        list_columns: 2,
        row_height: 56,
        item_gap: 12,
        row_gap: 8,
        label_height: 16,
        label_gap: 14,
        section_gap: 20,
        action_height: crate::Controls::SMALL_BUTTON,
        action_pad: 16,
        detail_icon_size: 72,
        main_action_height: crate::Controls::BUTTON,
        facts_width: 280,
        fact_row_height: 36,
        line_gap: 8,
        paragraph_gap: 8,
        badge_size: 18,
    };
}

impl Default for Store {
    fn default() -> Self {
        Self::DEFAULT
    }
}

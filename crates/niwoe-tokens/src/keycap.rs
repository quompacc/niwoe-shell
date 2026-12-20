//! Keys drawn as small caps, and the shortcut list that shows them (the
//! Hub's page "Tastenkürzel" and its search results). The caps use the
//! Hub's quiet fill and the glass rim like every other surface on it.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Keycap {
    pub height: i32,
    /// Room left and right of the label.
    pub pad_x: i32,
    /// A cap is never narrower than this (single letters stay square).
    pub min_width: i32,
    pub radius: i32,
    /// Between the caps of one combination.
    pub gap: i32,
    pub text_size: u16,
    /// One shortcut on the settings page: title left, caps right.
    pub row_height: i32,
    /// A group heading ("FENSTER") on the page, room above it included.
    pub heading_height: i32,
    /// Between the title and the caps, at least.
    pub title_gap: i32,
    /// Two columns of shortcuts once each gets this much width.
    pub column_min_width: i32,
    pub column_gap: i32,
    /// The caps' fill: the text colour at this opacity (the Hub's tiles).
    pub fill_alpha: u8,
}

impl Keycap {
    pub const DEFAULT: Keycap = Keycap {
        height: 24,
        pad_x: crate::Spacing::DEFAULT.sm,
        min_width: 24,
        radius: crate::Radius::DEFAULT.md,
        gap: crate::Spacing::DEFAULT.xs,
        text_size: crate::Typography::DEFAULT.caption_size,
        row_height: 36,
        heading_height: 32,
        title_gap: crate::Spacing::DEFAULT.lg,
        column_min_width: 400,
        column_gap: crate::Spacing::DEFAULT.xl,
        fill_alpha: crate::Hub::DEFAULT.fill_alpha,
    };
}

impl Default for Keycap {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::Keycap;

    #[test]
    fn caps_fit_their_rows_and_results() {
        let k = Keycap::DEFAULT;
        assert!(k.height < k.row_height);
        assert!(k.height < crate::Hub::DEFAULT.result_height);
        assert!(k.min_width >= k.height);
        assert!(i32::from(k.text_size) + 2 * crate::Spacing::DEFAULT.xs <= k.height);
    }
}

//! The short display over the lower edge: volume, or a power profile.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Osd {
    pub width: i32,
    pub height: i32,
    /// Between the bar and the card.
    pub bottom_gap: i32,
    pub padding: i32,
    /// The square with the symbol, at the left.
    pub icon_width: i32,
    /// The output's name over the slider.
    pub name_height: i32,
    pub slider_height: i32,
    /// Room for "100 %", or for the word that it is muted.
    pub value_width: i32,
    pub visible_ms: u64,
}

impl Osd {
    pub const DEFAULT: Osd = Osd {
        width: 340,
        height: 68,
        bottom_gap: 72,
        padding: 12,
        icon_width: 50,
        name_height: 20,
        slider_height: 24,
        value_width: 56,
        visible_ms: 1800,
    };
}

#[cfg(test)]
mod tests {
    use super::Osd;

    #[test]
    fn the_rows_fit_the_card() {
        let o = Osd::DEFAULT;
        assert_eq!(2 * o.padding + o.name_height + o.slider_height, o.height);
        assert!(o.width - 2 * o.padding - o.icon_width - o.value_width >= 200);
    }
}

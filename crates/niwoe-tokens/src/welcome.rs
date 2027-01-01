//! The question of the very first login: which layout? One card in the
//! middle of the screen, the same in both layouts, so nothing jumps while
//! the desktop around it changes.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Welcome {
    pub width: i32,
    pub height: i32,
    pub padding: i32,
    pub title_height: i32,
    pub line_height: i32,
    /// Between the head, the two choices and the foot.
    pub gap: i32,
    pub tile_gap: i32,
    pub tile_padding: i32,
    /// The small drawing of a desktop.
    pub picture_height: i32,
    pub picture_inset: i32,
    pub picture_bar: i32,
    pub picture_dot: i32,
    pub button_width: i32,
    pub button_height: i32,
}

impl Welcome {
    pub const DEFAULT: Welcome = Welcome {
        width: 760,
        height: 476,
        padding: 32,
        title_height: 34,
        line_height: 24,
        gap: 22,
        tile_gap: 20,
        tile_padding: 12,
        picture_height: 176,
        picture_inset: 8,
        picture_bar: 14,
        picture_dot: 6,
        button_width: 136,
        button_height: crate::Controls::BUTTON,
    };

    /// The card on a `width` x `height` screen, smaller only where it does
    /// not fit. x, y, w, h.
    pub fn rect(self, width: u32, height: u32) -> (i32, i32, u32, u32) {
        let scale = (f64::from(width) / f64::from(self.width))
            .min(f64::from(height) / f64::from(self.height))
            .min(1.0);
        let fitted = |length: i32| ((f64::from(length) * scale).round() as i32).max(1);
        let (w, h) = (fitted(self.width), fitted(self.height));
        (
            (width as i32 - w) / 2,
            (height as i32 - h) / 2,
            w as u32,
            h as u32,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_sits_in_the_middle_and_shrinks_on_small_screens() {
        let w = Welcome::DEFAULT;
        assert_eq!(w.rect(1920, 1080), (580, 302, 760, 476));
        let (x, y, width, height) = w.rect(380, 800);
        assert_eq!((x, width, height), (0, 380, 238));
        assert_eq!(y, 281);
    }
}

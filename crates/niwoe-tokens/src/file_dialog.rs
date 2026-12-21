//! The file dialog and "Öffnen mit" of the portal backend
//! (`xdg-desktop-portal-niwoe`, approved draft "NIWOE Dateidialog",
//! 21.12.2026): a floating window of glass like the Hub and the store,
//! with its own title bar (niri draws none). Sizes in logical pixels;
//! colours come from the palette, radii from [`crate::Radius`].

use crate::{glass_alpha, Backdrop, Controls, Palette, Radius, Spacing, Typography};

const S: Spacing = Spacing::DEFAULT;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FileDialog {
    /// The size it asks for; smaller when the screen is (niri's bounds).
    pub width: i32,
    pub height: i32,
    /// It never gets smaller than this.
    pub min_width: i32,
    pub min_height: i32,
    /// The window's corners, the same as niri's `geometry-corner-radius`.
    pub corner_radius: i32,
    /// Room between the edge and the content, left and right.
    pub pad: i32,
    /// The title bar: its height, the title's size.
    pub title_bar_height: i32,
    pub title_size: f32,
    /// The round close button at the right end of the title bar, its
    /// distance from the window's edges and the size of its cross.
    pub close_size: i32,
    pub close_margin: i32,
    pub close_icon_size: u32,
    /// Text in the content (placeholder, messages).
    pub body_size: f32,
    /// The buttons at the bottom (Abbrechen, Öffnen): height, side
    /// padding, gap between them, room below.
    pub button_height: i32,
    pub button_pad: i32,
    pub button_gap: i32,
    pub footer_pad: i32,
}

impl FileDialog {
    pub const DEFAULT: FileDialog = FileDialog {
        width: 1200,
        height: 820,
        min_width: 640,
        min_height: 420,
        corner_radius: Radius::DEFAULT.lg,
        pad: S.lg,
        title_bar_height: Controls::MIN_HEIGHT + 2 * S.sm,
        title_size: Typography::DEFAULT.title_size as f32,
        close_size: Controls::MIN_HEIGHT,
        close_margin: S.sm,
        close_icon_size: 20,
        body_size: Typography::DEFAULT.body_size as f32,
        button_height: Controls::FORM_HEIGHT,
        button_pad: S.lg - S.xs,
        button_gap: S.md,
        footer_pad: S.lg,
    };

    /// The cover of the dialog's glass. It floats above other windows and
    /// niri blurs what really lies beneath it (window rule, `xray false`),
    /// which can be anything from black to white: the cover keeps muted
    /// text readable over every grey. Without blur it is the shell's
    /// nearly opaque surface cover. `on_glass` is the palette the text is
    /// drawn in ([`Palette::on_glass`]).
    pub fn cover(on_glass: Palette, blurred: bool) -> u8 {
        let backdrop = if blurred {
            Backdrop::Blurred {
                darkest: 0,
                brightest: u8::MAX,
            }
        } else {
            Backdrop::Unblurred
        };
        glass_alpha(on_glass, backdrop)
    }

    /// The window size for niri's bounds (0 = no limit): the default,
    /// shrunk to fit, never under the minimum.
    pub fn size_within(&self, bound_w: i32, bound_h: i32) -> (i32, i32) {
        let fit = |want: i32, bound: i32, min: i32| {
            if bound > 0 {
                want.min(bound).max(min)
            } else {
                want
            }
        };
        (
            fit(self.width, bound_w, self.min_width),
            fit(self.height, bound_h, self.min_height),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_glass_covers_more_without_knowing_what_lies_beneath() {
        for palette in [Palette::DARK, Palette::LIGHT] {
            let floor = if palette.is_light() {
                crate::glass::LIGHT_MIN_ALPHA
            } else {
                crate::glass::DARK_MIN_ALPHA
            };
            let cover = FileDialog::cover(palette.on_glass(), true);
            assert!(cover > floor);
            assert_eq!(
                FileDialog::cover(palette.on_glass(), false),
                crate::chrome::SURFACE_ALPHA
            );
        }
    }

    #[test]
    fn the_size_follows_the_screen() {
        let d = FileDialog::DEFAULT;
        assert_eq!(d.size_within(0, 0), (1200, 820));
        assert_eq!(d.size_within(1366, 700), (1200, 700));
        assert_eq!(d.size_within(500, 300), (640, 420));
    }

    #[test]
    fn the_title_bar_holds_the_close_button() {
        let d = FileDialog::DEFAULT;
        assert_eq!(d.title_bar_height, d.close_size + 2 * d.close_margin);
    }
}

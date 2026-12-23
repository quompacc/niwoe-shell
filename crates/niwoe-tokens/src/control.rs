//! The look of what can be pressed: buttons, lists that open, the chosen
//! part of a segment bar. A surface only has a fill; a control also has a
//! rim and is lighter, so the two are told apart at a glance.
// guard:allow-file: canonical control tokens; the fills and the rim are defined here.

use crate::{Color, Palette};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Control {
    pub rest: Color,
    pub hover: Color,
    /// Pressed it sinks: less light than at rest.
    pub pressed: Color,
    pub rim: Color,
    /// The rim of the main button, over its accent.
    pub main_rim: Color,
    /// The groove a segment bar or a switch lies in.
    pub groove: Color,
}

const WHITE: Color = Color::rgb(0xff, 0xff, 0xff);

const fn with(color: Color, a: u8) -> Color {
    Color { a, ..color }
}

impl Palette {
    /// How controls look on the glass of this mode.
    pub fn control(self) -> Control {
        if self.is_high_contrast() {
            return Control {
                rest: self.surface,
                hover: with(self.text, 60),
                pressed: with(self.text, 90),
                rim: self.text_dim,
                main_rim: self.text,
                groove: self.surface,
            };
        }
        if self.is_light() {
            Control {
                rest: with(WHITE, 150),
                hover: with(WHITE, 215),
                pressed: with(WHITE, 70),
                rim: with(self.text, 54),
                main_rim: with(self.text, 40),
                groove: with(self.text, 16),
            }
        } else {
            Control {
                rest: with(self.text, 30),
                hover: with(self.text, 46),
                pressed: with(self.text, 18),
                rim: with(self.text, 48),
                main_rim: with(WHITE, 60),
                groove: with(self.text, 12),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_control_stands_out_from_the_surface_it_lies_on() {
        for palette in [Palette::DARK, Palette::LIGHT] {
            let c = palette.on_glass().control();
            assert!(c.rest.a > crate::Hub::DEFAULT.fill_alpha);
            assert!(c.pressed.a < c.rest.a && c.rest.a < c.hover.a);
            assert!(c.rim.a > c.groove.a);
        }
    }

    #[test]
    fn high_contrast_has_a_full_rim() {
        for palette in [Palette::DARK_CONTRAST, Palette::LIGHT_CONTRAST] {
            assert_eq!(palette.control().rim.a, u8::MAX);
        }
    }
}

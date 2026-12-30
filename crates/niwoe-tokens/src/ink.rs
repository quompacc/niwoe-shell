//! The colours of one draw on glass, worked out once from the palette. The
//! shell and the screenshot tool draw with the same ones.

use crate::{contrast_text, Color, Hub, Palette};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ink {
    pub text: Color,
    pub dim: Color,
    pub accent: Color,
    pub on_accent: Color,
    pub accent_soft: Color,
    pub error: Color,
    pub on_error: Color,
    /// Quiet fills (groups, key caps) and the chosen one.
    pub fill: Color,
    pub selected: Color,
    /// Fine lines: the rim of a card, dividers.
    pub border: Color,
    /// What can be pressed: its fill at rest and its rim.
    pub control: Color,
    pub rim: Color,
    /// The tint of glass, without its cover.
    pub glass: Color,
    /// A knob that lies on it: light in either mode.
    pub handle: Color,
}

impl Ink {
    /// `p` as drawn on glass ([`Palette::on_glass`]), `border` with the
    /// cover the theme gives a card's rim.
    pub fn new(p: Palette, border: Color) -> Ink {
        let hub = Hub::DEFAULT;
        Ink {
            text: p.text,
            dim: p.text_dim,
            accent: p.accent,
            on_accent: contrast_text(p.accent),
            accent_soft: p.accent.with_alpha(hub.accent_alpha),
            error: p.error,
            on_error: contrast_text(p.error),
            fill: p.text.with_alpha(hub.fill_alpha),
            selected: p.text.with_alpha(hub.selected_alpha),
            border,
            control: p.control().rest,
            rim: p.control().rim,
            glass: p.glass_tint(),
            handle: if p.is_light() { p.surface } else { p.text },
        }
    }

    /// Every colour changed by `f`, as into the byte order of a buffer.
    pub fn map(self, f: impl Fn(Color) -> Color) -> Ink {
        Ink {
            text: f(self.text),
            dim: f(self.dim),
            accent: f(self.accent),
            on_accent: f(self.on_accent),
            accent_soft: f(self.accent_soft),
            error: f(self.error),
            on_error: f(self.on_error),
            fill: f(self.fill),
            selected: f(self.selected),
            border: f(self.border),
            control: f(self.control),
            rim: f(self.rim),
            glass: f(self.glass),
            handle: f(self.handle),
        }
    }
}

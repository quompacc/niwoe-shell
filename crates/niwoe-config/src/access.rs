//! What makes NIWOE easier to see: high contrast and larger text. The theme
//! manager puts both into every theme it loads, so each program that asks
//! it for the theme follows ([`crate::ThemeManager::for_access`]).

use crate::ThemeConfig;

/// The user's choices on the page "Accessibility".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Access {
    pub high_contrast: bool,
    /// Size of text in percent, one of [`Access::TEXT_SIZES`].
    pub text_percent: u32,
}

impl Default for Access {
    fn default() -> Self {
        Self {
            high_contrast: false,
            text_percent: 100,
        }
    }
}

impl Access {
    /// The sizes offered. The shell multiplies them with the monitor's
    /// scale; these three keep whole pixels.
    pub const TEXT_SIZES: [u32; 3] = [100, 125, 150];

    /// `percent` if it is offered, else the next smaller size offered.
    pub fn known_text_size(percent: u32) -> u32 {
        let fitting = Self::TEXT_SIZES.into_iter().filter(|size| *size <= percent);
        fitting.max().unwrap_or(Self::TEXT_SIZES[0])
    }

    /// Put the choices into a loaded theme.
    pub fn apply_to(self, theme: &mut ThemeConfig) {
        theme.fonts.text_percent = self.text_percent;
        if self.high_contrast {
            let palette = if theme.appearance_is_light() {
                niwoe_tokens::Palette::LIGHT_CONTRAST
            } else {
                niwoe_tokens::Palette::DARK_CONTRAST
            };
            theme.colors = palette.into();
            theme.decorations.glass_alpha = 1.0;
            theme.decorations.glass_frame_alpha = 1.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_sizes_fall_back_to_offered_ones() {
        for (asked, got) in [(0, 100), (100, 100), (130, 125), (150, 150), (900, 150)] {
            assert_eq!(Access::known_text_size(asked), got);
        }
    }

    #[test]
    fn high_contrast_keeps_the_mode() {
        let mut theme = ThemeConfig::default();
        Access::default().apply_to(&mut theme);
        assert_eq!(theme.colors.text, niwoe_tokens::Palette::DARK.text);
        let access = Access {
            high_contrast: true,
            text_percent: 125,
        };
        access.apply_to(&mut theme);
        assert_eq!(
            theme.colors.background,
            niwoe_tokens::Palette::DARK_CONTRAST.background
        );
        assert_eq!(theme.fonts.text_percent, 125);
        theme.colors = niwoe_tokens::Palette::LIGHT.into();
        access.apply_to(&mut theme);
        assert_eq!(
            theme.colors.background,
            niwoe_tokens::Palette::LIGHT_CONTRAST.background
        );
    }
}

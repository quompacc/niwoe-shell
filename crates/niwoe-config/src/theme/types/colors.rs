//! The colours of a theme.

use serde::Deserialize;

use super::Color;

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct ThemeColors {
    pub background: Color,
    pub surface: Color,
    pub surface_alt: Color,
    pub accent: Color,
    pub accent_alt: Color,
    pub text: Color,
    pub text_dim: Color,
    pub border: Color,
    pub error: Color,
    pub warning: Color,
    pub success: Color,
}

impl Default for ThemeColors {
    // Defaults derive from the canonical palette in `niwoe_tokens` — the
    // single source of truth. No hand-synced mirror (design-tokens audit
    // 2026-06-04). The per-field hex assertions in the tests below guard that
    // this stays equal to the documented Tokyo-Night-Metro spec.
    fn default() -> Self {
        niwoe_tokens::Palette::DARK.into()
    }
}

impl From<niwoe_tokens::Palette> for ThemeColors {
    fn from(p: niwoe_tokens::Palette) -> Self {
        Self {
            background: p.background,
            surface: p.surface,
            surface_alt: p.surface_alt,
            accent: p.accent,
            accent_alt: p.accent_alt,
            text: p.text,
            text_dim: p.text_dim,
            border: p.border,
            error: p.error,
            warning: p.warning,
            success: p.success,
        }
    }
}

impl From<&ThemeColors> for niwoe_tokens::Palette {
    fn from(c: &ThemeColors) -> Self {
        Self {
            background: c.background,
            surface: c.surface,
            surface_alt: c.surface_alt,
            accent: c.accent,
            accent_alt: c.accent_alt,
            text: c.text,
            text_dim: c.text_dim,
            border: c.border,
            error: c.error,
            warning: c.warning,
            success: c.success,
        }
    }
}

impl super::ThemeConfig {
    /// The theme `name` from the text of its file. Its colours are those
    /// of the mode of that name in `niwoe_tokens`, the one place they are
    /// written down; the file only says where it differs.
    pub fn parse(name: &str, text: &str) -> Result<Self, toml::de::Error> {
        let mut theme: Self = toml::from_str(text)?;
        if name == "light" {
            let own: toml::Table = toml::from_str(text)?;
            let own = own.get("colors").and_then(toml::Value::as_table);
            theme.colors = theme
                .colors
                .over(niwoe_tokens::Palette::LIGHT.into(), |field| {
                    own.is_some_and(|own| own.contains_key(field))
                });
        }
        Ok(theme)
    }
}

impl ThemeColors {
    /// These colours where `own` says so, else those of `base`.
    fn over(self, base: Self, own: impl Fn(&str) -> bool) -> Self {
        macro_rules! pick {
            ($($field:ident),*) => {
                Self { $($field: if own(stringify!($field)) { self.$field } else { base.$field }),* }
            };
        }
        pick!(
            background,
            surface,
            surface_alt,
            accent,
            accent_alt,
            text,
            text_dim,
            border,
            error,
            warning,
            success
        )
    }
}

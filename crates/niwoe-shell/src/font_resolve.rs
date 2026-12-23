//! The theme's UI font: `theme.fonts.ui` is looked up through fontconfig
//! (`niwoe_freetype::fontconfig`) and becomes the active UI face.
use niwoe_config::ThemeConfig;
use tracing::{info, warn};

/// Apply `theme.fonts.ui` as the active UI font. An empty family keeps the
/// embedded fallback; configured families are resolved via fontconfig and
/// loaded when available. On any failure the embedded font is kept. The point
/// size in the string is not used (the render scale is fixed for now).
fn family_from_pattern(pattern: &str) -> &str {
    let trimmed = pattern.trim();
    let Some((family, maybe_size)) = trimmed.rsplit_once(' ') else {
        return trimmed;
    };
    if maybe_size.parse::<f32>().is_ok() {
        family.trim_end()
    } else {
        trimmed
    }
}

pub(crate) fn read_theme_font_bytes(pattern: &str) -> Option<Vec<u8>> {
    let family = family_from_pattern(pattern);
    if family.is_empty() {
        return None;
    }
    // Only the family itself, never a substitute fontconfig picks for it.
    let bytes = niwoe_freetype::fontconfig::load(family)?;
    if !niwoe_ui::font_supports_text(&bytes, niwoe_tokens::font::REQUIRED_UI_GLYPHS) {
        warn!(
            "UI font {:?} lacks required glyphs; using embedded Sans",
            family
        );
        return None;
    }
    Some(bytes)
}

pub(crate) fn apply_theme_ui_font(theme: &ThemeConfig) {
    let family = theme.fonts.ui_family();
    if family.is_empty() {
        niwoe_ui::clear_ui_font();
        return;
    }
    match read_theme_font_bytes(family) {
        Some(bytes) if niwoe_ui::set_ui_font(&bytes) => {
            niwoe_ui::set_strong_font(strong_cut(family));
            info!("UI font set from family {:?}", family);
        }
        _ => {
            info!("UI font {:?}: using embedded Sans fallback", family);
            niwoe_ui::clear_ui_font();
            niwoe_ui::set_strong_font(None);
        }
    }
}

/// The family's semibold cut, for titles and the figures in the bar.
fn strong_cut(family: &str) -> Option<Vec<u8>> {
    let family = family_from_pattern(family);
    let bytes = niwoe_freetype::fontconfig::load(&format!("{family}:weight=semibold"))?;
    niwoe_ui::font_supports_text(&bytes, niwoe_tokens::font::REQUIRED_UI_GLYPHS).then_some(bytes)
}

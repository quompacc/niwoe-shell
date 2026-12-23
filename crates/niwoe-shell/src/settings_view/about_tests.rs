//! "Übersicht", the page about this installation, with the wordmark on top.
use super::*;

fn config(p: niwoe_tokens::Palette) -> ThemeConfig {
    let mut t = ThemeConfig::default();
    let c = &mut t.colors;
    (c.background, c.surface, c.surface_alt) = (p.background, p.surface, p.surface_alt);
    (c.accent, c.accent_alt, c.border) = (p.accent, p.accent_alt, p.border);
    (c.text, c.text_dim) = (p.text, p.text_dim);
    (c.error, c.warning, c.success) = (p.error, p.warning, p.success);
    t
}

/// The page as the shell draws it on its card.
fn draw(width: u32, height: u32, config: &ThemeConfig) -> tiny_skia::Pixmap {
    let root = super::provider_tests::tree_with(
        width,
        height,
        SettingsCategory::SystemOverview,
        FormView::default(),
        &super::layout_tests::SHIPPED_SHORTCUTS,
        config,
    );
    paint(root.as_ref(), width, height, config)
}

/// A page's tree on the card, as the shell draws it.
pub(super) fn paint(
    root: &dyn Widget,
    width: u32,
    height: u32,
    config: &ThemeConfig,
) -> tiny_skia::Pixmap {
    let viewport = niwoe_ui::PixelSize { width, height };
    let layout = niwoe_ui::compute_layout(root, viewport).unwrap();
    let mut pixmap = tiny_skia::Pixmap::new(width, height).unwrap();
    crate::control_center::frame::paint_card(&mut pixmap.as_mut(), width, height, config);
    let theme = settings_theme_from_config(config);
    niwoe_ui::render(root, &layout, &mut pixmap.as_mut(), &theme, &|_| {
        WidgetState::Idle
    })
    .unwrap();
    pixmap
}

#[test]
fn the_overview_carries_the_wordmark_in_the_colours_of_the_mode() {
    let dir = std::env::var("NIWOE_SETTINGS_PREVIEW").ok();
    for (mode, p) in [
        ("dark", niwoe_tokens::Palette::DARK),
        ("light", niwoe_tokens::Palette::LIGHT),
    ] {
        let pixmap = draw(1200, 820, &config(p));
        let colors = niwoe_tokens::BrandColors::for_palette(p);
        for color in [colors.ink, colors.ring, colors.top] {
            let found = pixmap.pixels().iter().any(|px| {
                let c = px.demultiply();
                (c.red(), c.green(), c.blue(), c.alpha()) == (color.r, color.g, color.b, 255)
            });
            assert!(found, "{mode}: {color:?}");
        }
        if let Some(dir) = &dir {
            pixmap.save_png(format!("{dir}/about-{mode}.png")).unwrap();
        }
    }
}

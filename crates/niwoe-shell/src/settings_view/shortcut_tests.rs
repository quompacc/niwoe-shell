//! The page "Tastenkürzel": every shortcut can be scrolled to. `NIWOE_SETTINGS_PREVIEW=dir`
//! saves the pages, dark and light, as PNG.
use super::*;
use crate::shortcuts::ShortcutList;

const SIZES: [(u32, u32); 2] = [(1200, 820), (1040, 700)];

pub(crate) fn light() -> ThemeConfig {
    let p = niwoe_tokens::Palette::LIGHT;
    let mut t = ThemeConfig::default();
    let c = &mut t.colors;
    (c.background, c.surface, c.surface_alt) = (p.background, p.surface, p.surface_alt);
    (c.accent, c.accent_alt, c.border) = (p.accent, p.accent_alt, p.border);
    (c.text, c.text_dim) = (p.text, p.text_dim);
    (c.error, c.warning, c.success) = (p.error, p.warning, p.success);
    t
}

#[test]
fn the_page_scrolls_to_its_last_shortcut() {
    let k = niwoe_tokens::Keycap::DEFAULT;
    let list = crate::shortcuts::tests::shipped();
    for (width, height) in SIZES {
        let root = super::provider_tests::tree_with(
            width,
            height,
            SettingsCategory::Shortcuts,
            FormView::default(),
            &super::layout_tests::SHIPPED_SHORTCUTS,
            &ThemeConfig::default(),
        );
        let viewport = niwoe_ui::PixelSize { width, height };
        let layout = niwoe_ui::compute_layout(root.as_ref(), viewport).unwrap();
        let view = crate::widget_traversal::scroll_view(root.as_ref(), &layout).unwrap();
        assert!(view.limit + view.area.height >= list.len() as i32 * k.row_height);
    }
}

#[test]
fn the_page_draws_in_both_modes() {
    let dir = std::env::var("NIWOE_SETTINGS_PREVIEW").ok();
    let failed = ShortcutList::Failed("config.kdl ist fehlerhaft (Zeile 12).".into());
    for (mode, config) in [("dark", ThemeConfig::default()), ("light", light())] {
        for (width, height) in SIZES {
            let shipped = &*super::layout_tests::SHIPPED_SHORTCUTS;
            let cases = [
                ("top", 0, shipped),
                ("end", 9999, shipped),
                ("failed", 0, &failed),
            ];
            for (name, scroll, list) in cases {
                let root = super::provider_tests::tree_with(
                    width,
                    height,
                    SettingsCategory::Shortcuts,
                    FormView { scroll, open: None },
                    list,
                    &config,
                );
                let viewport = niwoe_ui::PixelSize { width, height };
                let layout = niwoe_ui::compute_layout(root.as_ref(), viewport).unwrap();
                let mut pixmap = tiny_skia::Pixmap::new(width, height).unwrap();
                crate::control_center::frame::paint_card(
                    &mut pixmap.as_mut(),
                    width,
                    height,
                    &config,
                );
                let theme = settings_theme_from_config(&config);
                niwoe_ui::render(
                    root.as_ref(),
                    &layout,
                    &mut pixmap.as_mut(),
                    &theme,
                    &|_| WidgetState::Idle,
                )
                .unwrap();
                let center = (height / 4 * width + width * 3 / 4) as usize * 4 + 3;
                assert_ne!(pixmap.data()[center], 0, "{mode} {name}: nothing drawn");
                if let Some(dir) = &dir {
                    pixmap
                        .save_png(format!(
                            "{dir}/shortcuts-{mode}-{width}x{height}-{name}.png"
                        ))
                        .unwrap();
                }
            }
        }
    }
}

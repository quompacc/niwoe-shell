//! The page "Tastenkürzel": columns hold every shortcut once, every page
//! fits the card and the paging is reachable. `NIWOE_SETTINGS_PREVIEW=dir`
//! saves the pages, dark and light, as PNG.
use super::*;
use crate::shortcuts::ShortcutList;

const SIZES: [(u32, u32); 2] = [(1200, 820), (1040, 700)];

fn content(width: u32, height: u32) -> (u32, u32) {
    let sidebar = niwoe_tokens::ControlCenter::DEFAULT.sidebar_width as u32;
    (width - sidebar, page_body_height(height))
}

pub(super) fn light() -> ThemeConfig {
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
fn columns_hold_every_shortcut_once_within_their_height() {
    let k = niwoe_tokens::Keycap::DEFAULT;
    let list = crate::shortcuts::tests::shipped();
    for (width, height) in SIZES {
        let (content_w, content_h) = content(width, height);
        let (per_page, column_w, column_h) = shortcut_geometry(content_w, content_h);
        // Two columns on the large card, one on the small one.
        assert_eq!(per_page, if width == 1200 { 2 } else { 1 });
        assert!(per_page == 1 || column_w >= k.column_min_width);
        let mut next = 0;
        for range in shortcut_columns(&list, column_h) {
            assert_eq!(range.start, next);
            assert!(range.end > range.start);
            let used: i32 = range
                .clone()
                .map(|i| {
                    let heading = i == range.start || list[i].group != list[i - 1].group;
                    k.row_height + if heading { k.heading_height } else { 0 }
                })
                .sum();
            assert!(used <= column_h, "{used} > {column_h} at {width}x{height}");
            next = range.end;
        }
        assert_eq!(next, list.len());
    }
    assert!(shortcut_columns(&[], 100).is_empty());
    assert_eq!(shortcut_page_count(&[], 944, 664), 1);
}

#[test]
fn every_page_fits_the_card_and_pages_by_keyboard() {
    for (width, height) in SIZES {
        let (content_w, content_h) = content(width, height);
        let list = crate::shortcuts::tests::shipped();
        let pages = shortcut_page_count(&list, content_w, content_h);
        assert!(pages > 1, "the shipped list needs paging");
        let viewport = niwoe_ui::PixelSize { width, height };
        for page in 0..pages + 1 {
            let root = super::provider_tests::tree_with(
                width,
                height,
                SettingsCategory::Shortcuts,
                page,
                &super::layout_tests::SHIPPED_SHORTCUTS,
                &ThemeConfig::default(),
            );
            let layout = niwoe_ui::compute_layout(root.as_ref(), viewport).unwrap();
            super::card_tests::assert_card_holds_content(root.as_ref(), &layout, "shortcuts");
            let targets = crate::widget_traversal::focus_targets(root.as_ref(), &layout, viewport);
            let shown = page.min(pages - 1);
            let has = |id: &str| targets.iter().any(|(t, _)| *t == id);
            assert_eq!(has("provider-page-previous"), shown > 0);
            assert_eq!(has("provider-page-next"), shown + 1 < pages);
        }
    }
}

#[test]
fn quiet_states_fit_and_offer_no_paging() {
    for list in [
        ShortcutList::Unread,
        ShortcutList::Failed("config.kdl ist fehlerhaft (Zeile 3).".into()),
        ShortcutList::Ready(Vec::new()),
    ] {
        for (width, height) in SIZES {
            let viewport = niwoe_ui::PixelSize { width, height };
            let root = super::provider_tests::tree_with(
                width,
                height,
                SettingsCategory::Shortcuts,
                0,
                &list,
                &ThemeConfig::default(),
            );
            let layout = niwoe_ui::compute_layout(root.as_ref(), viewport).unwrap();
            super::card_tests::assert_card_holds_content(root.as_ref(), &layout, "quiet");
            let targets = crate::widget_traversal::focus_targets(root.as_ref(), &layout, viewport);
            assert!(!targets
                .iter()
                .any(|(id, _)| id.starts_with("provider-page")));
        }
    }
}

#[test]
fn the_page_draws_in_both_modes() {
    let dir = std::env::var("NIWOE_SETTINGS_PREVIEW").ok();
    let failed = ShortcutList::Failed("config.kdl ist fehlerhaft (Zeile 12).".into());
    for (mode, config) in [("dark", ThemeConfig::default()), ("light", light())] {
        for (width, height) in SIZES {
            let (content_w, content_h) = content(width, height);
            let pages = shortcut_page_count(
                super::layout_tests::SHIPPED_SHORTCUTS.shown(),
                content_w,
                content_h,
            );
            let cases = (0..pages)
                .map(|page| {
                    (
                        format!("page{}", page + 1),
                        page,
                        &*super::layout_tests::SHIPPED_SHORTCUTS,
                    )
                })
                .chain([("failed".to_string(), 0, &failed)]);
            for (name, page, list) in cases {
                let root = super::provider_tests::tree_with(
                    width,
                    height,
                    SettingsCategory::Shortcuts,
                    page,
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
                let center = (height / 2 * width + width * 3 / 4) as usize * 4 + 3;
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

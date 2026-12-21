//! The page "Standard-Apps" (board 08): every category, program and type
//! is reachable by pointer and keyboard on every page, nothing leaves the
//! card, writes wait while one runs. `NIWOE_SETTINGS_PREVIEW=dir` saves
//! the page, dark and light, as PNG.
use super::*;
use crate::default_apps::{fixture, DefaultAppCategory, PageState, Subject};
use crate::widget_action::{action_for_id, WidgetAction};

const SIZES: [(u32, u32); 2] = [(1200, 820), (1040, 700)];

fn tree(width: u32, height: u32, page: &PageState, config: &ThemeConfig) -> Box<dyn Widget> {
    super::layout_tests::test_tree_with_apps(width, height, page, config)
}

/// The focus targets of the page, each checked to be hit by a click in
/// its middle.
fn reachable(root: &dyn Widget, width: u32, height: u32, page: &str) -> Vec<&'static str> {
    let viewport = niwoe_ui::PixelSize { width, height };
    let layout = niwoe_ui::compute_layout(root, viewport).unwrap();
    super::card_tests::assert_card_holds_content(root, &layout, page);
    let targets = crate::widget_traversal::focus_targets(root, &layout, viewport);
    for (id, area) in &targets {
        let path = niwoe_ui::hit_test(
            &layout,
            niwoe_ui::PointerPosition {
                x: area.x + area.width / 2,
                y: area.y + area.height / 2,
            },
        )
        .unwrap();
        assert_eq!(
            crate::widget_traversal::find_widget_at_path(root, &path).and_then(|w| w.id()),
            Some(*id),
            "{page}: {id} at {width}x{height}"
        );
    }
    targets.into_iter().map(|(id, _)| id).collect()
}

fn index_of(category: DefaultAppCategory) -> usize {
    DefaultAppCategory::ALL
        .iter()
        .position(|c| *c == category)
        .unwrap()
}

#[test]
fn the_overview_offers_every_category_the_links_and_the_store() {
    for (width, height) in SIZES {
        let page = fixture::board();
        let root = tree(width, height, &page, &ThemeConfig::default());
        let ids = reachable(root.as_ref(), width, height, "overview");
        for (i, category) in DefaultAppCategory::ALL.iter().enumerate() {
            let id = if *category == DefaultAppCategory::Archive {
                default_apps_store_id(i)
            } else {
                default_apps_group_id(i)
            };
            assert!(ids.contains(&id.unwrap()), "{category:?}");
        }
        assert!(ids.contains(&"default-apps-types"));
        assert!(ids.contains(&"default-apps-reset"));
        assert!(
            !ids.contains(&"default-apps-auto"),
            "the old button is gone"
        );
        assert_eq!(
            action_for_id(default_apps_store_id(index_of(DefaultAppCategory::Archive)).unwrap()),
            Some(WidgetAction::DefaultAppsStore(index_of(
                DefaultAppCategory::Archive
            )))
        );
        assert_eq!(
            action_for_id("default-apps-reset"),
            Some(WidgetAction::DefaultAppsReset)
        );
    }
}

#[test]
fn twenty_four_programs_are_reachable_across_the_open_categorys_pages() {
    let text = index_of(DefaultAppCategory::TextEditor);
    for (width, height) in SIZES {
        let mut page = fixture::many_editors(24);
        page.toggle(Subject::Group(DefaultAppCategory::TextEditor));
        let body = page_body_height(height);
        let slots = default_apps_choice_slots(body, false);
        let pages = 24_usize.div_ceil(slots);
        let mut seen = std::collections::BTreeSet::new();
        for shown in 0..pages {
            page.choice_page = shown;
            let root = tree(width, height, &page, &ThemeConfig::default());
            let ids = reachable(root.as_ref(), width, height, "open category");
            for (i, id) in (0..24).filter_map(|i| Some((i, default_apps_choice_id(i)?))) {
                if ids.contains(&id) {
                    assert_eq!(action_for_id(id), Some(WidgetAction::DefaultAppsPick(i)));
                    seen.insert(i);
                }
            }
            // The open category's row closes it; every other one stays.
            assert!(ids.contains(&default_apps_group_id(text).unwrap()));
            assert_eq!(ids.contains(&"default-apps-choices-previous"), shown > 0);
            assert_eq!(
                ids.contains(&"default-apps-choices-next"),
                shown + 1 < pages
            );
            assert!(ids.contains(&default_apps_store_id(text).unwrap()));
        }
        assert_eq!(seen, (0..24).collect(), "{width}x{height}");
    }
}

#[test]
fn while_a_write_runs_nothing_else_is_written() {
    for (width, height) in SIZES {
        let mut page = fixture::board();
        page.toggle(Subject::Group(DefaultAppCategory::Pdf));
        page.status.start(true);
        let root = tree(width, height, &page, &ThemeConfig::default());
        let ids = reachable(root.as_ref(), width, height, "busy");
        assert!(!ids.iter().any(|id| id.starts_with("default-apps-choice-")));
        assert!(!ids.contains(&"default-apps-reset"));
        assert!(!ids.contains(&"default-apps-types"));
        // Reading what is open stays possible.
        assert!(ids.contains(&default_apps_group_id(index_of(DefaultAppCategory::Pdf)).unwrap()));
    }
}

#[test]
fn every_single_type_is_reachable_on_the_sub_page() {
    for (width, height) in SIZES {
        let mut page = fixture::board();
        page.types = true;
        let count = page.snapshot.as_ref().unwrap().types.len();
        let slots = default_apps_type_slots(page_body_height(height));
        let pages = count.div_ceil(slots);
        let mut seen = std::collections::BTreeSet::new();
        for shown in 0..pages {
            page.page = shown;
            let root = tree(width, height, &page, &ThemeConfig::default());
            let ids = reachable(root.as_ref(), width, height, "types");
            assert!(ids.contains(&"default-apps-back"));
            for i in 0..count {
                if ids.contains(&default_apps_type_id(i).unwrap()) {
                    seen.insert(i);
                }
            }
            assert_eq!(ids.contains(&"default-apps-previous"), shown > 0);
            assert_eq!(ids.contains(&"default-apps-next"), shown + 1 < pages);
        }
        assert_eq!(seen, (0..count).collect(), "{width}x{height}");
        // An open type stands alone with its programs.
        page.toggle(Subject::Type(0));
        let root = tree(width, height, &page, &ThemeConfig::default());
        let ids = reachable(root.as_ref(), width, height, "open type");
        assert!(ids.contains(&default_apps_type_id(0).unwrap()));
        assert!(ids.contains(&default_apps_choice_id(0).unwrap()));
        assert!(!ids.contains(&default_apps_type_id(1).unwrap()));
    }
}

#[test]
fn the_page_draws_like_the_board_in_both_modes() {
    let dir = std::env::var("NIWOE_SETTINGS_PREVIEW").ok();
    let light = super::shortcut_tests::light();
    let mut open = fixture::board();
    open.toggle(Subject::Group(DefaultAppCategory::Pdf));
    let mut types = fixture::board();
    types.types = true;
    let mut open_type = fixture::board();
    open_type.types = true;
    open_type.toggle(Subject::Type(14));
    let cases = [
        ("open", open),
        ("closed", fixture::board()),
        ("types", types),
        ("type-open", open_type),
    ];
    for (mode, config) in [("dark", ThemeConfig::default()), ("light", light)] {
        for (width, height) in SIZES {
            for (name, page) in &cases {
                let root = tree(width, height, page, &config);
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
                if let Some(dir) = &dir {
                    pixmap
                        .save_png(format!(
                            "{dir}/default-apps-{mode}-{width}x{height}-{name}.png"
                        ))
                        .unwrap();
                }
            }
        }
    }
}

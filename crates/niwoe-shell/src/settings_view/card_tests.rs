//! The content card of every Settings page is one fixed rectangle: it fills
//! the page body and keeps the same distance to the bottom as to the sides.

use super::*;

const SIZES: [(u32, u32); 2] = [(1200, 820), (1040, 700)];

fn every_page() -> impl Iterator<Item = SettingsCategory> {
    SettingsCategory::ALL
        .iter()
        .flat_map(|group| group.iter().copied())
        .filter(|category| !super::layout_tests::FORM_PAGES.contains(category))
}

#[test]
fn the_cards_of_a_page_of_rows_stand_where_the_other_cards_stand() {
    for (width, height) in SIZES {
        let viewport = niwoe_ui::PixelSize { width, height };
        for category in super::layout_tests::FORM_PAGES {
            let root = super::layout_tests::test_tree(width, height, category, &[], 0);
            let layout = niwoe_ui::compute_layout(root.as_ref(), viewport).unwrap();
            let view = crate::widget_traversal::scroll_view(root.as_ref(), &layout).unwrap();
            let pad = SETTINGS_CHROME.content_pad;
            assert_eq!(view.area.y, SETTINGS_CHROME.header_height);
            assert_eq!(view.area.y + view.area.height, height as i32 - pad);
            let (area, node) = card(&layout);
            assert_eq!(area, view.area);
            let cards = &node.children[0];
            assert_eq!(cards.rect.x, pad);
            assert_eq!(cards.rect.width, area.width - pad * 2);
        }
    }
}

fn offset(rect: niwoe_ui::Rect, x: i32, y: i32) -> niwoe_ui::Rect {
    niwoe_ui::Rect {
        x: rect.x + x,
        y: rect.y + y,
        ..rect
    }
}

/// The card in canvas coordinates: root → page column → page body → card.
fn card(layout: &niwoe_ui::paint::LayoutTree) -> (niwoe_ui::Rect, &niwoe_ui::paint::LayoutNode) {
    let column = &layout.root.children[1];
    let body = &column.children[1];
    let card = &body.children[0];
    let rect = offset(
        card.rect,
        column.rect.x + body.rect.x,
        column.rect.y + body.rect.y,
    );
    (rect, card)
}

/// Every widget lies inside the card and keeps the height it asks for: a
/// card too small for its content would squeeze its rows instead.
fn assert_inside(
    widget: &dyn Widget,
    node: &niwoe_ui::paint::LayoutNode,
    origin: (i32, i32),
    card: niwoe_ui::Rect,
    page: &str,
) {
    let auto = WidgetStyle::default().size.height;
    for (child, child_node) in widget.children().iter().zip(&node.children) {
        let r = offset(child_node.rect, origin.0, origin.1);
        assert!(
            r.x >= card.x
                && r.y >= card.y
                && r.x + r.width <= card.x + card.width
                && r.y + r.height <= card.y + card.height,
            "{page}: {r:?} leaves the card {card:?}"
        );
        let asked = child.style().size.height;
        assert!(
            asked == auto || asked == ui_length(r.height as f32),
            "{page}: {r:?} is squeezed from {asked:?}"
        );
        assert_inside(child.as_ref(), child_node, (r.x, r.y), card, page);
    }
}

#[test]
fn every_page_has_the_same_card_with_equal_side_and_bottom_margin() {
    for (width, height) in SIZES {
        let viewport = niwoe_ui::PixelSize { width, height };
        let mut first = None;
        for category in every_page() {
            let root = super::layout_tests::test_tree(width, height, category, &[], 0);
            let layout = niwoe_ui::compute_layout(root.as_ref(), viewport).unwrap();
            let (rect, _) = card(&layout);
            let first = *first.get_or_insert(rect);
            assert_eq!(rect, first, "{category:?} at {width}x{height}");
            let pad = SETTINGS_CHROME.content_pad;
            assert_eq!(width as i32 - (rect.x + rect.width), pad);
            assert_eq!(height as i32 - (rect.y + rect.height), pad);
            assert_eq!(rect.y, SETTINGS_CHROME.header_height);
        }
    }
}

/// Content never leaves the fixed card, even on full, paged lists.
pub(super) fn assert_card_holds_content(
    root: &dyn Widget,
    layout: &niwoe_ui::paint::LayoutTree,
    page: &str,
) {
    let widget = root.children()[1].children()[1].children()[0].as_ref();
    let (rect, node) = card(layout);
    assert_inside(widget, node, (rect.x, rect.y), rect, page);
}

#[test]
fn every_page_keeps_its_content_inside_the_card() {
    for (width, height) in SIZES {
        let viewport = niwoe_ui::PixelSize { width, height };
        for category in every_page() {
            let root = super::layout_tests::test_tree(width, height, category, &[], 0);
            let layout = niwoe_ui::compute_layout(root.as_ref(), viewport).unwrap();
            assert_card_holds_content(root.as_ref(), &layout, &format!("{category:?}"));
        }
    }
}

#[test]
fn the_empty_part_of_the_card_takes_no_action() {
    for (width, height) in SIZES {
        let viewport = niwoe_ui::PixelSize { width, height };
        let root = super::layout_tests::test_tree(width, height, SettingsCategory::Restore, &[], 0);
        let layout = niwoe_ui::compute_layout(root.as_ref(), viewport).unwrap();
        let (rect, _) = card(&layout);
        let point = niwoe_ui::PointerPosition {
            x: rect.x + rect.width / 2,
            y: rect.y + rect.height - SETTINGS_CHROME.group_pad / 2,
        };
        let id = niwoe_ui::hit_test(&layout, point).and_then(|path| {
            crate::widget_traversal::find_widget_at_path(root.as_ref(), &path)
                .and_then(|widget| widget.id())
        });
        assert_eq!(id, None);
    }
}

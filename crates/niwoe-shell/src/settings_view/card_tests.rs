//! The content card of every Settings page is one fixed rectangle: it fills
//! the page body and keeps the same distance to the bottom as to the sides.

use super::*;

const SIZES: [(u32, u32); 2] = [(1200, 820), (1040, 700)];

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

#[test]
fn the_cards_of_a_page_of_rows_stand_where_the_other_cards_stand() {
    for (width, height) in SIZES {
        let viewport = niwoe_ui::PixelSize { width, height };
        for category in super::layout_tests::every_page() {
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

#[test]
fn the_empty_part_of_the_card_takes_no_action() {
    for (width, height) in SIZES {
        let viewport = niwoe_ui::PixelSize { width, height };
        let root = super::layout_tests::test_tree(width, height, SettingsCategory::Restore, &[], 0);
        let layout = niwoe_ui::compute_layout(root.as_ref(), viewport).unwrap();
        let (rect, _) = card(&layout);
        let point = niwoe_ui::PointerPosition {
            x: rect.x + rect.width / 2,
            y: rect.y + rect.height - 1,
        };
        let id = niwoe_ui::hit_test(&layout, point).and_then(|path| {
            crate::widget_traversal::find_widget_at_path(root.as_ref(), &path)
                .and_then(|widget| widget.id())
        });
        assert_eq!(id, None);
    }
}

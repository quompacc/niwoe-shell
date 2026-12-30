//! Every step a head shows leads somewhere, on every page.
use super::*;
use crate::control_center::{all_pages, page_of_link, pages, place_line, Page};
use crate::widget_action::{action_for_id, WidgetAction};

fn targets(size: (u32, u32), category: SettingsCategory) -> Vec<(&'static str, Rect)> {
    let root = super::layout_tests::test_tree(size.0, size.1, category, &[], 0);
    let viewport = niwoe_ui::PixelSize {
        width: size.0,
        height: size.1,
    };
    let layout = niwoe_ui::compute_layout(root.as_ref(), viewport).unwrap();
    crate::widget_traversal::reachable_targets(root.as_ref(), &layout, viewport)
}

fn page_for(id: &str) -> Option<Page> {
    match action_for_id(id) {
        Some(WidgetAction::OpenControlCenter(page)) => Some(page),
        _ => None,
    }
}

#[test]
fn every_step_of_every_settings_page_is_a_link_and_leads_up_to_all_pages() {
    for page in all_pages() {
        let Page::Settings(category) = page else {
            continue;
        };
        for size in [(1200, 820), (1040, 700)] {
            let found = targets(size, category);
            let steps: Vec<_> = steps_of(place_line(page)).collect();
            let head = crate::control_center::steps_to(page);
            for (step, id) in steps.iter().zip(head) {
                let (_, area) = *found
                    .iter()
                    .find(|(other, _)| *other == id)
                    .unwrap_or_else(|| panic!("{step} of {page:?} does nothing"));
                assert!(area.y < BAR.height && area.width > 0, "{step}");
                // It leads to the page of that very name.
                assert_eq!(page_for(id).map(Page::label), Some(*step));
            }
            let shown = matches!(category, SettingsCategory::Overview(None));
            assert_eq!(steps.is_empty(), shown, "{page:?} has no way up");
        }
    }
}

#[test]
fn the_overview_leads_to_every_page_and_a_groups_to_its_own() {
    let links = |category| -> Vec<Page> {
        let found = targets((1200, 1400), category);
        found
            .iter()
            .filter_map(|(id, _)| page_of_link(id))
            .collect()
    };
    let all: Vec<_> = pages(Area::Settings).collect();
    assert_eq!(links(SettingsCategory::Overview(None)), all);
    let parts = (0..crate::control_center::GROUPS.len() as u8)
        .flat_map(|group| links(SettingsCategory::Overview(Some(group))));
    assert_eq!(parts.collect::<Vec<_>>(), all);
    for page in all {
        assert_eq!(page_for(page.link_id().unwrap()), Some(page));
    }
}

#[test]
fn a_search_from_the_overview_finds_pages() {
    let from = SettingsCategory::Overview(None);
    let found = effective_settings_category(from, "wlan", &[], &[]);
    assert_eq!(found, SettingsCategory::Network);
}

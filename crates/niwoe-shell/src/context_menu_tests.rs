use super::*;
use niwoe_tokens::spacing::ContextMenu as T;

/// The middle of the row `i` above the rule.
pub(super) fn row_middle(i: usize) -> f64 {
    f64::from(T::VERTICAL_PAD + i as i32 * T::ROW_HEIGHT + T::ROW_HEIGHT / 2)
}

#[test]
fn the_last_item_stands_under_the_rule() {
    let last = desktop_item_list().len() - 1;
    let under = row_middle(last) + f64::from(T::RULE);
    assert_eq!(desktop_hit_item_local(55.0, under), Some(last));
    assert_eq!(desktop_hit_item_local(55.0, row_middle(0)), Some(0));
    let rule = row_middle(last) - f64::from(T::ROW_HEIGHT / 2) + 1.0;
    assert_eq!(desktop_hit_item_local(55.0, rule), None);
    assert_eq!(desktop_hit_item_local(-5.0, row_middle(0)), None);
}

#[test]
fn desktop_item_list_has_five_items_with_settings_at_idx_three() {
    let items = desktop_item_list();
    assert_eq!(items.len(), 5);
    assert_eq!(items[0].1, DesktopContextMenuAction::Terminal);
    assert_eq!(items[1].1, DesktopContextMenuAction::Launcher);
    assert_eq!(items[2].1, DesktopContextMenuAction::FileManager);
    assert_eq!(
        items[SETTINGS_ITEM_IDX].1,
        DesktopContextMenuAction::Settings
    );
    assert_eq!(items[4].1, DesktopContextMenuAction::LockScreen);
}

#[test]
fn submenu_items_has_expected_categories() {
    let items = submenu_items();
    assert!(items.iter().any(|(_, a)| *a == SettingsSubAction::Display));
    assert!(items
        .iter()
        .any(|(_, a)| *a == SettingsSubAction::Wallpaper));
    assert!(items.iter().any(|(_, a)| *a == SettingsSubAction::Theme));
    assert!(items.iter().any(|(_, a)| *a == SettingsSubAction::Sound));
    assert!(items.iter().any(|(_, a)| *a == SettingsSubAction::Network));
    assert!(items.iter().any(|(_, a)| *a == SettingsSubAction::Power));
}

#[test]
fn submenu_hit_item_local_hits_every_row_and_rejects_gap() {
    let x = (MENU_WIDTH + SUBMENU_GAP + 10) as f64;
    for i in 0..submenu_items().len() {
        let y = row_middle(i);
        assert_eq!(submenu_hit_item_local(x, y), Some(i));
    }

    let first_mid_y = row_middle(0);
    assert_eq!(submenu_hit_item_local(MENU_WIDTH as f64, first_mid_y), None);
    assert_eq!(
        submenu_hit_item_local((MENU_WIDTH + SUBMENU_GAP - 1) as f64, first_mid_y),
        None
    );
    assert_eq!(submenu_hit_item_local(x, 0.0), None);
    assert_eq!(
        submenu_hit_item_local(x, row_middle(submenu_items().len())),
        None
    );
}

#[test]
fn total_menu_width_grows_when_submenu_open() {
    assert_eq!(total_menu_width(false), MENU_WIDTH);
    assert!(total_menu_width(true) > MENU_WIDTH);
}

#[test]
fn only_a_default_apps_change_that_did_not_fail_closes_the_picker() {
    use crate::default_apps::refresh::ChangeOutcome;
    assert!(!default_apps_change_closes_picker(None));
    assert!(!default_apps_change_closes_picker(Some(&ChangeOutcome::Failed)));
    assert!(default_apps_change_closes_picker(Some(&ChangeOutcome::Saved)));
    assert!(default_apps_change_closes_picker(Some(&ChangeOutcome::Filled {
        changed: 1,
        unavailable: 0,
    })));
}

#[test]
fn the_wallpaper_catalog_changes_with_its_images_not_their_names() {
    let entry = |path: &str, name: &str| niwoe_config::WallpaperEntry {
        display_name: name.into(),
        apply_path: path.into(),
        thumbnail_path: path.into(),
    };
    let shown = [entry("/a.png", "A"), entry("/b.png", "B")];
    assert!(!wallpaper_catalog_changed(&shown, &[entry("/a.png", "x"), entry("/b.png", "y")]));
    assert!(wallpaper_catalog_changed(&shown, &[entry("/b.png", "B"), entry("/a.png", "A")]));
    assert!(wallpaper_catalog_changed(&shown, &shown[..1]));
}

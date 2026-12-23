// Existing provider categories live inside the shared Control Center content.
pub(crate) fn effective_settings_category(
    selected: SettingsCategory,
    search: &str,
    themes: &[String],
    wallpapers: &[WallpaperEntry],
) -> SettingsCategory {
    // Historical pinning data stays intact, but the current panel has no app
    // shortcuts. Old category requests use the active Apps page instead.
    let selected = if selected == SettingsCategory::PinnedApps {
        SettingsCategory::DefaultApps
    } else {
        selected
    };
    let query = search.trim().to_lowercase();
    if query.is_empty() || settings_category_matches(selected, &query, themes, wallpapers) {
        selected
    } else {
        SettingsCategory::ALL
            .iter()
            .flat_map(|categories| categories.iter())
            .copied()
            .filter(|cat| category_available(*cat))
            .find(|cat| settings_category_matches(*cat, &query, themes, wallpapers))
            .unwrap_or(selected)
    }
}

/// Pages for hardware or services this machine lacks are left out instead
/// of showing a dead entry. Checked once; adapters rarely come and go.
pub(crate) fn category_available(category: SettingsCategory) -> bool {
    use std::sync::OnceLock;
    static BLUETOOTH: OnceLock<bool> = OnceLock::new();
    static PRINTERS: OnceLock<bool> = OnceLock::new();
    match category {
        SettingsCategory::Bluetooth => *BLUETOOTH.get_or_init(|| {
            program_on_path("bluetoothctl")
                && std::fs::read_dir("/sys/class/bluetooth")
                    .is_ok_and(|mut adapters| adapters.next().is_some())
        }),
        SettingsCategory::Backup => crate::backup::available(),
        SettingsCategory::Restore => crate::updates::restore::available(),
        SettingsCategory::Printers => *PRINTERS.get_or_init(|| program_on_path("lpstat")),
        _ => true,
    }
}

pub(crate) fn program_on_path(name: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|path| {
        std::env::split_paths(&path).any(|dir| dir.join(name).is_file())
    })
}

/// The height left for a page's body below the header, in a settings
/// canvas `height` tall. Paging and drawing use the same value.
pub(crate) fn page_body_height(height: u32) -> u32 {
    height.saturating_sub(SETTINGS_CHROME.header_height as u32)
}

#[cfg(test)]
mod navigation_tests {
    #[test]
    fn programs_are_found_on_path() {
        assert!(super::program_on_path("sh"));
        assert!(!super::program_on_path("niwoe-no-such-program"));
    }
    #[test]
    fn historical_pinning_requests_use_the_active_apps_page() {
        assert_eq!(
            super::effective_settings_category(super::SettingsCategory::PinnedApps, "", &[], &[]),
            super::SettingsCategory::DefaultApps
        );
    }
    use super::*;
    #[test]
    fn search_updates_category_and_frame_identity_together() {
        let category = effective_settings_category(SettingsCategory::DefaultApps, "wlan", &[], &[]);
        assert_eq!(category, SettingsCategory::Network);
        assert_eq!(
            crate::control_center::Page::for_settings(category),
            crate::control_center::Page::Settings(SettingsCategory::Network)
        );
        assert_eq!(
            effective_settings_category(category, "no-matching-provider", &[], &[]),
            category
        );
    }
}

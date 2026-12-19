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
        SettingsCategory::Printers => *PRINTERS.get_or_init(|| program_on_path("lpstat")),
        _ => true,
    }
}

fn program_on_path(name: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|path| {
        std::env::split_paths(&path).any(|dir| dir.join(name).is_file())
    })
}

/// The tabs a page shows on this machine.
fn visible_categories(page: crate::control_center::Page) -> Vec<SettingsCategory> {
    page_categories(page)
        .iter()
        .copied()
        .filter(|category| category_available(*category))
        .collect()
}

fn page_categories(page: crate::control_center::Page) -> &'static [SettingsCategory] {
    use crate::control_center::Page;
    use SettingsCategory as Category;
    match page {
        Page::Apps => &[Category::DefaultApps],
        Page::Users => &[Category::Users],
        Page::Updates => &[Category::Updates],
        Page::Settings => &[
            Category::Theme,
            Category::Wallpaper,
            Category::Cursor,
            Category::Display,
        ],
        _ => &[
            Category::SystemOverview,
            Category::Network,
            Category::Bluetooth,
            Category::Sound,
            Category::Input,
            Category::Printers,
            Category::Power,
        ],
    }
}

struct CategoryTab {
    category: SettingsCategory,
    selected: bool,
    width: i32,
}
impl CategoryTab {
    fn component(&self) -> niwoe_ui::widget::Component<'static> {
        use niwoe_ui::widget::{Component, ComponentKind};
        let mut component = Component::new(ComponentKind::Tab, self.category.label(), self.width);
        component.state.selected = self.selected;
        component
    }
}
impl Widget for CategoryTab {
    fn id(&self) -> Option<&'static str> {
        Some(self.category.chip_id())
    }
    fn style(&self) -> WidgetStyle {
        self.component().style()
    }
    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, state: WidgetState) {
        self.component().paint(area, canvas, theme, state);
    }
}

fn build_category_navigation(width: u32, selected: SettingsCategory) -> Box<dyn Widget> {
    let page = crate::control_center::Page::for_settings(selected);
    let categories = visible_categories(page);
    let c = niwoe_tokens::ControlCenter::DEFAULT;
    let s = niwoe_tokens::Spacing::DEFAULT;
    let count = categories.len().max(1) as i32;
    let tab_width = (width as i32 - c.outer_pad * 2 - s.sm * (count - 1)) / count;
    let children: Vec<Box<dyn Widget>> = categories
        .iter()
        .filter(|_| categories.len() > 1)
        .map(|category| {
            Box::new(CategoryTab {
                category: *category,
                selected: *category == selected,
                width: tab_width,
            }) as Box<dyn Widget>
        })
        .collect();
    Box::new(Container::new(
        WidgetStyle {
            flex_direction: FlexDirection::Row,
            flex_shrink: 0.0,
            align_items: Some(AlignItems::Center),
            size: UiSize {
                width: ui_length(width as f32),
                height: ui_length(category_navigation_height(selected) as f32),
            },
            gap: UiSize {
                width: ui_length(s.sm as f32),
                height: ui_length(0.0_f32),
            },
            padding: TaffyRect {
                left: ui_length(c.outer_pad as f32),
                right: ui_length(c.outer_pad as f32),
                ..WidgetStyle::default().padding
            },
            ..Default::default()
        },
        children,
    ))
}

pub(crate) fn category_navigation_height(selected: SettingsCategory) -> i32 {
    if visible_categories(crate::control_center::Page::for_settings(selected)).len() > 1 {
        niwoe_tokens::ControlCenter::DEFAULT.config_tabs_height
    } else {
        0
    }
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
    #[test]
    fn single_page_sections_do_not_repeat_the_sidebar_as_a_tab() {
        for category in [SettingsCategory::DefaultApps, SettingsCategory::Users, SettingsCategory::Updates] {
            assert_eq!(category_navigation_height(category), 0);
            let tree = build_category_navigation(1118, category);
            assert!(tree.children().is_empty());
        }
        assert!(category_navigation_height(SettingsCategory::Display) > 0);
        assert!(category_navigation_height(SettingsCategory::Network) > 0);
    }
    use super::*;
    #[test]
    fn content_tabs_keep_all_active_providers_reachable_without_pin_or_theme_selection() {
        use crate::control_center::Page;
        let exposed: Vec<_> = [
            Page::Apps,
            Page::Users,
            Page::System,
            Page::Settings,
            Page::Updates,
        ]
        .into_iter()
        .flat_map(page_categories)
        .copied()
        .collect();
        assert_eq!(exposed.len(), 14);
        for category in SettingsCategory::ALL.iter().flat_map(|group| group.iter()) {
            assert!(exposed.contains(category));
        }
        assert!(!exposed.contains(&SettingsCategory::PinnedApps));
    }

    #[test]
    fn search_updates_category_and_frame_identity_together() {
        let category = effective_settings_category(SettingsCategory::DefaultApps, "wlan", &[], &[]);
        assert_eq!(category, SettingsCategory::Network);
        assert_eq!(
            crate::control_center::Page::for_settings(category),
            crate::control_center::Page::System
        );
        assert_eq!(
            effective_settings_category(category, "no-matching-provider", &[], &[]),
            category
        );
    }
}

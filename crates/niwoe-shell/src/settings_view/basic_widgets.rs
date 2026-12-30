fn settings_theme_from_config(config: &ThemeConfig) -> Theme {
    crate::glass_kit::glass_theme(config)
}

fn settings_category_matches(
    cat: SettingsCategory,
    query: &str,
    available_themes: &[String],
    available_wallpapers: &[WallpaperEntry],
) -> bool {
    // A search leads to a page, never to the list of them.
    if matches!(cat, SettingsCategory::Overview(_)) {
        return query.is_empty();
    }
    if query.is_empty()
        || cat.label().to_lowercase().contains(query)
        || cat.search_keywords().iter().any(|kw| kw.contains(query))
    {
        return true;
    }
    match cat {
        SettingsCategory::Theme => {
            available_themes
                .iter()
                .any(|theme| theme.to_lowercase().contains(query))
                || available_wallpapers
                    .iter()
                    .any(|wallpaper| wallpaper.display_name.to_lowercase().contains(query))
        }
        _ => false,
    }
}

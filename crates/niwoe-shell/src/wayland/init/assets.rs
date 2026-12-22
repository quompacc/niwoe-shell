use niwoe_config::ThemeConfig;

use crate::{icons::IconCache, output_scale::warm, panel};

pub(in crate::wayland) fn build_icon_cache(
    theme: &ThemeConfig,
    pinned_apps: &[panel::PinnedApp],
) -> IconCache {
    let mut icon_cache = IconCache::new_for_theme(&theme.icons.theme, &theme.colors.text.to_hex());
    warm_common(&mut icon_cache, pinned_apps);
    icon_cache
}

/// The icons the bar needs at once and the pinned programs', for every
/// scale in use. What is loaded already is left alone.
pub(in crate::wayland) fn warm_common(
    icon_cache: &mut IconCache,
    pinned_apps: &[panel::PinnedApp],
) {
    let app_icon_size = niwoe_tokens::Panel::DEFAULT.app_icon_size as u32;
    let status_icon_size = niwoe_tokens::Panel::DEFAULT.status_icon_size as u32;
    // Only warm icons needed immediately by the panel and tray. Launcher grid
    // icons remain lazy so SVG decoding cannot delay the first panel frame.
    warm(
        icon_cache,
        &["utilities-terminal", "chrome", "firefox", "org.kde.dolphin"],
        app_icon_size,
    );
    warm(
        icon_cache,
        &[
            "network-wired-symbolic",
            "network-wired-disconnected-symbolic",
            "network-wireless-signal-excellent-symbolic",
            "network-wireless-signal-good-symbolic",
            "network-wireless-signal-none-symbolic",
            "network-wireless-disconnected-symbolic",
            "network-vpn-symbolic",
            "network-offline-symbolic",
            "camera-photo-symbolic",
            "audio-volume-high-symbolic",
            "audio-volume-medium-symbolic",
            "audio-volume-low-symbolic",
            "audio-volume-muted-symbolic",
        ],
        status_icon_size,
    );
    warm(
        icon_cache,
        &[
            "thunderbird",
            "chrome",
            "system-file-manager",
            "gwenview",
            "amarok",
            "marble",
            "akregator",
            "org.kde.discover",
            "org.kde.korganizer",
            "org.kde.kweather",
            "org.kde.knotes",
        ],
        64,
    );
    warm(
        icon_cache,
        &[
            "system-shutdown",
            "system-reboot",
            "system-suspend",
            "system-lock-screen",
            "system-log-out",
        ],
        32,
    );

    let pinned_icons: Vec<&str> = pinned_apps
        .iter()
        .filter_map(|app| app.icon_name.as_deref())
        .filter(|name| !name.is_empty())
        .collect();
    if !pinned_icons.is_empty() {
        warm(icon_cache, &pinned_icons, app_icon_size);
        warm(icon_cache, &pinned_icons, 24);
        warm(icon_cache, &pinned_icons, 32);
        warm(icon_cache, &pinned_icons, 48);
    }
}

use niwoe_ui::Widget;

use super::*;
use crate::{audio::AudioSnapshot, icons::IconCache, network::NetworkState};

#[test]
fn panel_chip_style_returns_correct_size() {
    let chip = PanelChip::new("test", "Test".into(), None, 58, false);
    let style = chip.style();
    assert_eq!(style.size.width, ui_length(58.0_f32));
    assert_eq!(style.size.height, ui_length(CHIP_H as f32));
}

#[test]
fn tray_chip_widths_match() {
    assert_eq!(SNI_W, TRAY_W);
    assert_eq!(SCREENSHOT_W, PanelTokens::DEFAULT.control_width as i32);
    const { assert!(TRAY_W < SCREENSHOT_W) };
}

#[test]
fn status_notifier_label_prefers_title_then_icon_then_service() {
    assert_eq!(
        status_notifier_label(&StatusNotifierItem {
            service: "org.example.Service".to_string(),
            path: "/StatusNotifierItem".to_string(),
            title: Some("Dropbox".to_string()),
            id: None,
            icon_name: Some("cloud-sync".to_string()),
            icon_pixmap: None,
            menu_path: Some("/Menu".to_string()),
            item_is_menu: false,
        }),
        "DR"
    );
    assert_eq!(
        status_notifier_label(&StatusNotifierItem {
            service: "org.example.Service".to_string(),
            path: "/StatusNotifierItem".to_string(),
            title: None,
            id: None,
            icon_name: Some("cloud-sync".to_string()),
            icon_pixmap: None,
            menu_path: None,
            item_is_menu: false,
        }),
        "CL"
    );
    assert_eq!(
        status_notifier_label(&StatusNotifierItem {
            service: "org.example.Service".to_string(),
            path: "/StatusNotifierItem".to_string(),
            title: None,
            id: None,
            icon_name: None,
            icon_pixmap: None,
            menu_path: None,
            item_is_menu: false,
        }),
        "SE"
    );
    assert_eq!(
        status_notifier_label(&StatusNotifierItem {
            service: ":1.45".to_string(),
            path: "/org/ayatana/NotificationItem/nm_applet".to_string(),
            title: None,
            id: None,
            icon_name: None,
            icon_pixmap: None,
            menu_path: None,
            item_is_menu: false,
        }),
        "NM"
    );
}

#[test]
fn status_icons_have_legible_native_size() {
    const { assert!(STATUS_ICON_SIZE >= 20) };
}

#[test]
fn status_icon_tint_preserves_alpha_and_uses_premultiplied_theme_color() {
    let mut pixmap = Pixmap::new(1, 1).expect("pixmap");
    pixmap.data_mut().copy_from_slice(&[0, 0, 0, 128]);
    tint_pixmap_premul(&mut pixmap, Color::rgb(100, 80, 60));
    assert_eq!(pixmap.data(), &[50, 40, 30, 128]);
}

use niwoe_config::panel_preferences::PanelModule;

pub(super) const DEFAULT_MODULES: [PanelModule; 2] = [PanelModule::Tray, PanelModule::Status];

fn entries(total: u8) -> Vec<crate::wayland::WorkspaceEntry> {
    (1..=total)
        .map(|workspace| crate::wayland::WorkspaceEntry {
            workspace,
            name: workspace.to_string(),
            icon: None,
        })
        .collect()
}

fn window(title: &str) -> PanelWindowEntry {
    PanelWindowEntry {
        id: "w1".into(),
        title: title.into(),
        focused: true,
        minimized: false,
        app_id: None,
    }
}

/// Lay out a panel and return its click zones and the root layout.
fn layout_panel(
    width: u32,
    active: u8,
    total: u8,
    counts: &[u16; niwoe_config::MAX_WORKSPACES],
    windows: &[PanelWindowEntry],
    modules: &[PanelModule],
    theme: &Theme,
) -> (Vec<ClickZone>, LayoutNode) {
    let icons = IconCache::new();
    let audio = AudioSnapshot::unavailable();
    let workspaces = entries(total);
    let tree = build_panel_widget_tree(
        PanelInputs {
            width,
            window_entries: windows,
            network_state: &NetworkState::Disconnected,
            audio_snapshot: &audio,
            status_notifier_items: &[],
            battery: &niwoe_sysfs::BatterySnapshot::default(),
            active_workspace: active,
            workspaces: &workspaces,
            window_counts: counts,
            clock: "19:18  Mi. 23. Sep.",
            icon_cache: &icons,
            screenshot_icon: None,
            modules,
            unread: 0,
            dnd: false,
            restart_pending: false,
            open: OpenButtons::default(),
            tasks: &[],
        },
        theme,
    );
    let layout = compute_layout(
        &*tree,
        PixelSize {
            width,
            height: PANEL_SURFACE_HEIGHT,
        },
    )
    .unwrap();
    let mut zones = Vec::new();
    collect_click_zones(&*tree, &layout.root, 0, 0, &mut zones);
    (zones, layout.root)
}

pub(super) fn zone<'a>(zones: &'a [ClickZone], id: &str) -> &'a ClickZone {
    zones
        .iter()
        .find(|z| z.id.as_deref() == Some(id))
        .unwrap_or_else(|| panic!("{id}"))
}

const NO_WINDOWS: [u16; niwoe_config::MAX_WORKSPACES] = [0; niwoe_config::MAX_WORKSPACES];

#[test]
fn the_panel_is_three_islands() {
    let (_, root) = layout_panel(
        1920,
        1,
        4,
        &NO_WINDOWS,
        &[],
        &DEFAULT_MODULES,
        &Theme::TOKYO_NIGHT_METRO,
    );
    assert_eq!(root.children.len(), 3, "left, middle and right track");
    assert!(root.children.iter().all(|track| track.children.len() == 1));
    let islands = island_rects(&root);
    assert_eq!(islands[0].x, SIDE_MARGIN);
    assert_eq!(islands[2].x + islands[2].w, 1920 - SIDE_MARGIN);
    assert!((islands[1].x * 2 + islands[1].w - 1920).abs() <= 1);
    assert!(islands
        .iter()
        .all(|island| island.y == ISLAND_TOP && island.h == PANEL_H));
}

#[test]
fn draw_panel_ui_paints_glass_islands_and_fills_clicks() {
    let width = 1280u32;
    let height = PANEL_SURFACE_HEIGHT;
    let mut canvas = vec![0u8; (width * height * 4) as usize];
    let icon_cache = IconCache::new();
    let audio = AudioSnapshot::unavailable();
    let workspaces = entries(4);
    let mut counts = NO_WINDOWS;
    counts[0] = 2;
    let mut clicks = Vec::new();
    let theme = niwoe_config::ThemeConfig::default();
    let islands = draw_panel_ui(
        &mut canvas,
        height,
        PanelInputs {
            width,
            window_entries: &[window("kitty · ~/Projekte/niwoe-shell")],
            network_state: &NetworkState::Disconnected,
            audio_snapshot: &audio,
            status_notifier_items: &[],
            battery: &niwoe_sysfs::BatterySnapshot::default(),
            active_workspace: 1,
            workspaces: &workspaces,
            window_counts: &counts,
            clock: "18:33  Fr. 18. Dez.",
            icon_cache: &icon_cache,
            screenshot_icon: None,
            modules: &DEFAULT_MODULES,
            unread: 3,
            dnd: false,
            restart_pending: false,
            open: OpenButtons::default(),
            tasks: &[],
        },
        &theme,
        &|_| WidgetState::Idle,
        &mut clicks,
    );
    if let Ok(path) = std::env::var("NIWOE_PANEL_PREVIEW") {
        let mut rgba = canvas.clone();
        for pixel in rgba.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
        tiny_skia::Pixmap::from_vec(rgba, tiny_skia::IntSize::from_wh(width, height).unwrap())
            .unwrap()
            .save_png(path)
            .unwrap();
    }

    // Above the islands the surface stays clear, below them lies their soft
    // shadow (`Elevation::ISLAND`), inside them the tint.
    let alpha = |x: i32, y: i32| canvas[((y * width as i32 + x) * 4 + 3) as usize];
    assert_eq!(alpha(0, 0), 0);
    let first = islands[0];
    let below = |dy: i32| alpha(first.x + first.w / 2, first.y + first.h + dy);
    assert!(below(2) > 0, "the island casts a shadow downwards");
    assert!(below(2) > below(20), "the shadow fades out");
    let middle = islands[1];
    assert_eq!(
        alpha(middle.x + 3, middle.y + middle.h / 2),
        theme
            .decorations
            .shell_surface_fill_alpha(niwoe_config::ThemeSurface::Panel)
    );

    let launcher = zone(&clicks, "panel-launcher");
    let first = zone(&clicks, "panel-workspace-1");
    let clock = zone(&clicks, "panel-clock");
    let status = zone(&clicks, "panel-status");
    assert!(launcher.rect.x + launcher.rect.w <= first.rect.x);
    assert!(first.rect.x + first.rect.w <= clock.rect.x);
    assert!(clock.rect.x + clock.rect.w <= status.rect.x);
    assert!(matches!(first.action, ClickAction::SwitchWorkspace(1)));
    assert!(matches!(status.action, ClickAction::ToggleNetworkPopup));
    // Network and sound, then the bell, then the session.
    let bell = zone(&clicks, "panel-bell");
    let session = zone(&clicks, "panel-session");
    assert!(status.rect.x + status.rect.w <= bell.rect.x);
    assert!(bell.rect.x + bell.rect.w <= session.rect.x);
    assert!(matches!(
        bell.action,
        ClickAction::ToggleNotificationHistory
    ));
    assert!(matches!(session.action, ClickAction::ToggleSessionMenu));
    assert_eq!(islands[2].x + islands[2].w, width as i32 - SIDE_MARGIN);
    for id in ["panel-search", "panel-screenshot", "panel-workspace"] {
        assert!(clicks.iter().all(|z| z.id.as_deref() != Some(id)), "{id}");
    }
    assert!(clicks.iter().all(|z| z.rect.y >= ISLAND_TOP
        && z.rect.y + z.rect.h <= ISLAND_TOP + PANEL_H
        && z.rect.x >= 0
        && z.rect.x + z.rect.w <= width as i32));
}

#[test]
fn tabs_without_a_program_are_round_whatever_the_windows() {
    let mut counts = NO_WINDOWS;
    counts[0] = 2;
    counts[1] = 1;
    let (zones, _) = layout_panel(
        1280,
        1,
        3,
        &counts,
        &[],
        &DEFAULT_MODULES,
        &Theme::TOKYO_NIGHT_METRO,
    );
    let width = |id| zone(&zones, id).rect.w;
    let round = PanelTokens::DEFAULT.tab_min_width;
    assert_eq!(width("panel-workspace-1"), round);
    assert_eq!(width("panel-workspace-2"), round);
    assert_eq!(width("panel-workspace-3"), round);
}

#[test]
fn workspace_pages_are_fixed_and_keep_the_active_tab_visible() {
    let pills = |active| {
        let (zones, _) = layout_panel(
            1024,
            active,
            40,
            &NO_WINDOWS,
            &[],
            &DEFAULT_MODULES,
            &Theme::TOKYO_NIGHT_METRO,
        );
        assert!(zones
            .iter()
            .any(|z| z.id.as_deref() == Some("panel-workspace")));
        zones
            .into_iter()
            .filter_map(|zone| zone.id.filter(|id| id.starts_with("panel-workspace-")))
            .collect::<Vec<_>>()
    };
    assert_eq!(pills(1), pills(2));
    assert!(pills(1).len() < 40);
    assert!(pills(33).contains(&"panel-workspace-33".to_string()));
}

#[test]
fn every_workspace_shows_without_overflow_when_there_is_room() {
    let (zones, _) = layout_panel(
        1920,
        4,
        9,
        &NO_WINDOWS,
        &[],
        &DEFAULT_MODULES,
        &Theme::TOKYO_NIGHT_METRO,
    );
    assert!(zones
        .iter()
        .all(|zone| zone.id.as_deref() != Some("panel-workspace")));
    assert_eq!(
        zones
            .iter()
            .filter(|zone| zone
                .id
                .as_deref()
                .is_some_and(|id| id.starts_with("panel-workspace-")))
            .count(),
        9
    );
}

#[test]
fn the_title_of_the_active_window_fits_its_island() {
    let island_width = |windows: &[PanelWindowEntry], width| {
        let (_, root) = layout_panel(
            width,
            1,
            3,
            &NO_WINDOWS,
            windows,
            &DEFAULT_MODULES,
            &Theme::TOKYO_NIGHT_METRO,
        );
        island_rects(&root)[0].w
    };
    let bare = island_width(&[], 1280);
    assert!(island_width(&[window("kitty")], 1280) > bare);
    let long = "a very long window title ".repeat(20);
    let with_long = island_width(&[window(&long)], 1280);
    assert!(with_long - bare <= PanelTokens::DEFAULT.title_max_width + DIVIDER_W + 8);
    // Too narrow for a title: it is left out rather than squeezed.
    assert_eq!(island_width(&[window(&long)], 400), island_width(&[], 400));
}

#[test]
fn modules_keep_their_order() {
    for width in [1366, 1920] {
        for modules in [
            vec![],
            vec![PanelModule::Status, PanelModule::Search],
            vec![PanelModule::Search, PanelModule::Status],
            vec![PanelModule::Search, PanelModule::Screenshot],
            vec![PanelModule::Screenshot, PanelModule::Search],
        ] {
            let (zones, _) = layout_panel(
                width,
                1,
                9,
                &NO_WINDOWS,
                &[],
                &modules,
                &Theme::TOKYO_NIGHT_METRO,
            );
            let id = |module: &PanelModule| match module {
                PanelModule::Search => "panel-search",
                PanelModule::Screenshot => "panel-screenshot",
                PanelModule::Status => "panel-status",
                PanelModule::Tray => unreachable!(),
            };
            let xs: Vec<i32> = modules.iter().map(|m| zone(&zones, id(m)).rect.x).collect();
            assert!(xs.windows(2).all(|pair| pair[0] < pair[1]), "{modules:?}");
            assert_eq!(
                zones
                    .iter()
                    .any(|z| z.id.as_deref() == Some("panel-status")),
                modules.contains(&PanelModule::Status)
            );
            if modules.len() == 2 && !modules.contains(&PanelModule::Status) {
                let first = zone(&zones, "panel-search").rect.x;
                let second = zone(&zones, "panel-screenshot").rect.x;
                assert_eq!(first < second, modules[0] == PanelModule::Search);
            }
            let clock = zone(&zones, "panel-clock");
            assert!((clock.rect.x * 2 + clock.rect.w - width as i32).abs() <= 1);
        }
    }
}

#[test]
fn panel_targets_stay_apart_and_centred_across_viewports() {
    for width in [1024, 1366, 1920] {
        for palette in [niwoe_tokens::Palette::DARK, niwoe_tokens::Palette::LIGHT] {
            let theme = Theme {
                palette,
                ..Theme::TOKYO_NIGHT_METRO
            };
            for active in [1, 5, 9] {
                let (zones, _) = layout_panel(
                    width,
                    active,
                    9,
                    &NO_WINDOWS,
                    &[window("kitty")],
                    &DEFAULT_MODULES,
                    &theme,
                );
                let clock = zone(&zones, "panel-clock");
                assert!((clock.rect.x * 2 + clock.rect.w - width as i32).abs() <= 1);
                let active_directly_visible = zones
                    .iter()
                    .any(|z| matches!(z.action, ClickAction::SwitchWorkspace(w) if w == active));
                let overflow_visible = zones
                    .iter()
                    .any(|z| matches!(z.action, ClickAction::ToggleWorkspacePopup));
                assert!(active_directly_visible || overflow_visible);
                for (index, zone) in zones.iter().enumerate() {
                    assert!(zone.rect.x >= 0 && zone.rect.x + zone.rect.w <= width as i32);
                    for other in zones.iter().skip(index + 1) {
                        assert!(
                            zone.rect.x + zone.rect.w <= other.rect.x
                                || other.rect.x + other.rect.w <= zone.rect.x,
                            "overlapping panel targets at {width}: {:?} / {:?}",
                            zone.id,
                            other.id
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn action_for_id_as_click_screenshot() {
    assert!(matches!(
        action_for_id_as_click("panel-screenshot"),
        Some(ClickAction::TakeScreenshot)
    ));
    assert!(matches!(
        action_for_id_as_click("panel-status"),
        Some(ClickAction::ToggleNetworkPopup)
    ));
    assert!(action_for_id_as_click("panel-sound").is_none());
}

/// The bar drawn with `open` and every control in `state`: pixels and zones.
pub(super) fn render_buttons(
    open: OpenButtons,
    state: WidgetState,
) -> (Vec<u8>, Vec<ClickZone>, u32) {
    render_bar(open, state, false)
}

/// The same with or without a pending restart.
pub(super) fn render_bar(
    open: OpenButtons,
    state: WidgetState,
    restart_pending: bool,
) -> (Vec<u8>, Vec<ClickZone>, u32) {
    let width = 1280u32;
    let height = PANEL_SURFACE_HEIGHT;
    let mut canvas = vec![0u8; (width * height * 4) as usize];
    let icon_cache = IconCache::new();
    let audio = AudioSnapshot::unavailable();
    let workspaces = entries(2);
    let mut clicks = Vec::new();
    draw_panel_ui(
        &mut canvas,
        height,
        PanelInputs {
            width,
            window_entries: &[],
            network_state: &NetworkState::Disconnected,
            audio_snapshot: &audio,
            status_notifier_items: &[],
            battery: &niwoe_sysfs::BatterySnapshot::default(),
            active_workspace: 1,
            workspaces: &workspaces,
            window_counts: &NO_WINDOWS,
            clock: "18:33  Fr. 18. Dez.",
            icon_cache: &icon_cache,
            screenshot_icon: None,
            modules: &DEFAULT_MODULES,
            unread: 0,
            dnd: false,
            restart_pending,
            open,
            tasks: &[],
        },
        &niwoe_config::ThemeConfig::default(),
        &|_| state,
        &mut clicks,
    );
    (canvas, clicks, width)
}

#[test]
fn every_bar_button_shows_hover_press_and_open_alike() {
    let (rest, zones, width) = render_buttons(OpenButtons::default(), WidgetState::Idle);
    let (hover, ..) = render_buttons(OpenButtons::default(), WidgetState::Hovered);
    let (press, ..) = render_buttons(OpenButtons::default(), WidgetState::Pressed);
    let all_open = OpenButtons {
        hub: true,
        search: true,
        clock: true,
        status: true,
        bell: true,
        session: true,
        recording: None,
    };
    let (open, ..) = render_buttons(all_open, WidgetState::Idle);
    // A point inside each button's pill, beside its icon or text.
    let pixel = |canvas: &[u8], id: &str| {
        let r = zone(&zones, id).rect;
        let (x, y) = (r.x + r.h / 4 + 1, r.y + r.h / 2);
        let i = ((y * width as i32 + x) * 4) as usize;
        canvas[i..i + 4].to_vec()
    };
    for id in [
        "panel-launcher",
        "panel-clock",
        "panel-status",
        "panel-bell",
        "panel-session",
    ] {
        let rest = pixel(&rest, id);
        let hover = pixel(&hover, id);
        let press = pixel(&press, id);
        let open = pixel(&open, id);
        assert_ne!(rest, hover, "{id}: hover");
        assert_ne!(hover, press, "{id}: press");
        assert_ne!(rest, open, "{id}: open");
        assert_ne!(hover, open, "{id}: open differs from hover");
    }
}

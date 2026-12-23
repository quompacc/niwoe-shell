use super::*;

#[test]
fn focus_and_hits_exclude_unavailable_positions() {
    let mut state = PanelUi::default();
    assert!(!enabled(&state, 1));
    assert!(!enabled(&state, 11));
    assert!(!enabled(&state, 12));
    state.ready = true;
    assert!(enabled(&state, 12));
    crate::control_center::panel_modules::change_module(&mut state.draft, 0);
    assert!(!enabled(&state, 1));
    assert!(!enabled(&state, 2));
    let missing = control(C.canvas_min_width, C.canvas_min_height, 2);
    assert_eq!(
        hit(
            &state,
            missing.x + 1,
            missing.y + 1,
            C.canvas_min_width,
            C.canvas_min_height
        ),
        None
    );
    assert!(!focus_order(&state).contains(&2));
}

#[test]
fn native_preview_and_all_controls_fit_the_minimum_canvas() {
    let w = C.canvas_min_width;
    let h = C.canvas_min_height;
    let footer = control(w, h, 12);
    assert!(preview_y() + crate::PANEL_SURFACE_HEIGHT as i32 + S.xl < footer.y);
    for index in 0..14 {
        let area = control(w, h, index);
        assert!(area.x >= C.sidebar_width && area.x + area.width <= w as i32 - C.outer_pad);
        assert!(area.y >= 0 && area.y + area.height <= h as i32);
    }
    let area = control(w, h, 0);
    let lines = niwoe_ui::effect::text_pair_layout(area);
    assert!(lines.height + 2 * (Controls::FOCUS_INSET + Controls::FOCUS_WIDTH / 2) <= area.height);
}

/// `NIWOE_SETTINGS_PREVIEW=<dir>` writes the page in both languages, at the
/// smallest and the largest size, for a look at the texts.
#[test]
fn page_previews() {
    let Ok(dir) = std::env::var("NIWOE_SETTINGS_PREVIEW") else {
        return;
    };
    let config = niwoe_config::ThemeConfig::default();
    let state = PanelUi {
        ready: true,
        ..Default::default()
    };
    for language in niwoe_i18n::Language::ALL {
        niwoe_i18n::with_language(language, || {
            for (w, h) in [
                (C.canvas_min_width, C.canvas_min_height),
                (C.card_max_width as u32, C.card_max_height as u32),
            ] {
                let _scale = niwoe_ui::scale::enter(niwoe_ui::scale::Scale::from_steps(180));
                let bar_width = w - (C.sidebar_width + C.outer_pad * 2) as u32;
                let bar = bar_for_preview(bar_width, &config);
                let mut canvas = vec![0u8; niwoe_ui::scale::canvas_bytes(w, h)];
                draw(&mut canvas, w, h, &state, Some(&bar), &config);
                for pixel in canvas.as_chunks_mut::<4>().0 {
                    pixel.swap(0, 2);
                }
                Pixmap::from_vec(
                    canvas,
                    tiny_skia::IntSize::from_wh(w * 3 / 2, h * 3 / 2).unwrap(),
                )
                .unwrap()
                .save_png(format!("{dir}/panel-{}-{w}.png", language.code()))
                .unwrap();
            }
        });
    }
}

/// On a scaled display every control is painted where the pointer finds it.
#[test]
fn controls_are_painted_where_they_are_hit_at_any_scale() {
    let config = niwoe_config::ThemeConfig::default();
    let state = PanelUi {
        ready: true,
        ..Default::default()
    };
    let (w, h) = (C.canvas_min_width, C.canvas_min_height);
    for steps in [120, 150, 180, 240] {
        let _scale = niwoe_ui::scale::enter(niwoe_ui::scale::Scale::from_steps(steps));
        let mut canvas = vec![0u8; niwoe_ui::scale::canvas_bytes(w, h)];
        draw(&mut canvas, w, h, &state, None, &config);
        let stride = niwoe_ui::scale::len(w) as usize;
        let at = |x: i32, y: i32| {
            let (x, y) = (niwoe_ui::scale::px(x), niwoe_ui::scale::px(y));
            let start = (y as usize * stride + x as usize) * 4;
            canvas[start..start + 4].to_vec()
        };
        for index in 0..14 {
            let area = control(w, h, index);
            let middle = area.y + area.height / 2;
            let inside = at(area.x + area.width - 10, middle);
            let beside = at(area.x + area.width + 6, middle);
            assert_ne!(inside, beside, "control {index} at {steps}/120");
        }
    }
}

/// The bar as the Leiste page shows it, on a busy desk.
fn bar_for_preview(width: u32, theme: &niwoe_config::ThemeConfig) -> tiny_skia::Pixmap {
    let mut pixels = vec![0u8; niwoe_ui::scale::canvas_bytes(width, crate::PANEL_SURFACE_HEIGHT)];
    let icon_cache = crate::icons::IconCache::new();
    let audio = crate::audio::AudioSnapshot::unavailable();
    let workspaces: Vec<_> = (1..=4)
        .map(|workspace| crate::wayland::WorkspaceEntry {
            workspace,
            name: workspace.to_string(),
            icon: None,
        })
        .collect();
    let window = crate::panel::PanelWindowEntry {
        id: "w1".into(),
        title: "kitty · ~/Projekte/niwoe-shell".into(),
        focused: true,
        minimized: false,
        app_id: None,
    };
    crate::panel_view::draw_panel_ui(
        &mut pixels,
        crate::PANEL_SURFACE_HEIGHT,
        crate::panel_view::PanelInputs {
            width,
            window_entries: &[window],
            network_state: &crate::network::NetworkState::Disconnected,
            audio_snapshot: &audio,
            status_notifier_items: &[],
            battery: &niwoe_sysfs::BatterySnapshot::default(),
            active_workspace: 1,
            workspaces: &workspaces,
            window_counts: &[0; niwoe_config::MAX_WORKSPACES],
            clock: "18:33  Fr. 18. Dez.",
            icon_cache: &icon_cache,
            screenshot_icon: None,
            modules: &PanelUi::default().draft,
            unread: 3,
            dnd: false,
            restart_pending: false,
            open: crate::panel_view::OpenButtons::default(),
            tasks: &[],
        },
        theme,
        &|_| niwoe_ui::WidgetState::Idle,
        &mut Vec::new(),
    );
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    let size = tiny_skia::IntSize::from_wh(
        niwoe_ui::scale::len(width),
        niwoe_ui::scale::len(crate::PANEL_SURFACE_HEIGHT),
    );
    tiny_skia::Pixmap::from_vec(pixels, size.unwrap()).unwrap()
}

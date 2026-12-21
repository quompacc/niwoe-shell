pub(crate) fn draw_settings_launcher(
    canvas: &mut [u8],
    width: u32,
    height: u32,
    state: &SettingsState<'_>,
    focused_widget: Option<&'static str>,
    theme_config: &ThemeConfig,
    state_fn: &dyn Fn(&[usize]) -> WidgetState,
) {
    let theme = settings_theme_from_config(theme_config);
    let root = build_settings_widget_tree(width, height, state, &theme);
    draw_widget_page(
        canvas,
        (width, height),
        root.as_ref(),
        focused_widget,
        theme_config,
        state_fn,
    );
}

/// A page of the wide Hub card (the settings, the store): the card, the
/// page's widgets, the keyboard focus ring.
pub(crate) fn draw_widget_page(
    canvas: &mut [u8],
    (width, height): (u32, u32),
    root: &dyn Widget,
    focused_widget: Option<&'static str>,
    theme_config: &ThemeConfig,
    state_fn: &dyn Fn(&[usize]) -> WidgetState,
) {
    let expected = (width as usize)
        .saturating_mul(height as usize)
        .saturating_mul(4);
    if canvas.len() != expected {
        return;
    }
    let Some(mut pixmap) = crate::render_scratch::pixmap(width, height) else {
        return;
    };
    let theme = settings_theme_from_config(theme_config);
    pixmap.fill(tiny_skia::Color::TRANSPARENT);
    crate::control_center::frame::paint_card(&mut pixmap.as_mut(), width, height, theme_config);
    if let Ok(layout) = niwoe_ui::compute_layout(root, niwoe_ui::PixelSize { width, height }) {
        let mut pm = pixmap.as_mut();
        let _ = niwoe_ui::render(root, &layout, &mut pm, &theme, state_fn);
        if let Some(id) = focused_widget {
            if let Some((_, area)) = crate::widget_traversal::focus_targets(
                root,
                &layout,
                niwoe_ui::PixelSize { width, height },
            )
            .into_iter()
            .find(|(candidate, _)| *candidate == id)
            {
                niwoe_ui::effect::paint_focus(
                    &mut pm,
                    area,
                    theme.palette.border_focus(),
                    theme.radius.sm,
                );
            }
        }
    }
    blit_rgba_to_argb(pixmap.data(), canvas);
}

fn printer_service_message(service: PrinterServiceState) -> &'static str {
    match service {
        PrinterServiceState::Running => "",
        PrinterServiceState::Stopped => "Der CUPS-Druckdienst läuft nicht.",
        PrinterServiceState::Unavailable => "Der Druckstatus konnte nicht gelesen werden.",
    }
}

fn blit_rgba_to_argb(src: &[u8], dst: &mut [u8]) {
    if src.len() != dst.len() || !src.len().is_multiple_of(4) {
        return;
    }
    for (s, d) in src
        .as_chunks::<4>()
        .0
        .iter()
        .zip(dst.as_chunks_mut::<4>().0.iter_mut())
    {
        d[0] = s[2];
        d[1] = s[1];
        d[2] = s[0];
        d[3] = s[3];
    }
}

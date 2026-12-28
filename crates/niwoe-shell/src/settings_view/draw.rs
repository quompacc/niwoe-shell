/// How a page is drawn.
pub(crate) struct PageLooks<'a> {
    pub(crate) theme: &'a ThemeConfig,
    /// The compositor blurs what lies behind the glass.
    pub(crate) blurred: bool,
    /// The control the keyboard is on, or the row of the navigation.
    pub(crate) focused: Option<&'static str>,
    pub(crate) sidebar_focus: Option<Rect>,
}

/// A page of the settings or the store: the window's ground, the page's
/// widgets, the keyboard's focus ring.
pub(crate) fn draw_widget_page(
    canvas: &mut [u8],
    (width, height): (u32, u32),
    root: &dyn Widget,
    looks: &PageLooks<'_>,
    state_fn: &dyn Fn(&[usize]) -> WidgetState,
) {
    if canvas.len() != niwoe_ui::scale::canvas_bytes(width, height) {
        return;
    }
    let Some(mut pixmap) = crate::render_scratch::pixmap(width, height) else {
        return;
    };
    pixmap.fill(tiny_skia::Color::TRANSPARENT);
    paint_widget_page(&mut pixmap.as_mut(), (width, height), root, looks, state_fn);
    blit_rgba_to_argb(pixmap.data(), canvas);
}

/// The same onto a transparent picture.
pub(crate) fn paint_widget_page(
    pm: &mut PixmapMut<'_>,
    (width, height): (u32, u32),
    root: &dyn Widget,
    looks: &PageLooks<'_>,
    state_fn: &dyn Fn(&[usize]) -> WidgetState,
) {
    let theme = settings_theme_from_config(looks.theme);
    let palette = crate::ui::tokens::palette_from_config(looks.theme);
    let ground = WindowBar::ground(palette, looks.blurred);
    crate::control_center::frame::paint_ground(pm, (width, height), palette, ground);
    if let Ok(layout) = niwoe_ui::compute_layout(root, niwoe_ui::PixelSize { width, height }) {
        let _ = niwoe_ui::render(root, &layout, pm, &theme, state_fn);
        if let Some(id) = looks.focused {
            if let Some((_, area)) = crate::widget_traversal::focus_targets(
                root,
                &layout,
                niwoe_ui::PixelSize { width, height },
            )
            .into_iter()
            .find(|(candidate, _)| *candidate == id)
            {
                niwoe_ui::effect::paint_focus(
                    pm,
                    area,
                    theme.palette.border_focus(),
                    theme.radius.sm,
                );
            }
        }
    }
    if let Some(row) = looks.sidebar_focus {
        let ring = theme.palette.border_focus();
        niwoe_ui::effect::paint_focus(pm, row, ring, theme.radius.sm);
    }
}

fn printer_service_message(service: PrinterServiceState) -> &'static str {
    match service {
        PrinterServiceState::Running => "",
        PrinterServiceState::Stopped => t!("The CUPS print service is not running."),
        PrinterServiceState::Unavailable => t!("The print status could not be read."),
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

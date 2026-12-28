impl NiwoeShell {
    /// The page of the settings or the store as pixels for a window of
    /// `size`. `None` when a scaling failed.
    pub(super) fn paint_page(&mut self, size: (u32, u32)) -> Option<crate::render_scratch::Bytes> {
        let canvas_size = self.page_canvas_size();
        let mut canvas = crate::render_scratch::canvas(canvas_size.0, canvas_size.1);
        let active = self.settings.preview_widget_state.as_ref();
        let state_fn = |path: &[usize]| -> niwoe_ui::WidgetState {
            match active {
                Some((p, s)) if p.as_slice() == path => *s,
                _ => niwoe_ui::WidgetState::Idle,
            }
        };
        let root = self.settings_widget_tree(canvas_size.0, canvas_size.1);
        let nav = &self.settings.control_center_nav;
        let page = self.control_center_page();
        let looks = crate::settings_view::PageLooks {
            theme: &self.theme,
            blurred: self.glass.blur(),
            focused: nav.widget_focus,
            sidebar_focus: nav.sidebar_focus.map(|index| {
                crate::control_center::entry_rect(canvas_size.1, page.area(), index)
            }),
        };
        crate::settings_view::draw_widget_page(
            &mut canvas,
            canvas_size,
            root.as_ref(),
            &looks,
            &state_fn,
        );
        if canvas_size != size {
            shrink(&mut canvas, canvas_size, size)?;
        }
        Some(canvas)
    }
}

/// Scale a picture laid out for `from` to `to`; only below the least size
/// of a page. This path allocates.
fn shrink(
    pixels: &mut crate::render_scratch::Bytes,
    from: (u32, u32),
    to: (u32, u32),
) -> Option<()> {
    let scale = niwoe_ui::scale::current();
    let source = image::ImageBuffer::<image::Rgba<u8>, &[u8]>::from_raw(
        scale.len(from.0),
        scale.len(from.1),
        pixels.as_slice(),
    )?;
    **pixels = image::imageops::resize(
        &source,
        scale.len(to.0),
        scale.len(to.1),
        image::imageops::FilterType::Triangle,
    )
    .into_raw();
    Some(())
}

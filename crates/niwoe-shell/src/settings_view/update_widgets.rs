// update_widgets.rs — the parts of the "Updates" page the other pages do
// not have: the accent button, the progress bar and the log lines. Colours
// and sizes come from the theme and `niwoe_tokens` only.

/// The one accented action of the page ("Alle aktualisieren").
struct UpdatePrimaryButton {
    id: &'static str,
    label: &'static str,
    width: i32,
}

impl Widget for UpdatePrimaryButton {
    fn id(&self) -> Option<&'static str> {
        Some(self.id)
    }
    fn style(&self) -> WidgetStyle {
        niwoe_ui::widget::Component::new(
            niwoe_ui::widget::ComponentKind::Button,
            self.label,
            self.width,
        )
        .style()
    }
    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, state: WidgetState) {
        let pal = theme.palette;
        let fill = match state {
            WidgetState::Hovered => niwoe_tokens::Interaction::DEFAULT.hover(pal.accent),
            WidgetState::Pressed => niwoe_tokens::Interaction::DEFAULT.pressed(pal.accent),
            WidgetState::Idle => pal.accent,
        };
        if let Some(path) = rounded_rect_path(area, theme.radius.sm) {
            paint_fill(canvas, &path, fill);
        }
        let size = Typography::DEFAULT.body_size as f32;
        let (text_w, _) = niwoe_ui::effect::measure_text(self.label, size);
        let (ascent, descent) = niwoe_ui::effect::ui_line_metrics(size);
        let baseline = area.y + ((area.height as f32 + ascent + descent) / 2.0).round() as i32;
        paint_text(
            canvas,
            self.label,
            area.x + (area.width - text_w).max(0) / 2,
            baseline,
            size,
            pal.on_accent(),
        );
    }
}

/// A thin bar: the track in the control border colour, the done part in
/// the accent.
struct UpdateProgressBar {
    fraction: f32,
    width: i32,
}

impl Widget for UpdateProgressBar {
    fn style(&self) -> WidgetStyle {
        WidgetStyle {
            size: UiSize {
                width: ui_length(self.width as f32),
                height: ui_length(niwoe_tokens::Controls::TRACK_HEIGHT as f32),
            },
            ..Default::default()
        }
    }
    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, _: WidgetState) {
        let pal = theme.palette;
        if let Some(path) = rounded_rect_path(area, theme.radius.sm) {
            paint_fill(canvas, &path, pal.border_control());
        }
        let done = Rect {
            width: (area.width as f32 * self.fraction.clamp(0.0, 1.0)).round() as i32,
            ..area
        };
        if done.width > 0 {
            if let Some(path) = rounded_rect_path(done, theme.radius.sm) {
                paint_fill(canvas, &path, pal.accent);
            }
        }
    }
}

/// The newest log lines, cut to the width when the tree is built, so
/// painting allocates nothing.
struct UpdateLogLines {
    lines: Vec<String>,
    width: i32,
    height: i32,
}

fn update_log_line_height() -> i32 {
    let s = niwoe_tokens::Spacing::DEFAULT;
    Typography::DEFAULT.caption_size as i32 + s.sm
}

impl UpdateLogLines {
    fn new<'a>(log: impl DoubleEndedIterator<Item = &'a String>, width: i32, height: i32) -> Self {
        let s = niwoe_tokens::Spacing::DEFAULT;
        let fit = ((height - s.md * 2) / update_log_line_height()).max(1) as usize;
        let size = Typography::DEFAULT.caption_size as f32;
        let mut lines: Vec<String> = log
            .rev()
            .take(fit)
            .map(|line| niwoe_ui::effect::truncate_to_fit(line, width - s.lg * 2, size))
            .collect();
        lines.reverse();
        Self {
            lines,
            width,
            height,
        }
    }
}

impl Widget for UpdateLogLines {
    fn style(&self) -> WidgetStyle {
        WidgetStyle {
            size: UiSize {
                width: ui_length(self.width as f32),
                height: ui_length(self.height.max(0) as f32),
            },
            ..Default::default()
        }
    }
    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, _: WidgetState) {
        let pal = theme.palette;
        let s = niwoe_tokens::Spacing::DEFAULT;
        if let Some(path) = rounded_rect_path(area, theme.radius.sm) {
            paint_fill(canvas, &path, pal.surface_base());
            paint_border(
                canvas,
                &path,
                pal.border_subtle(),
                niwoe_tokens::Controls::BORDER as f32,
            );
        }
        let size = Typography::DEFAULT.caption_size as f32;
        let line_h = update_log_line_height();
        let mut baseline = area.y + s.md + Typography::DEFAULT.caption_size as i32;
        for line in &self.lines {
            if baseline > area.y + area.height - s.sm {
                break;
            }
            paint_text(canvas, line, area.x + s.lg, baseline, size, pal.text_dim);
            baseline += line_h;
        }
    }
}

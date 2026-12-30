struct PinnedAppLabel {
    label: Box<str>,
    program: Box<str>,
    width: i32,
    icon: Option<Pixmap>,
}

impl Widget for PinnedAppLabel {
    fn id(&self) -> Option<&'static str> {
        None
    }

    fn style(&self) -> WidgetStyle {
        WidgetStyle {
            size: UiSize {
                width: ui_length(self.width as f32),
                height: ui_length(PINNED_ROW_H as f32),
            },
            ..Default::default()
        }
    }

    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, _state: WidgetState) {
        if let Some(path) = rounded_rect_path(area, 0) {
            paint_fill(canvas, &path, theme.palette.surface);
        }
        let text_x = if let Some(ref icon) = self.icon {
            let size = PINNED_ICON;
            let at = Rect {
                x: area.x + 6,
                width: size,
                ..area
            };
            niwoe_ui::effect::paint_icon(canvas, icon, at, size as u32);
            area.x + 6 + size + 6
        } else {
            area.x + 10
        };
        let text = Rect {
            x: text_x,
            width: (area.x + area.width - text_x).max(0),
            ..area
        };
        let p = theme.palette;
        niwoe_ui::effect::paint_text_pair(
            canvas,
            text,
            &self.label,
            &self.program,
            p.text,
            p.text_dim,
        );
    }
}

struct SettingsPlaceholder {
    width: i32,
    text: &'static str,
}

impl Widget for SettingsPlaceholder {
    fn style(&self) -> WidgetStyle {
        WidgetStyle {
            size: UiSize {
                width: ui_length(self.width as f32),
                height: ui_length(60.0_f32),
            },
            ..Default::default()
        }
    }

    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, _state: WidgetState) {
        paint_text(
            canvas,
            self.text,
            area.x + 20,
            niwoe_ui::effect::centered_baseline(area, BODY),
            BODY,
            theme.palette.text_dim,
        );
    }
}

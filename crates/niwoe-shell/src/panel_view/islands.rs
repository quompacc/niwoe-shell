// ── Floating islands ────────────────────────────────────────────────────────
//
// The panel is three islands (DESIGN.md, "Leiste"): hub button, workspace
// pills and the active window's title on the left, time and date in the
// middle, the status button on the right. The islands' glass is painted by
// `draw_panel_ui`; these widgets paint their content.

/// Highlight behind a hovered or pressed control: a pill.
fn paint_pill_highlight(area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, state: WidgetState) {
    let alpha = match state {
        WidgetState::Idle => return,
        WidgetState::Hovered => PanelTokens::DEFAULT.hover_alpha,
        WidgetState::Pressed => PanelTokens::DEFAULT.pressed_alpha,
    };
    let c = theme.palette.surface_alt;
    if let Some(path) = rounded_rect_path(area, area.height.min(area.width) / 2) {
        paint_fill(canvas, &path, Color::rgba(c.r, c.g, c.b, alpha));
    }
}

/// One island: a row with the island's padding, `PANEL_H` tall.
fn island(padding_start: i32, padding_end: i32, gap: i32, children: Vec<Box<dyn Widget>>) -> Container {
    Container::new(
        WidgetStyle {
            flex_direction: FlexDirection::Row,
            align_items: Some(AlignItems::Center),
            flex_shrink: 0.0,
            size: UiSize {
                height: ui_length(PANEL_H as f32),
                ..WidgetStyle::default().size
            },
            padding: TaffyRect {
                left: ui_length(padding_start as f32),
                right: ui_length(padding_end as f32),
                top: ui_length(0.0_f32),
                bottom: ui_length(0.0_f32),
            },
            gap: UiSize {
                width: ui_length(gap as f32),
                height: ui_length(0.0_f32),
            },
            ..Default::default()
        },
        children,
    )
}

/// A track of the bar holding one island at its start, centre or end.
fn island_track(width: f32, justify: JustifyContent, island: Container) -> Container {
    Container::new(
        WidgetStyle {
            flex_direction: FlexDirection::Row,
            justify_content: Some(justify),
            align_items: Some(AlignItems::Center),
            flex_shrink: 0.0,
            size: UiSize {
                width: ui_length(width),
                height: ui_length(PANEL_H as f32),
            },
            ..Default::default()
        },
        vec![Box::new(island)],
    )
}

/// Round button at the start of the left island that opens the hub.
struct HubButton;

impl Widget for HubButton {
    fn id(&self) -> Option<&'static str> {
        Some("panel-launcher")
    }

    fn style(&self) -> WidgetStyle {
        let size = ui_length(HUB_BUTTON as f32);
        WidgetStyle {
            size: UiSize {
                width: size,
                height: size,
            },
            flex_shrink: 0.0,
            ..Default::default()
        }
    }

    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, state: WidgetState) {
        let accent = theme.palette.accent;
        let cushion = match state {
            WidgetState::Idle => Interaction::DEFAULT.accent_idle(accent),
            _ => Interaction::DEFAULT.accent_hover(accent),
        };
        if let Some(path) = rounded_rect_path(area, area.width / 2) {
            paint_fill(canvas, &path, cushion);
        }
        // Four rounded squares: the neutral "all programs" symbol.
        let cell = area.width / 6;
        let gap = cell * 2 / 3;
        let grid = cell * 2 + gap;
        let x0 = area.x + (area.width - grid) / 2;
        let y0 = area.y + (area.height - grid) / 2;
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let square = Rect {
                x: x0 + dx * (cell + gap),
                y: y0 + dy * (cell + gap),
                width: cell,
                height: cell,
            };
            if let Some(path) = rounded_rect_path(square, niwoe_tokens::Radius::DEFAULT.sm / 2) {
                paint_fill(canvas, &path, accent);
            }
        }
    }
}

/// A workspace as a pill: wide and in the accent when active, its length
/// growing with the windows on it, a dot when empty.
struct WorkspacePill {
    workspace: u8,
    windows: u8,
    active: bool,
}

impl WorkspacePill {
    fn slot_width(windows: u8, active: bool) -> i32 {
        PanelTokens::DEFAULT.pill_width(windows, active) + 2 * PanelTokens::DEFAULT.pill_padding
    }
}

impl Widget for WorkspacePill {
    fn id(&self) -> Option<&'static str> {
        TAB_IDS
            .get(self.workspace.saturating_sub(1) as usize)
            .copied()
    }

    fn style(&self) -> WidgetStyle {
        WidgetStyle {
            size: UiSize {
                width: ui_length(Self::slot_width(self.windows, self.active) as f32),
                height: ui_length(CHIP_H as f32),
            },
            flex_shrink: 0.0,
            ..Default::default()
        }
    }

    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, state: WidgetState) {
        paint_pill_highlight(area, canvas, theme, state);
        let tokens = PanelTokens::DEFAULT;
        let width = tokens.pill_width(self.windows, self.active);
        let pill = Rect {
            x: area.x + (area.width - width) / 2,
            y: area.y + (area.height - tokens.pill_height) / 2,
            width,
            height: tokens.pill_height,
        };
        let text = theme.palette.text;
        let color = match (self.active, self.windows) {
            (true, _) => theme.palette.accent,
            (false, 0) => Color::rgba(text.r, text.g, text.b, tokens.pill_empty_alpha),
            (false, _) => Color::rgba(text.r, text.g, text.b, tokens.pill_occupied_alpha),
        };
        if let Some(path) = rounded_rect_path(pill, tokens.pill_height / 2) {
            paint_fill(canvas, &path, color);
        }
    }
}

/// Title of the active window, already cut to fit.
struct PanelTitle {
    text: Box<str>,
    width: i32,
}

impl Widget for PanelTitle {
    fn style(&self) -> WidgetStyle {
        WidgetStyle {
            size: UiSize {
                width: ui_length(self.width as f32),
                height: ui_length(CHIP_H as f32),
            },
            flex_shrink: 0.0,
            ..Default::default()
        }
    }

    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, _state: WidgetState) {
        let (_, height) = measure_text(&self.text, TITLE_SIZE);
        paint_text(
            canvas,
            &self.text,
            area.x,
            area.y + (area.height + height) / 2,
            TITLE_SIZE,
            theme.palette.text_dim,
        );
    }
}

/// Time and date; the whole middle island is the button for the calendar.
struct PanelClockChip {
    value: Box<str>,
}

impl PanelClockChip {
    fn parts(&self) -> (&str, &str) {
        self.value.split_once("  ").unwrap_or((&self.value, ""))
    }

    /// Width of the island: both texts, the gap and the island's padding.
    fn width(&self) -> i32 {
        let (time, date) = self.parts();
        let (time_w, _) = measure_text(time, CLOCK_TIME_SIZE);
        let (date_w, _) = measure_text(date, TITLE_SIZE);
        let gap = if date.is_empty() { 0 } else { CLOCK_GAP };
        time_w + gap + date_w + 2 * PanelTokens::DEFAULT.clock_padding
    }
}

impl Widget for PanelClockChip {
    fn id(&self) -> Option<&'static str> {
        Some("panel-clock")
    }

    fn style(&self) -> WidgetStyle {
        WidgetStyle {
            size: UiSize {
                width: ui_length(self.width() as f32),
                height: ui_length(PANEL_H as f32),
            },
            flex_shrink: 0.0,
            ..Default::default()
        }
    }

    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, state: WidgetState) {
        paint_pill_highlight(area, canvas, theme, state);
        let (time, date) = self.parts();
        let (time_w, time_h) = measure_text(time, CLOCK_TIME_SIZE);
        let (_, date_h) = measure_text(date, TITLE_SIZE);
        let x = area.x + PanelTokens::DEFAULT.clock_padding;
        let baseline = area.y + (area.height + time_h.max(date_h)) / 2;
        paint_text(canvas, time, x, baseline, CLOCK_TIME_SIZE, theme.palette.text);
        paint_text(
            canvas,
            date,
            x + time_w + CLOCK_GAP,
            baseline,
            TITLE_SIZE,
            theme.palette.text_dim,
        );
    }
}

/// What the bell shows.
#[derive(Clone, Copy)]
struct Bell {
    unread: usize,
    dnd: bool,
    open: bool,
}

/// The unread count as the badge shows it.
fn badge_text(unread: usize) -> Box<str> {
    if unread > 9 {
        "9+".into()
    } else {
        unread.to_string().into_boxed_str()
    }
}

/// A round button in the right island: the bell (with its unread badge)
/// and the session.
struct RoundButton {
    id: &'static str,
    icon: Option<Pixmap>,
    active: bool,
    badge: Option<Box<str>>,
}

impl Widget for RoundButton {
    fn id(&self) -> Option<&'static str> {
        Some(self.id)
    }

    fn style(&self) -> WidgetStyle {
        let size = ui_length(HUB_BUTTON as f32);
        WidgetStyle {
            size: UiSize {
                width: size,
                height: size,
            },
            flex_shrink: 0.0,
            ..Default::default()
        }
    }

    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, state: WidgetState) {
        if self.active {
            if let Some(path) = rounded_rect_path(area, area.width / 2) {
                paint_fill(canvas, &path, Interaction::DEFAULT.accent_idle(theme.palette.accent));
            }
        } else {
            paint_pill_highlight(area, canvas, theme, state);
        }
        if let Some(icon) = &self.icon {
            canvas.draw_pixmap(
                area.x + (area.width - icon.width() as i32) / 2,
                area.y + (area.height - icon.height() as i32) / 2,
                icon.as_ref(),
                &PixmapPaint::default(),
                Transform::identity(),
                None,
            );
        }
        let Some(badge) = &self.badge else {
            return;
        };
        let size = niwoe_tokens::Notifications::DEFAULT.badge_size;
        let (text_w, text_h) = measure_text(badge, BADGE_TEXT);
        let width = (text_w + size / 2).max(size);
        let pill = Rect {
            x: area.x + area.width - width,
            y: area.y,
            width,
            height: size,
        };
        let accent = theme.palette.accent;
        if let Some(path) = rounded_rect_path(pill, size / 2) {
            paint_fill(canvas, &path, accent);
        }
        paint_text(
            canvas,
            badge,
            pill.x + (pill.width - text_w) / 2,
            pill.y + (pill.height + text_h) / 2,
            BADGE_TEXT,
            niwoe_tokens::contrast_text(accent),
        );
    }
}

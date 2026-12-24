// ── Floating islands ────────────────────────────────────────────────────────
//
// The panel is three islands (DESIGN.md, "Leiste"): hub button, workspace
// pills and the active window's title on the left, time and date in the
// middle, the status button on the right. The islands' glass is painted by
// `draw_panel_ui`; these widgets paint their content.

/// The one look of every button in the bar (DESIGN.md, "Leiste"), always a
/// pill: nothing at rest, a veil of the text colour under the pointer
/// (visible on dark and light glass), a stronger one while pressed, and the
/// accent while the button's window is open. In the taskbar a square, and
/// an open one is a neutral veil too: colour is left to the programs.
fn paint_button_state(
    area: Rect,
    canvas: &mut PixmapMut<'_>,
    theme: &Theme,
    state: WidgetState,
    open: bool,
) {
    let tokens = PanelTokens::DEFAULT;
    let interaction = Interaction::DEFAULT;
    let accent = theme.palette.accent;
    let c = theme.palette.text;
    let veil = |alpha| Color::rgba(c.r, c.g, c.b, alpha);
    let color = match (open, state) {
        (true, WidgetState::Idle) if flat() => veil(tokens.hover_alpha),
        (true, _) if flat() => veil(tokens.pressed_alpha),
        (true, WidgetState::Idle) => interaction.accent_idle(accent),
        (true, _) => interaction.accent_hover(accent),
        (false, WidgetState::Idle) => return,
        (false, WidgetState::Hovered) => veil(tokens.hover_alpha),
        (false, WidgetState::Pressed) => veil(tokens.pressed_alpha),
    };
    let radius = if flat() {
        0
    } else {
        area.height.min(area.width) / 2
    };
    if let Some(path) = rounded_rect_path(area, radius) {
        paint_fill(canvas, &path, color);
    }
}

/// One island: a row with the island's padding, `PANEL_H` tall.
fn island(padding_start: i32, padding_end: i32, gap: i32, children: Vec<Box<dyn Widget>>) -> Container {
    let (padding_start, padding_end, gap) = if flat() {
        (0, 0, 0)
    } else {
        (padding_start, padding_end, gap)
    };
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
struct HubButton {
    open: bool,
    /// A restart finishes an update (taskbar only).
    dot: bool,
}

impl Widget for HubButton {
    fn id(&self) -> Option<&'static str> {
        Some("panel-launcher")
    }

    fn style(&self) -> WidgetStyle {
        let (width, height) = round_button_size(T.start_width);
        WidgetStyle {
            size: UiSize {
                width: ui_length(width as f32),
                height: ui_length(height as f32),
            },
            flex_shrink: 0.0,
            ..Default::default()
        }
    }

    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, state: WidgetState) {
        paint_button_state(area, canvas, theme, state, self.open);
        // The brand's mark "OE" (DESIGN.md, "Marke") in the mode's brand
        // colours. While the Hub is open it lies on the accent cushion,
        // where the light mode's ring and green bar fade (1.6:1 and 1.2:1):
        // then all of it in the letters' colour, the brand's one-colour
        // drawing.
        let size = PanelTokens::DEFAULT.hub_symbol_size;
        let mark = Brand::symbol_for(size as f32);
        let brand = BrandColors::for_palette(theme.palette);
        let colors = if self.open {
            BrandColors::mono(brand.ink)
        } else {
            brand
        };
        // On whole pixels, so the small drawing stays sharp.
        let x = area.x + (area.width - size) / 2;
        let y = area.y + (area.height - size) / 2;
        let transform = niwoe_ui::brand::box_transform(&mark, x as f32, y as f32, size as f32);
        niwoe_ui::brand::paint_mark(canvas, &mark, colors, transform);
        if self.dot {
            paint_dot(canvas, round_part(area), theme);
        }
    }
}

/// A workspace as a tab (DESIGN.md, "Leiste"): its number and the symbol
/// of the first program given to it; on the accent when active (in the
/// taskbar on a neutral veil), fainter when empty.
struct WorkspaceTab {
    workspace: u8,
    windows: u8,
    active: bool,
    icon: Option<Pixmap>,
}

impl WorkspaceTab {
    /// The number as text, borrowed from the tab's widget id.
    fn number(workspace: u8) -> &'static str {
        TAB_IDS
            .get(workspace.saturating_sub(1) as usize)
            .and_then(|id| id.rsplit('-').next())
            .unwrap_or("")
    }

    fn slot_width(workspace: u8, icon: bool) -> i32 {
        let (number, _) = measure_strong(Self::number(workspace), TAB_SIZE);
        PanelTokens::DEFAULT.tab_width(number, icon)
    }
}

impl Widget for WorkspaceTab {
    fn id(&self) -> Option<&'static str> {
        TAB_IDS
            .get(self.workspace.saturating_sub(1) as usize)
            .copied()
    }

    fn style(&self) -> WidgetStyle {
        WidgetStyle {
            size: UiSize {
                width: ui_length(Self::slot_width(self.workspace, self.icon.is_some()) as f32),
                height: ui_length(button_height() as f32),
            },
            flex_shrink: 0.0,
            ..Default::default()
        }
    }

    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, state: WidgetState) {
        paint_button_state(area, canvas, theme, state, self.active);
        let tokens = PanelTokens::DEFAULT;
        let number = Self::number(self.workspace);
        let (number_w, number_h) = measure_strong(number, TAB_SIZE);
        // What is drawn, not the tab's least width: else a single figure
        // sits left of the middle.
        let icon_w = self.icon.as_ref().map_or(0, |_| tokens.tab_gap + tokens.tab_icon_size);
        let content = number_w + icon_w;
        let x = area.x + (area.width - content) / 2;
        let dim = theme.palette.text_dim;
        let color = match (self.active, self.windows) {
            (true, _) if flat() => theme.palette.text,
            (true, _) => theme.palette.accent,
            // An empty one steps back, except where that costs legibility.
            (false, 0) if !theme.palette.is_high_contrast() => Color::rgba(dim.r, dim.g, dim.b, tokens.tab_empty_alpha),
            (false, _) => theme.palette.text,
        };
        paint_strong(
            canvas,
            number,
            x,
            area.y + (area.height + number_h) / 2,
            TAB_SIZE,
            color,
        );
        if let Some(icon) = &self.icon {
            let size = tokens.tab_icon_size;
            let at = Rect {
                x: x + number_w + tokens.tab_gap,
                width: size,
                ..area
            };
            paint_icon(canvas, icon, at, size as u32);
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
                height: ui_length(button_height() as f32),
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
    /// The calendar is open.
    open: bool,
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
        if flat() {
            // The date before the time, which is larger.
            let (time_w, _) = measure_text(time, T.clock_size as f32);
            let gap = if date.is_empty() { 0 } else { T.clock_gap };
            return date_w + gap + time_w + 2 * T.clock_padding;
        }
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
        paint_button_state(area, canvas, theme, state, self.open);
        let (time, date) = self.parts();
        let (time_w, time_h) = measure_text(time, CLOCK_TIME_SIZE);
        let (date_w, date_h) = measure_text(date, TITLE_SIZE);
        if flat() {
            let right = area.x + area.width - T.clock_padding;
            let (time_w, time_h) = measure_text(time, T.clock_size as f32);
            let baseline = area.y + (area.height + time_h) / 2;
            let (text, dim) = (theme.palette.text, theme.palette.text_dim);
            let x = right - time_w;
            paint_text(canvas, time, x, baseline, T.clock_size as f32, text);
            paint_text(canvas, date, x - T.clock_gap - date_w, baseline, TITLE_SIZE, dim);
            return;
        }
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

/// The round button's square in the middle of a taller taskbar button.
fn round_part(area: Rect) -> Rect {
    Rect {
        x: area.x + (area.width - HUB_BUTTON) / 2,
        y: area.y + (area.height - HUB_BUTTON) / 2,
        width: HUB_BUTTON,
        height: HUB_BUTTON,
    }
}

/// The accent dot at the upper right corner: a restart finishes an update.
fn paint_dot(canvas: &mut PixmapMut<'_>, area: Rect, theme: &Theme) {
    let size = niwoe_tokens::Panel::DEFAULT.session_dot_size;
    let dot = Rect {
        x: area.x + area.width - size,
        y: area.y,
        width: size,
        height: size,
    };
    if let Some(path) = rounded_rect_path(dot, size / 2) {
        paint_fill(canvas, &path, theme.palette.accent);
    }
}

/// A round button in the right island: the bell (with its unread badge)
/// and the session (with a dot while a restart finishes an update).
struct RoundButton {
    id: &'static str,
    icon: Option<Pixmap>,
    active: bool,
    badge: Option<Box<str>>,
    dot: bool,
}

impl Widget for RoundButton {
    fn id(&self) -> Option<&'static str> {
        Some(self.id)
    }

    fn style(&self) -> WidgetStyle {
        let (width, height) = round_button_size(T.control_width);
        WidgetStyle {
            size: UiSize {
                width: ui_length(width as f32),
                height: ui_length(height as f32),
            },
            flex_shrink: 0.0,
            ..Default::default()
        }
    }

    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, state: WidgetState) {
        paint_button_state(area, canvas, theme, state, self.active);
        if let Some(icon) = &self.icon {
            paint_icon(canvas, icon, area, STATUS_ICON_SIZE);
        }
        // Dot and badge sit at the corner of the round button, also where
        // the button is a taller square.
        let area = round_part(area);
        if self.dot {
            paint_dot(canvas, area, theme);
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

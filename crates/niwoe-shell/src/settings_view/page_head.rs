/// The upper edge of the settings and the store, as in the file manager:
/// where one is, the search and the close button on the window's own
/// ground ([`WindowBar`]). The window is moved by it. Typing anywhere
/// searches the page's area (the settings, or the store).
pub(crate) struct PageHead {
    width: i32,
    place: Box<str>,
    title: Box<str>,
    query: Box<str>,
    placeholder: &'static str,
    border: Color,
    children: Vec<Box<dyn Widget>>,
}

const BAR: WindowBar = WindowBar::DEFAULT;

/// The ids of the close buttons.
pub(crate) const CLOSE_SETTINGS: &str = "close-settings";
pub(crate) const CLOSE_STORE: &str = "close-store";

impl PageHead {
    pub(crate) fn new(
        close: &'static str,
        width: i32,
        (place, title): (&str, &str),
        (query, placeholder): (&str, &'static str),
        border: Color,
    ) -> Self {
        Self {
            width,
            place: place.into(),
            title: title.into(),
            query: query.into(),
            placeholder,
            border,
            children: vec![Box::new(CloseButton { id: close, x: close_x(width) })],
        }
    }

    /// The search field in the head at `area`.
    fn field(&self, area: Rect) -> Rect {
        let width = niwoe_tokens::FileDialog::DEFAULT.search_width;
        let gap = niwoe_tokens::Spacing::DEFAULT.sm;
        Rect {
            x: area.x + close_x(self.width) - gap - width,
            y: area.y + (BAR.height - BAR.button) / 2,
            width,
            height: BAR.button,
        }
    }
}

/// Where the close button begins in a head `width` wide.
fn close_x(width: i32) -> i32 {
    width - BAR.end - BAR.button
}

impl Widget for PageHead {
    fn style(&self) -> WidgetStyle {
        WidgetStyle {
            flex_shrink: 0.0,
            size: UiSize {
                width: ui_length(self.width as f32),
                height: ui_length(BAR.height as f32),
            },
            ..Default::default()
        }
    }

    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, _state: WidgetState) {
        use crate::glass_kit::{search_field, Field, Ink};
        let ink = Ink::with_border(theme, self.border);
        let field = self.field(area);
        let row = Rect {
            x: area.x + BAR.start,
            width: field.x - area.x - BAR.start - niwoe_tokens::Spacing::DEFAULT.lg,
            ..field
        };
        paint_place(canvas, row, (&self.place, &self.title), &ink);
        let look = Field {
            radius: BAR.radius,
            // At rest as quiet as the buttons beside it
            lit: !self.query.is_empty(),
        };
        let texts = (&*self.query, self.placeholder, "");
        search_field(canvas, field, look, &ink, texts);
    }

    fn children(&self) -> &[Box<dyn Widget>] {
        &self.children
    }
}

/// The steps to the page, as the file manager shows a folder's: the last
/// one stands out.
fn paint_place(
    canvas: &mut PixmapMut<'_>,
    row: Rect,
    (place, title): (&str, &str),
    ink: &crate::glass_kit::Ink,
) {
    use niwoe_ui::effect::{measure_text, paint_strong, truncate_to_fit, Symbol};
    let files = niwoe_tokens::FileDialog::DEFAULT;
    let size = Typography::DEFAULT.body_size as f32;
    let (sign, pad) = (files.crumb_icon as i32, files.crumb_pad);
    let mut x = row.x;
    for step in place.split(" · ").filter(|step| !step.is_empty()) {
        crate::glass_kit::text_at(canvas, step, x, row, size, ink.dim);
        x += measure_text(step, size).0 + pad;
        let y = row.y + (row.height - sign) / 2;
        crate::glass_kit::draw_symbol(canvas, Symbol::ChevronRight, x, y, sign, ink.dim);
        x += sign + pad;
    }
    let baseline = crate::control_center::frame::centered_baseline(row, size);
    let title = truncate_to_fit(title, (row.x + row.width - x).max(0), size);
    paint_strong(canvas, &title, x, baseline, size, ink.text);
}

/// The window's close button, at the spot it has in every window.
struct CloseButton {
    id: &'static str,
    x: i32,
}

impl Widget for CloseButton {
    fn id(&self) -> Option<&'static str> {
        Some(self.id)
    }

    fn style(&self) -> WidgetStyle {
        WidgetStyle {
            position: niwoe_ui::Position::Absolute,
            inset: TaffyRect {
                left: ui_length(self.x as f32),
                top: ui_length(((BAR.height - BAR.button) / 2) as f32),
                ..WidgetStyle::default().inset
            },
            size: UiSize {
                width: ui_length(BAR.button as f32),
                height: ui_length(BAR.button as f32),
            },
            ..Default::default()
        }
    }

    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, state: WidgetState) {
        let ink = theme.palette.text;
        if let Some(color) = crate::glass_kit::state_fill(theme.palette, false, state) {
            crate::glass_kit::fill(canvas, area, color, BAR.radius);
        }
        let size = BAR.icon as i32;
        let (x, y) = (
            area.x + (area.width - size) / 2,
            area.y + (area.height - size) / 2,
        );
        let close = niwoe_ui::effect::Symbol::Close;
        crate::glass_kit::draw_symbol(canvas, close, x, y, size, ink);
    }
}

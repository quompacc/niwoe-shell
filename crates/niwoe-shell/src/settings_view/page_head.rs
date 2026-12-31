/// The upper edge of the settings and the store, as in the file manager:
/// where one is, the search and the buttons on the window's own
/// ground ([`WindowBar`]). The window is moved by it. Typing anywhere
/// searches the page's area (the settings, or the store).
pub(crate) struct PageHead {
    width: i32,
    place: Box<str>,
    title: Box<str>,
    query: Box<str>,
    placeholder: &'static str,
    border: Color,
    window: Buttons,
    children: Vec<Box<dyn Widget>>,
    /// The first steps are widgets of their own, to be clicked.
    linked: bool,
    /// The room of "back" and "forward" before the search field.
    way: i32,
}

const BAR: WindowBar = WindowBar::DEFAULT;

/// Back and forward in the settings.
pub(crate) const SETTINGS_BACK: &str = "settings-back";
pub(crate) const SETTINGS_FORWARD: &str = "settings-forward";

/// The buttons of both windows: whose, which, its id.
const HEAD_BUTTONS: [(Area, WindowButton, &str); 6] = [
    (Area::Settings, WindowButton::Minimize, "minimize-settings"),
    (Area::Settings, WindowButton::Fill, "fill-settings"),
    (Area::Settings, WindowButton::Close, "close-settings"),
    (Area::Store, WindowButton::Minimize, "minimize-store"),
    (Area::Store, WindowButton::Fill, "fill-store"),
    (Area::Store, WindowButton::Close, "close-store"),
];

/// Which button of which window `id` is.
pub(crate) fn head_button(id: &str) -> Option<(Area, WindowButton)> {
    let found = HEAD_BUTTONS.iter().find(|known| known.2 == id);
    found.map(|(area, button, _)| (*area, *button))
}

fn head_buttons(area: Area, window: Buttons, width: i32) -> Vec<Box<dyn Widget>> {
    let id = |button| {
        let mut all = HEAD_BUTTONS.iter();
        all.find(|known| (known.0, known.1) == (area, button))
            .map_or("", |known| known.2)
    };
    let head = |(button, x): (WindowButton, i32)| {
        Box::new(HeadButton {
            id: id(button),
            symbol: button.symbol(window.filled),
            x,
            disc: true,
        }) as Box<dyn Widget>
    };
    window.places(width).map(head).collect()
}

impl PageHead {
    pub(crate) fn new(
        (area, window): (Area, Buttons),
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
            window,
            children: head_buttons(area, window, width),
            linked: false,
            way: 0,
        }
    }

    /// The steps lead somewhere, by their ids, and there are buttons for
    /// back and forward, as over the files.
    pub(crate) fn with_way(
        mut self,
        steps: &[&'static str],
        [back, forward]: [(&'static str, bool); 2],
    ) -> Self {
        self.linked = true;
        self.way = BAR.button * 2;
        let end = self.field_x() - GAP;
        let signs = [Symbol::ChevronLeft, Symbol::ChevronRight];
        for (i, ((id, on), symbol)) in [back, forward].into_iter().zip(signs).enumerate() {
            self.children.push(Box::new(HeadButton {
                id: if on { id } else { "" },
                symbol,
                x: end - BAR.button * (2 - i as i32),
                disc: false,
            }));
        }
        let mut x = BAR.start;
        let place = self.place.clone();
        for (text, id) in steps_of(&place).zip(steps) {
            let width = step_width(text);
            self.children.push(Box::new(PlaceStep {
                id,
                text: text.into(),
                x,
                width,
            }));
            x += width + STEP_SIGN;
        }
        self
    }

    fn field_x(&self) -> i32 {
        let width = niwoe_tokens::FileDialog::DEFAULT.search_width;
        self.window.start(self.width) - GAP - width
    }

    /// The search field in the head at `area`.
    fn field(&self, area: Rect) -> Rect {
        Rect {
            x: area.x + self.field_x(),
            y: area.y + (BAR.height - BAR.button) / 2,
            width: niwoe_tokens::FileDialog::DEFAULT.search_width,
            height: BAR.button,
        }
    }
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
        use crate::glass_kit::{search_field, Field};
        let ink = crate::glass_kit::Ink::new((theme).palette, self.border);
        let field = self.field(area);
        let row = Rect {
            x: area.x + BAR.start,
            width: field.x - area.x - BAR.start - self.way - niwoe_tokens::Spacing::DEFAULT.lg,
            ..field
        };
        paint_place(canvas, row, (&self.place, &self.title), self.linked, &ink);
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

fn steps_of(place: &str) -> impl Iterator<Item = &str> {
    place.split(" · ").filter(|step| !step.is_empty())
}

const FILES: niwoe_tokens::FileDialog = niwoe_tokens::FileDialog::DEFAULT;
const GAP: i32 = niwoe_tokens::Spacing::DEFAULT.sm;
/// The sign after a step, with the space around it.
const STEP_SIGN: i32 = FILES.crumb_icon as i32 + FILES.crumb_pad;
const TEXT: f32 = Typography::DEFAULT.body_size as f32;

/// A step's text and the space up to the sign.
fn step_width(step: &str) -> i32 {
    niwoe_ui::effect::measure_text(step, TEXT).0 + FILES.crumb_pad
}

/// The steps to the page, as the file manager shows a folder's: the last
/// one stands out. Those that are `linked` draw their text themselves.
fn paint_place(
    canvas: &mut PixmapMut<'_>,
    row: Rect,
    (place, title): (&str, &str),
    linked: bool,
    ink: &crate::glass_kit::Ink,
) {
    use niwoe_ui::effect::{paint_strong, truncate_to_fit};
    let sign = FILES.crumb_icon as i32;
    let mut x = row.x;
    for step in steps_of(place) {
        if !linked {
            crate::glass_kit::text_at(canvas, step, x, row, TEXT, ink.dim);
        }
        x += step_width(step);
        let y = row.y + (row.height - sign) / 2;
        crate::glass_kit::draw_symbol(canvas, Symbol::ChevronRight, x, y, sign, ink.dim);
        x += STEP_SIGN;
    }
    let baseline = niwoe_ui::effect::centered_baseline(row, TEXT);
    let title = truncate_to_fit(title, (row.x + row.width - x).max(0), TEXT);
    paint_strong(canvas, &title, x, baseline, TEXT, ink.text);
}

/// Where a widget of the head is: at `x`, as high as the buttons.
fn in_head(x: i32, width: i32) -> WidgetStyle {
    WidgetStyle {
        position: niwoe_ui::Position::Absolute,
        inset: TaffyRect {
            left: ui_length(x as f32),
            top: ui_length(((BAR.height - BAR.button) / 2) as f32),
            ..WidgetStyle::default().inset
        },
        size: UiSize {
            width: ui_length(width as f32),
            height: ui_length(BAR.button as f32),
        },
        ..Default::default()
    }
}

/// A step that leads to what it names; brighter under the pointer.
struct PlaceStep {
    id: &'static str,
    text: Box<str>,
    x: i32,
    width: i32,
}

impl Widget for PlaceStep {
    fn id(&self) -> Option<&'static str> {
        Some(self.id)
    }

    fn style(&self) -> WidgetStyle {
        in_head(self.x, self.width)
    }

    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, state: WidgetState) {
        let p = theme.palette;
        let ink = match state {
            WidgetState::Idle => p.text_dim,
            _ => p.text,
        };
        crate::glass_kit::text_at(canvas, &self.text, area.x, area, TEXT, ink);
    }
}

/// A button of the head, those of the window at the spot they have in
/// every window. Without an id there is nothing to do: it is pale.
struct HeadButton {
    id: &'static str,
    symbol: Symbol,
    x: i32,
    /// One of the window's, round and seen at rest.
    disc: bool,
}

impl Widget for HeadButton {
    fn id(&self) -> Option<&'static str> {
        Some(self.id).filter(|id| !id.is_empty())
    }

    fn style(&self) -> WidgetStyle {
        in_head(self.x, BAR.button)
    }

    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, state: WidgetState) {
        let p = theme.palette;
        let ink = match self.id {
            "" => p.text_disabled(),
            _ => p.text,
        };
        if self.disc {
            let pressed = state == WidgetState::Pressed;
            let fill = WindowBar::disc_fill(p, state != WidgetState::Idle, pressed);
            let inset = (BAR.button - BAR.disc) / 2;
            let disc = Rect {
                x: area.x + inset,
                y: area.y + inset,
                width: BAR.disc,
                height: BAR.disc,
            };
            niwoe_ui::paint_capsule(canvas, disc, fill);
        } else if let Some(color) = crate::glass_kit::state_fill(p, false, state) {
            crate::glass_kit::fill(canvas, area, color, BAR.radius);
        }
        let size = BAR.icon as i32;
        let (x, y) = (
            area.x + (area.width - size) / 2,
            area.y + (area.height - size) / 2,
        );
        crate::glass_kit::draw_symbol(canvas, self.symbol, x, y, size, ink);
    }
}

// ─── Standard-Apps page widgets (draft "Dateidialog", board 08) ─────────────
//
// A category's row (symbol, name over program, origin and chevron, or
// mark!("missing") with a store pill), the open category with its programs, and
// the line below them. Texts are cut while the tree is built; painting
// only draws. Sizes from the Hub's and the store's tokens.

const DEFAULT_APP_ROW_H: i32 = niwoe_tokens::Store::DEFAULT.row_height;
const DEFAULT_APP_ROW_GAP: i32 = niwoe_tokens::Store::DEFAULT.row_gap;
const DEFAULT_APP_COLUMN_GAP: i32 = niwoe_tokens::Store::DEFAULT.item_gap;
const DEFAULT_APP_PAD: i32 = niwoe_tokens::Store::DEFAULT.item_pad;
/// A program in the open category: title over detail.
const DEFAULT_APP_CHOICE_H: i32 =
    niwoe_tokens::Controls::MIN_HEIGHT + niwoe_tokens::Spacing::DEFAULT.xs;
/// The line with the store link and the note.
const DEFAULT_APP_FOOTER_H: i32 = niwoe_tokens::Store::DEFAULT.action_height;
/// The open category's inner padding, top and bottom.
const DEFAULT_APP_PANEL_PAD: i32 = niwoe_tokens::Spacing::DEFAULT.sm;
/// The programs start below the category's name.
const DEFAULT_APP_INDENT: i32 = DEFAULT_APP_PAD + niwoe_tokens::Hub::DEFAULT.icon_box_size;
const DEFAULT_APP_TYPE_MAX: usize = 64;
const DEFAULT_APP_NOTE: &str = mark!("“Open with … Always use” sets this choice too.");

/// Stable `'static` ids `prefix` + index, leaked once per table.
fn default_apps_id(
    table: &'static std::sync::OnceLock<Vec<&'static str>>,
    prefix: &str,
    len: usize,
    index: usize,
) -> Option<&'static str> {
    table
        .get_or_init(|| {
            (0..len)
                .map(|i| Box::leak(format!("{prefix}{i}").into_boxed_str()) as &'static str)
                .collect()
        })
        .get(index)
        .copied()
}

fn default_apps_group_id(index: usize) -> Option<&'static str> {
    static IDS: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    let len = crate::default_apps::DefaultAppCategory::ALL.len();
    default_apps_id(&IDS, crate::widget_action::DEFAULT_APPS_GROUP_PREFIX, len, index)
}

fn default_apps_store_id(index: usize) -> Option<&'static str> {
    static IDS: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    let len = crate::default_apps::DefaultAppCategory::ALL.len();
    default_apps_id(&IDS, crate::widget_action::DEFAULT_APPS_STORE_PREFIX, len, index)
}

fn default_apps_choice_id(index: usize) -> Option<&'static str> {
    static IDS: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    let len = crate::default_apps::MAX_APPS_PER_CATEGORY;
    default_apps_id(&IDS, crate::widget_action::DEFAULT_APPS_CHOICE_PREFIX, len, index)
}

fn default_apps_type_id(index: usize) -> Option<&'static str> {
    static IDS: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    let prefix = crate::widget_action::DEFAULT_APPS_TYPE_PREFIX;
    default_apps_id(&IDS, prefix, DEFAULT_APP_TYPE_MAX, index)
}

/// The soft accent square with a symbol, an app icon or a letter.
fn paint_default_app_mark(
    canvas: &mut PixmapMut<'_>,
    rect: Rect,
    mark: &DefaultAppMark,
    theme: &Theme,
) {
    let h = niwoe_tokens::Hub::DEFAULT;
    let soft = Color {
        a: h.accent_alpha,
        ..theme.palette.accent
    };
    if let Some(path) = rounded_rect_path(rect, h.icon_box_radius) {
        paint_fill(canvas, &path, soft);
    }
    let inner = |side: i32| Rect {
        x: rect.x + (rect.width - side) / 2,
        y: rect.y + (rect.height - side) / 2,
        width: side,
        height: side,
    };
    match mark {
        DefaultAppMark::Image(image, side) => {
            niwoe_ui::effect::paint_image_contain(canvas, image, inner(*side));
        }
        DefaultAppMark::Letter(letter) => {
            let size = Typography::DEFAULT.body_size as f32;
            let w = niwoe_ui::measure_text(letter, size).0;
            default_app_text(canvas, letter, rect.x + (rect.width - w) / 2, rect, size, theme.palette.accent);
        }
    }
}

/// `text` vertically centred in `rect`, starting at `x`.
fn default_app_text(
    canvas: &mut PixmapMut<'_>,
    text: &str,
    x: i32,
    rect: Rect,
    size: f32,
    color: Color,
) {
    let (ascent, descent) = niwoe_ui::ui_line_metrics(size);
    let baseline = (rect.y as f32 + (rect.height as f32 + ascent + descent) / 2.0).round();
    paint_text(canvas, text, x, baseline as i32, size, color);
}

enum DefaultAppMark {
    /// A symbol or an app icon, drawn at this side.
    Image(std::sync::Arc<Pixmap>, i32),
    Letter(Box<str>),
}

impl DefaultAppMark {
    fn symbol(symbol: niwoe_ui::effect::Symbol, color: Color) -> Self {
        let side = niwoe_tokens::Controls::SYMBOL_SIZE;
        match niwoe_ui::effect::symbol_icon(symbol, color, side) {
            Some(image) => Self::Image(image, side as i32),
            None => Self::Letter("·".into()),
        }
    }

    fn program(icon: Option<std::sync::Arc<Pixmap>>, name: &str) -> Self {
        match icon {
            Some(image) => Self::Image(image, niwoe_tokens::Hub::DEFAULT.app_icon_size),
            None => {
                let c = name.chars().find(|c| c.is_alphanumeric()).unwrap_or('?');
                Self::Letter(c.to_uppercase().collect::<String>().into())
            }
        }
    }
}

/// What the right side of a category's row shows.
enum DefaultAppTrailing {
    /// Origin and chevron (down, or up when open).
    Origin {
        label: &'static str,
        chevron: Option<std::sync::Arc<Pixmap>>,
    },
    /// mark!("missing") in the warning colour; the store pill is a child.
    Missing(Option<std::sync::Arc<Pixmap>>),
}

/// A category (or single type): mark, name over program, and the right
/// side. Without fill when it heads its open panel.
struct DefaultAppRow {
    id: Option<&'static str>,
    width: i32,
    filled: bool,
    mark: DefaultAppMark,
    title: Box<str>,
    subtitle: Box<str>,
    trailing: DefaultAppTrailing,
    /// Room of the right side, the store pill included.
    trailing_w: i32,
    children: Vec<Box<dyn Widget>>,
}

impl DefaultAppRow {
    /// Measures the right side and cuts the texts to the room left of it.
    #[allow(clippy::too_many_arguments)] // One row's parts, built in one place.
    fn new(
        id: Option<&'static str>,
        width: i32,
        filled: bool,
        mark: DefaultAppMark,
        title: &str,
        subtitle: &str,
        (mut trailing, fold): (DefaultAppTrailing, bool),
        pill: Option<niwoe_ui::widget::collection::ActionButton>,
    ) -> Self {
        let h = niwoe_tokens::Hub::DEFAULT;
        let s = niwoe_tokens::Spacing::DEFAULT;
        let symbol = niwoe_tokens::Controls::SYMBOL_SIZE as i32;
        let body = Typography::DEFAULT.body_size as f32;
        let caption = Typography::DEFAULT.caption_size as f32;
        let pill_w = pill.as_ref().map_or(0, |p| p.width() + s.md);
        let trailing_w = match &trailing {
            DefaultAppTrailing::Origin { label, .. } => {
                niwoe_ui::measure_text(label, caption).0 + s.md + symbol
            }
            DefaultAppTrailing::Missing(_) => {
                niwoe_ui::measure_text(niwoe_i18n::tr(DEFAULT_APP_MISSING), caption).0 + s.sm + symbol + pill_w
            }
        };
        let mut room = width - DEFAULT_APP_PAD * 2 - h.icon_box_size - s.md * 2 - trailing_w;
        let mut subtitle = std::borrow::Cow::Borrowed(subtitle);
        // Narrow rows keep the names whole: the origin joins the second
        // line ("Firefox · Vorgabe von NIWOE").
        if let DefaultAppTrailing::Origin { label, .. } = &mut trailing {
            if fold && !label.is_empty() {
                subtitle = format!("{subtitle} · {label}").into();
                room += trailing_w - symbol;
                *label = "";
            }
        }
        let trailing_w = match &trailing {
            DefaultAppTrailing::Origin { label: "", .. } => symbol,
            _ => trailing_w,
        };
        Self {
            id,
            width,
            filled,
            mark,
            title: niwoe_ui::truncate_to_fit(title, room, body).into(),
            subtitle: niwoe_ui::truncate_to_fit(&subtitle, room, caption).into(),
            trailing,
            trailing_w,
            children: pill
                .into_iter()
                .map(|p| Box::new(p) as Box<dyn Widget>)
                .collect(),
        }
    }
}

const DEFAULT_APP_MISSING: &str = mark!("missing");

/// Whether rows `width` wide fold the origin into their second line: when
/// one of `titles` would not fit beside the longest origin.
fn default_app_fold<'a>(width: i32, titles: impl IntoIterator<Item = &'a str>) -> bool {
    let h = niwoe_tokens::Hub::DEFAULT;
    let s = niwoe_tokens::Spacing::DEFAULT;
    let caption = Typography::DEFAULT.caption_size as f32;
    let body = Typography::DEFAULT.body_size as f32;
    let origin = [
        crate::default_apps::Origin::User,
        crate::default_apps::Origin::Preset,
        crate::default_apps::Origin::Automatic,
    ]
    .iter()
    .map(|o| niwoe_ui::measure_text(o.label(), caption).0)
    .max()
    .unwrap_or(0);
    let trailing = origin + s.md + niwoe_tokens::Controls::SYMBOL_SIZE as i32;
    let room = width - DEFAULT_APP_PAD * 2 - h.icon_box_size - s.md * 2 - trailing;
    titles
        .into_iter()
        .any(|title| niwoe_ui::measure_text(title, body).0 > room)
}

impl Widget for DefaultAppRow {
    fn id(&self) -> Option<&'static str> {
        self.id
    }
    fn style(&self) -> WidgetStyle {
        WidgetStyle {
            flex_shrink: 0.0,
            justify_content: Some(niwoe_ui::JustifyContent::FlexEnd),
            align_items: Some(niwoe_ui::AlignItems::Center),
            padding: TaffyRect {
                left: ui_length(0.0_f32),
                right: ui_length(DEFAULT_APP_PAD as f32),
                top: ui_length(0.0_f32),
                bottom: ui_length(0.0_f32),
            },
            size: UiSize {
                width: ui_length(self.width as f32),
                height: ui_length(DEFAULT_APP_ROW_H as f32),
            },
            ..Default::default()
        }
    }
    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, state: WidgetState) {
        let h = niwoe_tokens::Hub::DEFAULT;
        let s = niwoe_tokens::Spacing::DEFAULT;
        let p = theme.palette;
        let base = p.surface;
        let fill = match (self.id.is_some(), state) {
            (true, WidgetState::Hovered) => Some(Interaction::DEFAULT.hover(base)),
            (true, WidgetState::Pressed) => Some(Interaction::DEFAULT.pressed(base)),
            _ => self.filled.then_some(base),
        };
        if let Some(color) = fill {
            if let Some(path) = rounded_rect_path(area, h.row_radius) {
                paint_fill(canvas, &path, color);
            }
        }
        let mark = Rect {
            x: area.x + DEFAULT_APP_PAD,
            y: area.y + (area.height - h.icon_box_size) / 2,
            width: h.icon_box_size,
            height: h.icon_box_size,
        };
        paint_default_app_mark(canvas, mark, &self.mark, theme);
        let x = mark.x + mark.width + s.md;
        let right = area.x + area.width - DEFAULT_APP_PAD;
        let text = Rect {
            x,
            y: area.y,
            width: (right - self.trailing_w - s.md - x).max(0),
            height: area.height,
        };
        niwoe_ui::effect::paint_text_pair(canvas, text, &self.title, &self.subtitle, p.text, p.text_dim);
        let symbol = niwoe_tokens::Controls::SYMBOL_SIZE as i32;
        let caption = Typography::DEFAULT.caption_size as f32;
        let icon_at = |x: i32| Rect {
            x,
            y: area.y + (area.height - symbol) / 2,
            width: symbol,
            height: symbol,
        };
        match &self.trailing {
            DefaultAppTrailing::Origin { label, chevron } => {
                if let Some(chevron) = chevron {
                    niwoe_ui::effect::paint_image_contain(canvas, chevron, icon_at(right - symbol));
                }
                let w = niwoe_ui::measure_text(label, caption).0;
                let x = right - symbol - s.md - w;
                default_app_text(canvas, label, x, area, caption, p.text_dim);
            }
            DefaultAppTrailing::Missing(warning) => {
                let mut x = right - self.trailing_w;
                if let Some(warning) = warning {
                    niwoe_ui::effect::paint_image_contain(canvas, warning, icon_at(x));
                }
                x += symbol + s.sm;
                default_app_text(canvas, niwoe_i18n::tr(DEFAULT_APP_MISSING), x, area, caption, p.warning);
            }
        }
    }
    fn children(&self) -> &[Box<dyn Widget>] {
        &self.children
    }
}

/// A program of the open category: mark, name over detail, a check on
/// the current one.
struct DefaultAppChoice {
    id: Option<&'static str>,
    width: i32,
    mark: DefaultAppMark,
    title: Box<str>,
    subtitle: Box<str>,
    check: Option<std::sync::Arc<Pixmap>>,
}

impl Widget for DefaultAppChoice {
    fn id(&self) -> Option<&'static str> {
        self.id
    }
    fn style(&self) -> WidgetStyle {
        WidgetStyle {
            flex_shrink: 0.0,
            margin: TaffyRect {
                left: ui_length(DEFAULT_APP_INDENT as f32),
                right: ui_length(0.0_f32),
                top: ui_length(0.0_f32),
                bottom: ui_length(0.0_f32),
            },
            size: UiSize {
                width: ui_length(self.width as f32),
                height: ui_length(DEFAULT_APP_CHOICE_H as f32),
            },
            ..Default::default()
        }
    }
    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, state: WidgetState) {
        let h = niwoe_tokens::Hub::DEFAULT;
        let s = niwoe_tokens::Spacing::DEFAULT;
        let p = theme.palette;
        let base = if self.check.is_some() {
            Some(Interaction::DEFAULT.selected_tint(p.surface))
        } else {
            None
        };
        let fill = match (self.id.is_some(), state) {
            (true, WidgetState::Hovered) => Some(Interaction::DEFAULT.hover(base.unwrap_or(p.surface))),
            (true, WidgetState::Pressed) => Some(Interaction::DEFAULT.pressed(base.unwrap_or(p.surface))),
            _ => base,
        };
        if let Some(color) = fill {
            if let Some(path) = rounded_rect_path(area, h.icon_box_radius) {
                paint_fill(canvas, &path, color);
            }
        }
        let side = h.icon_box_size - s.xs;
        let mark = Rect {
            x: area.x + s.md,
            y: area.y + (area.height - side) / 2,
            width: side,
            height: side,
        };
        paint_default_app_mark(canvas, mark, &self.mark, theme);
        let symbol = niwoe_tokens::Controls::SYMBOL_SIZE as i32;
        let right = area.x + area.width - s.lg;
        if let Some(check) = &self.check {
            let at = Rect {
                x: right - symbol,
                y: area.y + (area.height - symbol) / 2,
                width: symbol,
                height: symbol,
            };
            niwoe_ui::effect::paint_image_contain(canvas, check, at);
        }
        let x = mark.x + side + s.md;
        let text = Rect {
            x,
            y: area.y,
            width: (right - symbol - s.md - x).max(0),
            height: area.height,
        };
        niwoe_ui::effect::paint_text_pair(canvas, text, &self.title, &self.subtitle, p.text, p.text_dim);
    }
}

/// The open category: its row, its programs and the line below, on one
/// filled panel the width of the page.
struct DefaultAppPanel {
    width: i32,
    height: i32,
    children: Vec<Box<dyn Widget>>,
}

impl Widget for DefaultAppPanel {
    fn style(&self) -> WidgetStyle {
        WidgetStyle {
            flex_shrink: 0.0,
            flex_direction: FlexDirection::Column,
            padding: TaffyRect {
                left: ui_length(0.0_f32),
                right: ui_length(0.0_f32),
                top: ui_length(DEFAULT_APP_PANEL_PAD as f32),
                bottom: ui_length(DEFAULT_APP_PANEL_PAD as f32),
            },
            size: UiSize {
                width: ui_length(self.width as f32),
                height: ui_length(self.height as f32),
            },
            ..Default::default()
        }
    }
    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, _state: WidgetState) {
        if let Some(path) = rounded_rect_path(area, niwoe_tokens::Hub::DEFAULT.row_radius) {
            paint_fill(canvas, &path, theme.palette.surface);
        }
    }
    fn children(&self) -> &[Box<dyn Widget>] {
        &self.children
    }
}

/// Quiet caption text, right-aligned in its room (the note below the
/// programs, the page count).
struct DefaultAppNote {
    width: i32,
    text: Box<str>,
}

impl Widget for DefaultAppNote {
    fn style(&self) -> WidgetStyle {
        WidgetStyle {
            flex_shrink: 0.0,
            size: UiSize {
                width: ui_length(self.width.max(0) as f32),
                height: ui_length(DEFAULT_APP_FOOTER_H as f32),
            },
            ..Default::default()
        }
    }
    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, _state: WidgetState) {
        let caption = Typography::DEFAULT.caption_size as f32;
        let w = niwoe_ui::measure_text(&self.text, caption).0;
        let x = area.x + area.width - w;
        default_app_text(canvas, &self.text, x, area, caption, theme.palette.text_dim);
    }
}

fn default_apps_button(
    id: &'static str,
    label: &str,
    width: i32,
    disabled: bool,
) -> Box<dyn Widget> {
    Box::new(SettingsControl {
        id: Some(id),
        label: label.into(),
        width,
        disabled,
        selected: false,
        kind: niwoe_ui::widget::ComponentKind::Button,
    })
}

fn default_apps_navigation(
    width: i32,
    page: usize,
    pages: usize,
    label: String,
) -> Box<dyn Widget> {
    let c = SETTINGS_CHROME;
    Box::new(Container::row(
        c.option_gap,
        vec![
            default_apps_button(
                "default-apps-previous",
                t!("Previous"),
                c.wallpaper_control_width,
                page == 0,
            ),
            default_apps_button(
                "default-apps-next",
                t!("Next"),
                c.wallpaper_control_width,
                page + 1 >= pages,
            ),
            Box::new(SettingsPageLabel {
                label: t!("Page {page} of {pages} · {label}", page = page + 1, pages = pages, label = label),
                width: (width - c.wallpaper_control_width * 2 - c.option_gap * 2).max(0),
            }),
        ],
    ))
}

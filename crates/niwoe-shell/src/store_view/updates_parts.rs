//! Parts of the page "Aktualisierungen" the other store pages do not have:
//! the head's title over its line, a quiet notice with a symbol, and the
//! newest lines of the log. Texts are cut when the tree is built.
use super::S;
use niwoe_tokens::{Controls, Hub, Spacing, Typography};
use niwoe_ui::effect::{paint_image_contain, truncate_to_fit};
use niwoe_ui::{
    style::Color, ui_length, widget::Widget, Rect, Theme, UiSize, WidgetState, WidgetStyle,
};
use std::sync::Arc;
use tiny_skia::{Pixmap, PixmapMut};

const CAPTION: f32 = Typography::DEFAULT.caption_size as f32;
const BODY: f32 = Typography::DEFAULT.body_size as f32;
const TITLE: f32 = Typography::DEFAULT.title_size as f32;
const SP: Spacing = Spacing::DEFAULT;

fn size(width: i32, height: i32) -> WidgetStyle {
    WidgetStyle {
        flex_shrink: 0.0,
        size: UiSize {
            width: ui_length(width.max(0) as f32),
            height: ui_length(height.max(0) as f32),
        },
        ..Default::default()
    }
}

/// "4 Aktualisierungen" over "Zuletzt geprüft: 14:02".
pub(super) struct HeadTitle {
    title: Box<str>,
    line: Box<str>,
    width: i32,
}

impl HeadTitle {
    pub(super) fn new(title: &str, line: &str, width: i32) -> Self {
        Self {
            title: truncate_to_fit(title, width, TITLE).into(),
            line: truncate_to_fit(line, width, CAPTION + 1.0).into(),
            width,
        }
    }
}

impl Widget for HeadTitle {
    fn style(&self) -> WidgetStyle {
        size(self.width, S.main_action_height)
    }
    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, _: WidgetState) {
        let p = theme.palette;
        let top = Rect {
            height: area.height * 3 / 5,
            ..area
        };
        crate::glass_kit::text_at(canvas, &self.title, area.x, top, TITLE, p.text);
        let bottom = Rect {
            y: top.y + top.height,
            height: area.height - top.height,
            ..area
        };
        crate::glass_kit::text_at(
            canvas,
            &self.line,
            area.x,
            bottom,
            CAPTION + 1.0,
            p.text_dim,
        );
    }
}

/// A quiet surface with a symbol and one or two lines ("Vor dem Update
/// legt NIWOE einen Snapshot an", a result and its detail).
pub(super) struct Notice {
    symbol: Option<Arc<Pixmap>>,
    title: Box<str>,
    detail: Box<str>,
    width: i32,
    height: i32,
}

impl Notice {
    pub(super) fn new(symbol: Option<Arc<Pixmap>>, title: &str, detail: &str, width: i32) -> Self {
        let room = width - S.item_pad * 2 - Controls::SYMBOL_SIZE as i32 - SP.md;
        let two = !detail.is_empty();
        Self {
            symbol,
            title: truncate_to_fit(title, room, BODY).into(),
            detail: truncate_to_fit(detail, room, CAPTION + 1.0).into(),
            width,
            height: if two {
                S.row_height
            } else {
                Controls::FORM_HEIGHT
            },
        }
    }
}

impl Notice {
    pub(super) fn height(&self) -> i32 {
        self.height
    }
}

impl Widget for Notice {
    fn style(&self) -> WidgetStyle {
        size(self.width, self.height)
    }
    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, _: WidgetState) {
        let p = theme.palette;
        crate::glass_kit::fill(canvas, area, p.surface, Hub::DEFAULT.row_radius);
        let side = Controls::SYMBOL_SIZE as i32;
        let mut x = area.x + S.item_pad;
        if let Some(symbol) = &self.symbol {
            paint_image_contain(
                canvas,
                symbol,
                Rect {
                    x,
                    y: area.y + (area.height - side) / 2,
                    width: side,
                    height: side,
                },
            );
            x += side + SP.md;
        }
        if self.detail.is_empty() {
            crate::glass_kit::text_at(canvas, &self.title, x, area, BODY - 1.0, p.text);
            return;
        }
        let half = |n: i32| Rect {
            y: area.y + SP.sm + n * (area.height - 2 * SP.sm) / 2,
            height: (area.height - 2 * SP.sm) / 2,
            ..area
        };
        crate::glass_kit::text_at(canvas, &self.title, x, half(0), BODY, p.text);
        crate::glass_kit::text_at(canvas, &self.detail, x, half(1), CAPTION + 1.0, p.text_dim);
    }
}

/// The newest lines of the service's log in a quiet box.
pub(super) struct LogLines {
    lines: Vec<String>,
    width: i32,
    height: i32,
}

fn log_line_height() -> i32 {
    CAPTION as i32 + SP.sm
}

impl LogLines {
    pub(super) fn new<'a>(
        log: impl DoubleEndedIterator<Item = &'a String>,
        width: i32,
        height: i32,
    ) -> Self {
        let fit = ((height - SP.md * 2) / log_line_height()).max(1) as usize;
        let mut lines: Vec<String> = log
            .rev()
            .take(fit)
            .map(|line| truncate_to_fit(line, width - S.item_pad * 2, CAPTION))
            .collect();
        lines.reverse();
        Self {
            lines,
            width,
            height,
        }
    }
}

impl Widget for LogLines {
    fn style(&self) -> WidgetStyle {
        size(self.width, self.height)
    }
    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, _: WidgetState) {
        let p = theme.palette;
        crate::glass_kit::fill(canvas, area, p.surface, Hub::DEFAULT.row_radius);
        let mut y = area.y + SP.md;
        for line in &self.lines {
            if y + log_line_height() > area.y + area.height - SP.sm {
                break;
            }
            let row = Rect {
                y,
                height: log_line_height(),
                ..area
            };
            crate::glass_kit::text_at(canvas, line, area.x + S.item_pad, row, CAPTION, p.text_dim);
            y += log_line_height();
        }
    }
}

/// A status colour for a symbol.
pub(super) fn tone_color(theme: &Theme, warn: bool) -> Color {
    if warn {
        theme.palette.warning
    } else {
        theme.palette.text_dim
    }
}

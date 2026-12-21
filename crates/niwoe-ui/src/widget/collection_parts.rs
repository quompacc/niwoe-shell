//! The smaller parts of [`super`]: bar, caps heading, text line, fact box,
//! grid and pager.
use super::{fill, text_in, ActionButton, Container, Widget, BODY, CAPTION, GAP, H, S};
use crate::effect::truncate_to_fit;
use crate::{ui_length, Rect, Theme, UiSize, WidgetState, WidgetStyle};
use niwoe_tokens::{Controls, Spacing};
use tiny_skia::PixmapMut;

pub(super) fn paint_progress(canvas: &mut PixmapMut<'_>, bar: Rect, fraction: f32, theme: &Theme) {
    let p = theme.palette;
    let radius = bar.height / 2;
    fill(canvas, bar, p.border_control(), radius);
    let done = Rect {
        width: (bar.width as f32 * fraction.clamp(0.0, 1.0)).round() as i32,
        ..bar
    };
    if done.width > 0 {
        fill(canvas, done, p.accent, radius);
    }
}

/// A thin bar: the track in the control border colour, the done part in
/// the accent.
pub struct ProgressBar {
    pub fraction: f32,
    pub width: i32,
}

impl Widget for ProgressBar {
    fn style(&self) -> WidgetStyle {
        WidgetStyle {
            flex_shrink: 0.0,
            size: UiSize {
                width: ui_length(self.width as f32),
                height: ui_length(Controls::TRACK_HEIGHT as f32),
            },
            ..Default::default()
        }
    }
    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, _: WidgetState) {
        paint_progress(canvas, area, self.fraction, theme);
    }
}

/// A section's heading in small capitals, dim.
pub struct SectionLabel {
    text: Box<str>,
    width: i32,
}

impl SectionLabel {
    pub fn new(text: &str, width: i32) -> Self {
        Self {
            text: text.to_uppercase().into(),
            width,
        }
    }
}

impl Widget for SectionLabel {
    fn style(&self) -> WidgetStyle {
        WidgetStyle {
            flex_shrink: 0.0,
            size: UiSize {
                width: ui_length(self.width as f32),
                height: ui_length(S.label_height as f32),
            },
            ..Default::default()
        }
    }
    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, _: WidgetState) {
        text_in(
            canvas,
            &self.text,
            area.x,
            area,
            CAPTION,
            theme.palette.text_dim,
        );
    }
}

/// A line of text: dim or plain, body or caption size, cut to its width.
pub struct TextLine {
    text: Box<str>,
    width: i32,
    size: f32,
    dim: bool,
}

impl TextLine {
    pub fn new(text: &str, width: i32, caption: bool, dim: bool) -> Self {
        let size = if caption { CAPTION } else { BODY };
        Self {
            text: truncate_to_fit(text, width, size).into(),
            width,
            size,
            dim,
        }
    }
}

impl Widget for TextLine {
    fn style(&self) -> WidgetStyle {
        WidgetStyle {
            flex_shrink: 0.0,
            size: UiSize {
                width: ui_length(self.width as f32),
                height: ui_length(self.size + Spacing::DEFAULT.md as f32),
            },
            ..Default::default()
        }
    }
    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, _: WidgetState) {
        let p = theme.palette;
        let color = if self.dim { p.text_dim } else { p.text };
        text_in(canvas, &self.text, area.x, area, self.size, color);
    }
}

/// A small box with a label above a value ("Version", "1.2_1").
pub struct Fact {
    label: &'static str,
    value: Box<str>,
    width: i32,
}

impl Fact {
    pub fn new(label: &'static str, value: &str, width: i32) -> Self {
        Self {
            label,
            value: truncate_to_fit(value, width - S.item_pad * 2, BODY).into(),
            width,
        }
    }
}

impl Widget for Fact {
    fn style(&self) -> WidgetStyle {
        WidgetStyle {
            flex_shrink: 0.0,
            size: UiSize {
                width: ui_length(self.width as f32),
                height: ui_length(S.fact_height as f32),
            },
            ..Default::default()
        }
    }
    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, _: WidgetState) {
        fill(canvas, area, theme.palette.surface, H.row_radius);
        let inner = Rect {
            x: area.x + S.item_pad,
            width: area.width - S.item_pad * 2,
            ..area
        };
        let label = Rect {
            y: area.y + Spacing::DEFAULT.sm,
            height: CAPTION as i32 + Spacing::DEFAULT.sm,
            ..inner
        };
        let value = Rect {
            y: label.y + label.height,
            height: BODY as i32 + Spacing::DEFAULT.md,
            ..inner
        };
        text_in(
            canvas,
            self.label,
            inner.x,
            label,
            CAPTION,
            theme.palette.text_dim,
        );
        text_in(
            canvas,
            &self.value,
            inner.x,
            value,
            BODY,
            theme.palette.text,
        );
    }
}

/// Items in rows of `columns`, `gap` apart; the last row may be short.
pub fn grid(columns: usize, gap: i32, row_gap: i32, items: Vec<Box<dyn Widget>>) -> Container {
    let mut rows: Vec<Box<dyn Widget>> = Vec::new();
    let mut items = items.into_iter().peekable();
    while items.peek().is_some() {
        let row: Vec<Box<dyn Widget>> = items.by_ref().take(columns.max(1)).collect();
        rows.push(Box::new(Container::row(gap, row)));
    }
    Container::column(row_gap, rows)
}

/// Width of one of `columns` cells across `width`, `gap` apart.
pub fn cell_width(width: i32, columns: i32, gap: i32) -> i32 {
    (width - gap * (columns - 1).max(0)) / columns.max(1)
}

/// "Zurück", "Weiter" and "Seite 2 von 3" for a list in pages; nothing
/// when everything fits on one.
pub fn pager(
    width: i32,
    page: usize,
    pages: usize,
    (previous, next): (&'static str, &'static str),
) -> Option<Container> {
    if pages <= 1 {
        return None;
    }
    let page = page.min(pages - 1);
    let back = ActionButton::new((page > 0).then_some(previous), "‹ Zurück", false);
    let on = ActionButton::new((page + 1 < pages).then_some(next), "Weiter ›", false);
    let used = back.width() + on.width() + GAP * 2;
    let label = TextLine::new(
        &format!("Seite {} von {}", page + 1, pages),
        (width - used).max(0),
        true,
        true,
    );
    Some(Container::new(
        WidgetStyle {
            flex_direction: crate::FlexDirection::Row,
            align_items: Some(crate::AlignItems::Center),
            gap: UiSize {
                width: ui_length(GAP as f32),
                height: ui_length(0.0_f32),
            },
            ..Default::default()
        },
        vec![Box::new(back), Box::new(on), Box::new(label)],
    ))
}

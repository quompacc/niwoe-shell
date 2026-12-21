//! Longer text in [`super`]: a description wrapped into lines (paragraphs
//! and bullet points) and a quiet list of facts with a label and a value.
//!
//! Wrapping measures every word and is done once by the caller
//! ([`wrap_paragraphs`]); the block only draws the lines it is given.
use super::{fill, text_in, Widget, BODY, CAPTION, H, S};
use crate::effect::{measure_text, truncate_to_fit};
use crate::{ui_length, FlexDirection, Rect, TaffyRect, Theme, UiSize, WidgetState, WidgetStyle};
use niwoe_tokens::Spacing;
use std::sync::Arc;
use tiny_skia::PixmapMut;

/// The mark of a bullet point and the room it takes.
const BULLET: &str = "•";

/// One line of a wrapped description.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrappedLine {
    pub text: Box<str>,
    /// The first line of a bullet point: the mark is drawn before it.
    pub bullet: bool,
    /// A line of a bullet point: indented past the mark.
    pub indent: bool,
    /// The first line of a paragraph after another one: room above it.
    pub gap_before: bool,
}

fn bullet_indent() -> i32 {
    measure_text(BULLET, BODY).0 + Spacing::DEFAULT.sm
}

/// Height of one line, and of `lines` drawn from the top.
fn line_height() -> i32 {
    BODY as i32 + S.line_gap
}

/// Wraps paragraphs (`(is_bullet, text)`) at word boundaries to `width`;
/// a word wider than the line is cut with "…".
pub fn wrap_paragraphs<'a>(
    paragraphs: impl IntoIterator<Item = (bool, &'a str)>,
    width: i32,
) -> Vec<WrappedLine> {
    let mut out = Vec::new();
    for (bullet, text) in paragraphs {
        let room = if bullet {
            width - bullet_indent()
        } else {
            width
        };
        let first = out.len();
        let mut line = String::new();
        let push = |line: &mut String, out: &mut Vec<WrappedLine>| {
            let first_of_paragraph = out.len() == first;
            out.push(WrappedLine {
                text: truncate_to_fit(line, room, BODY).into(),
                bullet: bullet && first_of_paragraph,
                indent: bullet,
                gap_before: first_of_paragraph && first > 0,
            });
            line.clear();
        };
        for word in text.split_whitespace() {
            let before = line.len();
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
            if before > 0 && measure_text(&line, BODY).0 > room {
                line.truncate(before);
                push(&mut line, &mut out);
                line.push_str(word);
            }
        }
        if !line.is_empty() {
            push(&mut line, &mut out);
        }
    }
    out
}

/// The height `lines` take when drawn.
pub fn lines_height(lines: &[WrappedLine]) -> i32 {
    lines
        .iter()
        .map(|l| line_height() + if l.gap_before { S.paragraph_gap } else { 0 })
        .sum()
}

/// Wrapped lines, as many as fit into a height; when some are left out,
/// the last shown one ends with "…".
pub struct TextBlock {
    lines: Arc<[WrappedLine]>,
    shown: usize,
    last: Option<Box<str>>,
    width: i32,
    height: i32,
}

impl TextBlock {
    pub fn new(lines: Arc<[WrappedLine]>, width: i32, max_height: i32) -> Self {
        let mut shown = 0;
        let mut height = 0;
        for line in lines.iter() {
            let h = line_height() + if line.gap_before { S.paragraph_gap } else { 0 };
            if height + h > max_height {
                break;
            }
            height += h;
            shown += 1;
        }
        let last = (shown < lines.len() && shown > 0).then(|| {
            let line = &lines[shown - 1];
            let room = width - if line.indent { bullet_indent() } else { 0 };
            truncate_to_fit(&format!("{} …", line.text), room, BODY).into()
        });
        Self {
            lines,
            shown,
            last,
            width,
            height,
        }
    }

    /// The height of what is shown.
    pub fn height(&self) -> i32 {
        self.height
    }
}

impl Widget for TextBlock {
    fn style(&self) -> WidgetStyle {
        WidgetStyle {
            flex_shrink: 0.0,
            size: UiSize {
                width: ui_length(self.width as f32),
                height: ui_length(self.height as f32),
            },
            ..Default::default()
        }
    }
    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, _: WidgetState) {
        let p = theme.palette;
        let indent = bullet_indent();
        let mut y = area.y;
        for (i, line) in self.lines[..self.shown].iter().enumerate() {
            if line.gap_before {
                y += S.paragraph_gap;
            }
            let row = Rect {
                y,
                height: line_height(),
                ..area
            };
            if line.bullet {
                text_in(canvas, BULLET, area.x, row, BODY, p.text_dim);
            }
            let x = area.x + if line.indent { indent } else { 0 };
            let text = match &self.last {
                Some(last) if i + 1 == self.shown => last,
                _ => &line.text,
            };
            text_in(canvas, text, x, row, BODY, p.text);
            y += line_height();
        }
    }
}

/// Facts in a quiet card: a dim label on the left and its value on the
/// right, one per row; below them an optional child (a link).
pub struct FactList {
    rows: Vec<(&'static str, Box<str>)>,
    width: i32,
    children: Vec<Box<dyn Widget>>,
}

impl FactList {
    pub fn new(
        rows: Vec<(&'static str, String)>,
        width: i32,
        link: Option<Box<dyn Widget>>,
    ) -> Self {
        let label_w = rows
            .iter()
            .map(|(label, _)| measure_text(label, CAPTION).0)
            .max()
            .unwrap_or(0);
        let room = width - S.item_pad * 2 - label_w - Spacing::DEFAULT.md;
        Self {
            rows: rows
                .into_iter()
                .map(|(label, value)| (label, truncate_to_fit(&value, room, BODY).into()))
                .collect(),
            width,
            children: link.into_iter().collect(),
        }
    }

    /// The height of the card with its rows and child.
    pub fn height(&self) -> i32 {
        let link = if self.children.is_empty() {
            0
        } else {
            S.action_height + Spacing::DEFAULT.sm
        };
        S.item_pad + self.rows.len() as i32 * S.fact_row_height + link
    }
}

impl Widget for FactList {
    fn style(&self) -> WidgetStyle {
        let pad = ui_length(S.item_pad as f32);
        WidgetStyle {
            flex_shrink: 0.0,
            flex_direction: FlexDirection::Column,
            justify_content: Some(crate::JustifyContent::FlexEnd),
            padding: TaffyRect {
                // The link's text lines up with the labels.
                left: ui_length((S.item_pad - S.action_pad) as f32),
                right: pad,
                top: pad,
                bottom: ui_length((S.item_pad / 2) as f32),
            },
            size: UiSize {
                width: ui_length(self.width as f32),
                height: ui_length(self.height() as f32),
            },
            ..Default::default()
        }
    }
    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, _: WidgetState) {
        let p = theme.palette;
        fill(canvas, area, p.surface, H.row_radius);
        let x = area.x + S.item_pad;
        let right = area.x + area.width - S.item_pad;
        for (i, (label, value)) in self.rows.iter().enumerate() {
            let row = Rect {
                x,
                y: area.y + S.item_pad / 2 + i as i32 * S.fact_row_height,
                width: right - x,
                height: S.fact_row_height,
            };
            text_in(canvas, label, x, row, CAPTION, p.text_dim);
            let w = measure_text(value, BODY).0;
            text_in(canvas, value, right - w, row, BODY, p.text);
            if i + 1 < self.rows.len() {
                let line = Rect {
                    y: row.y + row.height,
                    height: 1,
                    ..row
                };
                fill(canvas, line, p.border, 0);
            }
        }
    }
    fn children(&self) -> &[Box<dyn Widget>] {
        &self.children
    }
}

//! Settings as rows: name and explanation on the left, one control at the
//! right edge. Cards of rows stand in a `ScrollArea` (`form_scroll.rs`).

use std::borrow::Cow;

use niwoe_tokens::{Color, Control, Controls, Form, Interaction, Typography};
use tiny_skia::PixmapMut;

use super::form_list::ListOption;
use super::Widget;
use crate::effect::{
    measure_text, paint_button_ground, paint_capsule, paint_capsule_edge, paint_edge, paint_fill,
    paint_icon, paint_text, rounded_rect_path,
};
use crate::effect::{paint_text_pair, truncate_to_fit, ui_line_metrics};
use crate::{ui_length, FlexDirection, Position, Rect, TaffyRect, Theme, UiSize};
use crate::{WidgetState, WidgetStyle};

const F: Form = Form::DEFAULT;

pub(super) fn sized(width: i32, height: i32) -> WidgetStyle {
    WidgetStyle {
        flex_shrink: 0.0,
        size: UiSize {
            width: ui_length(width as f32),
            height: ui_length(height as f32),
        },
        ..Default::default()
    }
}

pub(super) fn placed(x: i32, y: i32, width: i32, height: i32) -> WidgetStyle {
    WidgetStyle {
        position: Position::Absolute,
        inset: TaffyRect {
            left: ui_length(x as f32),
            top: ui_length(y as f32),
            ..WidgetStyle::default().inset
        },
        ..sized(width, height)
    }
}

pub(super) fn fill(canvas: &mut PixmapMut<'_>, area: Rect, color: Color, radius: i32) {
    if let Some(path) = rounded_rect_path(area, radius) {
        paint_fill(canvas, &path, color);
    }
}

pub(super) fn under_pointer(base: Color, state: WidgetState) -> Color {
    match state {
        WidgetState::Idle => base,
        WidgetState::Hovered => Interaction::DEFAULT.hover(base),
        WidgetState::Pressed => Interaction::DEFAULT.pressed(base),
    }
}

/// The fill of a control in `state`.
pub(super) fn control_fill(skin: Control, state: WidgetState) -> Color {
    match state {
        WidgetState::Idle => skin.rest,
        WidgetState::Hovered => skin.hover,
        WidgetState::Pressed => skin.pressed,
    }
}

/// One line, centred between top and bottom; `align` 0.0 starts at the
/// left edge, 0.5 centres, 1.0 ends at the right one.
pub(super) fn line(canvas: &mut PixmapMut<'_>, text: &str, area: Rect, align: f32, color: Color) {
    let size = Typography::DEFAULT.body_size as f32;
    let (ascent, descent) = ui_line_metrics(size);
    let free = (area.width - measure_text(text, size).0).max(0);
    paint_text(
        canvas,
        text,
        area.x + (free as f32 * align).round() as i32,
        area.y + ((area.height as f32 + ascent + descent) / 2.0).round() as i32,
        size,
        color,
    );
}

/// On or off. A click asks for the other state by its id.
pub struct Switch {
    pub on: bool,
    /// The actions that turn it on and off.
    pub ids: [&'static str; 2],
}

impl Widget for Switch {
    fn id(&self) -> Option<&'static str> {
        Some(self.ids[usize::from(self.on)])
    }

    fn style(&self) -> WidgetStyle {
        sized(F.switch_width, F.switch_height)
    }

    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, state: WidgetState) {
        let p = theme.palette;
        let (track, knob) = if self.on {
            (p.accent, p.on_accent())
        } else {
            (p.control().groove, p.text_dim)
        };
        paint_capsule(canvas, area, under_pointer(track, state));
        if !self.on {
            paint_capsule_edge(canvas, area, p.text_dim, Controls::BORDER as f32);
        }
        let side = area.height - F.switch_inset * 2;
        let knob_area = Rect {
            x: if self.on {
                area.x + area.width - F.switch_inset - side
            } else {
                area.x + F.switch_inset
            },
            y: area.y + F.switch_inset,
            width: side,
            height: side,
        };
        paint_capsule(canvas, knob_area, knob);
    }
}

/// A choice of a [`Segments`] bar.
struct Segment {
    id: &'static str,
    label: Box<str>,
    selected: bool,
    area: Rect,
}

/// Two to four choices side by side, one of them chosen.
pub struct Segments {
    children: Vec<Box<dyn Widget>>,
}

impl Segments {
    pub fn new<'a>(choices: impl IntoIterator<Item = (&'static str, &'a str, bool)>) -> Self {
        let choices: Vec<_> = choices.into_iter().collect();
        let count = choices.len().max(1) as i32;
        let inner = F.segments_width - F.segments_inset * 2;
        let children = choices
            .into_iter()
            .zip(0..)
            .map(|((id, label, selected), i)| {
                let (left, right) = (inner * i / count, inner * (i + 1) / count);
                Box::new(Segment {
                    id,
                    label: truncate_to_fit(
                        label,
                        right - left - F.segments_inset * 2,
                        Typography::DEFAULT.body_size as f32,
                    )
                    .into(),
                    selected,
                    area: Rect {
                        x: F.segments_inset + left,
                        y: F.segments_inset,
                        width: right - left,
                        height: F.segments_height - F.segments_inset * 2,
                    },
                }) as Box<dyn Widget>
            })
            .collect();
        Self { children }
    }
}

impl Widget for Segments {
    fn style(&self) -> WidgetStyle {
        sized(F.segments_width, F.segments_height)
    }

    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, _: WidgetState) {
        fill(
            canvas,
            area,
            theme.palette.control().groove,
            theme.radius.md,
        );
    }

    fn children(&self) -> &[Box<dyn Widget>] {
        &self.children
    }
}

impl Widget for Segment {
    fn id(&self) -> Option<&'static str> {
        Some(self.id)
    }

    fn style(&self) -> WidgetStyle {
        placed(self.area.x, self.area.y, self.area.width, self.area.height)
    }

    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, state: WidgetState) {
        let p = theme.palette;
        let radius = theme.radius.md - F.segments_inset;
        if self.selected {
            // Raised out of the groove, so not told by the tint alone.
            let skin = p.control();
            paint_button_ground(canvas, area, radius, control_fill(skin, state), skin.rim);
        } else if state != WidgetState::Idle {
            fill(
                canvas,
                area,
                under_pointer(p.surface_raised(), state),
                radius,
            );
        }
        let ink = if self.selected { p.text } else { p.text_dim };
        line(canvas, &self.label, area, 0.5, ink);
    }
}

/// Something that happens, as opposed to something that is set.
pub struct FormButton {
    pub id: Option<&'static str>,
    pub label: Cow<'static, str>,
    /// The one that matters most on its page.
    pub primary: bool,
}

impl Widget for FormButton {
    fn id(&self) -> Option<&'static str> {
        self.id
    }

    fn style(&self) -> WidgetStyle {
        sized(F.control_width, F.segments_height)
    }

    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, state: WidgetState) {
        let p = theme.palette;
        let skin = p.control();
        let (ground, rim, ink) = match (self.id, self.primary) {
            // Nothing to press: no rim either.
            (None, _) => (skin.groove, skin.groove, p.text_disabled()),
            (_, true) => (under_pointer(p.accent, state), skin.main_rim, p.on_accent()),
            (_, false) => (control_fill(skin, state), skin.rim, p.text),
        };
        paint_button_ground(canvas, area, theme.radius.md, ground, rim);
        line(canvas, &self.label, area, 0.5, ink);
    }
}

/// A plain value, for facts that cannot be changed here.
pub struct FormValue(Box<str>);

impl FormValue {
    pub fn new(value: &str) -> Self {
        let size = Typography::DEFAULT.body_size as f32;
        Self(truncate_to_fit(value, F.segments_width, size).into())
    }
}

impl Widget for FormValue {
    fn style(&self) -> WidgetStyle {
        sized(F.segments_width, F.segments_height)
    }

    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, _: WidgetState) {
        line(canvas, &self.0, area, 1.0, theme.palette.text_dim);
    }
}

/// A setting: what it is, and the control for it.
pub struct FormRow {
    title: Box<str>,
    note: Cow<'static, str>,
    width: i32,
    height: i32,
    text_width: i32,
    icon: Option<std::sync::Arc<tiny_skia::Pixmap>>,
    /// Below another row of its card: a line between them.
    follows: bool,
    children: Vec<Box<dyn Widget>>,
}

impl FormRow {
    pub fn new(
        title: impl Into<Box<str>>,
        note: impl Into<Cow<'static, str>>,
        control: Option<Box<dyn Widget>>,
    ) -> Self {
        Self {
            title: title.into(),
            note: note.into(),
            width: 0,
            height: F.row_height,
            text_width: 0,
            icon: None,
            follows: false,
            children: control.into_iter().collect(),
        }
    }

    /// With an icon before the text.
    pub fn with_icon(mut self, icon: Option<std::sync::Arc<tiny_skia::Pixmap>>) -> Self {
        self.icon = icon;
        self
    }

    /// Room the icon takes from the text.
    fn icon_room(&self) -> i32 {
        let side = Controls::SYMBOL_SIZE as i32;
        self.icon.as_ref().map_or(0, |_| side + F.list_pad)
    }

    /// The choices of an open list, below the row that opens it.
    pub fn list(options: impl IntoIterator<Item = ListOption>) -> Self {
        let options: Vec<_> = options
            .into_iter()
            .map(|option| Box::new(option) as Box<dyn Widget>)
            .collect();
        let height = options.len() as i32 * F.option_height + F.list_pad;
        let column = super::Container::column(0, options);
        Self {
            height,
            ..Self::new("", "", Some(Box::new(column)))
        }
    }

    fn fitted(mut self, width: i32, follows: bool) -> Self {
        // A control says its size in its style, as a length.
        let control = self.children.first().map_or(0, |control| {
            let width = control.style().size.width;
            width.into_option().map_or(0, |width| width as i32) + F.row_pad
        });
        self.width = width;
        self.text_width = width - F.row_pad * 2 - control - self.icon_room();
        self.follows = follows && !self.title.is_empty();
        self
    }

    /// The whole explanation is readable, in the width it has.
    pub fn note_fits(&self) -> bool {
        let size = Typography::DEFAULT.caption_size as f32;
        measure_text(&self.note, size).0 <= self.text_width
    }
}

impl Widget for FormRow {
    fn style(&self) -> WidgetStyle {
        WidgetStyle {
            align_items: Some(if self.height == F.row_height {
                crate::AlignItems::Center
            } else {
                crate::AlignItems::FlexStart
            }),
            justify_content: Some(crate::JustifyContent::FlexEnd),
            padding: TaffyRect {
                left: ui_length(F.row_pad as f32),
                right: ui_length(F.row_pad as f32),
                top: ui_length(0.0_f32),
                bottom: ui_length(0.0_f32),
            },
            ..sized(self.width, self.height)
        }
    }

    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, _: WidgetState) {
        let p = theme.palette;
        if self.follows {
            let height = Controls::BORDER;
            fill(canvas, Rect { height, ..area }, p.border_subtle(), 0);
        }
        let start = Rect {
            x: area.x + F.row_pad,
            width: Controls::SYMBOL_SIZE as i32,
            ..area
        };
        if let Some(icon) = &self.icon {
            paint_icon(canvas, icon, start, Controls::SYMBOL_SIZE);
        }
        let text = Rect {
            x: start.x + self.icon_room(),
            width: self.text_width,
            ..area
        };
        if self.note.is_empty() {
            let size = Typography::DEFAULT.body_size as f32;
            let title = truncate_to_fit(&self.title, text.width, size);
            line(canvas, &title, text, 0.0, p.text);
        } else {
            paint_text_pair(canvas, text, &self.title, &self.note, p.text, p.text_dim);
        }
    }

    fn children(&self) -> &[Box<dyn Widget>] {
        &self.children
    }
}

/// Rows that belong together, with a heading above when there are several
/// such groups on a page.
pub struct FormCard {
    heading: Cow<'static, str>,
    width: i32,
    height: i32,
    children: Vec<Box<dyn Widget>>,
}

impl FormCard {
    pub fn new(
        heading: impl Into<Cow<'static, str>>,
        rows: impl IntoIterator<Item = FormRow>,
        width: i32,
    ) -> Self {
        let mut height = 0;
        let children = rows
            .into_iter()
            .enumerate()
            .map(|(i, row)| {
                height += row.height;
                Box::new(row.fitted(width, i > 0)) as Box<dyn Widget>
            })
            .collect();
        Self::holding(heading, children, height, width)
    }

    /// The card with a `picture`, `height` tall, above its rows.
    pub fn below(mut self, picture: Box<dyn Widget>, height: i32) -> Self {
        self.children.insert(0, picture);
        self.height += height;
        self
    }

    /// The card with a `picture`, `height` tall, under its rows.
    pub fn above(mut self, picture: Box<dyn Widget>, height: i32) -> Self {
        self.children.push(picture);
        self.height += height;
        self
    }

    /// A card with something else than rows, `height` tall.
    pub fn holding(
        heading: impl Into<Cow<'static, str>>,
        children: Vec<Box<dyn Widget>>,
        height: i32,
        width: i32,
    ) -> Self {
        let heading = heading.into();
        let top = if heading.is_empty() {
            0
        } else {
            F.heading_height
        };
        Self {
            height: top + height,
            heading,
            width,
            children,
        }
    }

    /// A card of `items` in `columns`, each `item_height` tall.
    pub fn grid(
        heading: impl Into<Cow<'static, str>>,
        items: Vec<Box<dyn Widget>>,
        (columns, item_height): (usize, i32),
        gap: i32,
        width: i32,
    ) -> Self {
        let lines = items.len().div_ceil(columns) as i32;
        let mut rows: Vec<Box<dyn Widget>> = Vec::new();
        let mut items = items.into_iter().peekable();
        while items.peek().is_some() {
            let line = items.by_ref().take(columns).collect();
            rows.push(Box::new(super::Container::row(gap, line)));
        }
        let height = lines * item_height + (lines + 1) * gap;
        let inner = super::Container::new(
            WidgetStyle {
                flex_direction: FlexDirection::Column,
                gap: UiSize {
                    width: ui_length(0.0_f32),
                    height: ui_length(gap as f32),
                },
                padding: TaffyRect {
                    left: ui_length(gap as f32),
                    right: ui_length(gap as f32),
                    top: ui_length(gap as f32),
                    bottom: ui_length(gap as f32),
                },
                ..sized(width, height)
            },
            rows,
        );
        Self::holding(heading, vec![Box::new(inner)], height, width)
    }

    pub fn height(&self) -> i32 {
        self.height
    }

    fn top(&self) -> i32 {
        if self.heading.is_empty() {
            0
        } else {
            F.heading_height
        }
    }
}

impl Widget for FormCard {
    fn style(&self) -> WidgetStyle {
        WidgetStyle {
            flex_direction: FlexDirection::Column,
            padding: TaffyRect {
                left: ui_length(0.0_f32),
                right: ui_length(0.0_f32),
                top: ui_length(self.top() as f32),
                bottom: ui_length(0.0_f32),
            },
            ..sized(self.width, self.height)
        }
    }

    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, _: WidgetState) {
        let p = theme.palette;
        let top = self.top();
        if top > 0 {
            let head = Rect {
                x: area.x + F.row_pad,
                height: top,
                ..area
            };
            line(canvas, &self.heading, head, 0.0, p.text_dim);
        }
        let card = Rect {
            y: area.y + top,
            height: area.height - top,
            ..area
        };
        if let Some(path) = rounded_rect_path(card, theme.radius.lg) {
            paint_fill(canvas, &path, p.surface_alt);
        }
        paint_edge(
            canvas,
            card,
            theme.radius.lg,
            p.border,
            Controls::BORDER as f32,
        );
    }

    fn children(&self) -> &[Box<dyn Widget>] {
        &self.children
    }
}

#[cfg(test)]
#[path = "form_tests.rs"]
mod tests;

//! A page of cards that scrolls when it is taller than its place.

use niwoe_tokens::Form;
use tiny_skia::PixmapMut;

use super::form::{fill, placed, sized, FormCard};
use super::Widget;
use crate::{ui_length, FlexDirection, Rect, Theme, UiSize, WidgetState, WidgetStyle};

const F: Form = Form::DEFAULT;

/// Cards below each other, of which `height` is seen at a time.
pub struct ScrollArea {
    limit: i32,
    width: i32,
    height: i32,
    children: Vec<Box<dyn Widget>>,
}

struct Scrolled {
    offset: i32,
    side: i32,
    width: i32,
    height: i32,
    children: Vec<Box<dyn Widget>>,
}

struct Scrollbar(Rect);

impl ScrollArea {
    /// The cards keep `side` free on both sides; the bar stands there.
    pub fn new(cards: Vec<FormCard>, offset: i32, side: i32, (width, height): (i32, i32)) -> Self {
        let content = Self::content_height(&cards);
        let limit = (content - height).max(0);
        let offset = offset.clamp(0, limit);
        let mut children: Vec<Box<dyn Widget>> = vec![Box::new(Scrolled {
            offset,
            side,
            width: width - side * 2,
            height: content,
            children: cards
                .into_iter()
                .map(|card| Box::new(card) as Box<dyn Widget>)
                .collect(),
        })];
        if limit > 0 {
            let bar = (height * height / content).max(F.scrollbar_min);
            children.push(Box::new(Scrollbar(Rect {
                x: width - (side + F.scrollbar_width) / 2,
                y: (height - bar) * offset / limit,
                width: F.scrollbar_width,
                height: bar,
            })));
        }
        Self {
            limit,
            width,
            height,
            children,
        }
    }

    pub fn content_height(cards: &[FormCard]) -> i32 {
        let gaps = (cards.len() as i32 - 1).max(0) * F.section_gap;
        cards.iter().map(FormCard::height).sum::<i32>() + gaps
    }
}

impl Widget for ScrollArea {
    fn style(&self) -> WidgetStyle {
        sized(self.width, self.height)
    }

    fn paint(&self, _: Rect, _: &mut PixmapMut<'_>, _: &Theme, _: WidgetState) {}

    fn children(&self) -> &[Box<dyn Widget>] {
        &self.children
    }

    fn scroll_limit(&self) -> Option<i32> {
        Some(self.limit)
    }
}

impl Widget for Scrolled {
    fn style(&self) -> WidgetStyle {
        WidgetStyle {
            flex_direction: FlexDirection::Column,
            gap: UiSize {
                width: ui_length(0.0_f32),
                height: ui_length(F.section_gap as f32),
            },
            ..placed(self.side, -self.offset, self.width, self.height)
        }
    }

    fn paint(&self, _: Rect, _: &mut PixmapMut<'_>, _: &Theme, _: WidgetState) {}

    fn children(&self) -> &[Box<dyn Widget>] {
        &self.children
    }
}

impl Widget for Scrollbar {
    fn style(&self) -> WidgetStyle {
        placed(self.0.x, self.0.y, self.0.width, self.0.height)
    }

    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, _: WidgetState) {
        fill(canvas, area, theme.palette.border_control(), area.width / 2);
    }
}

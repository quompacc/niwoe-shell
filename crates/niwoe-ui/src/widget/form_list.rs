//! More choices than a bar holds: a list that opens below its row.

use niwoe_tokens::{Controls, Form, Interaction};
use tiny_skia::PixmapMut;

use super::form::{control_fill, fill, line, sized, under_pointer};
use super::Widget;
use crate::effect::{paint_button_ground, paint_icon, symbol_icon, truncate_to_fit, Symbol};
use crate::{Rect, Theme, WidgetState, WidgetStyle};

const F: Form = Form::DEFAULT;
const SIDE: i32 = Controls::SYMBOL_SIZE as i32;

fn symbol(canvas: &mut PixmapMut<'_>, symbol: Symbol, area: Rect, color: niwoe_tokens::Color) {
    if let Some(icon) = symbol_icon(symbol, color, Controls::SYMBOL_SIZE) {
        let at = Rect {
            x: area.x + area.width - F.list_pad - SIDE,
            width: SIDE,
            ..area
        };
        paint_icon(canvas, &icon, at, Controls::SYMBOL_SIZE);
    }
}

/// What is chosen; a click opens or closes the choices.
pub struct DropDown {
    id: &'static str,
    label: Box<str>,
    open: bool,
}

impl DropDown {
    pub fn new(id: &'static str, label: &str, open: bool) -> Self {
        Self {
            id,
            label: fitted(label),
            open,
        }
    }
}

fn fitted(label: &str) -> Box<str> {
    let size = niwoe_tokens::Typography::DEFAULT.body_size as f32;
    truncate_to_fit(label, F.segments_width - F.list_pad * 3 - SIDE, size).into()
}

impl Widget for DropDown {
    fn id(&self) -> Option<&'static str> {
        Some(self.id)
    }

    fn style(&self) -> WidgetStyle {
        sized(F.segments_width, F.segments_height)
    }

    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, state: WidgetState) {
        let p = theme.palette;
        let skin = p.control();
        let ground = control_fill(skin, state);
        let radius = niwoe_tokens::Controls::pill(area.height);
        paint_button_ground(canvas, area, radius, ground, skin.rim);
        let text = Rect {
            x: area.x + F.list_pad,
            ..area
        };
        line(canvas, &self.label, text, 0.0, p.text);
        let chevron = if self.open {
            Symbol::ChevronUp
        } else {
            Symbol::ChevronDown
        };
        symbol(canvas, chevron, area, p.text_dim);
    }
}

/// A choice of an open list, as wide as its [`DropDown`] and below it.
pub struct ListOption {
    id: &'static str,
    label: Box<str>,
    selected: bool,
}

impl ListOption {
    pub fn new(id: &'static str, label: &str, selected: bool) -> Self {
        Self {
            id,
            label: fitted(label),
            selected,
        }
    }
}

impl Widget for ListOption {
    fn id(&self) -> Option<&'static str> {
        Some(self.id)
    }

    fn style(&self) -> WidgetStyle {
        sized(F.segments_width, F.option_height)
    }

    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, state: WidgetState) {
        let p = theme.palette;
        let ground = if self.selected {
            Interaction::DEFAULT.selected_tint(p.surface_raised())
        } else {
            p.surface_raised()
        };
        if self.selected || state != WidgetState::Idle {
            let radius = niwoe_tokens::Controls::pill(area.height);
            fill(canvas, area, under_pointer(ground, state), radius);
        }
        let text = Rect {
            x: area.x + F.list_pad,
            ..area
        };
        line(canvas, &self.label, text, 0.0, p.text);
        if self.selected {
            symbol(canvas, Symbol::Check, area, p.accent);
        }
    }
}

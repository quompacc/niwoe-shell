//! Building blocks for lists of things: a row and a tile for one item, an
//! action pill, a caps heading, a progress bar, a list of facts, a block
//! of wrapped text and a pager.
//! Made for the store "Programme" and kept free of it, so other lists (the
//! file dialog) draw items the same way.
//!
//! Every text is cut to its room while the tree is built; painting only
//! draws. Colours come from the theme's palette and the Hub's tokens,
//! sizes from `niwoe_tokens::Store`.
use super::{Container, Widget};
use crate::effect::{
    measure_text, paint_fill, paint_image_contain, paint_text, rounded_rect_path, truncate_to_fit,
    ui_line_metrics,
};
use crate::{ui_length, Rect, Theme, UiSize, WidgetState, WidgetStyle};
use niwoe_tokens::{Color, Controls, Hub, Interaction, Spacing, Store, Typography};
use std::sync::Arc;
use tiny_skia::{Pixmap, PixmapMut};

const S: Store = Store::DEFAULT;
const H: Hub = Hub::DEFAULT;
const CAPTION: f32 = Typography::DEFAULT.caption_size as f32;
const BODY: f32 = Typography::DEFAULT.body_size as f32;
const TITLE: f32 = Typography::DEFAULT.title_size as f32;
const GAP: i32 = Spacing::DEFAULT.md;

/// What stands for an item: its own image, or its initial on the accent.
pub enum Mark {
    Image(Arc<Pixmap>),
    Letter(Box<str>),
}

impl Mark {
    /// The initial of `name`, upper case.
    pub fn letter(name: &str) -> Self {
        let c = name.chars().find(|c| c.is_alphanumeric()).unwrap_or('?');
        Mark::Letter(c.to_uppercase().collect::<String>().into())
    }

    /// The letter shown, if it is one.
    pub fn letter_text(&self) -> Option<&str> {
        match self {
            Mark::Letter(text) => Some(text),
            Mark::Image(_) => None,
        }
    }
}

/// The colour of a status note.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Plain,
    Good,
    Warn,
}

/// A quiet note with an optional symbol ("✓ Installiert", "Neustart nötig").
pub struct Status {
    pub label: Box<str>,
    pub symbol: Option<Arc<Pixmap>>,
    pub tone: Tone,
}

impl Status {
    fn width(&self) -> i32 {
        let symbol = self
            .symbol
            .as_ref()
            .map_or(0, |_| Controls::SYMBOL_SIZE as i32 + Spacing::DEFAULT.sm);
        symbol + measure_text(&self.label, CAPTION + 1.0).0
    }

    fn paint(&self, canvas: &mut PixmapMut<'_>, x: i32, rect: Rect, theme: &Theme) {
        let p = theme.palette;
        let color = match self.tone {
            Tone::Plain => p.text_dim,
            Tone::Good => p.success,
            Tone::Warn => p.warning,
        };
        let mut x = x;
        if let Some(symbol) = &self.symbol {
            let side = Controls::SYMBOL_SIZE as i32;
            paint_image_contain(
                canvas,
                symbol,
                Rect {
                    x,
                    y: rect.y + (rect.height - side) / 2,
                    width: side,
                    height: side,
                },
            );
            x += side + Spacing::DEFAULT.sm;
        }
        text_in(canvas, &self.label, x, rect, CAPTION + 1.0, color);
    }
}

pub(super) fn text_in(
    canvas: &mut PixmapMut<'_>,
    text: &str,
    x: i32,
    rect: Rect,
    size: f32,
    color: Color,
) {
    let (ascent, descent) = ui_line_metrics(size);
    let baseline = (rect.y as f32 + (rect.height as f32 + ascent + descent) / 2.0).round();
    paint_text(canvas, text, x, baseline as i32, size, color);
}

pub(super) fn fill(canvas: &mut PixmapMut<'_>, rect: Rect, color: Color, radius: i32) {
    if let Some(path) = rounded_rect_path(rect, radius) {
        paint_fill(canvas, &path, color);
    }
}

/// The fill of an item at rest, under the pointer and pressed.
fn item_fill(theme: &Theme, state: WidgetState, clickable: bool) -> Color {
    let base = theme.palette.surface;
    match (clickable, state) {
        (true, WidgetState::Hovered) => Interaction::DEFAULT.hover(base),
        (true, WidgetState::Pressed) => Interaction::DEFAULT.pressed(base),
        _ => base,
    }
}

fn paint_mark(canvas: &mut PixmapMut<'_>, mark: &Mark, rect: Rect, theme: &Theme, letter: f32) {
    let p = theme.palette;
    let soft = Color {
        a: H.accent_alpha,
        ..p.accent
    };
    match mark {
        Mark::Image(image) => {
            fill(canvas, rect, soft, H.icon_box_radius);
            let side = rect.width * H.app_icon_size / H.icon_box_size;
            paint_image_contain(
                canvas,
                image,
                Rect {
                    x: rect.x + (rect.width - side) / 2,
                    y: rect.y + (rect.height - side) / 2,
                    width: side,
                    height: side,
                },
            );
        }
        Mark::Letter(text) => {
            fill(canvas, rect, soft, H.icon_box_radius);
            let w = measure_text(text, letter).0;
            text_in(
                canvas,
                text,
                rect.x + (rect.width - w) / 2,
                rect,
                letter,
                p.accent,
            );
        }
    }
}

/// A title with the matched part in the accent; cut titles get no
/// highlight.
fn paint_title(
    canvas: &mut PixmapMut<'_>,
    title: &str,
    matched: Option<(usize, usize)>,
    x: i32,
    rect: Rect,
    theme: &Theme,
) {
    let p = theme.palette;
    match matched.filter(|&(a, b)| a < b && title.is_char_boundary(a) && title.is_char_boundary(b))
    {
        Some((a, b)) if b <= title.len() => {
            let mut cursor = x;
            for (part, color) in [
                (&title[..a], p.text),
                (&title[a..b], p.accent),
                (&title[b..], p.text),
            ] {
                if !part.is_empty() {
                    text_in(canvas, part, cursor, rect, BODY, color);
                    cursor += measure_text(part, BODY).0;
                }
            }
        }
        _ => text_in(canvas, title, x, rect, BODY, p.text),
    }
}

/// Title over subtitle in `rect` (the subtitle may be empty).
fn paint_pair(
    canvas: &mut PixmapMut<'_>,
    rect: Rect,
    title: &str,
    matched: Option<(usize, usize)>,
    subtitle: &str,
    theme: &Theme,
) {
    let small = Spacing::DEFAULT.xs;
    if subtitle.is_empty() {
        paint_title(canvas, title, matched, rect.x, rect, theme);
        return;
    }
    let half = rect.y + rect.height / 2;
    let top = Rect {
        y: half - BODY as i32 - small / 2,
        height: BODY as i32 + small,
        ..rect
    };
    let bottom = Rect {
        y: half + small / 2,
        height: CAPTION as i32 + small,
        ..rect
    };
    paint_title(canvas, title, matched, rect.x, top, theme);
    text_in(
        canvas,
        subtitle,
        rect.x,
        bottom,
        CAPTION,
        theme.palette.text_dim,
    );
}

/// A button with a label: the page's one main action in the accent, others
/// in the look of a control. Disabled ones have no id, no rim, no hover.
pub struct ActionButton {
    pub id: Option<&'static str>,
    pub label: &'static str,
    pub primary: bool,
    /// Accent text without a pill until hovered ("Webseite des Projekts ›").
    pub link: bool,
    pub symbol: Option<Arc<Pixmap>>,
    pub height: i32,
}

impl ActionButton {
    pub fn new(id: Option<&'static str>, label: &'static str, primary: bool) -> Self {
        Self {
            id,
            label,
            primary,
            link: false,
            symbol: None,
            height: S.action_height,
        }
    }

    /// A text link that leads somewhere else.
    pub fn link(id: Option<&'static str>, label: &'static str) -> Self {
        Self {
            link: true,
            ..Self::new(id, label, false)
        }
    }

    pub fn width(&self) -> i32 {
        let symbol = self
            .symbol
            .as_ref()
            .map_or(0, |_| Controls::SYMBOL_SIZE as i32 + Spacing::DEFAULT.sm);
        measure_text(self.label, BODY).0 + symbol + S.action_pad * 2
    }
}

impl Widget for ActionButton {
    fn id(&self) -> Option<&'static str> {
        self.id
    }
    fn style(&self) -> WidgetStyle {
        WidgetStyle {
            flex_shrink: 0.0,
            size: UiSize {
                width: ui_length(self.width() as f32),
                height: ui_length(self.height as f32),
            },
            ..Default::default()
        }
    }
    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, state: WidgetState) {
        let p = theme.palette;
        let i = Interaction::DEFAULT;
        let skin = p.control();
        let enabled = self.id.is_some();
        let (base, ink) = if self.primary {
            (p.accent, p.on_accent())
        } else if self.link {
            (
                Color {
                    a: if enabled && state != WidgetState::Idle {
                        H.selected_alpha
                    } else {
                        0
                    },
                    ..p.accent
                },
                p.accent,
            )
        } else {
            (
                match state {
                    WidgetState::Hovered => skin.hover,
                    WidgetState::Pressed => skin.pressed,
                    WidgetState::Idle => skin.rest,
                },
                p.text,
            )
        };
        let radius = Controls::pill(area.height);
        if !enabled {
            // Nothing to press: no rim either.
            fill(canvas, area, skin.groove, radius);
        } else if self.link {
            fill(canvas, area, base, radius);
        } else {
            let (ground, rim) = match (self.primary, state) {
                (true, WidgetState::Hovered) => (i.hover(base), skin.main_rim),
                (true, WidgetState::Pressed) => (i.pressed(base), skin.main_rim),
                (true, WidgetState::Idle) => (base, skin.main_rim),
                (false, _) => (base, skin.rim),
            };
            crate::effect::paint_button_ground(canvas, area, radius, ground, rim);
        }
        let ink = if enabled { ink } else { p.text_dim };
        let mut x = area.x + S.action_pad;
        if let Some(symbol) = &self.symbol {
            let side = Controls::SYMBOL_SIZE as i32;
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
            x += side + Spacing::DEFAULT.sm;
        }
        text_in(canvas, self.label, x, area, BODY, ink);
    }
}

/// One item in a list: its mark, title over subtitle, and on the right a
/// status note, an action pill (a child) or a progress bar below.
pub struct ItemRow {
    pub id: Option<&'static str>,
    width: i32,
    mark: Mark,
    title: Box<str>,
    matched: Option<(usize, usize)>,
    subtitle: Box<str>,
    status: Option<Status>,
    progress: Option<f32>,
    children: Vec<Box<dyn Widget>>,
}

/// What a row or tile shows besides its texts.
pub enum Trailing {
    None,
    Status(Status),
    Action(ActionButton),
    /// A bar from 0 to 1 below the texts, with a note on the right.
    Progress(f32, Status),
}

impl ItemRow {
    pub fn new(
        id: Option<&'static str>,
        width: i32,
        mark: Mark,
        (title, matched, subtitle): (&str, Option<(usize, usize)>, &str),
        trailing: Trailing,
    ) -> Self {
        let (status, progress, children, right) = match trailing {
            Trailing::None => (None, None, Vec::new(), 0),
            Trailing::Status(status) => {
                let w = status.width();
                (Some(status), None, Vec::new(), w)
            }
            Trailing::Action(button) => {
                let w = button.width();
                (None, None, vec![Box::new(button) as Box<dyn Widget>], w)
            }
            Trailing::Progress(fraction, status) => {
                let w = status.width();
                (Some(status), Some(fraction), Vec::new(), w)
            }
        };
        let room = width - S.item_pad * 2 - H.icon_box_size - GAP - right - GAP;
        let cut = truncate_to_fit(title, room, BODY);
        let matched = (cut == title).then_some(matched).flatten();
        Self {
            id,
            width,
            mark,
            title: cut.into(),
            matched,
            subtitle: truncate_to_fit(subtitle, room, CAPTION).into(),
            status,
            progress,
            children,
        }
    }
}

impl Widget for ItemRow {
    fn id(&self) -> Option<&'static str> {
        self.id
    }
    fn style(&self) -> WidgetStyle {
        WidgetStyle {
            flex_shrink: 0.0,
            justify_content: Some(crate::JustifyContent::FlexEnd),
            align_items: Some(crate::AlignItems::Center),
            padding: crate::TaffyRect {
                left: ui_length(0.0_f32),
                right: ui_length(S.item_pad as f32),
                top: ui_length(0.0_f32),
                bottom: ui_length(0.0_f32),
            },
            size: UiSize {
                width: ui_length(self.width as f32),
                height: ui_length(S.row_height as f32),
            },
            ..Default::default()
        }
    }
    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, state: WidgetState) {
        fill(
            canvas,
            area,
            item_fill(theme, state, self.id.is_some()),
            H.row_radius,
        );
        let mark = Rect {
            x: area.x + S.item_pad - Spacing::DEFAULT.xs,
            y: area.y + (area.height - H.icon_box_size) / 2,
            width: H.icon_box_size,
            height: H.icon_box_size,
        };
        paint_mark(canvas, &self.mark, mark, theme, BODY);
        let x = mark.x + mark.width + GAP;
        let right = self.status.as_ref().map_or(0, Status::width);
        let text = Rect {
            x,
            width: area.x + area.width - S.item_pad - right - GAP - x,
            ..area
        };
        paint_pair(
            canvas,
            text,
            &self.title,
            self.matched,
            &self.subtitle,
            theme,
        );
        if let Some(status) = &self.status {
            let at = area.x + area.width - S.item_pad - right;
            let row = Rect {
                height: if self.progress.is_some() {
                    area.height - Controls::TRACK_HEIGHT * 2
                } else {
                    area.height
                },
                ..area
            };
            status.paint(canvas, at, row, theme);
        }
        if let Some(fraction) = self.progress {
            let bar = Rect {
                x,
                y: area.y + area.height - Controls::TRACK_HEIGHT * 2,
                width: area.x + area.width - S.item_pad - x,
                height: Controls::TRACK_HEIGHT,
            };
            paint_progress(canvas, bar, fraction, theme);
        }
    }
    fn children(&self) -> &[Box<dyn Widget>] {
        &self.children
    }
}

/// One item as a tile: the mark on top, title and subtitle, then the
/// action pill or status at the bottom.
pub struct ItemTile {
    pub id: Option<&'static str>,
    width: i32,
    mark: Mark,
    title: Box<str>,
    subtitle: Box<str>,
    status: Option<Status>,
    children: Vec<Box<dyn Widget>>,
}

impl ItemTile {
    pub fn new(
        id: Option<&'static str>,
        width: i32,
        mark: Mark,
        (title, subtitle): (&str, &str),
        trailing: Trailing,
    ) -> Self {
        let room = width - S.item_pad * 2;
        let (status, children) = match trailing {
            Trailing::Action(button) => (None, vec![Box::new(button) as Box<dyn Widget>]),
            Trailing::Status(status) | Trailing::Progress(_, status) => (Some(status), Vec::new()),
            Trailing::None => (None, Vec::new()),
        };
        Self {
            id,
            width,
            mark,
            title: truncate_to_fit(title, room, BODY).into(),
            subtitle: truncate_to_fit(subtitle, room, CAPTION).into(),
            status,
            children,
        }
    }
}

impl Widget for ItemTile {
    fn id(&self) -> Option<&'static str> {
        self.id
    }
    fn style(&self) -> WidgetStyle {
        let pad = ui_length(S.item_pad as f32);
        WidgetStyle {
            flex_shrink: 0.0,
            flex_direction: crate::FlexDirection::Column,
            justify_content: Some(crate::JustifyContent::FlexEnd),
            align_items: Some(crate::AlignItems::FlexStart),
            padding: crate::TaffyRect {
                left: pad,
                right: pad,
                top: pad,
                bottom: pad,
            },
            size: UiSize {
                width: ui_length(self.width as f32),
                height: ui_length(S.tile_height as f32),
            },
            ..Default::default()
        }
    }
    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, state: WidgetState) {
        fill(
            canvas,
            area,
            item_fill(theme, state, self.id.is_some()),
            H.tile_radius,
        );
        let mark = Rect {
            x: area.x + S.item_pad,
            y: area.y + S.item_pad,
            width: S.tile_icon_size,
            height: S.tile_icon_size,
        };
        paint_mark(canvas, &self.mark, mark, theme, TITLE + 2.0);
        let text = Rect {
            x: mark.x,
            y: mark.y + mark.height + Spacing::DEFAULT.sm,
            width: area.width - S.item_pad * 2,
            height: BODY as i32 + CAPTION as i32 + Spacing::DEFAULT.lg,
        };
        paint_pair(canvas, text, &self.title, None, &self.subtitle, theme);
        if let Some(status) = &self.status {
            let row = Rect {
                y: area.y + area.height - S.item_pad - S.action_height,
                height: S.action_height,
                ..area
            };
            status.paint(canvas, mark.x, row, theme);
        }
    }
    fn children(&self) -> &[Box<dyn Widget>] {
        &self.children
    }
}

#[path = "collection_parts.rs"]
mod parts;
use parts::paint_progress;
pub use parts::{cell_width, grid, pager, ProgressBar, SectionLabel, TextLine};
#[path = "collection_text.rs"]
mod text;
pub use text::{lines_height, wrap_paragraphs, FactList, TextBlock, WrappedLine};

#[cfg(test)]
#[path = "collection_tests.rs"]
mod tests;

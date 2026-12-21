//! Drawing one dialog window into its shared-memory buffer, and where its
//! parts are (for the pointer). Pure, no Wayland here.
//!
//! The window is glass like the Hub (`FileDialog::cover`), with its own
//! title bar: the title on the left, a round close button on the right;
//! the whole bar drags the window. In this step the content is only a
//! placeholder and "Abbrechen"; the views follow (plan, step 4).

use niwoe_scene::draw::{fill, line_height, rounded, symbol, text, text_centered, with_alpha};
use niwoe_scene::Style;
use niwoe_tokens::{FileDialog, Interaction};
use niwoe_ui::effect::Symbol;
use tiny_skia::PixmapMut;

/// A part of the window the pointer can be on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Target {
    #[default]
    None,
    /// The title bar outside the close button: drags the window.
    TitleBar,
    Close,
    Cancel,
}

/// A rectangle in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    fn contains(&self, x: f64, y: f64) -> bool {
        let (x, y) = (x as f32, y as f32);
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}

/// Where the parts of a `width`×`height` window are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    pub close: Rect,
    pub cancel: Rect,
    pub title_bar_height: f32,
}

impl Layout {
    /// `cancel_text_w` is the width of "Abbrechen" (measured once).
    pub fn new(width: i32, height: i32, cancel_text_w: f32) -> Layout {
        let d = FileDialog::DEFAULT;
        let (w, h) = (width as f32, height as f32);
        let close = d.close_size as f32;
        let margin = d.close_margin as f32;
        let button_w = cancel_text_w + 2.0 * d.button_pad as f32;
        let button_h = d.button_height as f32;
        Layout {
            close: Rect {
                x: w - margin - close,
                y: margin,
                w: close,
                h: close,
            },
            cancel: Rect {
                x: w - d.pad as f32 - button_w,
                y: h - d.footer_pad as f32 - button_h,
                w: button_w,
                h: button_h,
            },
            title_bar_height: d.title_bar_height as f32,
        }
    }

    pub fn hit(&self, x: f64, y: f64) -> Target {
        if self.close.contains(x, y) {
            Target::Close
        } else if self.cancel.contains(x, y) {
            Target::Cancel
        } else if y >= 0.0 && (y as f32) < self.title_bar_height {
            Target::TitleBar
        } else {
            Target::None
        }
    }
}

/// What a frame shows.
pub struct View<'a> {
    pub title: &'a str,
    /// The placeholder's word in the middle ("Dateidialog").
    pub body: &'a str,
    pub cancel: &'a str,
    pub hover: Target,
    pub pressed: Target,
    /// Cover of the glass (0..=255).
    pub cover: u8,
}

/// Render into `pixels` (`width`×`height`, BGRA premultiplied as
/// `wl_shm` ARGB8888 wants it).
pub fn render(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    style: &Style,
    layout: &Layout,
    view: &View<'_>,
) {
    let n = (width as usize) * (height as usize) * 4;
    let Some(buf) = pixels.get_mut(..n) else {
        return;
    };
    buf.fill(0);
    let Some(mut out) = PixmapMut::from_bytes(buf, width, height) else {
        return;
    };
    let out = &mut out;
    let d = FileDialog::DEFAULT;
    let p = style.palette;
    let interaction = Interaction::DEFAULT;
    let (w, h) = (width as f32, height as f32);

    // The glass; niri's border and shadow frame it.
    if let Some(glass) = rounded(0.0, 0.0, w, h, d.corner_radius as f32) {
        fill(out, &glass, with_alpha(p.surface, view.cover));
    }

    // Title bar: the title, the round close button.
    let bar = layout.title_bar_height;
    let pad = d.pad as f32;
    let title_top = (bar - line_height(d.title_size)) / 2.0;
    let room = (layout.close.x - pad - d.close_margin as f32).max(0.0);
    let title = fit(view.title, room, d.title_size);
    text(out, &title, d.title_size, pad, title_top, p.text);

    let c = layout.close;
    let close_fill = match (view.hover, view.pressed) {
        (_, Target::Close) => Some(interaction.pressed(p.surface_alt)),
        (Target::Close, _) => Some(p.surface_alt),
        _ => None,
    };
    if let (Some(color), Some(circle)) = (close_fill, rounded(c.x, c.y, c.w, c.h, c.w / 2.0)) {
        fill(out, &circle, color);
    }
    let icon = d.close_icon_size;
    let cross = if close_fill.is_some() {
        p.text
    } else {
        p.text_dim
    };
    symbol(
        out,
        Symbol::Close,
        cross,
        icon,
        c.x + (c.w - icon as f32) / 2.0,
        c.y + c.h / 2.0,
    );

    // The placeholder in the middle of the content.
    let middle = bar + (layout.cancel.y - bar) / 2.0;
    text_centered(
        out,
        view.body,
        d.title_size,
        w / 2.0,
        middle - line_height(d.title_size) / 2.0,
        p.text_dim,
    );

    // "Abbrechen": a neutral pill.
    let b = layout.cancel;
    let base = p.surface_alt;
    let button = match (view.hover, view.pressed) {
        (_, Target::Cancel) => interaction.pressed(base),
        (Target::Cancel, _) => interaction.hover(base),
        _ => base,
    };
    if let Some(pill) = rounded(b.x, b.y, b.w, b.h, b.h / 2.0) {
        fill(out, &pill, button);
    }
    text_centered(
        out,
        view.cancel,
        d.body_size,
        b.x + b.w / 2.0,
        b.y + (b.h - line_height(d.body_size)) / 2.0,
        p.text,
    );

    // tiny-skia draws RGBA; the buffer is BGRA.
    for px in buf_pixels(pixels, n) {
        px.swap(0, 2);
    }
}

fn buf_pixels(pixels: &mut [u8], n: usize) -> impl Iterator<Item = &mut [u8; 4]> {
    pixels[..n].as_chunks_mut::<4>().0.iter_mut()
}

/// `s` cut with "…" to `room` pixels; borrowed when it fits.
fn fit(s: &str, room: f32, size: f32) -> std::borrow::Cow<'_, str> {
    if niwoe_ui::measure_text(s, size).0 as f32 <= room {
        std::borrow::Cow::Borrowed(s)
    } else {
        std::borrow::Cow::Owned(niwoe_ui::truncate_to_fit(s, room as i32, size))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_of_the_window() {
        let layout = Layout::new(1200, 820, 80.0);
        let d = FileDialog::DEFAULT;
        let close_x = (1200 - d.close_margin - d.close_size / 2) as f64;
        assert_eq!(layout.hit(close_x, 28.0), Target::Close);
        assert_eq!(layout.hit(300.0, 10.0), Target::TitleBar);
        assert_eq!(layout.hit(300.0, 400.0), Target::None);
        let c = layout.cancel;
        assert_eq!(
            layout.hit((c.x + 1.0) as f64, (c.y + 1.0) as f64),
            Target::Cancel
        );
        assert_eq!(c.x + c.w, (1200 - d.pad) as f32);
        assert_eq!(c.y + c.h, (820 - d.footer_pad) as f32);
    }

    #[test]
    fn a_frame_covers_the_window_with_glass() {
        let theme = niwoe_config::ThemeConfig::default();
        let style = Style::from_theme(&theme);
        let (w, h) = (320u32, 240u32);
        let layout = Layout::new(w as i32, h as i32, 60.0);
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        let view = View {
            title: "Datei öffnen",
            body: "Dateidialog",
            cancel: "Abbrechen",
            hover: Target::None,
            pressed: Target::None,
            cover: 200,
        };
        render(&mut pixels, w, h, &style, &layout, &view);
        let at = |x: u32, y: u32| pixels[((y * w + x) * 4 + 3) as usize];
        assert_eq!(at(w / 2, h / 3), 200, "glass in the middle");
        assert_eq!(at(0, 0), 0, "rounded corner stays clear");
    }
}

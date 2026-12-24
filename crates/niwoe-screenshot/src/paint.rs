//! Drawing in logical pixels on a physical canvas: glass with its shadow,
//! rounded fills and frames, text, symbols, key caps and switches. Every
//! colour comes from the theme ([`Ink`]), every size from the tokens.

use niwoe_scene::{draw, Style};
use niwoe_tokens::{contrast_text, Color, Controls, Elevation, Hub, Keycap, Screenshot};
use tiny_skia::{
    FillRule, FilterQuality, Paint, Pattern, Pixmap, PixmapMut, SpreadMode, Transform,
};

use crate::geometry::Rect;
use crate::symbols::{self, Glyph};

const T: Screenshot = Screenshot::DEFAULT;
const K: Keycap = Keycap::DEFAULT;

/// The colours of one draw, from the user's theme as drawn on glass.
#[derive(Debug, Clone, Copy)]
pub struct Ink {
    pub text: Color,
    pub dim: Color,
    pub accent: Color,
    pub on_accent: Color,
    pub error: Color,
    pub on_error: Color,
    /// Quiet fills (groups, key caps) and the chosen segment.
    pub fill: Color,
    pub selected: Color,
    /// Fine lines: the glass rim, dividers, key caps.
    pub line: Color,
    /// The glass tint (cover applied when drawn).
    pub glass: Color,
    /// The handles and the switch knob when off.
    pub handle: Color,
    pub light: bool,
}

impl Ink {
    pub fn new(style: &Style) -> Ink {
        let p = style.palette;
        let on_accent = contrast_text(p.accent);
        let with = |c: Color, a: u8| Color::rgba(c.r, c.g, c.b, a);
        Ink {
            text: p.text,
            dim: p.text_dim,
            accent: p.accent,
            on_accent,
            error: p.error,
            on_error: contrast_text(p.error),
            fill: with(p.text, Hub::DEFAULT.fill_alpha),
            selected: with(p.text, Hub::DEFAULT.selected_alpha),
            line: style.frame,
            glass: p.surface,
            // A light knob in either mode: the surface in the light mode,
            // the text colour in the dark one.
            handle: if style.light { p.surface } else { p.text },
            light: style.light,
        }
    }
}

/// A canvas in physical pixels addressed in logical ones.
pub struct Canvas<'a> {
    pub pm: PixmapMut<'a>,
    pub scale: f32,
}

impl Canvas<'_> {
    fn s(&self, v: f32) -> f32 {
        v * self.scale
    }

    pub fn fill(&mut self, r: Rect, radius: f32, color: Color) {
        let s = self.scale;
        if let Some(path) = draw::rounded(
            r.x as f32 * s,
            r.y as f32 * s,
            r.w as f32 * s,
            r.h as f32 * s,
            radius * s,
        ) {
            draw::fill(&mut self.pm, &path, color);
        }
    }

    /// A fill with round ends in every layout: switches and handles.
    pub fn capsule(&mut self, r: Rect, color: Color) {
        self.capsule_out(r, 0, color);
    }

    /// [`Canvas::capsule`] reaching `out` pixels beyond `r`.
    pub fn capsule_out(&mut self, r: Rect, out: i32, color: Color) {
        let s = self.scale;
        let at = |v: i32| v as f32 * s;
        if let Some(path) = draw::capsule(
            at(r.x - out),
            at(r.y - out),
            at(r.w + 2 * out),
            at(r.h + 2 * out),
        ) {
            draw::fill(&mut self.pm, &path, color);
        }
    }

    /// A frame of `width` lying `outset` outside `r` (negative: inside).
    pub fn frame(&mut self, r: Rect, radius: f32, width: f32, outset: f32, color: Color) {
        let s = self.scale;
        let o = outset + width / 2.0;
        if let Some(path) = draw::rounded(
            (r.x as f32 - o) * s,
            (r.y as f32 - o) * s,
            (r.w as f32 + 2.0 * o) * s,
            (r.h as f32 + 2.0 * o) * s,
            (radius + o).max(0.0) * s,
        ) {
            draw::stroke(&mut self.pm, &path, color, width * s);
        }
    }

    /// Glass at `r`: the soft shadow outside, the blurred picture inside,
    /// the tint at `cover` and the rim.
    pub fn glass(
        &mut self,
        r: Rect,
        radius: f32,
        lift: Elevation,
        ink: &Ink,
        cover: u8,
        blurred: &Pixmap,
    ) {
        let s = self.scale;
        let (w, h) = (self.pm.width() as i32, self.pm.height() as i32);
        niwoe_ui::effect::draw_soft_shadow(
            self.pm.data_mut(),
            w,
            h,
            (r.x as f32 * s).round() as i32,
            (r.y as f32 * s).round() as i32,
            (r.w as f32 * s).round() as i32,
            (r.h as f32 * s).round() as i32,
            radius * s,
            lift.blur * s,
            lift.alpha(ink.light),
            (lift.offset_y as f32 * s).round() as i32,
            true,
        );
        if let Some(path) = draw::rounded(
            r.x as f32 * s,
            r.y as f32 * s,
            r.w as f32 * s,
            r.h as f32 * s,
            radius * s,
        ) {
            let paint = Paint {
                anti_alias: true,
                shader: Pattern::new(
                    blurred.as_ref(),
                    SpreadMode::Pad,
                    FilterQuality::Nearest,
                    1.0,
                    Transform::identity(),
                ),
                ..Paint::default()
            };
            self.pm.fill_path(
                &path,
                &paint,
                FillRule::Winding,
                Transform::identity(),
                None,
            );
            let g = ink.glass;
            draw::fill(&mut self.pm, &path, Color::rgba(g.r, g.g, g.b, cover));
            draw::stroke(&mut self.pm, &path, ink.line, Controls::BORDER as f32 * s);
        }
    }

    /// Width of `text` at `size`, in logical pixels.
    pub fn measure(&self, text: &str, size: f32) -> f32 {
        niwoe_ui::measure_text(text, self.s(size)).0 as f32 / self.scale
    }

    /// Text starting at `x`, centred on the height of `r`.
    pub fn text(&mut self, text: &str, x: f32, r: Rect, size: f32, color: Color) {
        let size_px = self.s(size);
        let top = (r.y as f32 * self.scale)
            + (r.h as f32 * self.scale - draw::line_height(size_px)) / 2.0;
        let x = self.s(x);
        draw::text(&mut self.pm, text, size_px, x, top, color);
    }

    /// A symbol `T.symbol_size` square, its left at `x`, centred on `r`.
    pub fn glyph(&mut self, glyph: Glyph, x: f32, r: Rect, size: f32, color: Color) {
        let y = r.y as f32 + (r.h as f32 - size) / 2.0;
        let (x, y, size) = (self.s(x), self.s(y), self.s(size));
        symbols::draw(&mut self.pm, glyph, x, y, size, color);
    }

    /// A key cap with its left at `x`, centred on `r`; `on` is the colour
    /// of the filled button it sits on, if any.
    pub fn cap(&mut self, label: &str, x: f32, r: Rect, on: Option<Color>, ink: &Ink) -> f32 {
        let w = (self.measure(label, K.text_size as f32) + 2.0 * K.pad_x as f32)
            .max(K.min_width as f32);
        let cap = Rect::new(
            x.round() as i32,
            r.y + (r.h - K.height) / 2,
            w.round() as i32,
            K.height,
        );
        let radius = K.radius as f32;
        let fg = match on {
            Some(color) => {
                self.fill(
                    cap,
                    radius,
                    Color::rgba(color.r, color.g, color.b, T.cap_on_fill_alpha),
                );
                color
            }
            None => {
                self.fill(cap, radius, ink.fill);
                self.frame(
                    cap,
                    radius,
                    Controls::BORDER as f32,
                    -(Controls::BORDER as f32),
                    ink.line,
                );
                ink.dim
            }
        };
        let tw = self.measure(label, K.text_size as f32);
        self.text(
            label,
            cap.x as f32 + (w - tw) / 2.0,
            cap,
            K.text_size as f32,
            fg,
        );
        w
    }

    /// A switch with its left at `x`, centred on `r`.
    pub fn switch(&mut self, on: bool, x: f32, r: Rect, ink: &Ink) {
        let track = Rect::new(
            x.round() as i32,
            r.y + (r.h - T.switch_height) / 2,
            T.switch_width,
            T.switch_height,
        );
        self.capsule(track, if on { ink.accent } else { ink.selected });
        let knob = T.switch_height - 2 * T.switch_knob_inset;
        let kx = if on {
            track.right() - T.switch_knob_inset - knob
        } else {
            track.x + T.switch_knob_inset
        };
        let knob_rect = Rect::new(kx, track.y + T.switch_knob_inset, knob, knob);
        self.capsule(knob_rect, if on { ink.on_accent } else { ink.handle });
    }
}

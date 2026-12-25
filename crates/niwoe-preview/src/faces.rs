//! The faces a text is set in: the theme's in its cuts, one of fixed
//! width, and what the system has for characters neither knows. Found
//! through fontconfig; without it the built-in face stands in.

use std::collections::HashMap;

use niwoe_freetype::{fontconfig, Font};
use niwoe_tokens::Color;
use tiny_skia::PixmapMut;

/// The system's face for source code (package `dejavu-fonts-ttf`).
const FIXED: &str = "DejaVu Sans Mono";
/// Further faces kept, and characters looked up in all.
const MORE: usize = 6;
const LOOKUPS: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Face {
    Body,
    Strong,
    Slanted,
    StrongSlanted,
    Fixed,
    FixedStrong,
}

const ALL: [Face; 6] = [
    Face::Body,
    Face::Strong,
    Face::Slanted,
    Face::StrongSlanted,
    Face::Fixed,
    Face::FixedStrong,
];

pub struct Faces {
    /// Those of [`ALL`], then the further ones.
    fonts: Vec<Font>,
    /// Which font draws a character of a face.
    drawn_by: HashMap<(Face, char), u8>,
    lookups: usize,
}

fn built_in() -> Option<Font> {
    Font::from_static_bytes(niwoe_tokens::font::ADWAITA_SANS_REGULAR)
}

fn fixed(strong: bool) -> Option<Font> {
    let weight = if strong { ":weight=bold" } else { "" };
    let bytes = fontconfig::load(&format!("{FIXED}{weight}")).or_else(|| {
        let path = fontconfig::resolve(&format!("monospace{weight}"))?;
        fontconfig::read_bounded(&path, fontconfig::MAX_FONT_BYTES)
    });
    bytes.and_then(Font::from_bytes)
}

impl Faces {
    /// The faces for the theme's font (`"Inter 11"`).
    pub fn load(ui: &str) -> Option<Faces> {
        let ui = ui.trim();
        let family = match ui.rsplit_once(' ') {
            Some((family, size)) if size.parse::<f32>().is_ok() => family,
            _ => ui,
        };
        let cut = |cut: &str| {
            let bytes = fontconfig::load(&format!("{family}{cut}"));
            bytes.and_then(Font::from_bytes)
        };
        let mut fonts = Vec::new();
        for face in ALL {
            let font = match face {
                Face::Body => cut(""),
                Face::Strong => cut(":weight=bold"),
                Face::Slanted => cut(":slant=italic"),
                Face::StrongSlanted => cut(":weight=bold:slant=italic"),
                Face::Fixed => fixed(false),
                Face::FixedStrong => fixed(true),
            };
            fonts.push(font.or_else(built_in)?);
        }
        Some(Faces {
            fonts,
            drawn_by: HashMap::new(),
            lookups: 0,
        })
    }

    /// The font that has `c`, looked for once.
    fn font_of(&mut self, face: Face, c: char) -> usize {
        let own = face as usize;
        if c.is_ascii() {
            return own;
        }
        if let Some(i) = self.drawn_by.get(&(face, c)) {
            return usize::from(*i);
        }
        let mut buf = [0; 4];
        let s: &str = c.encode_utf8(&mut buf);
        let more = (ALL.len()..self.fonts.len()).chain([Face::Fixed as usize]);
        let mut has = std::iter::once(own)
            .chain(more)
            .find(|i| self.fonts[*i].has_glyphs(s));
        if has.is_none() && self.fonts.len() < ALL.len() + MORE && self.lookups < LOOKUPS {
            self.lookups += 1;
            let pattern = format!("sans:charset={:x}", u32::from(c));
            let font = fontconfig::resolve(&pattern)
                .and_then(|path| fontconfig::read_bounded(&path, fontconfig::MAX_FONT_BYTES))
                .and_then(Font::from_bytes)
                .filter(|f| f.has_glyphs(s));
            if let Some(mut font) = font {
                // A face of pictures alone cannot be drawn at every size.
                if font.rasterize(c, 16.0).is_some() {
                    self.fonts.push(font);
                    has = Some(self.fonts.len() - 1);
                }
            }
        }
        let i = has.unwrap_or(own);
        if self.drawn_by.len() < 1 << 16 {
            self.drawn_by.insert((face, c), i as u8);
        }
        i
    }

    /// `s` in stretches that one font draws.
    fn stretches<'a>(&mut self, face: Face, s: &'a str, mut each: impl FnMut(&mut Font, &'a str)) {
        let mut from = 0;
        let mut font = None;
        for (i, c) in s.char_indices() {
            let of = self.font_of(face, c);
            match font {
                Some(f) if f != of => {
                    each(&mut self.fonts[f], &s[from..i]);
                    from = i;
                    font = Some(of);
                }
                None => font = Some(of),
                _ => {}
            }
        }
        if let Some(f) = font {
            each(&mut self.fonts[f], &s[from..]);
        }
    }

    /// Width in logical pixels at the current scale.
    pub fn width(&mut self, face: Face, s: &str, size: f32) -> f32 {
        let scale = niwoe_ui::scale::current().factor();
        let mut width = 0.0;
        self.stretches(face, s, |font, part| {
            width += advance(font, part, size * scale)
        });
        width / scale
    }

    /// Ascent and descent (positive) in logical pixels.
    pub fn line(&self, face: Face, size: f32) -> (f32, f32) {
        let metrics = self.fonts[face as usize].line_metrics(size);
        metrics.map_or((size * 0.8, size * 0.2), |(a, d)| (a, -d))
    }

    /// Draw `s` from `x` on `baseline`, both logical; where it ends.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        out: &mut PixmapMut,
        face: Face,
        s: &str,
        size: f32,
        x: f32,
        baseline: f32,
        color: Color,
    ) -> f32 {
        let scale = niwoe_ui::scale::current().factor();
        let mut pen = x * scale;
        let y = (baseline * scale).round() as i32;
        self.stretches(face, s, |font, part| {
            let at = (pen.round() as i32, y);
            niwoe_ui::paint_with_face(out, font, part, at, size * scale, color);
            pen += advance(font, part, size * scale);
        });
        pen / scale
    }
}

fn advance(font: &mut Font, s: &str, px: f32) -> f32 {
    s.chars()
        .filter_map(|c| font.rasterize(c, px).map(|g| g.advance_x))
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_as_wide_as_its_parts() {
        let mut f = Faces::load("NoSuchFamilyNiwoe 11").unwrap();
        for face in ALL {
            let whole = f.width(face, "Größe 5 × 60", 15.0);
            let parts = f.width(face, "Größe", 15.0) + f.width(face, " 5 × 60", 15.0);
            assert!((whole - parts).abs() < 0.01 && whole > 20.0);
        }
        let mut picture = tiny_skia::Pixmap::new(60, 30).unwrap();
        let ink = Color::rgba(255, 255, 255, 255);
        let end = f.draw(
            &mut picture.as_mut(),
            Face::Body,
            "ab",
            15.0,
            3.0,
            20.0,
            ink,
        );
        assert!((end - 3.0 - f.width(Face::Body, "ab", 15.0)).abs() < 0.01);
        assert!(picture.data().iter().any(|b| *b > 0));
    }
}

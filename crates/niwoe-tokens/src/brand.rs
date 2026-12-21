//! The NIWOE brand (the user's originals of 20.12.2026, `assets/brand/`):
//! the wordmark NIW + OE and the mark "OE", a blue ring and three bars,
//! the top one green. Both are lines with round ends, one circle and, in
//! the mark's own drawing for 16 pixels, rounded rectangles; they are
//! drawn from these values (`niwoe_ui::brand`), never from the SVG files
//! at run time.
//!
//! Coordinates are the SVG files' user units. The colours are the files'
//! colours for each mode. Green is otherwise a status colour
//! (`docs/DESIGN.md`, "Farbe"); the top bar of the mark is its one
//! exception, as part of the brand.
//!
//! guard:allow-file: canonical brand colours, taken from the user's SVG
//! originals; the brand is drawn only from here.

use crate::{Color, Palette};

/// Which colour a part of the brand takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// The letters N, I, W and the lower two bars of the E.
    Ink,
    /// The ring, the O.
    Ring,
    /// The top bar of the E, green.
    Top,
}

/// One part of a drawing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shape {
    /// An open line through `points`, stroked with the drawing's width,
    /// round caps and round joins.
    Line {
        points: &'static [(f32, f32)],
        role: Role,
    },
    /// A circle stroked with the drawing's width.
    Ring {
        cx: f32,
        cy: f32,
        r: f32,
        role: Role,
    },
    /// A filled rectangle with rounded corners.
    Bar {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        role: Role,
    },
}

/// One drawing of the brand.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mark {
    /// The SVG `viewBox`: x, y, width, height.
    pub view_box: [f32; 4],
    /// Width of every line and ring.
    pub stroke: f32,
    pub shapes: &'static [Shape],
}

impl Mark {
    /// The ink's extent (left, top, right, bottom): round caps and joins
    /// reach half the stroke beyond every point.
    pub fn ink(&self) -> [f32; 4] {
        let half = self.stroke / 2.0;
        let mut ink = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        let mut grow = |x0: f32, y0: f32, x1: f32, y1: f32| {
            ink = [
                ink[0].min(x0),
                ink[1].min(y0),
                ink[2].max(x1),
                ink[3].max(y1),
            ];
        };
        for shape in self.shapes {
            match *shape {
                Shape::Line { points, .. } => {
                    for &(x, y) in points {
                        grow(x - half, y - half, x + half, y + half);
                    }
                }
                Shape::Ring { cx, cy, r, .. } => {
                    grow(cx - r - half, cy - r - half, cx + r + half, cy + r + half)
                }
                Shape::Bar { x, y, w, h, .. } => grow(x, y, x + w, y + h),
            }
        }
        ink
    }

    pub fn ink_width(&self) -> f32 {
        let [x0, _, x1, _] = self.ink();
        x1 - x0
    }

    pub fn ink_height(&self) -> f32 {
        let [_, y0, _, y1] = self.ink();
        y1 - y0
    }
}

/// The colours of the brand in one mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BrandColors {
    pub ink: Color,
    pub ring: Color,
    pub top: Color,
}

impl BrandColors {
    /// On dark ground (`niwoe_schriftzug_dunkel.svg`).
    pub const DARK: BrandColors = BrandColors {
        ink: Color::rgb(0xe6, 0xf6, 0xff),
        ring: Color::rgb(0x4f, 0xc3, 0xf7),
        top: Color::rgb(0x3d, 0xdc, 0x84),
    };

    /// On light ground (`niwoe_schriftzug_hell.svg`).
    pub const LIGHT: BrandColors = BrandColors {
        ink: Color::rgb(0x12, 0x30, 0x4f),
        ring: Color::rgb(0x2e, 0x9f, 0xdc),
        top: Color::rgb(0x2f, 0xc2, 0x74),
    };

    /// All in one colour (`*_mono.svg`), for example on the accent.
    pub const fn mono(color: Color) -> BrandColors {
        BrandColors {
            ink: color,
            ring: color,
            top: color,
        }
    }

    /// The colours for a mode's palette.
    pub fn for_palette(palette: Palette) -> BrandColors {
        if palette.is_light() {
            Self::LIGHT
        } else {
            Self::DARK
        }
    }

    pub const fn of(self, role: Role) -> Color {
        match role {
            Role::Ink => self.ink,
            Role::Ring => self.ring,
            Role::Top => self.top,
        }
    }
}

/// The drawings of the brand.
pub struct Brand;

impl Brand {
    /// The wordmark (`niwoe_schriftzug_*.svg`): N, I and W as lines, the
    /// ring as O and three bars as E, the middle one shorter.
    pub const WORDMARK: Mark = Mark {
        view_box: [-12.0, -12.0, 636.0, 142.0],
        stroke: 21.0,
        shapes: &[
            Shape::Line {
                points: &[(0.0, 118.0), (0.0, 0.0), (88.0, 118.0), (88.0, 0.0)],
                role: Role::Ink,
            },
            Shape::Line {
                points: &[(150.0, 118.0), (150.0, 0.0)],
                role: Role::Ink,
            },
            Shape::Line {
                points: &[
                    (212.0, 0.0),
                    (252.0, 118.0),
                    (287.0, 30.0),
                    (322.0, 118.0),
                    (362.0, 0.0),
                ],
                role: Role::Ink,
            },
            Shape::Ring {
                cx: 476.0,
                cy: 59.0,
                r: 59.0,
                role: Role::Ring,
            },
            Shape::Line {
                points: &[(546.0, 0.0), (612.0, 0.0)],
                role: Role::Top,
            },
            Shape::Line {
                points: &[(568.0, 59.0), (612.0, 59.0)],
                role: Role::Ink,
            },
            Shape::Line {
                points: &[(546.0, 118.0), (612.0, 118.0)],
                role: Role::Ink,
            },
        ],
    };

    /// The mark "OE" (`niwoe_symbol_*.svg`), for sizes above
    /// [`Brand::SMALL_UP_TO`].
    pub const SYMBOL: Mark = Mark {
        view_box: [0.0, 0.0, 256.0, 256.0],
        stroke: 28.0,
        shapes: &[
            Shape::Ring {
                cx: 86.0,
                cy: 128.0,
                r: 60.0,
                role: Role::Ring,
            },
            Shape::Line {
                points: &[(166.0, 68.0), (230.0, 68.0)],
                role: Role::Top,
            },
            Shape::Line {
                points: &[(186.0, 128.0), (230.0, 128.0)],
                role: Role::Ink,
            },
            Shape::Line {
                points: &[(166.0, 188.0), (230.0, 188.0)],
                role: Role::Ink,
            },
        ],
    };

    /// The mark's own drawing for 16 pixels (`niwoe_symbol_klein_*.svg`):
    /// on whole pixels, the bars as rectangles with small corners.
    pub const SYMBOL_SMALL: Mark = Mark {
        view_box: [0.0, 0.0, 16.0, 16.0],
        stroke: 2.0,
        shapes: &[
            Shape::Ring {
                cx: 5.0,
                cy: 8.0,
                r: 4.0,
                role: Role::Ring,
            },
            Shape::Bar {
                x: 10.0,
                y: 3.0,
                w: 6.0,
                h: 2.0,
                radius: 0.6,
                role: Role::Top,
            },
            Shape::Bar {
                x: 11.0,
                y: 7.0,
                w: 5.0,
                h: 2.0,
                radius: 0.6,
                role: Role::Ink,
            },
            Shape::Bar {
                x: 10.0,
                y: 11.0,
                w: 6.0,
                h: 2.0,
                radius: 0.6,
                role: Role::Ink,
            },
        ],
    };

    /// Up to this many pixels of view box the mark is drawn from its
    /// 16-pixel drawing, above from the large one (scaled further, the
    /// small drawing's whole-pixel bars blur and look heavy).
    pub const SMALL_UP_TO: f32 = 20.0;

    /// The mark for a view box `size` pixels wide.
    pub fn symbol_for(size: f32) -> Mark {
        if size <= Self::SMALL_UP_TO {
            Self::SYMBOL_SMALL
        } else {
            Self::SYMBOL
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ink_reaches_half_a_stroke_beyond_the_points() {
        assert_eq!(Brand::WORDMARK.ink(), [-10.5, -10.5, 622.5, 128.5]);
        assert_eq!(Brand::SYMBOL.ink(), [12.0, 54.0, 244.0, 202.0]);
        assert_eq!(Brand::SYMBOL_SMALL.ink(), [0.0, 3.0, 16.0, 13.0]);
    }

    #[test]
    fn the_ink_lies_inside_the_view_box() {
        for mark in [Brand::WORDMARK, Brand::SYMBOL, Brand::SYMBOL_SMALL] {
            let [vx, vy, vw, vh] = mark.view_box;
            let [x0, y0, x1, y1] = mark.ink();
            assert!(x0 >= vx && y0 >= vy && x1 <= vx + vw && y1 <= vy + vh);
        }
    }

    #[test]
    fn the_mark_is_centred_in_its_box() {
        for mark in [Brand::SYMBOL, Brand::SYMBOL_SMALL] {
            let [vx, vy, vw, vh] = mark.view_box;
            let [x0, y0, x1, y1] = mark.ink();
            assert_eq!((x0 + x1) / 2.0, vx + vw / 2.0);
            assert_eq!((y0 + y1) / 2.0, vy + vh / 2.0);
        }
    }

    #[test]
    fn the_colours_follow_the_mode() {
        assert_eq!(BrandColors::for_palette(Palette::DARK), BrandColors::DARK);
        assert_eq!(BrandColors::for_palette(Palette::LIGHT), BrandColors::LIGHT);
        // The letters keep body-text contrast on the mode's ground.
        assert!(crate::contrast_ratio(BrandColors::DARK.ink, Palette::DARK.background) >= 4.5);
        assert!(crate::contrast_ratio(BrandColors::LIGHT.ink, Palette::LIGHT.background) >= 4.5);
    }

    #[test]
    fn small_sizes_take_the_small_drawing() {
        assert_eq!(Brand::symbol_for(16.0), Brand::SYMBOL_SMALL);
        assert_eq!(Brand::symbol_for(20.0), Brand::SYMBOL_SMALL);
        assert_eq!(Brand::symbol_for(24.0), Brand::SYMBOL);
    }
}

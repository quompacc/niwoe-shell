// guard:allow-file: vector icon artwork uses a normalized 24-unit coordinate grid; colors and raster size come from tokens.
use super::*;
use std::cell::RefCell;
use tiny_skia::{LineCap, LineJoin, Paint, PathBuilder, Stroke};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Symbol {
    Wired(bool),
    Wifi(bool),
    Audio(bool),
    /// Muted.
    Microphone(bool),
    Brightness,
    Battery(u8, bool),
    Bluetooth,
    Performance,
    Power,
    /// The bell; crossed out for "Nicht stören".
    Bell(bool),
    Close,
}

type Entry = (Symbol, Color, Pixmap);
/// Two scales of the common symbols: a bar on each of two monitors.
const MAX_ENTRIES: usize = 64;
thread_local! { static CACHE: RefCell<Vec<Entry>> = const { RefCell::new(Vec::new()) }; }

/// Bounded raster cache, keyed by theme colour and output scale. No icon decoding or rerasterization on idle redraws.
pub(crate) fn icon(symbol: Symbol, color: Color) -> Option<Pixmap> {
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        let side = niwoe_ui::scale::len(STATUS_ICON_SIZE);
        if let Some((_, _, pm)) = cache
            .iter()
            .find(|(s, c, pm)| *s == symbol && *c == color && pm.width() == side)
        {
            return Some(pm.clone());
        }
        let mut pm = Pixmap::new(side, side)?;
        let mut path = PathBuilder::new();
        match symbol {
            Symbol::Bell(muted) => {
                path.move_to(6., 16.5);
                path.line_to(6., 11.);
                path.cubic_to(6., 7.7, 8.7, 5., 12., 5.);
                path.cubic_to(15.3, 5., 18., 7.7, 18., 11.);
                path.line_to(18., 16.5);
                path.line_to(19.5, 18.);
                path.line_to(4.5, 18.);
                path.close();
                path.move_to(10., 20.5);
                path.line_to(14., 20.5);
                if muted {
                    path.move_to(4., 4.);
                    path.line_to(20., 20.);
                }
            }
            Symbol::Close => {
                path.move_to(6.5, 6.5);
                path.line_to(17.5, 17.5);
                path.move_to(17.5, 6.5);
                path.line_to(6.5, 17.5);
            }
            Symbol::Power => {
                path.move_to(12., 3.5);
                path.line_to(12., 11.5);
                path.move_to(7., 6.5);
                path.cubic_to(2.5, 10., 3.5, 18.5, 9.5, 19.8);
                path.cubic_to(15.5, 21., 21.5, 15.5, 19.5, 10.);
                path.cubic_to(19., 8.6, 18.2, 7.4, 17., 6.5);
            }
            Symbol::Bluetooth => {
                path.move_to(12., 2.);
                path.line_to(18., 7.);
                path.line_to(6., 17.);
                path.move_to(12., 22.);
                path.line_to(18., 17.);
                path.line_to(6., 7.);
                path.move_to(12., 2.);
                path.line_to(12., 22.);
            }
            Symbol::Performance => {
                path.move_to(14., 2.);
                path.line_to(5., 14.);
                path.line_to(11., 14.);
                path.line_to(10., 22.);
                path.line_to(19., 10.);
                path.line_to(13., 10.);
                path.close();
            }
            // The same drawing as the network page: a screen would look like
            // the display's symbol beside it.
            Symbol::Wired(connected) => {
                path.move_to(8., 3.);
                path.line_to(16., 3.);
                path.line_to(16., 9.);
                path.line_to(8., 9.);
                path.close();
                path.move_to(12., 9.);
                path.line_to(12., 13.);
                path.move_to(6., 17.);
                path.line_to(6., 13.);
                path.line_to(18., 13.);
                path.line_to(18., 17.);
                for x in [3., 15.] {
                    path.move_to(x, 17.);
                    path.line_to(x + 6., 17.);
                    path.line_to(x + 6., 21.);
                    path.line_to(x, 21.);
                    path.close();
                }
                if !connected {
                    path.move_to(3., 3.);
                    path.line_to(21., 21.);
                }
            }
            Symbol::Wifi(connected) => {
                path.move_to(2., 8.);
                path.quad_to(12., 0., 22., 8.);
                path.move_to(5., 12.);
                path.quad_to(12., 6., 19., 12.);
                path.move_to(8., 16.);
                path.quad_to(12., 12., 16., 16.);
                path.move_to(12., 20.);
                path.line_to(12., 20.1);
                if !connected {
                    path.move_to(3., 3.);
                    path.line_to(21., 21.);
                }
            }
            Symbol::Audio(muted) => {
                path.move_to(3., 9.);
                path.line_to(7., 9.);
                path.line_to(12., 5.);
                path.line_to(12., 19.);
                path.line_to(7., 15.);
                path.line_to(3., 15.);
                path.close();
                if muted {
                    path.move_to(17., 9.);
                    path.line_to(22., 15.);
                    path.move_to(22., 9.);
                    path.line_to(17., 15.);
                } else {
                    path.move_to(16., 8.);
                    path.quad_to(20., 12., 16., 16.);
                    path.move_to(19., 5.);
                    path.quad_to(25., 12., 19., 19.);
                }
            }
            Symbol::Microphone(muted) => {
                path.move_to(9., 6.);
                path.quad_to(9., 3., 12., 3.);
                path.quad_to(15., 3., 15., 6.);
                path.line_to(15., 11.);
                path.quad_to(15., 14., 12., 14.);
                path.quad_to(9., 14., 9., 11.);
                path.close();
                path.move_to(6., 11.);
                path.quad_to(6., 17., 12., 17.);
                path.quad_to(18., 17., 18., 11.);
                path.move_to(12., 17.);
                path.line_to(12., 21.);
                if muted {
                    path.move_to(3., 3.);
                    path.line_to(21., 21.);
                }
            }
            Symbol::Brightness => {
                path.push_circle(12., 12., 4.);
                // The rays, straight and across.
                for (x, y) in [(1., 0.), (0., 1.), (0.707, 0.707), (0.707, -0.707)] {
                    for side in [-1., 1.] {
                        path.move_to(12. + side * x * 7.5, 12. + side * y * 7.5);
                        path.line_to(12. + side * x * 9.5, 12. + side * y * 9.5);
                    }
                }
            }
            Symbol::Battery(level, charging) => {
                path.move_to(2., 6.);
                path.line_to(20., 6.);
                path.line_to(20., 18.);
                path.line_to(2., 18.);
                path.close();
                path.move_to(23., 10.);
                path.line_to(23., 14.);
                if charging {
                    path.move_to(12., 8.);
                    path.line_to(9., 12.);
                    path.line_to(13., 12.);
                    path.line_to(10., 16.);
                } else {
                    for x in 0..level {
                        path.move_to(5. + f32::from(x) * 3., 9.);
                        path.line_to(5. + f32::from(x) * 3., 15.);
                    }
                }
            }
        }
        let mut paint = Paint {
            anti_alias: true,
            ..Paint::default()
        };
        paint.set_color_rgba8(color.r, color.g, color.b, color.a);
        let stroke = Stroke {
            width: 1.5,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };
        pm.stroke_path(
            &path.finish()?,
            &paint,
            &stroke,
            Transform::from_scale(side as f32 / 24., side as f32 / 24.),
            None,
        );
        if cache.len() >= MAX_ENTRIES {
            cache.remove(0);
        }
        cache.push((symbol, color, pm.clone()));
        Some(pm)
    })
}

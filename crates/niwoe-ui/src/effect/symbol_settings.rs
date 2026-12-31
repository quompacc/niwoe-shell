//! Artwork of the settings navigation (Round 5 draft): design, wallpaper,
//! pointer, power, updates, overview, shortcuts; the power symbol also
//! serves the login's "Ausschalten", the moon the session's "Bereitschaft".
//! On the same 24-unit grid as the rest.
use super::{rect, Symbol};
use tiny_skia::PathBuilder;

pub(super) fn settings_artwork(symbol: Symbol, path: &mut PathBuilder) {
    match symbol {
        Symbol::Palette => {
            path.move_to(12., 3.5);
            path.cubic_to(7.3, 3.5, 3.5, 7.3, 3.5, 12.);
            path.cubic_to(3.5, 16.7, 7.3, 20.5, 12., 20.5);
            path.cubic_to(13.2, 20.5, 13.8, 19.6, 13.5, 18.5);
            path.cubic_to(13.1, 17.2, 13.9, 16., 15.3, 16.);
            path.line_to(17., 16.);
            path.cubic_to(18.9, 16., 20.5, 14.4, 20.5, 12.5);
            path.cubic_to(20.5, 7.5, 16.7, 3.5, 12., 3.5);
            path.close();
            for (x, y) in [(7.8, 11.), (10.5, 7.5), (15., 8.)] {
                path.push_circle(x, y, 1.);
            }
        }
        Symbol::Image => {
            rect(path, 3.5, 5., 20.5, 19.);
            path.push_circle(9., 10., 1.6);
            path.move_to(4.5, 17.5);
            path.line_to(9.5, 13.);
            path.line_to(13.5, 16.5);
            path.line_to(16., 14.5);
            path.line_to(19.5, 17.5);
        }
        Symbol::Pointer => {
            path.move_to(6., 3.5);
            path.line_to(18., 10.5);
            path.line_to(12.5, 12.);
            path.line_to(10., 18.);
            path.close();
        }
        Symbol::Battery => {
            rect(path, 3.5, 7.5, 18.5, 16.5);
            path.move_to(20.5, 10.5);
            path.line_to(20.5, 13.5);
        }
        Symbol::Refresh => {
            path.move_to(19.5, 12.);
            path.cubic_to(19.5, 16.14, 16.14, 19.5, 12., 19.5);
            path.cubic_to(7.86, 19.5, 4.5, 16.14, 4.5, 12.);
            path.cubic_to(4.5, 7.86, 7.86, 4.5, 12., 4.5);
            path.cubic_to(13.99, 4.5, 15.89, 5.29, 17.3, 6.7);
            path.move_to(19.5, 4.5);
            path.line_to(19.5, 8.5);
            path.line_to(15.5, 8.5);
        }
        Symbol::Eye => {
            path.move_to(2.8, 12.);
            path.cubic_to(5.2, 7.6, 8.4, 5.6, 12., 5.6);
            path.cubic_to(15.6, 5.6, 18.8, 7.6, 21.2, 12.);
            path.cubic_to(18.8, 16.4, 15.6, 18.4, 12., 18.4);
            path.cubic_to(8.4, 18.4, 5.2, 16.4, 2.8, 12.);
            path.close();
            path.push_circle(12., 12., 2.9);
        }
        Symbol::Info => {
            path.push_circle(12., 12., 8.5);
            path.move_to(12., 11.);
            path.line_to(12., 16.5);
            path.move_to(12., 7.5);
            path.line_to(12., 7.6);
        }
        Symbol::Power => {
            // An open ring with the stroke through its gap.
            path.move_to(16.6, 6.4);
            path.cubic_to(20.4, 8.9, 21.2, 14.2, 18.4, 17.7);
            path.cubic_to(15.3, 21.7, 8.7, 21.7, 5.6, 17.7);
            path.cubic_to(2.8, 14.2, 3.6, 8.9, 7.4, 6.4);
            path.move_to(12., 3.5);
            path.line_to(12., 11.5);
        }
        Symbol::Sleep => {
            // A crescent: the outer arc of a circle round (12, 12), closed
            // by the inner arc of a circle round (17, 7) that cuts it.
            path.move_to(20.43, 13.11);
            arc(path, (12., 12., 8.5), 7.5, 262.5);
            arc(path, (17., 7., 7.), 209.3, 60.7);
            path.close();
        }
        Symbol::ChevronLeft => {
            path.move_to(14.5, 6.5);
            path.line_to(9., 12.);
            path.line_to(14.5, 17.5);
        }
        Symbol::Shortcut => {
            // Two keys, each with its letter as a short stroke.
            rect(path, 2.5, 7., 11., 17.);
            rect(path, 13., 7., 21.5, 17.);
            path.move_to(5.5, 10.5);
            path.line_to(8., 10.5);
            path.move_to(16., 10.5);
            path.line_to(18.5, 10.5);
        }
        Symbol::Terminal => {
            // A window with a prompt and the place to type.
            rect(path, 3., 4., 21., 20.);
            path.move_to(7., 9.);
            path.line_to(10., 12.);
            path.line_to(7., 15.);
            path.move_to(13., 15.);
            path.line_to(17., 15.);
        }
        Symbol::Warning => {
            path.move_to(12., 3.5);
            path.line_to(21.5, 20.);
            path.line_to(2.5, 20.);
            path.close();
            path.move_to(12., 9.5);
            path.line_to(12., 13.5);
            path.move_to(12., 16.5);
            path.line_to(12., 16.6);
        }
        Symbol::Keyboard => {
            rect(path, 2.5, 6., 21.5, 18.);
            for x in [6.5, 10., 13.5, 17.] {
                path.move_to(x, 10.);
                path.line_to(x + 0.1, 10.);
            }
            path.move_to(8., 14.);
            path.line_to(16., 14.);
        }
        _ => {}
    }
}

/// Line segments along a circle `(cx, cy, r)` from one angle to another
/// (degrees, y down), continuing the current contour.
fn arc(path: &mut PathBuilder, (cx, cy, r): (f32, f32, f32), from: f32, to: f32) {
    const STEPS: u16 = 16;
    for step in 1..=STEPS {
        let angle = (from + (to - from) * f32::from(step) / f32::from(STEPS)).to_radians();
        path.line_to(cx + r * angle.cos(), cy + r * angle.sin());
    }
}

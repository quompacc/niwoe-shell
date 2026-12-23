//! Artwork of the image viewer's controls, on the same 24-unit grid as the
//! rest.
use super::Symbol;
use tiny_skia::PathBuilder;

pub(super) fn media_artwork(symbol: Symbol, path: &mut PathBuilder) {
    match symbol {
        Symbol::Plus => {
            path.move_to(12., 5.);
            path.line_to(12., 19.);
            path.move_to(5., 12.);
            path.line_to(19., 12.);
        }
        Symbol::Minus => {
            path.move_to(5., 12.);
            path.line_to(19., 12.);
        }
        // A picture and the arrow that turns it to the right.
        Symbol::Turn => {
            path.move_to(4., 11.);
            path.line_to(14., 11.);
            path.line_to(14., 21.);
            path.line_to(4., 21.);
            path.close();
            path.move_to(9., 6.);
            path.line_to(14., 6.);
            path.cubic_to(17.3, 6., 19., 7.7, 19., 11.);
            path.line_to(19., 15.);
            path.move_to(15.8, 12.);
            path.line_to(19., 15.2);
            path.line_to(22.2, 12.);
        }
        Symbol::Fullscreen => {
            for (x, y) in [(4., 4.), (20., 4.), (20., 20.), (4., 20.)] {
                let inward = |v: f32| if v < 12. { v + 5. } else { v - 5. };
                path.move_to(inward(x), y);
                path.line_to(x, y);
                path.line_to(x, inward(y));
            }
        }
        _ => {}
    }
}

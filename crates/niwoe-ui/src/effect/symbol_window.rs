//! Artwork of windows: the program itself and the buttons at its corner.
use super::{rect, Symbol};
use tiny_skia::PathBuilder;

pub(super) fn window_artwork(symbol: Symbol, path: &mut PathBuilder) {
    match symbol {
        Symbol::Close => {
            path.move_to(6.5, 6.5);
            path.line_to(17.5, 17.5);
            path.move_to(17.5, 6.5);
            path.line_to(6.5, 17.5);
        }
        Symbol::Maximize => rect(path, 5., 5., 19., 19.),
        Symbol::Workspace => {
            path.move_to(12., 2.);
            path.line_to(21., 7.);
            path.line_to(21., 17.);
            path.line_to(12., 22.);
            path.line_to(3., 17.);
            path.line_to(3., 7.);
            path.close();
            path.move_to(3., 7.);
            path.line_to(12., 12.);
            path.line_to(21., 7.);
            path.move_to(12., 12.);
            path.line_to(12., 22.);
        }
        _ => {
            rect(path, 3., 4., 21., 20.);
            path.move_to(3., 9.);
            path.line_to(21., 9.);
            if symbol == Symbol::App {
                path.move_to(9., 9.);
                path.line_to(9., 20.);
            }
        }
    }
}

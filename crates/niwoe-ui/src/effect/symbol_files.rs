//! Artwork of the file dialog (approved draft "NIWOE Dateidialog"): the
//! places in its sidebar and the step forward in its path bar. On the same
//! 24-unit grid as the rest.
use super::Symbol;
use tiny_skia::PathBuilder;

pub(super) fn files_artwork(symbol: Symbol, path: &mut PathBuilder) {
    match symbol {
        Symbol::ChevronRight => {
            path.move_to(9., 6.);
            path.line_to(15., 12.);
            path.line_to(9., 18.);
        }
        Symbol::Music => {
            path.move_to(9., 18.);
            path.line_to(9., 5.);
            path.line_to(21., 3.);
            path.line_to(21., 16.);
            path.push_circle(6., 18., 3.);
            path.push_circle(18., 16., 3.);
        }
        Symbol::Video => {
            path.move_to(2., 6.);
            path.line_to(16., 6.);
            path.line_to(16., 18.);
            path.line_to(2., 18.);
            path.close();
            path.move_to(16., 10.);
            path.line_to(22., 7.);
            path.line_to(22., 17.);
            path.line_to(16., 14.);
        }
        Symbol::Bookmark => {
            path.move_to(6., 3.);
            path.line_to(18., 3.);
            path.line_to(18., 21.);
            path.line_to(12., 16.5);
            path.line_to(6., 21.);
            path.close();
        }
        _ => {}
    }
}

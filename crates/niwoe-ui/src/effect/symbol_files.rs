//! Artwork of the file dialog (approved draft "NIWOE Dateidialog"): the
//! places in its sidebar and the step forward in its path bar; the
//! categories of the settings page "Standard-Apps". On the same 24-unit
//! grid as the rest.
use super::{rect, Symbol};
use tiny_skia::PathBuilder;

pub(super) fn files_artwork(symbol: Symbol, path: &mut PathBuilder) {
    match symbol {
        // "Vorschau": long lines go on in the next row.
        Symbol::LineWrap => {
            path.move_to(4., 6.);
            path.line_to(20., 6.);
            path.move_to(4., 12.);
            path.line_to(17., 12.);
            path.cubic_to(21., 12., 21., 18., 17., 18.);
            path.line_to(11., 18.);
            path.move_to(14., 15.);
            path.line_to(11., 18.);
            path.line_to(14., 21.);
            path.move_to(4., 18.);
            path.line_to(7., 18.);
        }
        Symbol::Reply | Symbol::ReplyAll | Symbol::Forward => {
            // To the left; forwarding goes to the right.
            let x = |x: f32| {
                if symbol == Symbol::Forward {
                    24. - x
                } else {
                    x
                }
            };
            let by = if symbol == Symbol::ReplyAll { 4.5 } else { 0. };
            path.move_to(x(8.5 + by), 5.);
            path.line_to(x(3. + by), 10.5);
            path.line_to(x(8.5 + by), 16.);
            path.move_to(x(3. + by), 10.5);
            path.line_to(x(14.), 10.5);
            path.cubic_to(x(18.5), 10.5, x(21.), 13., x(21.), 19.);
            if by > 0. {
                path.move_to(8.5, 5.);
                path.line_to(3., 10.5);
                path.line_to(8.5, 16.);
            }
        }
        Symbol::Send => {
            path.move_to(21., 3.);
            path.line_to(3., 10.);
            path.line_to(10.5, 13.5);
            path.line_to(14., 21.);
            path.close();
            path.move_to(21., 3.);
            path.line_to(10.5, 13.5);
        }
        Symbol::Paperclip => {
            path.move_to(20., 11.);
            path.line_to(11.5, 19.5);
            path.cubic_to(8., 23., 2., 17.5, 5.5, 13.5);
            path.line_to(14., 5.);
            path.cubic_to(16.5, 2.5, 20.5, 6.5, 18., 9.);
            path.line_to(9.8, 17.2);
            path.cubic_to(8.5, 18.5, 6.4, 16.6, 7.8, 15.2);
            path.line_to(15., 8.);
        }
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
        Symbol::Pencil => {
            path.move_to(4., 20.);
            path.line_to(4., 16.);
            path.line_to(15., 5.);
            path.line_to(19., 9.);
            path.line_to(8., 20.);
            path.close();
            path.move_to(13., 7.);
            path.line_to(17., 11.);
        }
        Symbol::FolderPlus => {
            path.move_to(3., 6.);
            path.line_to(9., 6.);
            path.line_to(11., 8.);
            path.line_to(21., 8.);
            path.line_to(21., 19.);
            path.line_to(3., 19.);
            path.close();
            path.move_to(12., 11.);
            path.line_to(12., 16.);
            path.move_to(9.5, 13.5);
            path.line_to(14.5, 13.5);
        }
        Symbol::Eject => {
            path.move_to(12., 5.);
            path.line_to(19., 13.);
            path.line_to(5., 13.);
            path.close();
            path.move_to(5., 18.);
            path.line_to(19., 18.);
        }
        Symbol::Mail => {
            path.move_to(3., 6.);
            path.line_to(21., 6.);
            path.line_to(21., 18.);
            path.line_to(3., 18.);
            path.close();
            path.move_to(3., 7.);
            path.line_to(12., 13.);
            path.line_to(21., 7.);
        }
        Symbol::TextLines => {
            for (y, end) in [(6., 20.), (10., 20.), (14., 20.), (18., 14.)] {
                path.move_to(4., y);
                path.line_to(end, y);
            }
        }
        Symbol::Calendar => {
            rect(path, 4., 5., 20., 20.);
            for (x, y, to) in [
                (4., 10., (20., 10.)),
                (8., 2.5, (8., 7.)),
                (16., 2.5, (16., 7.)),
            ] {
                path.move_to(x, y);
                path.line_to(to.0, to.1);
            }
        }
        Symbol::Archive => {
            path.move_to(3., 4.);
            path.line_to(21., 4.);
            path.line_to(21., 8.);
            path.line_to(3., 8.);
            path.close();
            path.move_to(5., 8.);
            path.line_to(5., 20.);
            path.line_to(19., 20.);
            path.line_to(19., 8.);
            path.move_to(10., 12.);
            path.line_to(14., 12.);
        }
        _ => {}
    }
}

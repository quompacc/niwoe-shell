//! Artwork of the image viewer, the music collection and the file manager, on the same 24-unit grid as the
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
        Symbol::Menu => {
            for y in [7., 12., 17.] {
                path.move_to(4., y);
                path.line_to(20., y);
            }
        }
        // A window with two folders beside each other.
        Symbol::Halves => {
            path.move_to(3., 5.);
            path.line_to(21., 5.);
            path.line_to(21., 19.);
            path.line_to(3., 19.);
            path.close();
            path.move_to(12., 5.);
            path.line_to(12., 19.);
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
        Symbol::Disc => {
            path.push_circle(12., 12., 9.);
            path.push_circle(12., 12., 2.5);
        }
        Symbol::Start => triangle(path, 8., 19., 7.),
        Symbol::Pause => {
            path.move_to(8.5, 6.);
            path.line_to(8.5, 18.);
            path.move_to(15.5, 6.);
            path.line_to(15.5, 18.);
        }
        Symbol::Previous => {
            triangle(path, 18., 9., 6.);
            path.move_to(6., 6.);
            path.line_to(6., 18.);
        }
        Symbol::Next => {
            triangle(path, 6., 15., 6.);
            path.move_to(18., 6.);
            path.line_to(18., 18.);
        }
        Symbol::Shuffle => {
            line(path, &[(3., 7.), (7., 7.), (17., 17.), (21., 17.)]);
            line(path, &[(3., 17.), (7., 17.), (10., 14.)]);
            line(path, &[(14., 10.), (17., 7.), (21., 7.)]);
            line(path, &[(18., 4.), (21., 7.), (18., 10.)]);
            line(path, &[(18., 14.), (21., 17.), (18., 20.)]);
        }
        Symbol::Queue => {
            for (y, end) in [(5., 20.), (10., 20.), (15., 13.), (20., 13.)] {
                line(path, &[(4., y), (end, y)]);
            }
        }
        Symbol::Trash => {
            line(path, &[(4., 7.), (20., 7.)]);
            line(path, &[(9., 7.), (9., 4.), (15., 4.), (15., 7.)]);
            line(path, &[(6., 7.), (7., 20.), (17., 20.), (18., 7.)]);
            line(path, &[(10., 11.), (10., 16.)]);
            line(path, &[(14., 11.), (14., 16.)]);
        }
        Symbol::Copy => {
            line(path, &[(9., 9.), (20., 9.), (20., 20.), (9., 20.)]);
            path.close();
            line(
                path,
                &[(15., 9.), (15., 4.), (4., 4.), (4., 15.), (9., 15.)],
            );
        }
        Symbol::Cut => {
            path.push_circle(6., 18., 3.);
            path.push_circle(18., 18., 3.);
            line(path, &[(7.8, 15.6), (17., 3.)]);
            line(path, &[(16.2, 15.6), (7., 3.)]);
        }
        Symbol::Paste => {
            line(path, &[(9., 5.), (5., 5.), (5., 21.), (19., 21.)]);
            line(path, &[(19., 21.), (19., 5.), (15., 5.)]);
            line(path, &[(9., 3.), (15., 3.), (15., 7.), (9., 7.)]);
            path.close();
        }
        Symbol::Undo => {
            line(path, &[(9., 5.), (4., 10.), (9., 15.)]);
            path.move_to(4., 10.);
            path.line_to(14., 10.);
            path.cubic_to(21.5, 10., 21.5, 20., 14., 20.);
            path.line_to(11., 20.);
        }
        Symbol::Phone => {
            line(path, &[(7., 2.), (17., 2.), (17., 22.), (7., 22.)]);
            path.close();
            line(path, &[(10.5, 18.5), (13.5, 18.5)]);
        }
        Symbol::Usb => {
            line(path, &[(7., 9.), (17., 9.), (17., 22.), (7., 22.)]);
            path.close();
            line(path, &[(9., 9.), (9., 3.), (15., 3.), (15., 9.)]);
        }
        Symbol::Key => {
            path.push_circle(8., 16., 4.);
            line(path, &[(11., 13.), (20., 4.)]);
            line(path, &[(16., 8.), (19., 11.)]);
        }
        _ => {}
    }
}

fn line(path: &mut PathBuilder, points: &[(f32, f32)]) {
    for (i, &(x, y)) in points.iter().enumerate() {
        if i == 0 {
            path.move_to(x, y);
        } else {
            path.line_to(x, y);
        }
    }
}

/// From a base at `x` to a tip at `tip`, `half` high on either side.
fn triangle(path: &mut PathBuilder, x: f32, tip: f32, half: f32) {
    line(path, &[(x, 12. - half), (tip, 12.), (x, 12. + half)]);
    path.close();
}

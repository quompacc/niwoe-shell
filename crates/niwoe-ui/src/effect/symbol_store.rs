//! Artwork of the store "Programme" (approved draft "NIWOE Store im Hub"):
//! its navigation, the categories, the shield of a signed source and the
//! bag of the store itself. On
//! the same 24-unit grid as the rest, traced from the draft's outlines.
use super::{rect, Symbol};
use tiny_skia::PathBuilder;

fn line(path: &mut PathBuilder, points: &[(f32, f32)]) {
    if let Some((&(x, y), rest)) = points.split_first() {
        path.move_to(x, y);
        for &(x, y) in rest {
            path.line_to(x, y);
        }
    }
}

pub(super) fn store_artwork(symbol: Symbol, path: &mut PathBuilder) {
    match symbol {
        Symbol::Compass => {
            path.push_circle(12., 12., 9.);
            line(
                path,
                &[(15.5, 8.5), (13.5, 13.5), (8.5, 15.5), (10.5, 10.5)],
            );
            path.close();
        }
        Symbol::CheckCircle => {
            path.push_circle(12., 12., 9.);
            line(path, &[(8., 12.5), (11., 15.5), (16., 9.5)]);
        }
        Symbol::Globe => {
            path.push_circle(12., 12., 9.);
            line(path, &[(3., 12.), (21., 12.)]);
            path.move_to(12., 3.);
            path.cubic_to(15., 6.5, 15., 17.5, 12., 21.);
            path.move_to(12., 3.);
            path.cubic_to(9., 6.5, 9., 17.5, 12., 21.);
        }
        Symbol::Document => {
            line(
                path,
                &[(7., 3.), (14., 3.), (18., 7.), (18., 21.), (7., 21.)],
            );
            path.close();
            line(path, &[(14., 3.), (14., 7.), (18., 7.)]);
            line(path, &[(10., 12.), (15., 12.)]);
            line(path, &[(10., 16.), (15., 16.)]);
        }
        Symbol::Play => {
            rect(path, 3., 5., 21., 19.);
            line(path, &[(10., 9.), (15., 12.), (10., 15.)]);
            path.close();
        }
        Symbol::Brush => {
            path.move_to(4., 20.);
            path.cubic_to(7., 20., 8., 18.5, 8., 16.5);
            path.cubic_to(8., 14.5, 9.5, 13., 11., 13.);
            path.cubic_to(12.5, 13., 14., 14.5, 14., 16.);
            line(path, &[(11., 13.), (20., 4.)]);
        }
        Symbol::Code => {
            line(path, &[(8., 8.), (4., 12.), (8., 16.)]);
            line(path, &[(16., 8.), (20., 12.), (16., 16.)]);
            line(path, &[(13., 6.), (11., 18.)]);
        }
        Symbol::Gamepad => {
            rect(path, 3., 8., 21., 17.);
            line(path, &[(8., 11.), (8., 14.)]);
            line(path, &[(6.5, 12.5), (9.5, 12.5)]);
            path.push_circle(15.5, 12.5, 0.6);
            path.push_circle(18., 12.5, 0.6);
        }
        Symbol::Sun => {
            path.push_circle(12., 12., 3.);
            for (a, b) in [
                ((12., 3.), (12., 6.)),
                ((12., 18.), (12., 21.)),
                ((3., 12.), (6., 12.)),
                ((18., 12.), (21., 12.)),
                ((5.6, 5.6), (7.7, 7.7)),
                ((16.3, 16.3), (18.4, 18.4)),
                ((5.6, 18.4), (7.7, 16.3)),
                ((16.3, 7.7), (18.4, 5.6)),
            ] {
                line(path, &[a, b]);
            }
        }
        Symbol::Package => {
            line(
                path,
                &[
                    (4., 8.),
                    (12., 4.),
                    (20., 8.),
                    (20., 16.),
                    (12., 20.),
                    (4., 16.),
                ],
            );
            path.close();
            line(path, &[(4., 8.), (12., 12.), (20., 8.)]);
            line(path, &[(12., 12.), (12., 20.)]);
        }
        Symbol::Shield => {
            line(path, &[(12., 3.), (19., 6.), (19., 11.)]);
            path.cubic_to(19., 16., 15.5, 19., 12., 21.);
            path.cubic_to(8.5, 19., 5., 16., 5., 11.);
            path.line_to(5., 6.);
            path.close();
            line(path, &[(9., 12.), (11., 14.), (15., 10.)]);
        }
        Symbol::Store => {
            line(path, &[(5., 8.), (19., 8.), (18., 21.), (6., 21.)]);
            path.close();
            path.move_to(9., 11.);
            path.line_to(9., 7.);
            path.cubic_to(9., 3., 15., 3., 15., 7.);
            path.line_to(15., 11.);
        }
        _ => {}
    }
}

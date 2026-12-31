//! Artwork of the weather: a cloud, alone or with what falls from it, and
//! the sun behind one. Sun and moon are those of the store and the session.
//! On the same 24-unit grid as the rest.
use super::Symbol;
use tiny_skia::PathBuilder;

/// A cloud whose flat side lies at `y`, `x` further right.
fn cloud(path: &mut PathBuilder, x: f32, y: f32) {
    path.move_to(x + 7., y);
    path.line_to(x + 17., y);
    path.cubic_to(x + 22.2, y, x + 22.2, y - 7., x + 17.2, y - 7.2);
    path.cubic_to(x + 16.6, y - 13., x + 8.4, y - 13.4, x + 7.2, y - 7.8);
    path.cubic_to(x + 1.8, y - 8., x + 1.6, y, x + 7., y);
    path.close();
}

fn lines(path: &mut PathBuilder, lines: &[[f32; 4]]) {
    for [ax, ay, bx, by] in lines {
        path.move_to(*ax, *ay);
        path.line_to(*bx, *by);
    }
}

pub(super) fn weather_artwork(symbol: Symbol, path: &mut PathBuilder) {
    match symbol {
        Symbol::Cloud => cloud(path, 0., 18.),
        Symbol::SunCloud => {
            cloud(path, 0.5, 20.);
            path.move_to(5.2, 10.6);
            path.cubic_to(3.6, 6.8, 7.8, 3.8, 11., 6.2);
            lines(
                path,
                &[
                    [7.8, 1.6, 7.8, 2.6],
                    [1.4, 8., 2.4, 8.],
                    [3.2, 3.4, 4., 4.2],
                ],
            );
        }
        Symbol::Fog => {
            cloud(path, 0., 14.);
            lines(path, &[[5., 17.5, 19., 17.5], [8., 21., 16., 21.]]);
        }
        Symbol::Rain => {
            cloud(path, 0., 14.);
            let drops = [
                [8.5, 17., 7.3, 21.],
                [12.6, 17., 11.4, 21.],
                [16.7, 17., 15.5, 21.],
            ];
            lines(path, &drops);
        }
        Symbol::Snow => {
            cloud(path, 0., 14.);
            for (x, y) in [(7.5, 17.6), (12., 20.8), (16.5, 17.6)] {
                path.push_circle(x, y, 0.7);
            }
        }
        _ => {
            cloud(path, 0., 14.);
            path.move_to(13., 15.5);
            path.line_to(10.4, 18.8);
            path.line_to(13.6, 18.8);
            path.line_to(11., 22.2);
        }
    }
}

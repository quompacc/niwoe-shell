//! The tool's line symbols, as in the approved draft: area corners,
//! screen, window, camera, video camera, pointer, speaker, cross, dot.
// guard:allow-file: symbol artwork on a normalized 24-unit grid; colour and size come from the caller (tokens).

use niwoe_tokens::Color;
use tiny_skia::{
    FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, PixmapMut, Stroke, Transform,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Glyph {
    Area,
    Screen,
    Window,
    Photo,
    Video,
    Pointer,
    Sound,
    /// A sheet over another one.
    Copy,
    Close,
    /// A filled dot: the video shutter and the recording mark.
    Dot,
}

/// Stroke width on the 24-unit grid.
const LINE: f32 = 1.8;
/// A circle's quarter as one cubic.
const K: f32 = 0.552_284_8;

fn rounded(pb: &mut PathBuilder, x: f32, y: f32, w: f32, h: f32, r: f32) {
    let (x1, y1) = (x + w, y + h);
    let k = K * r;
    pb.move_to(x + r, y);
    pb.line_to(x1 - r, y);
    pb.cubic_to(x1 - r + k, y, x1, y + r - k, x1, y + r);
    pb.line_to(x1, y1 - r);
    pb.cubic_to(x1, y1 - r + k, x1 - r + k, y1, x1 - r, y1);
    pb.line_to(x + r, y1);
    pb.cubic_to(x + r - k, y1, x, y1 - r + k, x, y1 - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    pb.close();
}

fn circle(pb: &mut PathBuilder, cx: f32, cy: f32, r: f32) {
    rounded(pb, cx - r, cy - r, 2.0 * r, 2.0 * r, r);
}

fn polyline(pb: &mut PathBuilder, points: &[(f32, f32)], close: bool) {
    let Some(((x, y), rest)) = points.split_first() else {
        return;
    };
    pb.move_to(*x, *y);
    for (x, y) in rest {
        pb.line_to(*x, *y);
    }
    if close {
        pb.close();
    }
}

fn path(glyph: Glyph) -> Option<Path> {
    let mut pb = PathBuilder::new();
    match glyph {
        Glyph::Area => {
            polyline(&mut pb, &[(4., 9.), (4., 4.), (9., 4.)], false);
            polyline(&mut pb, &[(15., 4.), (20., 4.), (20., 9.)], false);
            polyline(&mut pb, &[(20., 15.), (20., 20.), (15., 20.)], false);
            polyline(&mut pb, &[(9., 20.), (4., 20.), (4., 15.)], false);
        }
        Glyph::Screen => {
            rounded(&mut pb, 3., 4., 18., 12., 2.);
            polyline(&mut pb, &[(9., 20.), (15., 20.)], false);
            polyline(&mut pb, &[(12., 16.), (12., 20.)], false);
        }
        Glyph::Window => {
            rounded(&mut pb, 3., 5., 18., 14., 2.);
            polyline(&mut pb, &[(3., 9.), (21., 9.)], false);
        }
        Glyph::Photo => {
            polyline(
                &mut pb,
                &[
                    (4., 8.5),
                    (7.5, 7.),
                    (9., 5.),
                    (15., 5.),
                    (16.5, 7.),
                    (20., 8.5),
                ],
                false,
            );
            rounded(&mut pb, 4., 7., 16., 12., 1.5);
            circle(&mut pb, 12., 13., 3.5);
        }
        Glyph::Video => {
            rounded(&mut pb, 3., 6., 12., 12., 2.);
            polyline(
                &mut pb,
                &[(15., 10.5), (21., 7.), (21., 17.), (15., 13.5)],
                false,
            );
        }
        Glyph::Pointer => polyline(
            &mut pb,
            &[
                (6., 3.5),
                (17.5, 12.5),
                (12.5, 13.3),
                (15.5, 19.5),
                (13.1, 20.6),
                (10.1, 14.3),
                (6., 18.),
            ],
            true,
        ),
        Glyph::Sound => {
            polyline(
                &mut pb,
                &[
                    (4., 9.5),
                    (7.5, 9.5),
                    (12., 6.),
                    (12., 18.),
                    (7.5, 14.5),
                    (4., 14.5),
                ],
                true,
            );
            pb.move_to(15.5, 9.);
            pb.cubic_to(17.5, 10.5, 17.5, 13.5, 15.5, 15.);
            pb.move_to(18., 6.5);
            pb.cubic_to(21.5, 9.5, 21.5, 14.5, 18., 17.5);
        }
        Glyph::Copy => {
            rounded(&mut pb, 9., 9., 11., 11., 2.);
            polyline(
                &mut pb,
                &[(5.5, 15.), (4., 15.), (4., 4.), (15., 4.), (15., 5.5)],
                false,
            );
        }
        Glyph::Close => {
            polyline(&mut pb, &[(6.5, 6.5), (17.5, 17.5)], false);
            polyline(&mut pb, &[(17.5, 6.5), (6.5, 17.5)], false);
        }
        Glyph::Dot => circle(&mut pb, 12., 12., 6.),
    }
    pb.finish()
}

/// Draw `glyph` `size` pixels square with its top left at `(x, y)`.
pub fn draw(out: &mut PixmapMut, glyph: Glyph, x: f32, y: f32, size: f32, color: Color) {
    let Some(path) = path(glyph) else {
        return;
    };
    let mut paint = Paint::default();
    paint.set_color_rgba8(color.r, color.g, color.b, color.a);
    paint.anti_alias = true;
    let scale = size / 24.0;
    let transform = Transform::from_row(scale, 0.0, 0.0, scale, x, y);
    if glyph == Glyph::Dot {
        out.fill_path(&path, &paint, FillRule::Winding, transform, None);
        return;
    }
    let stroke = Stroke {
        width: LINE,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Stroke::default()
    };
    out.stroke_path(&path, &paint, &stroke, transform, None);
}

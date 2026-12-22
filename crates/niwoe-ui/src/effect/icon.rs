//! Draw a cached icon or symbol centred in an area, pixel for pixel when it
//! was rasterized for the current scale.
use tiny_skia::{FilterQuality, Pixmap, PixmapMut, PixmapPaint, Transform};

use crate::{scale, Rect};

/// Paint `image`, an icon meant to be `size` logical pixels large, centred
/// in `area`. A picture of another size (an icon that is not loaded for this
/// scale yet) is fitted to `size`; at scale 1 a smaller one keeps its pixels.
pub fn paint_icon(canvas: &mut PixmapMut<'_>, image: &Pixmap, area: Rect, size: u32) {
    let area = scale::rect(area);
    let (w, h) = (image.width() as i32, image.height() as i32);
    let target = scale::len(size);
    let side = w.max(h) as u32;
    if side == target || (scale::current() == scale::Scale::ONE && side < target) {
        canvas.draw_pixmap(
            area.x + (area.width - w) / 2,
            area.y + (area.height - h) / 2,
            image.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
        return;
    }
    let factor = target as f32 / w.max(h) as f32;
    let x = area.x as f32 + (area.width as f32 - w as f32 * factor) / 2.0;
    let y = area.y as f32 + (area.height as f32 - h as f32 * factor) / 2.0;
    canvas.draw_pixmap(
        0,
        0,
        image.as_ref(),
        &PixmapPaint {
            quality: FilterQuality::Bilinear,
            ..PixmapPaint::default()
        },
        Transform::from_scale(factor, factor).post_translate(x.round(), y.round()),
        None,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn extent(canvas: &Pixmap) -> (u32, u32, u32, u32) {
        let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
        for y in 0..canvas.height() {
            for x in 0..canvas.width() {
                if canvas.pixel(x, y).unwrap().alpha() > 0 {
                    (x0, y0) = (x0.min(x), y0.min(y));
                    (x1, y1) = (x1.max(x + 1), y1.max(y + 1));
                }
            }
        }
        (x0, y0, x1, y1)
    }

    #[test]
    fn small_and_fitting_rasters_cover_the_same_place() {
        let _scale = scale::enter(scale::Scale::whole(2));
        let area = Rect {
            x: 10,
            y: 10,
            width: 20,
            height: 20,
        };
        for side in [16, 32] {
            let mut image = Pixmap::new(side, side).unwrap();
            image.fill(tiny_skia::Color::WHITE);
            let mut canvas = Pixmap::new(80, 80).unwrap();
            paint_icon(&mut canvas.as_mut(), &image, area, 16);
            assert_eq!(extent(&canvas), (24, 24, 56, 56), "raster of {side}");
        }
    }
}

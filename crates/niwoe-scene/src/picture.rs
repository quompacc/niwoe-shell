//! Small pictures out of files somebody else made: covers, the faces of
//! contacts. Decoded with limits, cut to a square, drawn with round corners.

use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageReader, Limits};
use tiny_skia::{
    FillRule, FilterQuality, Paint, Pattern, Pixmap, PixmapMut, SpreadMode, Transform,
};

use crate::draw::rounded;
use crate::kit::Rect;

const MAX_SIDE: u32 = 12_000;
const MAX_DECODED: u64 = 512 << 20;

/// A PNG, JPEG or WebP, turned as its camera noted.
pub fn decode(bytes: &[u8]) -> Option<DynamicImage> {
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(MAX_DECODED);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().ok()?;
    let turned = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let mut image = DynamicImage::from_decoder(decoder).ok()?;
    image.apply_orientation(turned);
    Some(image)
}

/// The middle of the picture, at most `most` wide.
pub fn square(image: &DynamicImage, most: u32) -> DynamicImage {
    let side = image.width().min(image.height());
    let (x, y) = ((image.width() - side) / 2, (image.height() - side) / 2);
    let cut = image.crop_imm(x, y, side, side);
    if side > most {
        cut.resize_exact(most, most, FilterType::Lanczos3)
    } else {
        cut
    }
}

pub fn jpeg(image: &DynamicImage) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    JpegEncoder::new_with_quality(&mut out, 90)
        .encode_image(&image.to_rgb8())
        .ok()?;
    Some(out)
}

/// The square `image` with `side` pixels.
pub fn pixmap(image: &DynamicImage, side: u32) -> Option<Pixmap> {
    if side == 0 {
        return None;
    }
    let filter = if side < image.width() {
        FilterType::Lanczos3
    } else {
        FilterType::CatmullRom
    };
    let scaled = image.resize_exact(side, side, filter).to_rgb8();
    let mut out = Pixmap::new(side, side)?;
    let pixels = out.data_mut().as_chunks_mut::<4>().0;
    for (to, from) in pixels.iter_mut().zip(scaled.pixels()) {
        *to = [from[0], from[1], from[2], 255];
    }
    Some(out)
}

/// The pixels a square picture `width` wide has on this screen.
pub fn side(width: f32) -> u32 {
    niwoe_ui::scale::len(width.round() as u32)
}

/// Pixel for pixel: `image` was made with [`side`] for `r`.
pub fn paint(out: &mut PixmapMut, image: &Pixmap, r: Rect, radius: f32) {
    let Some(path) = rounded(r.x, r.y, r.w, r.h, radius) else {
        return;
    };
    let factor = niwoe_ui::scale::current().factor();
    let snap = |v: f32| (v * factor).round() / factor;
    let place = Transform::from_row(1.0 / factor, 0.0, 0.0, 1.0 / factor, snap(r.x), snap(r.y));
    let nearest = FilterQuality::Nearest;
    let paint = Paint {
        shader: Pattern::new(image.as_ref(), SpreadMode::Pad, nearest, 1.0, place),
        anti_alias: true,
        ..Paint::default()
    };
    let whole = niwoe_ui::scale::transform();
    out.fill_path(&path, &paint, FillRule::Winding, whole, None);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_is_cut_to_its_middle_square() {
        let mut wide = image::RgbImage::new(300, 100);
        for (x, _, px) in wide.enumerate_pixels_mut() {
            *px = image::Rgb(if (100..200).contains(&x) {
                [250, 0, 0]
            } else {
                [0, 0, 250]
            });
        }
        let cover = square(&DynamicImage::ImageRgb8(wide), 512);
        assert_eq!((cover.width(), cover.height()), (100, 100));
        let map = pixmap(&cover, 40).unwrap();
        let corner = map.pixel(1, 1).unwrap();
        assert!(corner.red() > 200 && corner.blue() < 50);
        let small = decode(&jpeg(&square(&cover, 50)).unwrap()).unwrap();
        assert_eq!(small.width(), 50);
        assert!(decode(b"<html>").is_none());
    }
}

//! What the facts column, the tiles and the large view show of a file:
//! an image (decoded with the decoders the shell already has, or taken
//! from the thumbnail cache), the first lines of a text, or nothing (then
//! the type's icon stands in). Made on the preview thread.

use std::io::Read;
use std::path::Path;
use std::sync::Arc;

use image::metadata::Orientation;
use image::ImageDecoder;
use tiny_skia::Pixmap;

use super::thumb;

/// Images larger than this are not decoded (the thumbnail cache may still
/// have one).
const MAX_IMAGE_BYTES: u64 = 64 << 20;
/// Nor images with more pixels than this.
const MAX_PIXELS: u64 = 64_000_000;
/// The start of a text that is shown.
const TEXT_BYTES: usize = 4096;
/// Texts up to this size get their lines counted.
const COUNT_BYTES: u64 = 1 << 20;
/// Lines kept of a text.
pub const TEXT_LINES: usize = 40;

#[derive(Debug, Clone)]
pub enum Preview {
    /// Scaled to fit the asked size; `width`×`height` of the original
    /// (0 when unknown, as for thumbnails of documents).
    Image {
        image: Arc<Pixmap>,
        width: u32,
        height: u32,
    },
    /// The first lines; `lines` counts all of them when known.
    Text {
        head: Arc<[Box<str>]>,
        lines: Option<usize>,
    },
    /// Nothing to show: the icon stands in.
    None,
}

/// The preview of `path` (type `mime`, modified at `mtime`, `size` bytes)
/// fitting a `px`×`px` box.
pub fn make(path: &Path, mime: &str, mtime: i64, size: u64, px: u32) -> Preview {
    // A FIFO or device named like a picture would hold up this thread.
    if !std::fs::metadata(path).is_ok_and(|m| m.is_file()) {
        return Preview::None;
    }
    let root = thumb::root();
    let cached = || {
        root.as_deref()
            .and_then(|root| thumb::find(root, path, mtime, px))
    };
    if super::outside::makes(mime) {
        // The preview program made it once and it is kept: that takes long.
        let kept = root.as_deref().filter(|_| px <= thumb::KEPT_LARGE);
        if let Some(found) = kept.and_then(|root| thumb::sharp(root, path, mtime, px)) {
            return image_preview(fit(found.image, px), found.size.0, found.size.1);
        }
        let box_px = match kept {
            Some(_) if px <= thumb::KEPT => thumb::KEPT,
            Some(_) => thumb::KEPT_LARGE,
            None => px,
        };
        if let Some(made) = super::outside::picture(path, box_px) {
            if let Some(root) = kept {
                if let Err(e) = thumb::keep(root, path, mtime, &made) {
                    tracing::debug!("thumbnail: {e}");
                }
            }
            return image_preview(fit(made.image, px), made.size.0, made.size.1);
        }
        // Markdown is a text all the same.
        if let Some(text) = is_text(mime).then(|| read_text(path, size)).flatten() {
            return text;
        }
    } else if is_raster(mime) {
        // What was decoded once is kept, except for the large view.
        let kept = root.as_deref().filter(|_| px <= thumb::KEPT);
        if let Some(found) = kept.and_then(|root| thumb::sharp(root, path, mtime, px)) {
            let (w, h) = raster_size(path).unwrap_or_default();
            return image_preview(fit(found.image, px), w, h);
        }
        let box_px = if kept.is_some() { thumb::KEPT } else { px };
        if let Some((image, w, h)) = decode_raster(path, size, box_px) {
            let large = w > thumb::KEPT || h > thumb::KEPT;
            let made = thumb::Thumb {
                image,
                size: (w, h),
            };
            if let Some(root) = kept.filter(|_| large) {
                if let Err(e) = thumb::keep(root, path, mtime, &made) {
                    tracing::debug!("thumbnail: {e}");
                }
            }
            return image_preview(fit(made.image, px), w, h);
        }
    } else if mime == "image/svg+xml" {
        if let Some((image, w, h)) = render_svg(path, size, px) {
            return image_preview(image, w, h);
        }
    } else if is_text(mime) {
        if let Some(text) = read_text(path, size) {
            return text;
        }
    }
    match cached() {
        Some(found) => image_preview(fit(found.image, px), found.size.0, found.size.1),
        None => Preview::None,
    }
}

fn image_preview(image: Pixmap, width: u32, height: u32) -> Preview {
    Preview::Image {
        image: Arc::new(image),
        width,
        height,
    }
}

fn is_raster(mime: &str) -> bool {
    matches!(mime, "image/png" | "image/jpeg" | "image/webp")
}

/// Types whose start is readable text.
pub fn is_text(mime: &str) -> bool {
    mime.starts_with("text/")
        || matches!(
            mime,
            "application/json"
                | "application/xml"
                | "application/x-shellscript"
                | "application/toml"
                | "application/x-yaml"
                | "application/javascript"
                | "application/x-desktop"
        )
}

/// Decoder, orientation and size as it is seen: cameras store pictures
/// lying and note how to turn them.
fn raster(path: &Path) -> Option<(impl ImageDecoder, Orientation, u32, u32)> {
    let mut reader = image::ImageReader::open(path)
        .ok()?
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(MAX_PIXELS * 4 + (16 << 20));
    reader.limits(limits);
    let mut decoder = reader.into_decoder().ok()?;
    let turn = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let (w, h) = decoder.dimensions();
    let lying = matches!(
        turn,
        Orientation::Rotate90
            | Orientation::Rotate270
            | Orientation::Rotate90FlipH
            | Orientation::Rotate270FlipH
    );
    let (w, h) = if lying { (h, w) } else { (w, h) };
    Some((decoder, turn, w, h))
}

fn raster_size(path: &Path) -> Option<(u32, u32)> {
    raster(path).map(|(_, _, w, h)| (w, h))
}

/// A PNG, JPEG or WebP scaled to fit `px`, with its own size.
fn decode_raster(path: &Path, size: u64, px: u32) -> Option<(Pixmap, u32, u32)> {
    if size > MAX_IMAGE_BYTES {
        return None;
    }
    let (decoder, turn, w, h) = raster(path)?;
    if u64::from(w) * u64::from(h) > MAX_PIXELS {
        return None;
    }
    let decoded = image::DynamicImage::from_decoder(decoder).ok()?;
    let mut small = if w > px || h > px {
        decoded.thumbnail(px, px)
    } else {
        decoded
    };
    small.apply_orientation(turn);
    let rgba = small.to_rgba8();
    Some((pixmap_of(rgba.width(), rgba.height(), rgba.as_raw())?, w, h))
}

/// Straight RGBA bytes as a premultiplied pixmap.
fn pixmap_of(w: u32, h: u32, rgba: &[u8]) -> Option<Pixmap> {
    let mut pixmap = Pixmap::new(w, h)?;
    let pixels = rgba.as_chunks::<4>().0;
    for (out, px) in pixmap
        .data_mut()
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(pixels)
    {
        let a = u16::from(px[3]);
        let pre = |c: u8| ((u16::from(c) * a + 127) / 255) as u8;
        out.copy_from_slice(&[pre(px[0]), pre(px[1]), pre(px[2]), px[3]]);
    }
    Some(pixmap)
}

/// An SVG drawn to fit `px`, with its own size.
fn render_svg(path: &Path, size: u64, px: u32) -> Option<(Pixmap, u32, u32)> {
    if size > 8 << 20 {
        return None;
    }
    let data = std::fs::read(path).ok()?;
    let tree = niwoe_icons::svg_guard::parse(&data)?;
    let s = tree.size();
    let (w, h) = (s.width(), s.height());
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let scale = (px as f32 / w).min(px as f32 / h);
    let (tw, th) = ((w * scale).round().max(1.0), (h * scale).round().max(1.0));
    let mut pixmap = Pixmap::new(tw as u32, th as u32)?;
    let at = resvg::tiny_skia::Transform::from_scale(scale, scale);
    resvg::render(&tree, at, &mut pixmap.as_mut());
    Some((pixmap, w.round() as u32, h.round() as u32))
}

/// A thumbnail too large for the box, scaled down.
fn fit(image: Pixmap, px: u32) -> Pixmap {
    let (w, h) = (image.width(), image.height());
    if w <= px && h <= px {
        return image;
    }
    let scale = (px as f32 / w as f32).min(px as f32 / h as f32);
    let (tw, th) = (
        ((w as f32 * scale).round() as u32).max(1),
        ((h as f32 * scale).round() as u32).max(1),
    );
    let Some(mut out) = Pixmap::new(tw, th) else {
        return image;
    };
    let paint = tiny_skia::PixmapPaint {
        quality: tiny_skia::FilterQuality::Bilinear,
        ..Default::default()
    };
    out.draw_pixmap(
        0,
        0,
        image.as_ref(),
        &paint,
        tiny_skia::Transform::from_scale(scale, scale),
        None,
    );
    out
}

/// The first lines of a text file; `None` for anything that is not text
/// (zero bytes, broken UTF-8).
fn read_text(path: &Path, size: u64) -> Option<Preview> {
    let mut file = std::fs::File::open(path).ok()?;
    let mut start = Vec::with_capacity(TEXT_BYTES);
    file.by_ref()
        .take(TEXT_BYTES as u64)
        .read_to_end(&mut start)
        .ok()?;
    let text = text_start(&start)?;
    let head: Vec<Box<str>> = text
        .lines()
        .take(TEXT_LINES)
        .map(|l| l.replace('\t', "    ").into_boxed_str())
        .collect();
    let lines = if size <= COUNT_BYTES {
        let mut rest = Vec::new();
        file.take(COUNT_BYTES).read_to_end(&mut rest).ok()?;
        let newlines = start.iter().chain(&rest).filter(|&&b| b == b'\n').count();
        let unterminated = start
            .iter()
            .chain(&rest)
            .last()
            .is_some_and(|&b| b != b'\n');
        Some(newlines + usize::from(unterminated))
    } else {
        None
    };
    Some(Preview::Text {
        head: head.into(),
        lines,
    })
}

/// The bytes as text, cut before a character the read split; `None` for
/// binary data.
pub fn text_start(bytes: &[u8]) -> Option<&str> {
    if bytes.contains(&0) {
        return None;
    }
    match std::str::from_utf8(bytes) {
        Ok(text) => Some(text),
        // Only an end cut in the middle of a character is fine.
        Err(e) if e.error_len().is_none() => std::str::from_utf8(&bytes[..e.valid_up_to()]).ok(),
        Err(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_cut_at_a_character() {
        let bytes = "Grüße".as_bytes();
        assert_eq!(text_start(&bytes[..3]), Some("Gr"));
        assert_eq!(text_start(bytes), Some("Grüße"));
        assert_eq!(text_start(b"a\0b"), None);
        assert_eq!(text_start(&[b'a', 0xff, b'b']), None);
    }

    #[test]
    fn a_text_file_shows_its_start_and_counts_lines() {
        let file = std::env::temp_dir().join(format!("niwoe-preview-{}.txt", std::process::id()));
        std::fs::write(&file, "eins\nzwei\tdrei\nvier").unwrap();
        match make(&file, "text/plain", 0, 19, 200) {
            Preview::Text { head, lines } => {
                assert_eq!(&*head[1], "zwei    drei");
                assert_eq!(lines, Some(3));
            }
            other => panic!("{other:?}"),
        }
        let _ = std::fs::remove_file(file);
    }

    #[test]
    fn a_png_is_scaled_to_the_box() {
        let file = std::env::temp_dir().join(format!("niwoe-preview-{}.png", std::process::id()));
        let img = image::RgbaImage::from_pixel(400, 200, image::Rgba([10, 20, 30, 255]));
        img.save(&file).unwrap();
        match make(&file, "image/png", 0, 1000, 100) {
            Preview::Image {
                image,
                width,
                height,
            } => {
                assert_eq!((width, height), (400, 200));
                assert_eq!((image.width(), image.height()), (100, 50));
            }
            other => panic!("{other:?}"),
        }
        let _ = std::fs::remove_file(file);
    }

    #[test]
    fn a_photo_taken_upright_stands_upright() {
        use image::codecs::jpeg::JpegEncoder;
        use image::ImageEncoder;
        // An EXIF block with one entry: orientation 6, a quarter to the right.
        let exif = b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0";
        let mut bytes = Vec::new();
        let mut encoder = JpegEncoder::new(&mut bytes);
        encoder.set_exif_metadata(exif.to_vec()).unwrap();
        let lying = vec![120u8; 40 * 20 * 3];
        encoder
            .write_image(&lying, 40, 20, image::ExtendedColorType::Rgb8)
            .unwrap();
        let file = std::env::temp_dir().join(format!("niwoe-exif-{}.jpg", std::process::id()));
        std::fs::write(&file, &bytes).unwrap();
        let (image, w, h) = decode_raster(&file, bytes.len() as u64, 10).unwrap();
        assert_eq!((w, h), (20, 40));
        assert_eq!((image.width(), image.height()), (5, 10));
        let _ = std::fs::remove_file(file);
    }
}

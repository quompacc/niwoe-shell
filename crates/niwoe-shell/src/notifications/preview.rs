//! The picture of a notification: the `image-data` or `image-path` hint
//! (freedesktop notification spec, "Icons and Images"), or the file of a
//! shell notice. It is decoded and scaled down to the toast once, off the
//! main loop (on the D-Bus thread or a short-lived worker), so painting a
//! toast only copies a small premultiplied pixmap.
//!
//! Everything a sender passes is bounded: the file size, the pixel count
//! and the size of the raw pixels; anything beyond is ignored, never an
//! error for the sender.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use tiny_skia::{IntSize, Pixmap};
use zbus::zvariant::OwnedValue;

const T: niwoe_tokens::Notifications = niwoe_tokens::Notifications::DEFAULT;
/// Largest picture file read from `image-path`.
const MAX_FILE_BYTES: u64 = 32 * 1024 * 1024;
/// Largest picture, in pixels per side, that is decoded at all.
const MAX_SIDE: u32 = 8192;
/// Largest decoded picture in bytes.
const MAX_DECODED_BYTES: u64 = 256 * 1024 * 1024;

/// A picture scaled to fit the toast, premultiplied.
#[derive(Debug, Clone)]
pub struct Preview {
    pixmap: Pixmap,
    /// The logical size it is shown at; the raster has the pixels of the
    /// largest scale in use, as far as the picture has them.
    size: (u32, u32),
}

impl Preview {
    pub fn pixmap(&self) -> &Pixmap {
        &self.pixmap
    }

    /// Width and height in the toast, logical.
    pub fn size(&self) -> (i32, i32) {
        (self.size.0 as i32, self.size.1 as i32)
    }

    /// Straight RGBA rows, scaled to fit [`box_size`].
    fn from_rgba(image: image::RgbaImage) -> Option<Self> {
        let (max_w, max_h) = box_size();
        let shown = fit(image.width(), image.height(), max_w, max_h)?;
        let scale = crate::output_scale::largest();
        let (w, h) = fit(
            image.width(),
            image.height(),
            scale.len(shown.0),
            scale.len(shown.1),
        )?;
        let image = if (w, h) == image.dimensions() {
            image
        } else {
            image::imageops::resize(&image, w, h, image::imageops::FilterType::Triangle)
        };
        let size = IntSize::from_wh(w, h)?;
        let mut data = image.into_raw();
        for px in data.as_chunks_mut::<4>().0 {
            let a = u16::from(px[3]);
            for c in &mut px[..3] {
                *c = ((u16::from(*c) * a + 127) / 255) as u8;
            }
        }
        Some(Self {
            pixmap: Pixmap::from_vec(data, size)?,
            size: shown,
        })
    }
}

/// The largest picture a toast shows: the card's inner width and the
/// preview height of the tokens.
pub fn box_size() -> (u32, u32) {
    (
        (T.width - 2 * T.card_padding) as u32,
        T.preview_max_height as u32,
    )
}

/// `width` × `height` scaled down (never up) to fit `max_w` × `max_h`,
/// keeping the aspect; `None` for an empty picture.
pub fn fit(width: u32, height: u32, max_w: u32, max_h: u32) -> Option<(u32, u32)> {
    if width == 0 || height == 0 || max_w == 0 || max_h == 0 {
        return None;
    }
    let scale = (f64::from(max_w) / f64::from(width))
        .min(f64::from(max_h) / f64::from(height))
        .min(1.0);
    let w = ((f64::from(width) * scale).round() as u32).clamp(1, max_w);
    let h = ((f64::from(height) * scale).round() as u32).clamp(1, max_h);
    Some((w, h))
}

/// The picture of a `Notify` call, by the spec's precedence.
pub fn from_hints(hints: &HashMap<String, OwnedValue>) -> Option<Preview> {
    for key in ["image-data", "image_data"] {
        if let Some(value) = hints.get(key) {
            return image_data(value);
        }
    }
    for key in ["image-path", "image_path"] {
        if let Some(path) = hints.get(key).and_then(|v| <&str>::try_from(v).ok()) {
            return local_path(path).and_then(|p| from_file(&p));
        }
    }
    hints.get("icon_data").and_then(image_data)
}

/// The `(iiibiiay)` structure of `image-data`.
fn image_data(value: &OwnedValue) -> Option<Preview> {
    type Raw = (i32, i32, i32, bool, i32, i32, Vec<u8>);
    let (width, height, stride, alpha, bits, channels, data) =
        Raw::try_from(value.try_clone().ok()?).ok()?;
    from_raw(width, height, stride, alpha, bits, channels, &data)
}

/// Raw pixels as the spec describes them: 8 bits per sample, RGB or RGBA,
/// rows `stride` bytes apart.
pub fn from_raw(
    width: i32,
    height: i32,
    stride: i32,
    alpha: bool,
    bits: i32,
    channels: i32,
    data: &[u8],
) -> Option<Preview> {
    let (w, h) = (u32::try_from(width).ok()?, u32::try_from(height).ok()?);
    let stride = usize::try_from(stride).ok()?;
    let channels = usize::try_from(channels).ok()?;
    if bits != 8 || channels != if alpha { 4 } else { 3 } {
        return None;
    }
    if w == 0 || h == 0 || w > MAX_SIDE || h > MAX_SIDE || stride < w as usize * channels {
        return None;
    }
    // The last row may stop at its last pixel.
    let needed = stride * (h as usize - 1) + w as usize * channels;
    if data.len() < needed {
        return None;
    }
    let mut rgba = Vec::with_capacity(w as usize * h as usize * 4);
    for row in 0..h as usize {
        let start = row * stride;
        for px in data[start..start + w as usize * channels].chunks_exact(channels) {
            rgba.extend_from_slice(&[px[0], px[1], px[2], if alpha { px[3] } else { 255 }]);
        }
    }
    Preview::from_rgba(image::RgbaImage::from_raw(w, h, rgba)?)
}

/// A picture file (PNG, JPEG, WebP), bounded in size.
pub fn from_file(path: &Path) -> Option<Preview> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_FILE_BYTES {
        return None;
    }
    let mut reader = image::ImageReader::open(path)
        .ok()?
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(MAX_DECODED_BYTES);
    reader.limits(limits);
    let decoded = reader.decode().ok()?;
    Preview::from_rgba(decoded.to_rgba8())
}

/// An absolute path or a `file://` URI as a path; anything else (icon
/// names, other schemes) is not a picture for the toast.
pub fn local_path(text: &str) -> Option<PathBuf> {
    let raw = match text.strip_prefix("file://") {
        Some(rest) => percent_decode(rest.strip_prefix("localhost").unwrap_or(rest))?,
        None => text.to_owned(),
    };
    let path = PathBuf::from(raw);
    path.is_absolute().then_some(path)
}

fn percent_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = std::str::from_utf8(bytes.get(i + 1..i + 3)?).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use zbus::zvariant::{StructureBuilder, Value};

    #[test]
    fn pictures_shrink_to_the_box_and_never_grow() {
        assert_eq!(fit(1920, 1080, 352, 198), Some((352, 198)));
        assert_eq!(fit(1080, 1920, 352, 198), Some((111, 198)));
        assert_eq!(fit(40, 30, 352, 198), Some((40, 30)));
        assert_eq!(fit(10_000, 1, 352, 198), Some((352, 1)));
        assert_eq!(fit(0, 10, 352, 198), None);
    }

    #[test]
    fn raw_pixels_are_checked_and_premultiplied() {
        // 2×1 RGBA, rows padded to 12 bytes: half-transparent white, red.
        let data = [255, 255, 255, 128, 255, 0, 0, 255, 0, 0, 0, 0];
        let preview = from_raw(2, 1, 12, true, 8, 4, &data).unwrap();
        let px = preview.pixmap().pixel(0, 0).unwrap();
        assert_eq!((px.red(), px.alpha()), (128, 128));
        assert_eq!(preview.pixmap().pixel(1, 0).unwrap().red(), 255);
        // Too little data, a wrong layout, absurd sizes.
        assert!(from_raw(2, 2, 12, true, 8, 4, &data).is_none());
        assert!(from_raw(2, 1, 12, true, 16, 4, &data).is_none());
        assert!(from_raw(2, 1, 12, false, 8, 4, &data).is_none());
        assert!(from_raw(2, 1, 4, true, 8, 4, &data).is_none());
        assert!(from_raw(-2, 1, 12, true, 8, 4, &data).is_none());
        assert!(from_raw(9000, 1, 36_000, true, 8, 4, &data).is_none());
    }

    #[test]
    fn the_image_data_hint_is_read_from_dbus_values() {
        let structure = StructureBuilder::new()
            .add_field(1i32)
            .add_field(1i32)
            .add_field(3i32)
            .add_field(false)
            .add_field(8i32)
            .add_field(3i32)
            .add_field(vec![0u8, 0, 255])
            .build()
            .unwrap();
        let value = OwnedValue::try_from(Value::from(structure)).unwrap();
        let hints = HashMap::from([("image-data".to_string(), value)]);
        let preview = from_hints(&hints).unwrap();
        assert_eq!(preview.pixmap().pixel(0, 0).unwrap().blue(), 255);
    }

    #[test]
    fn image_paths_and_file_uris() {
        assert_eq!(
            local_path("file:///home/a/Bilder/x%20y.png"),
            Some(PathBuf::from("/home/a/Bilder/x y.png"))
        );
        assert_eq!(local_path("/tmp/a.png"), Some(PathBuf::from("/tmp/a.png")));
        assert_eq!(local_path("dialog-information"), None);
        assert_eq!(local_path("https://example.org/a.png"), None);
        assert_eq!(local_path("file:///bad%zz"), None);
    }

    #[test]
    fn a_picture_file_becomes_a_small_preview() {
        let dir = std::env::temp_dir().join(format!("niwoe-preview-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("big.png");
        image::RgbaImage::from_pixel(800, 450, image::Rgba([10, 20, 30, 255]))
            .save(&path)
            .unwrap();
        let preview = from_file(&path).unwrap();
        assert_eq!(
            (preview.pixmap().width(), preview.pixmap().height()),
            box_size()
        );
        std::fs::write(dir.join("junk.png"), b"not a picture").unwrap();
        assert!(from_file(&dir.join("junk.png")).is_none());
        assert!(from_file(&dir).is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

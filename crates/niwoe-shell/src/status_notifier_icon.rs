//! Raster icons of status notifier items. Qt programs (qBittorrent,
//! Telegram, KeePassXC) and Electron send no `IconName`, only
//! `IconPixmap`: images as ARGB32 in network byte order, in several sizes.
//! The best one is scaled once, when the item registers, to the bar's icon
//! size; drawing only copies it.

use tiny_skia::{FilterQuality, IntSize, Pixmap, PixmapPaint, Transform};

/// Larger images are ignored: a tray icon has no use for them, and the
/// data comes from another program.
const MAX_SIDE: i32 = 1024;

/// An item's icon, `size` × `size`, premultiplied RGBA.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TrayPixmap {
    size: u32,
    rgba: Vec<u8>,
}

impl TrayPixmap {
    /// The image of `images` that fits `size` best (the smallest at least
    /// that large, else the largest), scaled into a `size` square.
    pub(crate) fn from_argb(images: &[(i32, i32, Vec<u8>)], size: u32) -> Option<Self> {
        let valid = images.iter().filter(|(w, h, data)| {
            (1..=MAX_SIDE).contains(w)
                && (1..=MAX_SIDE).contains(h)
                && data.len() == (*w as usize) * (*h as usize) * 4
        });
        let side = |(w, h, _): &&(i32, i32, Vec<u8>)| (*w).min(*h) as u32;
        let best = valid
            .clone()
            .filter(|image| side(image) >= size)
            .min_by_key(side)
            .or_else(|| valid.max_by_key(side))?;
        let source = premultiplied(best)?;
        let mut out = Pixmap::new(size, size)?;
        let scale = size as f32 / source.width().max(source.height()) as f32;
        let x = (size as f32 - source.width() as f32 * scale) / 2.0;
        let y = (size as f32 - source.height() as f32 * scale) / 2.0;
        let paint = PixmapPaint {
            quality: FilterQuality::Bicubic,
            ..PixmapPaint::default()
        };
        out.draw_pixmap(
            0,
            0,
            source.as_ref(),
            &paint,
            Transform::from_row(scale, 0.0, 0.0, scale, x, y),
            None,
        );
        Some(Self {
            size,
            rgba: out.take(),
        })
    }

    /// A pixmap for the bar.
    pub(crate) fn to_pixmap(&self) -> Option<Pixmap> {
        Pixmap::from_vec(self.rgba.clone(), IntSize::from_wh(self.size, self.size)?)
    }
}

/// ARGB32, big-endian, straight alpha → premultiplied RGBA.
fn premultiplied((w, h, data): &(i32, i32, Vec<u8>)) -> Option<Pixmap> {
    let mut rgba = Vec::with_capacity(data.len());
    for px in data.as_chunks::<4>().0 {
        let a = px[0] as u16;
        let mul = |c: u8| ((c as u16 * a + 127) / 255) as u8;
        rgba.extend_from_slice(&[mul(px[1]), mul(px[2]), mul(px[3]), px[0]]);
    }
    Pixmap::from_vec(rgba, IntSize::from_wh(*w as u32, *h as u32)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(side: i32, argb: [u8; 4]) -> (i32, i32, Vec<u8>) {
        (side, side, argb.repeat((side * side) as usize))
    }

    #[test]
    fn the_smallest_image_that_covers_the_size_wins() {
        let images = [
            solid(16, [255, 255, 0, 0]),
            solid(32, [255, 0, 255, 0]),
            solid(64, [255, 0, 0, 255]),
        ];
        let icon = TrayPixmap::from_argb(&images, 22).unwrap();
        let pm = icon.to_pixmap().unwrap();
        assert_eq!((pm.width(), pm.height()), (22, 22));
        let c = pm.pixel(11, 11).unwrap();
        assert_eq!((c.red(), c.green(), c.blue(), c.alpha()), (0, 255, 0, 255));
    }

    #[test]
    fn small_images_are_scaled_up_and_alpha_is_premultiplied() {
        let icon = TrayPixmap::from_argb(&[solid(8, [128, 255, 255, 255])], 22).unwrap();
        let c = icon.to_pixmap().unwrap().pixel(11, 11).unwrap();
        assert_eq!(c.alpha(), 128);
        assert_eq!(c.red(), 128);
    }

    #[test]
    fn broken_images_are_ignored() {
        assert!(TrayPixmap::from_argb(&[], 22).is_none());
        assert!(TrayPixmap::from_argb(&[(4, 4, vec![0; 10])], 22).is_none());
        assert!(TrayPixmap::from_argb(&[(0, 4, Vec::new())], 22).is_none());
        let wide = (4096, 1, vec![0; 4096 * 4]);
        assert!(TrayPixmap::from_argb(&[wide], 22).is_none());
    }
}

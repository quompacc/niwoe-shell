//! The frozen picture of one screen, taken before the tool shows itself:
//! as it is (with and without the pointer), under the veil, and blurred
//! for the glass of the bar and the pills. Made once when the tool opens;
//! each frame only copies from these.

use niwoe_tokens::{Color, LockScreen, Palette, Screenshot};
use tiny_skia::Pixmap;

use crate::geometry::Rect;

pub struct Frozen {
    /// Physical size.
    pub width: u32,
    pub height: u32,
    plain: Pixmap,
    with_pointer: Option<Pixmap>,
    veiled: Pixmap,
    veiled_pointer: Option<Pixmap>,
    pub blurred: Pixmap,
}

/// BGRA (or BGRX) rows as opaque RGBA.
fn rgba_from_bgra(bgra: &[u8], width: u32, height: u32) -> Option<Pixmap> {
    let mut out = Pixmap::new(width, height)?;
    if bgra.len() != out.data().len() {
        return None;
    }
    for (o, i) in out
        .data_mut()
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(bgra.as_chunks::<4>().0)
    {
        *o = [i[2], i[1], i[0], 0xff];
    }
    Some(out)
}

/// `color` at `alpha` over every pixel of the opaque `picture`.
fn veiled(picture: &Pixmap, color: Color, alpha: u8) -> Pixmap {
    let mut out = picture.clone();
    let a = u32::from(alpha);
    for p in out.data_mut().as_chunks_mut::<4>().0 {
        for (dst, src) in p.iter_mut().zip([color.r, color.g, color.b]) {
            *dst = ((u32::from(src) * a + u32::from(*dst) * (255 - a) + 127) / 255) as u8;
        }
    }
    out
}

/// The veil's colour: the dark mode's background in either mode.
pub fn veil_color() -> Color {
    Palette::DARK.background
}

impl Frozen {
    /// From the compositor's BGRA copies of the screen (`pointer` with the
    /// pointer drawn in); `light` picks the veil's cover.
    pub fn from_bgra(
        plain: &[u8],
        pointer: Option<&[u8]>,
        width: u32,
        height: u32,
        light: bool,
    ) -> Option<Frozen> {
        let alpha = Screenshot::DEFAULT.veil_alpha(light);
        let plain_px = rgba_from_bgra(plain, width, height)?;
        let pointer_px = pointer.and_then(|p| rgba_from_bgra(p, width, height));
        let (w, h) = (width as usize, height as usize);
        let small = niwoe_wallpaper::blur::shrink_blur(
            plain,
            w,
            h,
            LockScreen::DEFAULT.blur_radius as usize,
        );
        let mut blurred = Pixmap::new(width, height)?;
        niwoe_wallpaper::blur::enlarge(
            &small,
            (0.0, 0.0, small.width as f32, small.height as f32),
            w,
            h,
            blurred.data_mut(),
        );
        Some(Frozen {
            width,
            height,
            veiled: veiled(&plain_px, veil_color(), alpha),
            veiled_pointer: pointer_px.as_ref().map(|p| veiled(p, veil_color(), alpha)),
            plain: plain_px,
            with_pointer: pointer_px,
            blurred,
        })
    }

    /// Only the picture itself, for the magnifier: no veil, no blur.
    pub fn plain(plain: &[u8], width: u32, height: u32) -> Option<Frozen> {
        Some(Frozen {
            width,
            height,
            plain: rgba_from_bgra(plain, width, height)?,
            with_pointer: None,
            veiled: Pixmap::new(1, 1)?,
            veiled_pointer: None,
            blurred: Pixmap::new(1, 1)?,
        })
    }

    pub fn has_pointer(&self) -> bool {
        self.with_pointer.is_some()
    }

    pub fn picture(&self, pointer: bool) -> &Pixmap {
        match (&self.with_pointer, pointer) {
            (Some(p), true) => p,
            _ => &self.plain,
        }
    }

    pub fn veiled(&self, pointer: bool) -> &Pixmap {
        match (&self.veiled_pointer, pointer) {
            (Some(p), true) => p,
            _ => &self.veiled,
        }
    }

    /// The part `rect` (physical pixels) as straight RGBA rows, for the
    /// file and the clipboard.
    pub fn crop(&self, rect: Rect, pointer: bool) -> Option<(u32, u32, Vec<u8>)> {
        let bounds = Rect::new(0, 0, self.width as i32, self.height as i32);
        let r = rect.intersect(bounds);
        if r.is_empty() {
            return None;
        }
        let src = self.picture(pointer);
        let stride = self.width as usize * 4;
        let mut out = Vec::with_capacity(r.w as usize * r.h as usize * 4);
        for y in r.y..r.bottom() {
            let start = y as usize * stride + r.x as usize * 4;
            out.extend_from_slice(&src.data()[start..start + r.w as usize * 4]);
        }
        Some((r.w as u32, r.h as u32, out))
    }
}

/// Copy the rows of `rect` (physical) from `src` into `dst`, both of the
/// same size.
pub fn copy_rect(dst: &mut Pixmap, src: &Pixmap, rect: Rect) {
    let bounds = Rect::new(0, 0, dst.width() as i32, dst.height() as i32);
    let r = rect.intersect(bounds);
    if r.is_empty() || src.width() != dst.width() || src.height() != dst.height() {
        return;
    }
    let stride = dst.width() as usize * 4;
    let (from, len) = (r.x as usize * 4, r.w as usize * 4);
    let data = dst.data_mut();
    for y in r.y..r.bottom() {
        let start = y as usize * stride + from;
        data[start..start + len].copy_from_slice(&src.data()[start..start + len]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bgra(w: u32, h: u32) -> Vec<u8> {
        (0..w * h)
            .flat_map(|i| [(i % 256) as u8, 10, 200, 0])
            .collect()
    }

    #[test]
    fn copies_come_out_as_opaque_rgba() {
        let f = Frozen::from_bgra(&bgra(8, 4), None, 8, 4, false).unwrap();
        let (w, h, px) = f.crop(Rect::new(2, 1, 3, 2), false).unwrap();
        assert_eq!((w, h, px.len()), (3, 2, 24));
        // Pixel (2, 1) is number 10: B = 10, G = 10, R = 200.
        assert_eq!(&px[..4], &[200, 10, 10, 255]);
        assert!(f.crop(Rect::new(20, 20, 3, 3), false).is_none());
        assert!(!f.has_pointer());
        // The veil darkens.
        assert!(f.veiled(false).data()[0] < f.picture(false).data()[0]);
    }

    #[test]
    fn a_wrong_size_is_refused() {
        assert!(Frozen::from_bgra(&[0; 12], None, 2, 2, true).is_none());
    }

    #[test]
    fn copy_rect_copies_only_inside() {
        let mut dst = Pixmap::new(4, 4).unwrap();
        let mut src = Pixmap::new(4, 4).unwrap();
        src.fill(tiny_skia::Color::WHITE);
        copy_rect(&mut dst, &src, Rect::new(1, 1, 10, 1));
        let white: Vec<usize> = dst
            .data()
            .as_chunks::<4>()
            .0
            .iter()
            .enumerate()
            .filter(|(_, p)| p[0] == 255)
            .map(|(i, _)| i)
            .collect();
        assert_eq!(white, [5, 6, 7]);
    }
}

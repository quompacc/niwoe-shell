//! The soft blur behind the lock screen and the login, in two halves: the
//! picture is averaged down by [`SCALE_DOWN`] and blurred there
//! ([`shrink_blur`]), then drawn back up bilinearly ([`enlarge`]). The
//! small half is also what the shell leaves for the login (a user's own
//! wallpaper, see [`crate::login_look`]): the login only enlarges it.

/// The picture is blurred at this fraction of the screen size: a blur this
/// wide needs no detail, and it keeps the work small.
pub const SCALE_DOWN: usize = 4;

/// A blurred picture at a quarter of the screen size, RGB.
#[derive(Debug, Clone, PartialEq)]
pub struct Small {
    pub width: usize,
    pub height: usize,
    pub rgb: Vec<[f32; 3]>,
}

impl Small {
    /// From 8-bit RGB rows (`width * height * 3` bytes).
    pub fn from_rgb8(width: usize, height: usize, bytes: &[u8]) -> Option<Small> {
        if width == 0 || height == 0 || bytes.len() != width * height * 3 {
            return None;
        }
        let rgb = bytes
            .as_chunks::<3>()
            .0
            .iter()
            .map(|p| p.map(f32::from))
            .collect();
        Some(Small { width, height, rgb })
    }

    /// As 8-bit RGB rows.
    pub fn to_rgb8(&self) -> Vec<u8> {
        self.rgb
            .iter()
            .flat_map(|p| p.map(|c| c.round().clamp(0.0, 255.0) as u8))
            .collect()
    }

    /// The part of this picture that fills a `width`×`height` screen
    /// (centred, cut at the long side): left, top, width, height in cells.
    pub fn fill_crop(&self, width: u32, height: u32) -> (f32, f32, f32, f32) {
        let (sw, sh) = (self.width as f32, self.height as f32);
        let aspect = width.max(1) as f32 / height.max(1) as f32;
        let (cw, ch) = if sw / sh > aspect {
            (sh * aspect, sh)
        } else {
            (sw, sw / aspect)
        };
        ((sw - cw) / 2.0, (sh - ch) / 2.0, cw, ch)
    }
}

/// Average the BGRA `src` (`w`×`h`) down by [`SCALE_DOWN`], then three box
/// passes each way with `radius` screen pixels (close to a Gaussian).
pub fn shrink_blur(src: &[u8], w: usize, h: usize, radius: usize) -> Small {
    let (sw, sh) = (w.div_ceil(SCALE_DOWN), h.div_ceil(SCALE_DOWN));
    let mut small = vec![[0f32; 3]; sw * sh];
    for (sy, row) in small.chunks_mut(sw.max(1)).enumerate() {
        for (sx, cell) in row.iter_mut().enumerate() {
            let (mut sum, mut n) = ([0f32; 3], 0f32);
            for y in sy * SCALE_DOWN..((sy + 1) * SCALE_DOWN).min(h) {
                for x in sx * SCALE_DOWN..((sx + 1) * SCALE_DOWN).min(w) {
                    let i = (y * w + x) * 4;
                    // BGRA in, RGB out.
                    sum[0] += src[i + 2] as f32;
                    sum[1] += src[i + 1] as f32;
                    sum[2] += src[i] as f32;
                    n += 1.0;
                }
            }
            *cell = sum.map(|c| c / n.max(1.0));
        }
    }
    let r = (radius / SCALE_DOWN).max(1);
    let mut scratch = vec![[0f32; 3]; sw.max(sh)];
    for _ in 0..3 {
        for y in 0..sh {
            box_pass(&mut small, y * sw, 1, sw, r, &mut scratch);
        }
        for x in 0..sw {
            box_pass(&mut small, x, sw, sh, r, &mut scratch);
        }
    }
    Small {
        width: sw,
        height: sh,
        rgb: small,
    }
}

/// Draw `crop` (left, top, width, height in cells of `small`) bilinearly
/// over the whole opaque RGBA `dst` (`w`×`h`).
pub fn enlarge(small: &Small, crop: (f32, f32, f32, f32), w: usize, h: usize, dst: &mut [u8]) {
    let (sw, sh) = (small.width, small.height);
    if sw == 0 || sh == 0 {
        return;
    }
    let (cx, cy, cw, ch) = crop;
    let (step_x, step_y) = (cw / w.max(1) as f32, ch / h.max(1) as f32);
    let at = |xx: usize, yy: usize| small.rgb[yy * sw + xx];
    for y in 0..h {
        let fy = (cy + (y as f32 + 0.5) * step_y - 0.5).clamp(0.0, (sh - 1) as f32);
        let (y0, ty) = (fy as usize, fy.fract());
        let y1 = (y0 + 1).min(sh - 1);
        for x in 0..w {
            let fx = (cx + (x as f32 + 0.5) * step_x - 0.5).clamp(0.0, (sw - 1) as f32);
            let (x0, tx) = (fx as usize, fx.fract());
            let x1 = (x0 + 1).min(sw - 1);
            let i = (y * w + x) * 4;
            for c in 0..3 {
                let top = at(x0, y0)[c] * (1.0 - tx) + at(x1, y0)[c] * tx;
                let bottom = at(x0, y1)[c] * (1.0 - tx) + at(x1, y1)[c] * tx;
                dst[i + c] = (top * (1.0 - ty) + bottom * ty).round() as u8;
            }
            dst[i + 3] = 255;
        }
    }
}

/// One box blur of `len` cells, `stride` apart from `start`; edges repeat.
fn box_pass(
    cells: &mut [[f32; 3]],
    start: usize,
    stride: usize,
    len: usize,
    r: usize,
    scratch: &mut [[f32; 3]],
) {
    let at = |cells: &[[f32; 3]], i: isize| {
        let i = i.clamp(0, len as isize - 1) as usize;
        cells[start + i * stride]
    };
    let width = (2 * r + 1) as f32;
    let mut sum = [0f32; 3];
    for i in -(r as isize)..=(r as isize) {
        let v = at(cells, i);
        for c in 0..3 {
            sum[c] += v[c];
        }
    }
    for (i, out) in scratch.iter_mut().enumerate().take(len) {
        *out = sum.map(|s| s / width);
        let leaving = at(cells, i as isize - r as isize);
        let entering = at(cells, i as isize + r as isize + 1);
        for c in 0..3 {
            sum[c] += entering[c] - leaving[c];
        }
    }
    for (i, value) in scratch.iter().enumerate().take(len) {
        cells[start + i * stride] = *value;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_full_crop_of_the_same_aspect_is_the_whole_picture() {
        let small = Small {
            width: 480,
            height: 270,
            rgb: vec![[0.0; 3]; 480 * 270],
        };
        assert_eq!(small.fill_crop(1920, 1080), (0.0, 0.0, 480.0, 270.0));
        let (x, y, w, h) = small.fill_crop(1000, 1000);
        assert_eq!((y, w, h), (0.0, 270.0, 270.0));
        assert_eq!(x, 105.0);
        assert_eq!(small.fill_crop(1920, 1200), (24.0, 0.0, 432.0, 270.0));
        assert_eq!(small.fill_crop(2160, 1080), (0.0, 15.0, 480.0, 240.0));
    }

    #[test]
    fn rgb8_round_trips() {
        let bytes = [1u8, 2, 3, 250, 251, 252];
        let small = Small::from_rgb8(2, 1, &bytes).unwrap();
        assert_eq!(small.to_rgb8(), bytes);
        assert!(Small::from_rgb8(2, 2, &bytes).is_none());
        assert!(Small::from_rgb8(0, 1, &[]).is_none());
    }

    #[test]
    fn enlarging_a_flat_picture_keeps_its_colour() {
        let small = Small {
            width: 4,
            height: 2,
            rgb: vec![[10.0, 20.0, 30.0]; 8],
        };
        let mut dst = vec![0u8; 16 * 8 * 4];
        enlarge(&small, small.fill_crop(16, 8), 16, 8, &mut dst);
        assert!(dst
            .as_chunks::<4>()
            .0
            .iter()
            .all(|p| *p == [10, 20, 30, 255]));
    }
}

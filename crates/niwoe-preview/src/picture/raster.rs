//! Pixels as the compositor takes them (premultiplied, blue first), scaled
//! down by the mean of what falls into each new pixel, and turned.

/// Longest side kept: every graphics chip takes a texture this large.
pub const MAX_SIDE: u32 = 8192;

#[derive(Clone, PartialEq)]
pub struct Raster {
    pub w: u32,
    pub h: u32,
    /// `w * h * 4` bytes.
    pub data: Vec<u8>,
    pub opaque: bool,
}

impl Raster {
    /// From straight RGBA; `None` when the length is wrong.
    pub fn from_rgba(w: u32, h: u32, mut data: Vec<u8>) -> Option<Raster> {
        if w == 0 || h == 0 || data.len() != w as usize * h as usize * 4 {
            return None;
        }
        let mut opaque = true;
        for px in data.as_chunks_mut::<4>().0 {
            let [r, g, b, a] = *px;
            if a == u8::MAX {
                *px = [b, g, r, a];
            } else {
                opaque = false;
                let pre = |c: u8| ((u16::from(c) * u16::from(a) + 127) / 255) as u8;
                *px = [pre(b), pre(g), pre(r), a];
            }
        }
        Some(Raster { w, h, data, opaque }.within(MAX_SIDE))
    }

    /// From premultiplied RGBA (tiny-skia).
    pub fn from_pixmap(pixmap: tiny_skia::Pixmap) -> Raster {
        let (w, h) = (pixmap.width(), pixmap.height());
        let mut data = pixmap.take();
        let mut opaque = true;
        for px in data.as_chunks_mut::<4>().0 {
            px.swap(0, 2);
            opaque &= px[3] == u8::MAX;
        }
        Raster { w, h, data, opaque }
    }

    /// For tiny-skia, its longer side at most `px`.
    pub fn fitting(&self, px: u32) -> Option<tiny_skia::Pixmap> {
        let small = self.clone().within(px.max(1));
        let size = tiny_skia::IntSize::from_wh(small.w, small.h)?;
        let mut data = small.data;
        for px in data.as_chunks_mut::<4>().0 {
            px.swap(0, 2);
        }
        tiny_skia::Pixmap::from_vec(data, size)
    }

    fn within(self, side: u32) -> Raster {
        let long = self.w.max(self.h);
        if long <= side {
            return self;
        }
        let k = f64::from(side) / f64::from(long);
        let len = |v: u32| ((f64::from(v) * k).round() as u32).max(1);
        self.scaled(len(self.w), len(self.h))
    }

    /// A smaller copy: each pixel the mean of the area it stands for.
    pub fn scaled(&self, w: u32, h: u32) -> Raster {
        let (w, h) = (w.clamp(1, self.w), h.clamp(1, self.h));
        let columns = spans(self.w, w);
        let rows = spans(self.h, h);
        let mut data = vec![0; w as usize * h as usize * 4];
        let stride = self.w as usize * 4;
        let mut line = vec![0f32; w as usize * 4];
        let mut sum = vec![0f32; w as usize * 4];
        let mut held = usize::MAX;
        for (row, out) in rows.iter().zip(data.chunks_exact_mut(w as usize * 4)) {
            sum.fill(0.0);
            for y in row.first..=row.last {
                // Neighbours share a source row: squeeze it only once.
                if held != y {
                    squeeze(&self.data[y * stride..][..stride], &columns, &mut line);
                    held = y;
                }
                let weight = row.weight(y);
                for (s, v) in sum.iter_mut().zip(&line) {
                    *s += v * weight;
                }
            }
            for (o, s) in out.iter_mut().zip(&sum) {
                *o = (s + 0.5) as u8;
            }
        }
        Raster {
            w,
            h,
            data,
            opaque: self.opaque,
        }
    }

    /// Turned clockwise by a quarter.
    pub fn turned(&self) -> Raster {
        let (w, h) = (self.h, self.w);
        let mut data = vec![0; self.data.len()];
        let source = self.data.as_chunks::<4>().0;
        for (y, row) in data.chunks_exact_mut(w as usize * 4).enumerate() {
            for (x, px) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                *px = source[(self.h as usize - 1 - x) * self.w as usize + y];
            }
        }
        Raster {
            w,
            h,
            data,
            opaque: self.opaque,
        }
    }
}

/// The source pixels one new pixel covers, the outer two in part.
struct Span {
    first: usize,
    last: usize,
    head: f32,
    tail: f32,
    inner: f32,
}

impl Span {
    fn weight(&self, at: usize) -> f32 {
        if at == self.first {
            self.head
        } else if at == self.last {
            self.tail
        } else {
            self.inner
        }
    }
}

fn spans(from: u32, to: u32) -> Vec<Span> {
    let ratio = f64::from(from) / f64::from(to);
    (0..to)
        .map(|i| {
            let start = f64::from(i) * ratio;
            let end = (start + ratio).min(f64::from(from));
            let first = start as usize;
            let last = ((end.ceil() as usize).max(first + 1) - 1).min(from as usize - 1);
            let part = |v: f64| (v / (end - start)) as f32;
            Span {
                first,
                last,
                head: part(end.min(first as f64 + 1.0) - start),
                tail: part(end - last as f64),
                inner: part(1.0),
            }
        })
        .collect()
}

fn squeeze(source: &[u8], columns: &[Span], line: &mut [f32]) {
    let source = source.as_chunks::<4>().0;
    for (span, out) in columns.iter().zip(line.as_chunks_mut::<4>().0) {
        let mut sum = [0f32; 4];
        let covered = &source[span.first..=span.last];
        for (i, px) in covered.iter().enumerate() {
            let weight = span.weight(span.first + i);
            for (s, v) in sum.iter_mut().zip(*px) {
                *s += f32::from(v) * weight;
            }
        }
        *out = sum;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_turn_to_the_compositors_order() {
        let r = Raster::from_rgba(2, 1, vec![10, 20, 30, 255, 200, 100, 0, 128]).unwrap();
        assert_eq!(r.data, [30, 20, 10, 255, 0, 50, 100, 128]);
        assert!(!r.opaque);
        assert!(Raster::from_rgba(2, 2, vec![0; 4]).is_none());
    }

    #[test]
    fn scaling_keeps_the_mean_and_an_even_colour() {
        let flat = Raster::from_rgba(301, 77, [90, 120, 250, 255].repeat(301 * 77)).unwrap();
        let small = flat.scaled(100, 40);
        assert_eq!((small.w, small.h), (100, 40));
        for px in small.data.as_chunks::<4>().0 {
            assert_eq!(px, &[250, 120, 90, 255]);
        }
        let halves = Raster::from_rgba(2, 1, vec![0, 0, 0, 255, 200, 200, 200, 255]).unwrap();
        assert_eq!(halves.scaled(1, 1).data, [100, 100, 100, 255]);
    }

    #[test]
    fn four_turns_are_none() {
        let data: Vec<u8> = (0..3 * 2 * 4).map(|i| i as u8 | 3).collect();
        let r = Raster {
            w: 3,
            h: 2,
            data,
            opaque: false,
        };
        let once = r.turned();
        assert_eq!((once.w, once.h), (2, 3));
        // The lower left corner comes to the upper left.
        assert_eq!(once.data[..4], r.data[3 * 4..][..4]);
        assert!(once.turned().turned().turned() == r);
    }

    #[test]
    fn a_huge_picture_fits_a_texture() {
        let r = Raster::from_rgba(MAX_SIDE + 2, 2, vec![255; (MAX_SIDE as usize + 2) * 8]).unwrap();
        assert_eq!((r.w, r.h), (MAX_SIDE, 2));
    }
}

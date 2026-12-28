//! Turned screens: the copy comes as it lies in memory, the tool shows and
//! saves it as the user sees it.

/// How a screen lies in memory: quarter turns against the clock, and
/// mirrored left to right before that.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Turn {
    quarters: u8,
    mirrored: bool,
}

impl Turn {
    /// From the number of a `wl_output` transform (0 to 7).
    pub fn from_output(transform: u32) -> Turn {
        Turn {
            quarters: (transform % 4) as u8,
            mirrored: transform & 4 != 0,
        }
    }

    /// The picture (four bytes a pixel, no stride) the right way up, with
    /// its size.
    pub fn upright(self, (w, h): (u32, u32), pixels: Vec<u8>) -> (u32, u32, Vec<u8>) {
        if self == Turn::default() {
            return (w, h, pixels);
        }
        let (width, height) = if self.quarters % 2 == 1 {
            (h, w)
        } else {
            (w, h)
        };
        let (source, _) = pixels.as_chunks::<4>();
        let mut out = Vec::with_capacity(pixels.len());
        for y in 0..height {
            for x in 0..width {
                let x = if self.mirrored { width - 1 - x } else { x };
                let (from_x, from_y) = match self.quarters {
                    0 => (x, y),
                    1 => (y, h - 1 - x),
                    2 => (w - 1 - x, h - 1 - y),
                    _ => (w - 1 - y, x),
                };
                out.extend_from_slice(&source[from_y as usize * w as usize + from_x as usize]);
            }
        }
        (width, height, out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One letter a pixel, rows one after the other.
    fn turned(transform: u32, size: (u32, u32), letters: &str) -> (u32, u32, String) {
        let pixels = letters.bytes().flat_map(|b| [b; 4]).collect();
        let (w, h, out) = Turn::from_output(transform).upright(size, pixels);
        let letters = out.iter().step_by(4).map(|b| char::from(*b)).collect();
        (w, h, letters)
    }

    #[test]
    fn every_turn_comes_out_as_it_is_seen() {
        // Seen: "abc" over "def"
        let seen = (3, 2, "abcdef".to_string());
        assert_eq!(turned(0, (3, 2), "abcdef"), seen);
        assert_eq!(turned(1, (2, 3), "cfbead"), seen);
        assert_eq!(turned(2, (3, 2), "fedcba"), seen);
        assert_eq!(turned(3, (2, 3), "daebfc"), seen);
        assert_eq!(turned(4, (3, 2), "cbafed"), seen);
        assert_eq!(turned(5, (2, 3), "adbecf"), seen);
    }
}

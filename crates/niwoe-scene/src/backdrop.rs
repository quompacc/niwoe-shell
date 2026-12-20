//! What lies behind the lock screen and the login: a wallpaper, blurred
//! and veiled in the mode's background colour. niri blurs nothing behind a
//! lock or login surface, so the program does it itself, once per screen
//! size.

use std::cell::OnceCell;

use niwoe_config::WallpaperMode;
use niwoe_tokens::{Backdrop, Color, LockScreen, Palette};
use niwoe_wallpaper::RgbaImage;
use tiny_skia::Pixmap;

/// The picture is blurred at this fraction of the screen size: a blur
/// this wide needs no detail, and it keeps the work small.
const SCALE_DOWN: usize = 4;

/// Which wallpaper to show and how.
pub struct Source {
    pub path: Option<String>,
    pub mode: WallpaperMode,
    pub theme_name: String,
    /// The decoded picture, read once for every screen size; `None` inside
    /// when there is none or it is not readable (plain colour then).
    /// Released once every screen has its background.
    pub picture: OnceCell<Option<RgbaImage>>,
}

impl Source {
    fn picture(&self) -> Option<&RgbaImage> {
        self.picture
            .get_or_init(|| {
                niwoe_wallpaper::source(self.path.as_deref(), &self.theme_name)
                    .and_then(|path| niwoe_wallpaper::load(&path))
            })
            .as_ref()
    }
}

impl Source {
    /// Drop the decoded picture (33 MB for a 4K one) once every screen
    /// has its blurred background. A screen that appears or changes size
    /// later reads the file again.
    pub fn release_picture(&mut self) {
        if self.picture.take().is_some() {
            niwoe_sys::heap::trim();
        }
    }
}

impl Default for Source {
    fn default() -> Source {
        Source {
            path: None,
            mode: WallpaperMode::Fill,
            theme_name: "dark".to_string(),
            picture: OnceCell::new(),
        }
    }
}

impl Source {
    pub fn load() -> Source {
        let config = niwoe_config::NiwoeConfig::load();
        let wallpaper = config.wallpaper.unwrap_or_default();
        let theme = config.general.theme.trim();
        Source {
            path: Some(wallpaper.path).filter(|p| !p.trim().is_empty()),
            mode: wallpaper.mode,
            theme_name: if theme.is_empty() { "dark" } else { theme }.to_string(),
            picture: OnceCell::new(),
        }
    }
}

/// The finished background, opaque RGBA.
pub fn render(source: &Source, width: u32, height: u32, palette: &Palette) -> Option<Pixmap> {
    let frame = niwoe_wallpaper::compose(
        source.picture(),
        source.mode,
        width,
        height,
        palette.background,
    );
    let tokens = LockScreen::DEFAULT;
    let mut out = Pixmap::new(width, height)?;
    blur_into(
        &frame.pixels,
        width as usize,
        height as usize,
        tokens.blur_radius as usize,
        out.data_mut(),
    );
    veil(out.data_mut(), palette.background, tokens.veil_alpha);
    Some(out)
}

/// Blur the BGRA `src` into the RGBA `dst` of the same size: average down
/// by [`SCALE_DOWN`], three box passes each way (close to a Gaussian),
/// then bilinear back up.
fn blur_into(src: &[u8], w: usize, h: usize, radius: usize, dst: &mut [u8]) {
    let (sw, sh) = (w.div_ceil(SCALE_DOWN), h.div_ceil(SCALE_DOWN));
    let mut small = vec![[0f32; 3]; sw * sh];
    for (sy, row) in small.chunks_mut(sw).enumerate() {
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
    for y in 0..h {
        let fy = ((y as f32 + 0.5) / SCALE_DOWN as f32 - 0.5).clamp(0.0, (sh - 1) as f32);
        let (y0, ty) = (fy as usize, fy.fract());
        let y1 = (y0 + 1).min(sh - 1);
        for x in 0..w {
            let fx = ((x as f32 + 0.5) / SCALE_DOWN as f32 - 0.5).clamp(0.0, (sw - 1) as f32);
            let (x0, tx) = (fx as usize, fx.fract());
            let x1 = (x0 + 1).min(sw - 1);
            let at = |xx: usize, yy: usize| small[yy * sw + xx];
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

/// `color` at `alpha` over every pixel of the opaque RGBA `pixels`.
fn veil(pixels: &mut [u8], color: Color, alpha: u8) {
    let a = alpha as u32;
    for p in pixels.as_chunks_mut::<4>().0 {
        for (dst, src) in p.iter_mut().zip([color.r, color.g, color.b]) {
            *dst = ((src as u32 * a + *dst as u32 * (255 - a) + 127) / 255) as u8;
        }
    }
}

/// How bright the background is inside `(x, y, w, h)`: the darkest and
/// brightest grey level (by luminance). It is already blurred, so single
/// pixels will do.
pub fn backdrop_in(bg: &Pixmap, x: i32, y: i32, w: i32, h: i32) -> Backdrop {
    let (bw, bh) = (bg.width() as i32, bg.height() as i32);
    let (x0, y0) = (x.clamp(0, bw), y.clamp(0, bh));
    let (x1, y1) = ((x + w).clamp(0, bw), (y + h).clamp(0, bh));
    let (mut darkest, mut brightest) = (u8::MAX, u8::MIN);
    let data = bg.data();
    // Every fourth pixel each way: the picture has no detail left.
    for py in (y0..y1).step_by(SCALE_DOWN) {
        for px in (x0..x1).step_by(SCALE_DOWN) {
            let i = ((py * bw + px) * 4) as usize;
            let grey = grey_level(data[i], data[i + 1], data[i + 2]);
            darkest = darkest.min(grey);
            brightest = brightest.max(grey);
        }
    }
    if darkest > brightest {
        return Backdrop::Unblurred;
    }
    Backdrop::Blurred { darkest, brightest }
}

/// The grey level with the same luminance as `(r, g, b)`.
fn grey_level(r: u8, g: u8, b: u8) -> u8 {
    let lum = niwoe_tokens::relative_luminance(Color::rgb(r, g, b));
    let s = if lum <= 0.003_130_8 {
        lum * 12.92
    } else {
        1.055 * lum.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0).round().clamp(0.0, 255.0) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sharp_edge_becomes_a_soft_ramp() {
        let (w, h) = (64, 16);
        let mut src = vec![0u8; w * h * 4];
        for y in 0..h {
            for x in w / 2..w {
                src[(y * w + x) * 4..][..4].copy_from_slice(&[255, 255, 255, 255]);
            }
        }
        let mut dst = vec![0u8; w * h * 4];
        blur_into(&src, w, h, 12, &mut dst);
        let at = |x: usize| dst[(8 * w + x) * 4];
        assert!(at(0) < 30 && at(63) > 225, "ends keep their colour");
        let middle = at(w / 2);
        assert!(middle > 60 && middle < 200, "the edge is soft: {middle}");
        assert_eq!(dst[3], 255);
    }

    #[test]
    fn a_released_picture_is_read_again_for_a_new_size() {
        let path = std::env::temp_dir().join(format!("niwoe-scene-{}.png", std::process::id()));
        let white = RgbaImage::from_raw(8, 8, vec![255; 8 * 8 * 4]).unwrap();
        white.save(&path).unwrap();
        let mut source = Source {
            path: path.to_str().map(str::to_string),
            ..Source::default()
        };
        let palette = Palette::DARK;
        let first = render(&source, 16, 8, &palette).unwrap();
        assert!(source.picture.get().is_some_and(Option::is_some));
        source.release_picture();
        assert!(source.picture.get().is_none());
        let again = render(&source, 16, 8, &palette).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(first.data(), again.data());
    }

    #[test]
    fn the_veil_pulls_toward_the_background() {
        let mut pixels = vec![255u8; 4];
        veil(&mut pixels, Color::rgb(0, 0, 0), 115);
        assert_eq!(pixels[0], 140);
    }

    #[test]
    fn backdrop_reports_the_range_inside_the_rect() {
        let mut bg = Pixmap::new(16, 16).unwrap();
        bg.fill(tiny_skia::Color::from_rgba8(255, 255, 255, 255));
        assert_eq!(
            backdrop_in(&bg, 0, 0, 8, 8),
            Backdrop::Blurred {
                darkest: 255,
                brightest: 255
            }
        );
        assert_eq!(backdrop_in(&bg, 20, 20, 4, 4), Backdrop::Unblurred);
    }
}

//! What lies behind the lock screen and the login: a wallpaper, blurred
//! and veiled in the mode's background colour. niri blurs nothing behind a
//! lock or login surface, so the program does it itself, once per screen
//! size.

use std::cell::OnceCell;

use niwoe_config::WallpaperMode;
use niwoe_tokens::{Backdrop, Color, LockScreen, Palette};
use niwoe_wallpaper::RgbaImage;
use tiny_skia::Pixmap;

use niwoe_wallpaper::blur::{self, Small, SCALE_DOWN};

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

/// The finished background, opaque RGBA, `width`×`height` physical pixels.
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
        niwoe_ui::scale::len(tokens.blur_radius) as usize,
        out.data_mut(),
    );
    veil(out.data_mut(), palette.background, tokens.veil_alpha);
    Some(out)
}

/// Blur the BGRA `src` into the RGBA `dst` of the same size (see
/// [`niwoe_wallpaper::blur`]).
fn blur_into(src: &[u8], w: usize, h: usize, radius: usize, dst: &mut [u8]) {
    let small = blur::shrink_blur(src, w, h, radius);
    let full = (
        0.0,
        0.0,
        w as f32 / SCALE_DOWN as f32,
        h as f32 / SCALE_DOWN as f32,
    );
    blur::enlarge(&small, full, w, h, dst);
}

/// The background from a picture blurred beforehand (a user's own
/// wallpaper as the shell left it for the login): cut to fill the screen,
/// enlarged and veiled. No blur here, so it is cheap.
pub fn render_blurred(small: &Small, width: u32, height: u32, palette: &Palette) -> Option<Pixmap> {
    let mut out = Pixmap::new(width, height)?;
    blur::enlarge(
        small,
        small.fill_crop(width, height),
        width as usize,
        height as usize,
        out.data_mut(),
    );
    veil(
        out.data_mut(),
        palette.background,
        LockScreen::DEFAULT.veil_alpha,
    );
    Some(out)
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
/// brightest grey level (by luminance). The area is logical. It is already blurred, so single
/// pixels will do.
pub fn backdrop_in(bg: &Pixmap, x: i32, y: i32, w: i32, h: i32) -> Backdrop {
    let niwoe_ui::Rect {
        x,
        y,
        width: w,
        height: h,
    } = niwoe_ui::scale::rect(niwoe_ui::Rect {
        x,
        y,
        width: w,
        height: h,
    });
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

/// The grey level with the same luminance as `(r, g, b)`: WCAG's relative
/// luminance (linear light, 0 to 1, as `contrast_ratio` and the shell's
/// `niwoe_wallpaper::backdrop_of` take it), encoded back to sRGB.
/// (`niwoe_tokens::relative_luminance` is a 0..255 luma for picking a
/// foreground; with it every colour came out as 255.)
fn grey_level(r: u8, g: u8, b: u8) -> u8 {
    let linear = |v: u8| {
        let s = v as f32 / 255.0;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    let lum = 0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b);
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

    #[test]
    fn greys_keep_their_level_and_colours_their_luminance() {
        for level in [0, 11, 64, 128, 200, 255] {
            assert_eq!(grey_level(level, level, level), level);
        }
        // The dark base of the dark mode is dark, a pure green brighter
        // than a pure blue of the same value.
        let base = Palette::DARK.background;
        assert!(grey_level(base.r, base.g, base.b) < 20);
        assert!(grey_level(0, 200, 0) > grey_level(0, 0, 200));
        let mut bg = Pixmap::new(8, 8).unwrap();
        bg.fill(tiny_skia::Color::from_rgba8(40, 40, 40, 255));
        assert_eq!(
            backdrop_in(&bg, 0, 0, 8, 8),
            Backdrop::Blurred {
                darkest: 40,
                brightest: 40
            }
        );
    }
}

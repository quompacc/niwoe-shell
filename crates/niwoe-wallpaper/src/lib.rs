//! The wallpaper as a picture: which file, decoded and laid out on a
//! screen, and how bright it is behind glass. The shell shows it on the
//! desktop, the lock screen blurs it.

pub mod blur;
pub mod login_look;

use std::path::{Path, PathBuf};

use image::imageops::FilterType;
use image::GenericImageView;
pub use image::RgbaImage;
use niwoe_config::{Color, WallpaperMode};

/// Finished pixels, premultiplied BGRA like the shm buffers.
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
    /// The picture's darkest and brightest region once blurred; sets how
    /// much the shell's glass must cover it.
    pub backdrop: niwoe_tokens::Backdrop,
    /// The same behind the bar alone (the top rows it covers).
    pub bar_backdrop: niwoe_tokens::Backdrop,
}

/// Side of the square regions averaged for [`backdrop_of`], in pixels;
/// roughly the reach of the compositor's blur.
const BACKDROP_REGION: usize = 32;

/// The file to show: the user's pick if it exists, else the theme's.
pub fn source(path: Option<&str>, theme_name: &str) -> Option<PathBuf> {
    if let Some(path) = path.filter(|p| !p.trim().is_empty()) {
        let path = PathBuf::from(path);
        if path.is_file() {
            return Some(path);
        }
        tracing::warn!("wallpaper {path:?} missing; using the theme's");
    }
    let mut themes = niwoe_config::ThemeManager::new();
    if themes.current().name != theme_name {
        themes.set_theme(theme_name).ok()?;
    }
    let theme = themes.current();
    theme
        .wallpaper_path()
        .filter(|p| p.is_file())
        .or_else(|| theme.asset_path("wallpaper.png"))
}
/// Grey levels (by luminance) of the darkest and brightest region of the
/// frame's `rows`, each region averaged as a blur would.
pub fn backdrop_of(frame: &Frame, rows: std::ops::Range<u32>) -> niwoe_tokens::Backdrop {
    let linear = |v: u8| {
        let s = v as f32 / 255.0;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    let (w, h) = (frame.width as usize, rows.end.min(frame.height) as usize);
    let (mut darkest, mut brightest) = (f32::MAX, f32::MIN);
    for by in (rows.start as usize..h).step_by(BACKDROP_REGION) {
        for bx in (0..w).step_by(BACKDROP_REGION) {
            let (mut sum, mut count) = (0.0, 0.0);
            for y in by..(by + BACKDROP_REGION).min(h) {
                for x in bx..(bx + BACKDROP_REGION).min(w) {
                    let i = (y * w + x) * 4;
                    let [b, g, r] = [frame.pixels[i], frame.pixels[i + 1], frame.pixels[i + 2]];
                    sum += 0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b);
                    count += 1.0;
                }
            }
            if count > 0.0 {
                let mean = sum / count;
                darkest = darkest.min(mean);
                brightest = brightest.max(mean);
            }
        }
    }
    if darkest > brightest {
        return niwoe_tokens::Backdrop::Unblurred;
    }
    let grey = |y: f32| {
        let s = if y <= 0.003_130_8 {
            y * 12.92
        } else {
            1.055 * y.powf(1.0 / 2.4) - 0.055
        };
        (s * 255.0).round().clamp(0.0, 255.0) as u8
    };
    niwoe_tokens::Backdrop::Blurred {
        darkest: grey(darkest),
        brightest: grey(brightest),
    }
}

/// The longest side a wallpaper may have (16K).
const MAX_SIDE: u32 = 16_384;
/// The most memory the decoder may allocate: an 8K picture needs half.
const MAX_ALLOC: u64 = 256 * 1024 * 1024;

/// Decode the picture, within [`MAX_SIDE`] and [`MAX_ALLOC`]. `None` for a
/// file that is missing, broken, too large or makes the decoder panic: the
/// caller shows its plain colour then.
pub fn load(path: &Path) -> Option<RgbaImage> {
    let decoded = std::panic::catch_unwind(|| decode(path)).unwrap_or_else(|_| {
        Err(image::ImageError::IoError(std::io::Error::other(
            "decoder panicked",
        )))
    });
    match decoded {
        Ok(image) => Some(image),
        Err(error) => {
            tracing::warn!("wallpaper {path:?} not readable: {error}");
            None
        }
    }
}

fn decode(path: &Path) -> image::ImageResult<RgbaImage> {
    let mut reader = image::ImageReader::open(path)?;
    reader.limits(limits());
    Ok(reader.decode()?.into_rgba8())
}

fn limits() -> image::Limits {
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(MAX_ALLOC);
    limits
}

/// Lay the picture out on a `width`×`height` screen.
pub fn compose(
    image: Option<&RgbaImage>,
    mode: WallpaperMode,
    width: u32,
    height: u32,
    background: Color,
) -> Frame {
    let mut pixels = Vec::with_capacity(width as usize * height as usize * 4);
    for _ in 0..width as usize * height as usize {
        pixels.extend_from_slice(&[background.b, background.g, background.r, 255]);
    }
    let mut frame = Frame {
        width,
        height,
        pixels,
        backdrop: niwoe_tokens::Backdrop::Unblurred,
        bar_backdrop: niwoe_tokens::Backdrop::Unblurred,
    };
    let Some(image) = image.filter(|i| i.width() > 0 && i.height() > 0) else {
        return frame;
    };
    let (iw, ih) = (image.width() as f64, image.height() as f64);
    let (w, h) = (width as f64, height as f64);
    match mode {
        WallpaperMode::Fill => {
            // Crop the source to the screen's aspect first: less to scale.
            let scale = (w / iw).max(h / ih);
            let (cw, ch) = ((w / scale).round() as u32, (h / scale).round() as u32);
            let (cw, ch) = (cw.clamp(1, image.width()), ch.clamp(1, image.height()));
            let crop = image.view((image.width() - cw) / 2, (image.height() - ch) / 2, cw, ch);
            let scaled = image::imageops::resize(&*crop, width, height, FilterType::Triangle);
            blit(&mut frame, &scaled, 0, 0);
        }
        WallpaperMode::Fit => {
            let scale = (w / iw).min(h / ih);
            let (sw, sh) = (
                ((iw * scale).round() as u32).max(1),
                ((ih * scale).round() as u32).max(1),
            );
            let scaled = image::imageops::resize(image, sw, sh, FilterType::Triangle);
            let x = (width as i64 - sw as i64) / 2;
            let y = (height as i64 - sh as i64) / 2;
            blit(&mut frame, &scaled, x, y);
        }
        WallpaperMode::Center => {
            let x = (width as i64 - image.width() as i64) / 2;
            let y = (height as i64 - image.height() as i64) / 2;
            blit(&mut frame, image, x, y);
        }
        WallpaperMode::Tile => {
            for y in (0..height).step_by(image.height() as usize) {
                for x in (0..width).step_by(image.width() as usize) {
                    blit(&mut frame, image, x as i64, y as i64);
                }
            }
        }
    }
    frame
}

/// Copy `image` to (`x`, `y`), clipped, blended over what is there.
fn blit(frame: &mut Frame, image: &RgbaImage, x: i64, y: i64) {
    let (fw, fh) = (frame.width as i64, frame.height as i64);
    for (sy, row) in image.rows().enumerate() {
        let ty = y + sy as i64;
        if !(0..fh).contains(&ty) {
            continue;
        }
        for (sx, pixel) in row.enumerate() {
            let tx = x + sx as i64;
            if !(0..fw).contains(&tx) {
                continue;
            }
            let i = ((ty * fw + tx) * 4) as usize;
            let [r, g, b, a] = pixel.0;
            let a = a as u32;
            let out = &mut frame.pixels[i..i + 4];
            for (dst, src) in out.iter_mut().zip([b, g, r]) {
                *dst = ((src as u32 * a + *dst as u32 * (255 - a)) / 255) as u8;
            }
            out[3] = 255;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BG: Color = Color {
        r: 10,
        g: 20,
        b: 30,
        a: 255,
    };

    fn temp_file(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("niwoe-wallpaper-{}-{name}", std::process::id()))
    }

    #[test]
    fn a_picture_within_the_limits_loads() {
        let path = temp_file("small.png");
        RgbaImage::new(4, 2).save(&path).unwrap();
        let image = load(&path);
        let _ = std::fs::remove_file(&path);
        assert_eq!(image.map(|i| i.dimensions()), Some((4, 2)));
    }

    #[test]
    fn a_too_wide_or_broken_picture_gives_none() {
        let wide = temp_file("wide.png");
        RgbaImage::new(MAX_SIDE + 1, 1).save(&wide).unwrap();
        let broken = temp_file("broken.png");
        std::fs::write(&broken, b"\x89PNG\r\n\x1a\nnot really").unwrap();
        let (wide_image, broken_image) = (load(&wide), load(&broken));
        let _ = std::fs::remove_file(&wide);
        let _ = std::fs::remove_file(&broken);
        assert!(wide_image.is_none());
        assert!(broken_image.is_none());
    }

    fn pixel(frame: &Frame, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * frame.width + x) * 4) as usize;
        frame.pixels[i..i + 4].try_into().unwrap()
    }

    fn red(w: u32, h: u32) -> RgbaImage {
        RgbaImage::from_pixel(w, h, image::Rgba([255, 0, 0, 255]))
    }

    #[test]
    fn backdrop_reports_the_darkest_and_brightest_region() {
        let mut image = RgbaImage::from_pixel(64, 32, image::Rgba([0, 0, 0, 255]));
        for y in 0..32 {
            for x in 32..64 {
                image.put_pixel(x, y, image::Rgba([255, 255, 255, 255]));
            }
        }
        let frame = compose(
            Some(&image),
            WallpaperMode::Center,
            64,
            32,
            Color::rgb(9, 9, 9),
        );
        assert_eq!(
            backdrop_of(&frame, 0..32),
            niwoe_tokens::Backdrop::Blurred {
                darkest: 0,
                brightest: 255
            }
        );
    }

    #[test]
    fn without_a_picture_the_background_color_shows() {
        let frame = compose(None, WallpaperMode::Fill, 4, 2, BG);
        assert_eq!(frame.pixels.len(), 4 * 2 * 4);
        assert_eq!(pixel(&frame, 3, 1), [30, 20, 10, 255]);
    }

    #[test]
    fn fill_covers_the_whole_screen() {
        let frame = compose(Some(&red(10, 10)), WallpaperMode::Fill, 40, 20, BG);
        assert_eq!(pixel(&frame, 0, 0), [0, 0, 255, 255]);
        assert_eq!(pixel(&frame, 39, 19), [0, 0, 255, 255]);
    }

    #[test]
    fn fit_leaves_bars_in_the_background_color() {
        let frame = compose(Some(&red(10, 10)), WallpaperMode::Fit, 40, 20, BG);
        assert_eq!(pixel(&frame, 0, 10), [30, 20, 10, 255]);
        assert_eq!(pixel(&frame, 20, 10), [0, 0, 255, 255]);
    }

    #[test]
    fn center_keeps_size_and_tile_repeats() {
        let center = compose(Some(&red(2, 2)), WallpaperMode::Center, 6, 6, BG);
        assert_eq!(pixel(&center, 0, 0), [30, 20, 10, 255]);
        assert_eq!(pixel(&center, 2, 2), [0, 0, 255, 255]);
        let tile = compose(Some(&red(2, 2)), WallpaperMode::Tile, 5, 5, BG);
        assert_eq!(pixel(&tile, 4, 4), [0, 0, 255, 255]);
    }

    #[test]
    fn a_missing_user_file_is_not_used() {
        assert_ne!(
            source(Some("/nonexistent/wallpaper.png"), "none-such-theme"),
            Some(PathBuf::from("/nonexistent/wallpaper.png"))
        );
    }
}

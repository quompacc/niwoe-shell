//! Decodes and scales the wallpaper for the background surface.
//!
//! Decoding a photo and scaling it to the screen takes long enough to stall
//! the desktop, so it runs on a worker thread. The result lands in a slot
//! and wakes the event loop; the shell then copies it into a shm buffer
//! once. An idle desktop never touches the wallpaper again.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use image::imageops::FilterType;
use image::{GenericImageView, RgbaImage};
use niwoe_config::{Color, WallpaperMode};

/// What to draw and how big.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Request {
    /// The wallpaper the user picked; empty for the theme's own.
    pub(crate) path: Option<String>,
    pub(crate) mode: WallpaperMode,
    pub(crate) theme_name: String,
    pub(crate) width: u32,
    pub(crate) height: u32,
    /// Shown where the picture does not reach, and if nothing loads.
    pub(crate) background: Color,
}

/// Finished pixels, premultiplied BGRA like the shm buffers.
pub(crate) struct Frame {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) pixels: Vec<u8>,
}

type Slot = Arc<Mutex<Option<(u64, Frame)>>>;

/// Hands requests to workers and keeps only the newest result.
#[derive(Default)]
pub(crate) struct Renderer {
    generation: u64,
    last: Option<Request>,
    slot: Slot,
}

impl Renderer {
    /// Start rendering unless the same request is already done or running.
    pub(crate) fn request(&mut self, request: Request) {
        if self.last.as_ref() == Some(&request) {
            return;
        }
        self.generation += 1;
        self.last = Some(request.clone());
        let generation = self.generation;
        let slot = Arc::clone(&self.slot);
        let spawned = std::thread::Builder::new()
            .name("niwoe-wallpaper".into())
            .spawn(move || {
                let frame = render(&request);
                if let Ok(mut slot) = slot.lock() {
                    *slot = Some((generation, frame));
                }
                crate::wake::wake();
            });
        if let Err(error) = spawned {
            tracing::warn!("wallpaper worker not started: {error}");
            self.last = None;
        }
    }

    /// The newest finished frame, if it belongs to the latest request.
    pub(crate) fn take(&mut self) -> Option<Frame> {
        let (generation, frame) = self.slot.lock().ok()?.take()?;
        (generation == self.generation).then_some(frame)
    }
}

/// The file to show: the user's pick if it exists, else the theme's.
fn source(request: &Request) -> Option<PathBuf> {
    if let Some(path) = request.path.as_deref().filter(|p| !p.trim().is_empty()) {
        let path = PathBuf::from(path);
        if path.is_file() {
            return Some(path);
        }
        tracing::warn!("wallpaper {path:?} missing; using the theme's");
    }
    let mut themes = niwoe_config::ThemeManager::new();
    if themes.current().name != request.theme_name {
        themes.set_theme(&request.theme_name).ok()?;
    }
    let theme = themes.current();
    theme
        .wallpaper_path()
        .filter(|p| p.is_file())
        .or_else(|| theme.asset_path("wallpaper.png"))
}

fn render(request: &Request) -> Frame {
    let image = source(request).and_then(|path| load(&path));
    compose(
        image.as_ref(),
        request.mode,
        request.width,
        request.height,
        request.background,
    )
}

fn load(path: &Path) -> Option<RgbaImage> {
    match image::open(path) {
        Ok(image) => Some(image.into_rgba8()),
        Err(error) => {
            tracing::warn!("wallpaper {path:?} not readable: {error}");
            None
        }
    }
}

/// Lay the picture out on a `width`×`height` screen.
pub(crate) fn compose(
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

    fn pixel(frame: &Frame, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * frame.width + x) * 4) as usize;
        frame.pixels[i..i + 4].try_into().unwrap()
    }

    fn red(w: u32, h: u32) -> RgbaImage {
        RgbaImage::from_pixel(w, h, image::Rgba([255, 0, 0, 255]))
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
        let request = Request {
            path: Some("/nonexistent/wallpaper.png".into()),
            mode: WallpaperMode::Fill,
            theme_name: "none-such-theme".into(),
            width: 1,
            height: 1,
            background: BG,
        };
        assert_ne!(
            source(&request),
            Some(PathBuf::from("/nonexistent/wallpaper.png"))
        );
    }
}

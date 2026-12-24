//! Decodes and scales the wallpaper for the background surface.
//!
//! Decoding a photo and scaling it to the screen takes long enough to stall
//! the desktop, so it runs on a worker thread. The result lands in a slot
//! and wakes the event loop; the shell then copies it into a shm buffer
//! once. An idle desktop never touches the wallpaper again.

use std::sync::{Arc, Mutex};

use niwoe_config::{Color, WallpaperMode};
pub(crate) use niwoe_wallpaper::Frame;
use niwoe_wallpaper::{backdrop_of, compose, load, source};

/// The size of a screen in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Size {
    pub(crate) width: u32,
    pub(crate) height: u32,
    /// The rows behind the bar.
    pub(crate) bar: (u32, u32),
    pub(crate) scale: niwoe_ui::Scale,
}

/// What to draw, and for which screens.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Request {
    /// The wallpaper the user picked; empty for the theme's own.
    pub(crate) path: Option<String>,
    pub(crate) mode: WallpaperMode,
    pub(crate) theme_name: String,
    /// One frame per size; the picture is decoded once. The first is also
    /// the login's.
    pub(crate) sizes: Vec<Size>,
    /// Shown where the picture does not reach, and if nothing loads.
    pub(crate) background: Color,
    /// Leave the look for the login as well (`crate::login_look`).
    pub(crate) login: bool,
    /// The layout's corners are square; the login follows.
    pub(crate) square: bool,
    /// With the own wallpaper (blurred), not only the mode.
    pub(crate) login_picture: bool,
}

type Slot = Arc<Mutex<Option<(u64, Vec<Frame>)>>>;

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
                let frames = render(&request);
                if let Ok(mut slot) = slot.lock() {
                    *slot = Some((generation, frames));
                }
                crate::wake::wake();
            });
        if let Err(error) = spawned {
            tracing::warn!("wallpaper worker not started: {error}");
            self.last = None;
        }
    }

    /// Render the next request even when it equals the last one: the frame
    /// was shown on a surface that no longer exists.
    pub(crate) fn forget(&mut self) {
        self.last = None;
    }

    /// The newest finished frames, if they belong to the latest request.
    pub(crate) fn take(&mut self) -> Option<Vec<Frame>> {
        let (generation, frames) = self.slot.lock().ok()?.take()?;
        (generation == self.generation).then_some(frames)
    }
}

fn render(request: &Request) -> Vec<Frame> {
    let image = source(request.path.as_deref(), &request.theme_name).and_then(|path| load(&path));
    let mut frames = Vec::with_capacity(request.sizes.len());
    for (index, size) in request.sizes.iter().enumerate() {
        let mut frame = compose(
            image.as_ref(),
            request.mode,
            size.width,
            size.height,
            request.background,
        );
        frame.backdrop = backdrop_of(&frame, 0..frame.height);
        frame.bar_backdrop = backdrop_of(&frame, size.bar.0..size.bar.1);
        if request.login && index == 0 {
            crate::login_look::publish(request, &frame);
        }
        frames.push(frame);
    }
    frames
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rss_anon_kib() -> u64 {
        let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
        status
            .lines()
            .find_map(|l| l.strip_prefix("RssAnon:"))
            .and_then(|v| v.trim().trim_end_matches("kB").trim().parse().ok())
            .unwrap_or(0)
    }

    /// Changes the wallpaper between two 4K pictures as the shell does (a
    /// worker per request, the frame dropped and the heap trimmed on this
    /// thread) and prints the anonymous resident size after each change.
    /// Run with `cargo test -p niwoe-shell --release -- --ignored
    /// --nocapture --test-threads=1 wallpaper_changes`; set
    /// `NIWOE_DEFAULT_MALLOC=1` to compare with glibc's default thresholds.
    #[test]
    #[ignore = "measurement, prints memory use"]
    fn wallpaper_changes_return_memory() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
        let pictures = [
            format!("{root}/themes/dark/assets/wallpaper.png"),
            format!("{root}/themes/light/assets/wallpaper.png"),
        ];
        // As in main: without this every change leaves memory behind.
        if std::env::var_os("NIWOE_DEFAULT_MALLOC").is_none() {
            assert!(niwoe_sys::heap::release_large_frees());
        }
        let mut renderer = Renderer::default();
        let before = rss_anon_kib();
        println!("RssAnon before: {} MB", before / 1024);
        let mut last = before;
        for round in 0..8 {
            renderer.request(Request {
                path: Some(pictures[round % 2].clone()),
                mode: WallpaperMode::Fill,
                theme_name: String::new(),
                sizes: vec![Size {
                    width: 1920,
                    height: 1080,
                    bar: (0, niwoe_tokens::Panel::DEFAULT.window_reservation()),
                    scale: niwoe_ui::Scale::ONE,
                }],
                background: Color::rgb(0, 0, 0),
                login: false,
                square: false,
                login_picture: false,
            });
            let frame = loop {
                if let Some(frame) = renderer.take() {
                    break frame;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            };
            let during = rss_anon_kib();
            drop(frame);
            crate::render_scratch::trim_heap();
            // The worker has finished; let it exit before measuring.
            std::thread::sleep(std::time::Duration::from_millis(50));
            last = rss_anon_kib();
            println!(
                "change {}: with frame {} MB, after {} MB",
                round + 1,
                during / 1024,
                last / 1024
            );
        }
        println!("RssAnon after: {} MB", last / 1024);
    }
}

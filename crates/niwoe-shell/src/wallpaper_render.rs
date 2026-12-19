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

    /// Render the next request even when it equals the last one: the frame
    /// was shown on a surface that no longer exists.
    pub(crate) fn forget(&mut self) {
        self.last = None;
    }

    /// The newest finished frame, if it belongs to the latest request.
    pub(crate) fn take(&mut self) -> Option<Frame> {
        let (generation, frame) = self.slot.lock().ok()?.take()?;
        (generation == self.generation).then_some(frame)
    }
}

fn render(request: &Request) -> Frame {
    let image = source(request.path.as_deref(), &request.theme_name).and_then(|path| load(&path));
    let mut frame = compose(
        image.as_ref(),
        request.mode,
        request.width,
        request.height,
        request.background,
    );
    frame.backdrop = backdrop_of(&frame, frame.height);
    frame.bar_backdrop = backdrop_of(&frame, niwoe_tokens::Panel::DEFAULT.window_reservation());
    frame
}

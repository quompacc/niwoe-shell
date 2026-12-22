//! The wallpaper behind everything and the backdrop it gives the glass.

use niwoe_tokens::Backdrop;

#[derive(Default)]
pub(crate) struct Desktop {
    pub(crate) wallpaper: crate::wallpaper_render::Renderer,
    /// Behind the cards and behind the bar, for each size of monitor.
    pub(crate) backdrops: Vec<(Backdrop, Backdrop)>,
}

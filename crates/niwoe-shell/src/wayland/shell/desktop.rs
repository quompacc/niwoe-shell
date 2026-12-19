//! The wallpaper behind everything and the backdrop it gives the glass.

pub(crate) struct Desktop {
    /// Whether the background surface carries a wallpaper buffer.
    pub(crate) mapped: bool,
    pub(crate) wallpaper: crate::wallpaper_render::Renderer,
    pub(crate) backdrop: niwoe_tokens::Backdrop,
    pub(crate) bar_backdrop: niwoe_tokens::Backdrop,
}

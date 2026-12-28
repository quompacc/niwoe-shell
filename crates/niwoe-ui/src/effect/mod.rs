//! Visual effect building blocks.
//!
//! `rounded_rect_path` is a setup/resize helper and may allocate internally.
//! Cache the resulting `Path` if it is reused across frames.
//! `paint_border` is render-loop code and must remain allocation-free.
//! `paint_text` rasterizes glyphs on demand and allocates per glyph — known
//! trade-off, see text.rs.

mod border;
mod dominant_color;
mod fill;
mod icon;
mod image_contain;
mod image_cover;
pub use icon::paint_icon;
pub use image_contain::paint_image_contain;
mod metro_surface;
mod radius;
mod shadow;
mod symbol;
mod text;
mod text_roles;

pub use border::paint_border;
pub use dominant_color::dominant_color;
pub use fill::paint_fill;
pub use image_cover::{image_cover_transform, paint_image_cover};
pub use metro_surface::paint_metro_surface;
pub use radius::{
    capsule_path, paint_button_ground, paint_capsule, paint_capsule_edge, paint_edge,
    rounded_rect_path,
};
pub use shadow::{composite_card_onto_surface, draw_soft_shadow, draw_soft_shadow_px};
pub use symbol::{symbol_icon, Symbol};
pub use text::{
    blend_text_sample, centered_baseline, clear_ui_font, font_supports_text, measure_strong,
    measure_text, paint_strong, paint_text, paint_with_face, set_strong_font, set_ui_font,
    truncate_to_fit, ui_font, ui_line_metrics, with_ui_face, TextInk,
};
pub use text_roles::{
    paint_focus, paint_text_pair, paint_title_pair, text_pair_layout, TextPairLayout,
};

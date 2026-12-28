#![deny(unsafe_code)]
//! NIWOE UI foundation crate built on `taffy` and `tiny_skia`.
//! It will host style tokens, visual effects, widget abstractions, and paint paths.
//! This crate currently provides module skeletons and dependency smoke tests only.
//! Render-loop contracts forbid heap allocation and clone-heavy hot-path logic.

pub mod brand;
pub mod cursor;
pub mod effect;
pub mod event;
pub mod paint;
pub mod scale;
mod shape;
pub mod style;
pub mod widget;
pub mod window;
pub mod zoom;
pub use effect::{
    blend_text_sample, clear_ui_font, composite_card_onto_surface, draw_soft_shadow,
    font_supports_text, measure_strong, measure_text, paint_border, paint_button_ground,
    paint_capsule, paint_capsule_edge, paint_edge, paint_fill, paint_metro_surface, paint_strong,
    paint_text, paint_with_face, rounded_rect_path, set_strong_font, set_ui_font, truncate_to_fit,
    ui_font, ui_line_metrics, with_ui_face, TextInk,
};
pub use event::{hit_test, Event, PointerButton, PointerPosition, WidgetPath, WidgetState};
pub use paint::{compute_layout, render, render_idle, PixelSize, Rect};
pub use scale::Scale;
pub use shape::rounded_rects;
pub use style::Theme;
pub use widget::{Button, Tile, TileSize, Widget};
pub use zoom::Zoom;

pub use taffy::prelude::length as ui_length;
pub use taffy::prelude::span as grid_span;
pub use taffy::prelude::AlignItems;
pub use taffy::prelude::Dimension as UiDimension;
pub use taffy::prelude::FlexDirection;
pub use taffy::prelude::JustifyContent;
pub use taffy::prelude::Rect as TaffyRect;
pub use taffy::prelude::Size as UiSize;
pub use taffy::prelude::Style as WidgetStyle;
pub use taffy::Overflow;
pub use taffy::Point as TaffyPoint;
pub use taffy::Position;

#[cfg(test)]
mod smoke {
    use taffy::prelude::*;
    use tiny_skia::Pixmap;

    #[test]
    fn taffy_computes_basic_flex_layout() {
        let mut tree: TaffyTree<()> = TaffyTree::new();
        let child = tree
            .new_leaf(Style {
                size: Size {
                    width: length(50.0_f32),
                    height: length(50.0_f32),
                },
                ..Default::default()
            })
            .expect("create child node");
        let root = tree
            .new_with_children(
                Style {
                    size: Size {
                        width: length(200.0_f32),
                        height: length(100.0_f32),
                    },
                    ..Default::default()
                },
                &[child],
            )
            .expect("create root node");

        tree.compute_layout(root, Size::MAX_CONTENT)
            .expect("compute layout");
        let layout = tree.layout(child).expect("load child layout");
        assert_eq!(layout.size.width, 50.0);
        assert_eq!(layout.size.height, 50.0);
    }

    #[test]
    fn tiny_skia_pixmap_allocates() {
        let pixmap = Pixmap::new(64, 64).expect("pixmap alloc");
        assert_eq!(pixmap.width(), 64);
        assert_eq!(pixmap.height(), 64);
    }
}

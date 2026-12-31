use taffy::prelude::{length, AlignItems, FlexDirection, JustifyContent, Size, Style};
use tiny_skia::PixmapMut;

use crate::{event::WidgetState, paint::Rect, style::Theme};

/// Trait implemented by all renderable UI widgets.
///
/// The style method is consumed during the setup/layout phase.
/// The paint method is called in the render path and must not allocate.
pub trait Widget {
    /// Return the taffy style used to build this node in the layout tree.
    fn style(&self) -> Style;

    /// Paint this widget into the assigned rectangle.
    ///
    /// Contract: must be allocation-free and side-effect free.
    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, state: WidgetState);

    /// Optional stable identifier used for action dispatch.
    ///
    /// This field is ignored by all render paths.
    fn id(&self) -> Option<&'static str> {
        None
    }

    /// Optional launch info for widgets that represent launchable apps.
    ///
    /// Returns `(exec, args)` if this widget can be launched.
    /// Render paths ignore this field.
    fn launch_info(&self) -> Option<(&str, &[String])> {
        None
    }

    /// Optional exec path for widgets that represent launchable apps.
    ///
    /// Returns the program name if this widget can be launched.
    /// Simpler alternative to `launch_info` for widgets without args.
    /// Render paths ignore this field.
    fn launch_exec(&self) -> Option<&str> {
        None
    }

    /// Index of the program a taskbar button stands for.
    fn task_idx(&self) -> Option<usize> {
        None
    }

    /// Child widgets in tree order.
    fn children(&self) -> &[Box<dyn Widget>] {
        &[]
    }

    /// For a widget that scrolls: how far. Its children are not painted
    /// above or below it.
    fn scroll_limit(&self) -> Option<i32> {
        None
    }
}

/// Minimal container widget used for bootstrapping and tests.
pub struct Container {
    style: Style,
    children: Vec<Box<dyn Widget>>,
}

impl Container {
    pub fn new(style: Style, children: Vec<Box<dyn Widget>>) -> Self {
        Self { style, children }
    }

    pub fn leaf(style: Style) -> Self {
        Self::new(style, Vec::new())
    }

    /// Column viewport anchored to the top, children centered horizontally.
    /// Optional top/side padding and inter-child gap.
    pub fn top_viewport(
        width: u32,
        height: u32,
        pad_top: i32,
        pad_x: i32,
        gap: i32,
        children: Vec<Box<dyn Widget>>,
    ) -> Self {
        Self::new(
            Style {
                flex_direction: FlexDirection::Column,
                justify_content: Some(JustifyContent::FlexStart),
                align_items: Some(AlignItems::Center),
                size: Size {
                    width: length(width as f32),
                    height: length(height as f32),
                },
                padding: taffy::prelude::Rect {
                    left: length(pad_x.max(0) as f32),
                    right: length(pad_x.max(0) as f32),
                    top: length(pad_top.max(0) as f32),
                    bottom: length(0.0_f32),
                },
                gap: Size {
                    width: length(0.0_f32),
                    height: length(gap.max(0) as f32),
                },
                ..Default::default()
            },
            children,
        )
    }

    pub fn column(gap_px: i32, children: Vec<Box<dyn Widget>>) -> Self {
        let gap = gap_px.max(0) as f32;
        Self::new(
            Style {
                flex_direction: FlexDirection::Column,
                gap: Size {
                    width: length(0.0_f32),
                    height: length(gap),
                },
                ..Default::default()
            },
            children,
        )
    }

    pub fn row(gap_px: i32, children: Vec<Box<dyn Widget>>) -> Self {
        let gap = gap_px.max(0) as f32;
        Self::new(
            Style {
                flex_direction: FlexDirection::Row,
                gap: Size {
                    width: length(gap),
                    height: length(0.0_f32),
                },
                ..Default::default()
            },
            children,
        )
    }
}

impl Widget for Container {
    fn style(&self) -> Style {
        self.style.clone()
    }

    fn paint(&self, _area: Rect, _canvas: &mut PixmapMut<'_>, _theme: &Theme, _state: WidgetState) {
    }

    fn children(&self) -> &[Box<dyn Widget>] {
        &self.children
    }
}

#[cfg(test)]
mod tests {
    use taffy::prelude::{length, Size, Style};

    use super::{Container, Widget};
    use crate::paint::{compute_layout, PixelSize};

    #[test]
    fn container_leaf_has_no_children() {
        let leaf = Container::leaf(Style::default());
        assert!(leaf.children().is_empty());
    }

    #[test]
    fn container_style_roundtrips() {
        let widget = Container::leaf(Style {
            size: Size {
                width: length(42.0_f32),
                height: length(24.0_f32),
            },
            ..Default::default()
        });
        let style = widget.style();
        assert_eq!(style.size.width, length(42.0_f32));
        assert_eq!(style.size.height, length(24.0_f32));
    }

    #[test]
    fn column_stacks_children_vertically_with_gap() {
        let children: Vec<Box<dyn Widget>> = vec![
            Box::new(Container::leaf(Style {
                size: Size {
                    width: length(100.0_f32),
                    height: length(80.0_f32),
                },
                ..Default::default()
            })),
            Box::new(Container::leaf(Style {
                size: Size {
                    width: length(100.0_f32),
                    height: length(40.0_f32),
                },
                ..Default::default()
            })),
        ];
        let root = Container::column(12, children);
        let layout = compute_layout(
            &root,
            PixelSize {
                width: 400,
                height: 400,
            },
        )
        .expect("layout computes");

        let first = layout.root.children[0].rect;
        let second = layout.root.children[1].rect;
        assert_eq!(second.y - first.y, 92);
    }

    #[test]
    fn container_row_has_correct_child_count() {
        let children: Vec<Box<dyn Widget>> = vec![
            Box::new(Container::leaf(Style {
                size: Size {
                    width: length(100.0_f32),
                    height: length(50.0_f32),
                },
                ..Default::default()
            })),
            Box::new(Container::leaf(Style {
                size: Size {
                    width: length(80.0_f32),
                    height: length(50.0_f32),
                },
                ..Default::default()
            })),
        ];
        let root = Container::row(8, children);
        assert_eq!(root.children().len(), 2);
    }
}

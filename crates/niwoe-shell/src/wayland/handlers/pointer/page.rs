//! The pointer on the window of the settings or the store: its edges
//! resize it, its head and navigation move it, the rest is the page's.

use niwoe_ui::window::Button;
use smithay_client_toolkit::seat::pointer::{PointerEvent, PointerEventKind};
use wayland_client::QueueHandle;

use super::super::{pointer_state, pointer_translate::translate_pointer_event};
use crate::control_center::Area;
use crate::wayland::{NiwoeShell, RepaintReason, SurfaceKind};
use crate::widget_traversal::{find_widget_at_path, focus_targets};

const LEFT: u32 = 0x110;
/// At the side of the mouse: back and forward, as in the file manager.
const SIDE: u32 = 0x113;
const EXTRA: u32 = 0x114;

impl NiwoeShell {
    pub(super) fn page_pointer(
        &mut self,
        qh: &QueueHandle<Self>,
        area: Area,
        event: &PointerEvent,
    ) {
        match event.kind {
            PointerEventKind::Enter { serial } => self.enter_page(qh, area, serial, event.position),
            PointerEventKind::Motion { .. } => self.follow_edge(qh, area, event.position),
            PointerEventKind::Leave { .. } => return self.leave_page(qh, area),
            PointerEventKind::Press {
                button: LEFT,
                serial,
                ..
            } if self.resize_page(area, serial) => return,
            PointerEventKind::Press {
                button: side @ (SIDE | EXTRA),
                ..
            } => {
                return match area {
                    Area::Store => self.step_store(qh, side == EXTRA),
                    Area::Settings => self.step_settings(qh, side == EXTRA),
                }
            }
            PointerEventKind::Press { .. } => {
                self.page[area].nav = Default::default();
            }
            _ => {}
        }
        if let PointerEventKind::Axis { vertical, .. } = &event.kind {
            // Only the settings' pages are longer than their window.
            if area == Area::Settings {
                self.scroll_settings(qh, (vertical.discrete, vertical.absolute));
            }
            return;
        }
        self.point_at_page(qh, area, event);
    }

    fn enter_page(&mut self, qh: &QueueHandle<Self>, area: Area, serial: u32, at: (f64, f64)) {
        let Some(page) = self.page[area].window_mut() else {
            return;
        };
        let (edge, shape) = page.edge_at(at);
        (page.entered, page.edge) = (serial, edge);
        self.shape_pointer(qh, area, shape);
    }

    fn follow_edge(&mut self, qh: &QueueHandle<Self>, area: Area, at: (f64, f64)) {
        let Some(page) = self.page[area].window_mut() else {
            return;
        };
        let (edge, shape) = page.edge_at(at);
        if page.edge != edge {
            page.edge = edge;
            self.shape_pointer(qh, area, shape);
        }
    }

    fn leave_page(&mut self, qh: &QueueHandle<Self>, area: Area) {
        self.seat.pointer_surface = SurfaceKind::None;
        self.seat.pointer_position = (-1.0, -1.0);
        if let Some(page) = self.page[area].window_mut() {
            page.edge = None;
        }
        if self.page[area].touch.take().is_some() {
            self.draw_page(qh, area, RepaintReason::Pointer);
        }
    }

    /// Whether a press at the edge became a resize.
    fn resize_page(&mut self, area: Area, serial: u32) -> bool {
        let seat = self.seat_state.seats().next();
        let page = self.page[area].window();
        let (Some(seat), Some(page)) = (seat, page) else {
            return false;
        };
        page.edge
            .map(|edge| page.window.resize(&seat, serial, edge))
            .is_some()
    }

    /// Hovering, pressing and dragging what is on the page.
    fn point_at_page(&mut self, qh: &QueueHandle<Self>, area: Area, event: &PointerEvent) {
        let Some(size) = self.page[area].window().map(|page| page.size) else {
            return;
        };
        let (width, height) = self.page[area].canvas_size();
        // A page shown smaller than it was laid out.
        let at = (
            event.position.0 * f64::from(width) / f64::from(size.0.max(1)),
            event.position.1 * f64::from(height) / f64::from(size.1.max(1)),
        );
        let Some(input) = translate_pointer_event(&event.kind, at) else {
            return;
        };
        // What is below does not matter while a monitor moves.
        let moves = matches!(input, niwoe_ui::Event::PointerMove { .. });
        if moves
            && (self.drag_output(qh, &input, None)
                || self.drag_slider(qh, &input, None)
                || self.drag_panel_part(qh, &input, None))
        {
            return;
        }
        let tree = self.page_tree(area, (width, height));
        let canvas = niwoe_ui::PixelSize { width, height };
        let layout = match niwoe_ui::compute_layout(&*tree, canvas) {
            Ok(layout) => layout,
            Err(error) => {
                tracing::warn!("the page has no layout: {error:?}");
                return;
            }
        };
        let position = niwoe_ui::PointerPosition {
            x: at.0 as i32,
            y: at.1 as i32,
        };
        let path = niwoe_ui::hit_test(&layout, position);
        let widget = path
            .as_ref()
            .and_then(|path| find_widget_at_path(&*tree, path));
        let over = widget.and_then(|widget| widget.id());
        if let PointerEventKind::Press {
            button: LEFT,
            serial,
            ..
        } = event.kind
        {
            if over.is_none() && on_ground(position) {
                self.move_page(area, serial);
                return;
            }
        }
        if self.drag_output(qh, &input, over) {
            return;
        }
        let held = over.and_then(|id| {
            focus_targets(&*tree, &layout, canvas)
                .into_iter()
                .find(|(other, _)| *other == id)
        });
        if self.drag_slider(qh, &input, held) || self.drag_panel_part(qh, &input, held) {
            return;
        }
        let before = &self.page[area].touch;
        let clicked = pointer_state::detect_click(before.as_ref(), &input, path.as_ref());
        let now = pointer_state::apply_pointer_event(before.clone(), &input, path);
        if now != *before {
            self.page[area].touch = now;
            self.draw_page(qh, area, RepaintReason::Pointer);
        }
        let action = clicked
            .and_then(|path| find_widget_at_path(&*tree, &path)?.id())
            .and_then(crate::widget_action::action_for_id);
        if let Some(action) = action {
            self.dispatch_widget_action(qh, action);
        }
    }

    fn move_page(&mut self, area: Area, serial: u32) {
        let seat = self.seat_state.seats().next();
        let (Some(seat), Some(page)) = (seat, self.page[area].window_mut()) else {
            return;
        };
        // The second press fills the screen.
        if page.buttons.has(Button::Fill) && page.presses.twice() {
            self.press_page_button(area, Button::Fill);
        } else {
            page.window.move_(&seat, serial);
        }
    }
}

/// The head and the navigation: what the window is held by.
fn on_ground(at: niwoe_ui::PointerPosition) -> bool {
    at.y < niwoe_tokens::WindowBar::DEFAULT.height
        || at.x < niwoe_tokens::ControlCenter::DEFAULT.sidebar_width
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_is_held_by_its_head_and_its_navigation() {
        let at = |x, y| on_ground(niwoe_ui::PointerPosition { x, y });
        assert!(at(700, 10) && at(10, 700));
        assert!(!at(700, 400));
    }
}

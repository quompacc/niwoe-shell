//! The pointer: buttons on the picture, dragging the window, its edges or
//! the zoomed picture, and the controls that come and go with it.

use std::time::{Duration, Instant};

use niwoe_client::window::Presses;
use niwoe_scene::window::Button;
use niwoe_tokens::Viewer;
use wayland_protocols::wp::cursor_shape::v1::client::wp_cursor_shape_device_v1::Shape;

use crate::picture::app::App;
use crate::picture::controls::{Item, Layout};
use crate::picture::keys::Act;
use crate::picture::view::Grip;

const V: Viewer = Viewer::DEFAULT;
/// Two clicks within this many milliseconds are one double click.
const DOUBLE_CLICK: u32 = 400;
/// So long after the window changed its size or place, a movement is its
/// own, not the hand's.
const SHIFTING: Duration = Duration::from_millis(400);

#[derive(Default)]
pub struct Pointer {
    at: (f64, f64),
    /// The serial of the last enter: cursor shapes need it.
    entered: u32,
    shape: Option<Shape>,
    /// The controls show.
    pub awake: bool,
    pub layout: Option<Layout>,
    pub hover: Option<Item>,
    /// The button that is held down.
    pub held: Option<Item>,
    /// A press on the picture that may become a drag: serial and place.
    press: Option<(u32, (f64, f64))>,
    panning: bool,
    last_click: Option<u32>,
    /// Those on the bar.
    presses: Presses,
    /// When the window last changed under the pointer.
    shifted: Option<Instant>,
}

impl App {
    pub fn pointer_entered(&mut self, serial: u32, x: f64, y: f64) {
        self.pointer.entered = serial;
        self.pointer.shape = None;
        // The controls come with the first movement, not when a window
        // opens under a resting pointer.
        self.pointer.at = (x, y);
        self.point();
    }

    pub fn pointer_left(&mut self) {
        let p = &mut self.pointer;
        p.awake = false;
        p.hover = None;
        p.held = None;
        p.press = None;
        p.panning = false;
        self.show();
    }

    pub fn pointer_moved(&mut self, x: f64, y: f64) {
        let (dx, dy) = (x - self.pointer.at.0, y - self.pointer.at.1);
        if (dx, dy) == (0.0, 0.0) {
            return;
        }
        self.pointer.at = (x, y);
        let shifted = self.pointer.shifted;
        if shifted.is_none_or(|at| at.elapsed() > SHIFTING) {
            self.wake();
        }
        if self.pointer.panning {
            self.pan(dx, dy);
            return;
        }
        if let Some((serial, from)) = self.pointer.press {
            if (x - from.0).hypot(y - from.1) >= V.drag_threshold {
                self.pointer.press = None;
                if self.zoomed() {
                    self.pointer.panning = true;
                    self.pan(x - from.0, y - from.1);
                } else if self.free() {
                    self.move_window(serial);
                }
            }
        }
        self.point();
        self.show();
    }

    /// Another picture came, perhaps with a window of another size.
    pub fn picture_changed(&mut self) {
        self.pointer.shifted = Some(Instant::now());
        self.point();
    }

    fn wake(&mut self) {
        self.pointer.awake = true;
        self.hide_later();
    }

    /// The pointer lay still: the controls go, unless it lies on them.
    pub fn pointer_rested(&mut self) {
        let p = &mut self.pointer;
        let on = p.layout.as_ref().is_some_and(|l| l.covers(p.at.0, p.at.1));
        if on || p.panning {
            return;
        }
        p.awake = false;
        p.hover = None;
        self.show();
    }

    /// What lies under the pointer, and the shape that says so.
    fn point(&mut self) {
        let (x, y) = self.pointer.at;
        let layout = self.pointer.layout.as_ref().filter(|_| self.pointer.awake);
        self.pointer.hover = layout.and_then(|l| l.hit(x, y));
        let on_controls = layout.is_some_and(|l| l.covers(x, y));
        let shape = if on_controls {
            Shape::Default
        } else if let Some(grip) = self.grip_at(x, y) {
            match (grip.x, grip.y) {
                (0, _) => Shape::NsResize,
                (_, 0) => Shape::EwResize,
                (a, b) if a == b => Shape::NwseResize,
                _ => Shape::NeswResize,
            }
        } else if self.pointer.panning {
            Shape::Grabbing
        } else if self.zoomed() {
            Shape::Grab
        } else {
            Shape::Default
        };
        if self.pointer.shape != Some(shape) {
            self.pointer.shape = Some(shape);
            self.wl.set_cursor(self.pointer.entered, shape);
        }
    }

    fn grip_at(&self, x: f64, y: f64) -> Option<Grip> {
        self.free().then(|| Grip::at(x, y, self.window())).flatten()
    }

    pub fn pressed(&mut self, serial: u32, time: u32) {
        let (x, y) = self.pointer.at;
        self.wake();
        self.show();
        // The bar may have come only now, below a pointer at rest.
        self.point();
        if let Some(item) = self.pointer.hover {
            self.pointer.held = Some(item);
            self.show();
            return;
        }
        let on_controls = self
            .pointer
            .layout
            .as_ref()
            .is_some_and(|l| self.pointer.awake && l.covers(x, y));
        if on_controls {
            // As with every bar: it moves the window.
            let frame = self.now.frame;
            if frame.has(Button::Fill) && self.pointer.presses.twice() {
                self.clicked(Item::Frame(Button::Fill));
            } else if !frame.whole {
                self.move_window(serial);
            }
            return;
        }
        if let Some(grip) = self.grip_at(x, y) {
            self.resize_window(serial, grip);
            return;
        }
        let before = self.pointer.last_click.replace(time);
        if before.is_some_and(|b| time.wrapping_sub(b) <= DOUBLE_CLICK) {
            self.pointer.last_click = None;
            self.act(Act::Fullscreen);
            return;
        }
        self.pointer.press = Some((serial, (x, y)));
    }

    pub fn released(&mut self) {
        self.pointer.press = None;
        self.pointer.panning = false;
        let held = self.pointer.held.take();
        self.point();
        self.show();
        if let Some(item) = held.filter(|i| self.pointer.hover == Some(*i)) {
            self.clicked(item);
        }
    }

    /// `steps` of the wheel, up is positive.
    pub fn wheel(&mut self, steps: f64) {
        self.wake();
        self.zoom(V.zoom_step.powf(steps), self.pointer.at);
        self.point();
    }
}

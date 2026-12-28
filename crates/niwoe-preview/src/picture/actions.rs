//! What keys, buttons and the pointer make the window do.

use niwoe_client::window;
use niwoe_scene::window::Button;
use niwoe_tokens::Viewer;

use crate::picture::app::{App, Shows};
use crate::picture::controls::Item;
use crate::picture::keys::Act;
use crate::picture::view::Grip;
use crate::picture::worker::Job;

const V: Viewer = Viewer::DEFAULT;

impl App {
    pub fn key(&mut self, key: u32) {
        if let Some(act) = self.keys.act(key) {
            if act.repeats() {
                self.keys.start(&self.handle, key);
            }
            self.act(act);
        }
    }

    pub fn act(&mut self, act: Act) {
        let last = self.files.len().saturating_sub(1);
        match act {
            Act::Back if self.now.frame.whole => self.toplevel.unset_fullscreen(),
            Act::Back | Act::Close => self.running = false,
            // Round and round, as in every folder of pictures.
            Act::Previous => self.go(self.at.checked_sub(1).unwrap_or(last)),
            Act::Next => self.go(if self.at >= last { 0 } else { self.at + 1 }),
            Act::First => self.go(0),
            Act::Last => self.go(last),
            Act::Larger => self.zoom(V.zoom_step, self.middle()),
            Act::Smaller => self.zoom(1.0 / V.zoom_step, self.middle()),
            Act::Fit => {
                if let Some(view) = self.view() {
                    view.fit_window();
                    self.show();
                }
            }
            Act::OwnSize => {
                let at = self.middle();
                if let Some(view) = self.view() {
                    view.zoom_to(1.0, at);
                    self.show();
                }
            }
            Act::Turn => self.turn(),
            Act::Fullscreen if self.now.frame.whole => self.toplevel.unset_fullscreen(),
            Act::Fullscreen => self.toplevel.set_fullscreen(None),
        }
    }

    pub(crate) fn clicked(&mut self, item: Item) {
        let act = match item {
            Item::Frame(Button::Close) => Act::Close,
            Item::Frame(button) => {
                return window::ask(&self.toplevel, self.now.frame, button);
            }
            Item::Previous => Act::Previous,
            Item::Next => Act::Next,
            Item::Smaller => Act::Smaller,
            Item::Larger => Act::Larger,
            Item::Zoom if self.zoomed() => Act::Fit,
            Item::Zoom => Act::OwnSize,
            Item::Turn => Act::Turn,
            Item::Fullscreen => Act::Fullscreen,
        };
        self.act(act);
    }

    fn go(&mut self, to: usize) {
        if to != self.at && to < self.files.len() {
            self.at = to;
            self.load();
            self.show();
        }
    }

    fn turn(&mut self) {
        let Shows::Picture(s) = &self.shows else {
            return;
        };
        let picture = s.picture.clone();
        self.ticket = self.worker.ticket();
        self.worker.send(Job::Turn {
            picture,
            room: self.room(),
            ticket: self.ticket,
        });
    }

    fn middle(&self) -> (f64, f64) {
        (f64::from(self.size.0) / 2.0, f64::from(self.size.1) / 2.0)
    }

    pub(crate) fn zoom(&mut self, by: f64, at: (f64, f64)) {
        if let Some(view) = self.view() {
            view.zoom_by(by, at);
            self.show();
        }
    }

    pub(crate) fn pan(&mut self, dx: f64, dy: f64) {
        if let Some(view) = self.view() {
            view.pan(dx, dy);
            self.show();
        }
    }

    pub(crate) fn move_window(&mut self, serial: u32) {
        if let Some(seat) = &self.wl.seat {
            self.toplevel._move(seat, serial);
        }
    }

    pub(crate) fn resize_window(&mut self, serial: u32, grip: Grip) {
        use wayland_protocols::xdg::shell::client::xdg_toplevel::ResizeEdge as E;
        let edge = match (grip.x, grip.y) {
            (-1, -1) => E::TopLeft,
            (1, -1) => E::TopRight,
            (-1, 1) => E::BottomLeft,
            (1, 1) => E::BottomRight,
            (-1, _) => E::Left,
            (1, _) => E::Right,
            (_, -1) => E::Top,
            _ => E::Bottom,
        };
        self.grip = Some(grip);
        if let Some(seat) = &self.wl.seat {
            self.toplevel.resize(seat, serial, edge);
        }
    }

    /// The window can be dragged and resized.
    pub(crate) fn free(&self) -> bool {
        !self.whole()
    }
}

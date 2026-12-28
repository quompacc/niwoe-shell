//! A body in the window: how it is turned, and the pictures of it. While
//! it moves they are quick ones, in rest a smooth one follows.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use niwoe_i18n::{decimal, t};
use niwoe_scene::keys::{Key, Mods};
use niwoe_scene::kit::Rect;
use niwoe_tokens::Color;
use tiny_skia::{FilterQuality, Pixmap, PixmapMut, PixmapPaint, Transform};

use crate::app::{Action, App, Kind, State, M};
use crate::bar;
use crate::point::Drag;
use crate::raster::{self, Room, Shot, View};
use crate::solid::{Opened, Solid};

/// Dots of a smooth picture before its dots are put together.
const MOST_DOTS: u32 = 20_000_000;
/// A picture on the move that takes longer is drawn with fewer dots.
const QUICK: Duration = Duration::from_millis(22);
const COARSEST: u32 = 3;

pub const START: View = View {
    turn: M.solid_turn,
    tilt: M.solid_tilt,
    zoom: 1.0,
    shift: (0.0, 0.0),
};

struct Seen {
    image: Pixmap,
    view: View,
    size: (u32, u32),
    smooth: bool,
    /// It has been in the window.
    shown: bool,
}

pub struct Model {
    solid: Arc<Solid>,
    pub view: View,
    /// How far it reaches as it stands at first.
    reach: f32,
    seen: Option<Seen>,
    /// Being drawn, and whether as a smooth one.
    asked: Option<bool>,
    /// Ends the picture that is being drawn.
    stop: Arc<AtomicBool>,
    room: Arc<Mutex<Room>>,
    /// While it moves one dot stands for this many by as many.
    coarse: u32,
    /// Which reading of the file answers belong to.
    turn: u32,
}

/// A picture to be drawn, with all that it takes.
pub struct Wanted {
    shot: Shot,
    smooth: bool,
    size: (u32, u32),
    turn: u32,
    solid: Arc<Solid>,
    room: Arc<Mutex<Room>>,
    stop: Arc<AtomicBool>,
}

pub struct Shown {
    image: Option<Pixmap>,
    view: View,
    size: (u32, u32),
    smooth: bool,
    took: Duration,
    turn: u32,
}

impl Wanted {
    pub fn draw(self, ink: Color) -> Shown {
        let start = Instant::now();
        let mut room = self.room.lock().unwrap_or_else(|e| e.into_inner());
        Shown {
            image: raster::draw(&self.solid, &self.shot, ink, &mut room, &self.stop),
            view: self.shot.view,
            size: self.size,
            smooth: self.smooth,
            took: start.elapsed(),
            turn: self.turn,
        }
    }
}

impl App {
    pub fn opened_solid(&mut self, opened: Result<Opened, String>) {
        let opened = match opened {
            Ok(opened) => opened,
            Err(e) if self.ready() => {
                self.told = Some(e);
                return;
            }
            Err(e) => {
                self.state = State::Failed(e);
                return;
            }
        };
        // Read again: it is looked at from the same side.
        let old = self.model.take();
        if let Some(old) = &old {
            old.stop.store(true, Ordering::Relaxed);
        }
        // A flat one fills the window, too, and still fits when turned.
        let reach = raster::reach(&opened.solid, &START).max(M.solid_least);
        self.model = Some(Model {
            reach,
            solid: Arc::new(opened.solid),
            view: old.as_ref().map_or(START, |m| m.view),
            turn: old.as_ref().map_or(1, |m| m.turn + 1),
            coarse: old.as_ref().map_or(1, |m| m.coarse),
            seen: old.and_then(|m| m.seen),
            asked: None,
            stop: Arc::default(),
            room: Arc::default(),
        });
        if let Some(seen) = self.model.as_mut().and_then(|m| m.seen.as_mut()) {
            // The old shape, until the new one is drawn.
            (seen.size, seen.shown) = ((0, 0), true);
        }
        self.sheets = None;
        self.paper = None;
        self.book = None;
        self.stamp = opened.stamp;
        self.kind = Kind::Solid;
        self.shown = false;
        self.search = None;
        self.state = State::Ready;
        self.sync();
    }

    /// It is a text, and not something one only looks at.
    pub fn writable(&self) -> bool {
        self.sheets.is_none() && self.model.is_none() && self.paper.is_none() && self.book.is_none()
    }

    /// Nothing of what was shown is there any more.
    pub fn forget(&mut self) {
        self.sheets = None;
        self.model = None;
        self.paper = None;
        self.book = None;
    }

    /// Radius of the body in the window, in logical pixels.
    fn radius(&self) -> f32 {
        let reach = self.model.as_ref().map_or(1.0, |m| m.reach);
        self.width.min(self.height) / 2.0 * M.solid_share / reach
    }

    /// The next picture to draw, when the last one has been seen.
    pub fn wanted_view(&mut self) -> Option<Wanted> {
        let (by, base) = (self.factor(), self.radius());
        let (width, height) = (self.width, self.height);
        let resting = !matches!(self.drag, Drag::Turn(..) | Drag::Shift(..));
        let size = ((width * by).round() as u32, (height * by).round() as u32);
        let model = self.model.as_mut()?;
        let (same, smooth, shown) = model.seen.as_ref().map_or((false, false, true), |s| {
            (s.view == model.view && s.size == size, s.smooth, s.shown)
        });
        if let Some(smooth) = model.asked {
            // It moves again: the smooth picture comes too late.
            if smooth && !same {
                model.stop.store(true, Ordering::Relaxed);
            }
            return None;
        }
        if size.0 == 0 || size.1 == 0 || !shown || same && (smooth || !resting) {
            return None;
        }
        let dots = size.0.saturating_mul(size.1).max(1);
        let (fine, less) = match same {
            true if dots <= MOST_DOTS / 9 => (3, 1),
            true if dots <= MOST_DOTS / 4 => (2, 1),
            true => (1, 1),
            false => (1, model.coarse),
        };
        let view = model.view;
        let scale = by / less as f32;
        let middle = |room: f32, shift: f32| (room / 2.0 + shift) * scale;
        model.asked = Some(same);
        model.stop = Arc::default();
        Some(Wanted {
            shot: Shot {
                view,
                size: (size.0.div_ceil(less), size.1.div_ceil(less)),
                radius: base * view.zoom * scale,
                middle: (middle(width, view.shift.0), middle(height, view.shift.1)),
                smooth: fine,
            },
            smooth: same,
            size,
            turn: model.turn,
            solid: model.solid.clone(),
            room: model.room.clone(),
            stop: model.stop.clone(),
        })
    }

    /// The answer to it; whether there is something new to see.
    pub fn viewed(&mut self, shown: Shown) -> bool {
        let Some(model) = self.model.as_mut().filter(|m| m.turn == shown.turn) else {
            return false;
        };
        model.asked = None;
        let Some(image) = shown.image else {
            return false;
        };
        if !shown.smooth {
            model.coarse = match shown.took {
                t if t > QUICK => (model.coarse + 1).min(COARSEST),
                t if t < QUICK / 4 => (model.coarse - 1).max(1),
                _ => model.coarse,
            };
        }
        model.seen = Some(Seen {
            image,
            view: shown.view,
            size: shown.size,
            smooth: shown.smooth,
            shown: false,
        });
        true
    }

    /// The colours have changed.
    pub fn recoloured(&mut self) {
        if let Some(seen) = self.model.as_mut().and_then(|m| m.seen.as_mut()) {
            seen.size = (0, 0);
        }
    }

    // ---- what the user does ----

    /// A press on the body, not on the bar.
    pub fn press_solid(&mut self, x: f64, y: f64, count: u32, shift: bool) -> Action {
        if count == 2 {
            return self.view_again();
        }
        self.drag = match shift {
            true => Drag::Shift(x, y),
            false => Drag::Turn(x, y),
        };
        Action::Redraw
    }

    /// The middle or right button: move it instead of turning it.
    pub fn side_button(&mut self, pressed: bool) -> Action {
        let _scale = self.scaled();
        let (x, y) = self.pointer;
        let free = self.model.is_some() && self.ready() && self.card.is_none();
        match (pressed, self.drag) {
            (true, Drag::None) if free => {
                let over = self.bar_shown() && bar::layout(self).area.contains(x, y);
                if !over {
                    self.drag = Drag::Shift(x, y);
                }
                Action::None
            }
            (false, Drag::Shift(..)) => {
                self.drag = Drag::None;
                Action::View
            }
            _ => Action::None,
        }
    }

    pub fn drag_solid(&mut self, x: f64, y: f64) -> Action {
        let radius = self.radius();
        let Some(model) = &mut self.model else {
            return Action::None;
        };
        let view = &mut model.view;
        match &mut self.drag {
            Drag::Turn(fx, fy) => {
                let by = |to: f64, from: f64| (to - from) as f32 * M.solid_speed;
                view.turn = (view.turn + by(x, *fx)).rem_euclid(std::f32::consts::TAU);
                view.tilt = tilted(view.tilt + by(y, *fy));
                (*fx, *fy) = (x, y);
            }
            Drag::Shift(fx, fy) => {
                view.shift.0 += (x - *fx) as f32;
                view.shift.1 += (y - *fy) as f32;
                keep_near(view, radius);
                (*fx, *fy) = (x, y);
            }
            _ => return Action::None,
        }
        Action::View
    }

    /// Larger or smaller; what is under the point (x, y) stays there.
    pub fn zoom_solid(&mut self, by: f32, (x, y): (f32, f32)) -> Action {
        let (radius, width, height) = (self.radius(), self.width, self.height);
        let Some(model) = &mut self.model else {
            return Action::None;
        };
        let view = &mut model.view;
        let zoom = (view.zoom * by).clamp(M.zoom_least, M.solid_zoom);
        let by = zoom / view.zoom;
        let (x, y) = (x - width / 2.0, y - height / 2.0);
        view.shift = (x - (x - view.shift.0) * by, y - (y - view.shift.1) * by);
        view.zoom = zoom;
        keep_near(view, radius);
        Action::View
    }

    pub fn view_again(&mut self) -> Action {
        if let Some(model) = &mut self.model {
            model.view = START;
        }
        Action::View
    }

    pub fn solid_key(&mut self, key: Key, mods: Mods) -> Action {
        let middle = (self.width / 2.0, self.height / 2.0);
        let Some(model) = &mut self.model else {
            return Action::None;
        };
        let view = &mut model.view;
        let step = M.solid_step;
        match key {
            Key::Left if mods.shift => view.shift.0 -= M.solid_shift,
            Key::Right if mods.shift => view.shift.0 += M.solid_shift,
            Key::Up if mods.shift => view.shift.1 -= M.solid_shift,
            Key::Down if mods.shift => view.shift.1 += M.solid_shift,
            Key::Left => view.turn -= step,
            Key::Right => view.turn += step,
            Key::Up => view.tilt = tilted(view.tilt - step),
            Key::Down => view.tilt = tilted(view.tilt + step),
            Key::Char('+' | '=') => return self.zoom_solid(M.zoom_step, middle),
            Key::Char('-') => return self.zoom_solid(1.0 / M.zoom_step, middle),
            Key::Char('0') | Key::Home => return self.view_again(),
            Key::Escape => return self.close(),
            _ => return Action::None,
        }
        let radius = self.radius();
        if let Some(model) = &mut self.model {
            keep_near(&mut model.view, radius);
        }
        Action::View
    }

    /// "80 × 40 × 22,5 mm": width, depth and height.
    pub fn measures(&self) -> Option<String> {
        let solid = &self.model.as_ref()?.solid;
        let [w, d, h] = solid.size.map(measure);
        Some(match solid.metric {
            true => t!("{w} × {d} × {h} mm", w = w, d = d, h = h),
            false => format!("{w} × {d} × {h}"),
        })
    }
}

fn tilted(tilt: f32) -> f32 {
    let most = std::f32::consts::FRAC_PI_2;
    tilt.clamp(-most, most)
}

/// The body never leaves the window for good.
fn keep_near(view: &mut View, radius: f32) {
    let most = radius * view.zoom.max(1.0);
    view.shift.0 = view.shift.0.clamp(-most, most);
    view.shift.1 = view.shift.1.clamp(-most, most);
}

/// Two places after the point, without noughts at the end.
fn measure(v: f32) -> String {
    let v = (f64::from(v) * 100.0).round() / 100.0;
    let places = (0..2).find(|n| {
        let by = 10f64.powi(*n);
        ((v * by).round() / by - v).abs() < 1e-6
    });
    decimal(v, places.unwrap_or(2) as usize)
}

/// The latest picture, stretched when it was made for another size.
pub fn solid(out: &mut PixmapMut, app: &mut App) {
    let area = Rect::new(0.0, 0.0, app.width, app.height);
    let Some(seen) = app.model.as_mut().and_then(|m| m.seen.as_mut()) else {
        return;
    };
    seen.shown = true;
    let f = niwoe_ui::scale::current().factor();
    let (w, h) = (seen.image.width() as f32, seen.image.height() as f32);
    let (sx, sy) = (area.w * f / w, area.h * f / h);
    let whole = (sx - 1.0).abs() * w < 2.0 && (sy - 1.0).abs() * h < 2.0;
    let (sx, sy, quality) = match whole {
        true => (1.0, 1.0, FilterQuality::Nearest),
        false => (sx, sy, FilterQuality::Bilinear),
    };
    let paint = PixmapPaint {
        quality,
        ..PixmapPaint::default()
    };
    let at = Transform::from_scale(sx, sy);
    out.draw_pixmap(0, 0, seen.image.as_ref(), &paint, at, None);
}

#[cfg(test)]
#[path = "model_tests.rs"]
pub mod tests;

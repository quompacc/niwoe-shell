//! The free windows of the compact layout.
//!
//! niri knows a maximised window only among those side by side, and draws
//! it below every free one. So a free window that fills the monitor stays
//! free here and gets the size instead, whoever asked for it: the menu of
//! the taskbar or the button in the program's own title bar.

use std::collections::HashMap;

use niwoe_niri::{Action, Model, PositionChange, SizeChange, Window};

use super::NiwoeShell;

/// Step between windows that would open exactly on each other.
const CASCADE: i32 = niwoe_tokens::Taskbar::DEFAULT.cascade;
const CASCADE_STEPS: i32 = 8;
/// Part of the monitor for a window that never had a free place.
const FALLBACK_PERCENT: (f64, f64) = (60.0, 80.0);

/// Place and size of a free window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Place {
    at: (f64, f64),
    size: (i32, i32),
}

/// What the shell remembers of a free window.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Free {
    /// Where it goes back to when it no longer fills the monitor.
    back: Option<Place>,
    /// It filled the monitor when niri last took it out of the free ones.
    was_full: bool,
}

pub(crate) type FreeWindows = HashMap<u64, Free>;

/// Whether the window takes all the room above the taskbar. A fullscreen
/// one takes more.
fn fills(window: &Window, room: (i32, i32)) -> bool {
    let near = |size: f64, room: i32| (size - f64::from(room)).abs() < 2.0;
    let (width, height) = window.layout.tile_size;
    near(width, room.0) && near(height, room.1)
}

fn place(window: &Window) -> Option<Place> {
    let at = window.layout.tile_pos_in_workspace_view?;
    let size = window.layout.window_size;
    window.is_floating.then_some(Place { at, size })
}

/// niri takes a window out of the free ones: remember what it was.
fn note_leaving(free: &mut FreeWindows, before: &Window, now: &Window, room: (i32, i32)) {
    if now.is_floating {
        return;
    }
    let Some(place) = place(before) else {
        return;
    };
    let entry = free.entry(now.id).or_default();
    entry.was_full = fills(before, room);
    if !entry.was_full {
        entry.back = Some(place);
    }
}

/// How far a window that just opened moves so that it does not lie exactly
/// on another; 0 when it does not.
fn cascade(model: &Model, opened: u64) -> i32 {
    let corner = |window: &Window| {
        let (x, y) = window.layout.tile_pos_in_workspace_view?;
        Some((x.round() as i32, y.round() as i32))
    };
    let windows = model.windows();
    let Some(window) = windows.iter().find(|w| w.id == opened && w.is_floating) else {
        return 0;
    };
    let Some((x, y)) = corner(window) else {
        return 0;
    };
    let near = |a: i32, b: i32| (a - b).abs() < CASCADE / 2;
    let taken = |by: i32| {
        windows
            .iter()
            .filter(|w| w.id != opened && w.is_floating && w.workspace_id == window.workspace_id)
            .filter_map(|w| corner(w))
            .any(|(other_x, other_y)| near(other_x, x + by) && near(other_y, y + by))
    };
    (0..CASCADE_STEPS)
        .map(|step| step * CASCADE)
        .find(|by| !taken(*by))
        .unwrap_or(0)
}

impl NiwoeShell {
    /// The room windows have on the monitor of a workspace.
    fn room_of(&self, window: &Window) -> Option<(i32, i32)> {
        let workspaces = self.compositor.model.workspaces();
        let home = workspaces
            .iter()
            .find(|workspace| Some(workspace.id) == window.workspace_id)?;
        let name = home.output.as_deref()?;
        let screen = self.screens.iter().find(|screen| screen.name == name)?;
        // The shell counts in its own zoomed units, niri does not.
        let zoom = crate::ui_zoom::current();
        let bar = zoom.outward(crate::bar_place::reservation() as i32);
        let width = zoom.outward(screen.desktop.width as i32);
        let height = zoom.outward(screen.desktop.height as i32) - bar;
        (width > 0 && height > 0).then_some((width, height))
    }

    /// Before niri's news of a window is taken in.
    pub(crate) fn note_free_window(&mut self, now: &Window) {
        if !crate::bar_place::free_windows() {
            return;
        }
        let windows = self.compositor.model.windows();
        let before = windows.into_iter().find(|window| window.id == now.id);
        if let Some((before, room)) = before.and_then(|b| Some((b, self.room_of(b)?))) {
            note_leaving(&mut self.compositor.free, before, now, room);
        }
    }

    /// Windows niri maximised become free ones again: filling the monitor,
    /// or back in their place when they filled it before.
    pub(crate) fn tend_free_windows(&mut self) {
        if !crate::bar_place::free_windows() {
            return;
        }
        let model = &self.compositor.model;
        let windows = model.windows();
        let maximized: Vec<u64> = windows
            .iter()
            .filter(|window| !window.is_floating)
            .filter(|window| self.room_of(window).is_some_and(|room| fills(window, room)))
            .map(|window| window.id)
            .collect();
        self.compositor
            .free
            .retain(|id, _| windows.iter().any(|window| window.id == *id));
        for id in maximized {
            let free = self.compositor.free.get(&id).copied().unwrap_or_default();
            self.niri_action(Action::MoveWindowToFloating { id: Some(id) });
            self.size_free_window(id, !free.was_full, free.back);
        }
    }

    /// Fill the monitor up to the taskbar, or go back.
    pub(crate) fn maximize_window(&mut self, id: &str) {
        let Ok(id) = id.parse::<u64>() else {
            return;
        };
        let windows = self.compositor.model.windows();
        let window = windows.into_iter().find(|window| window.id == id);
        let free = window.filter(|w| w.is_floating && crate::bar_place::free_windows());
        let Some((window, room)) = free.and_then(|w| Some((w, self.room_of(w)?))) else {
            self.niri_action(Action::MaximizeWindowToEdges { id: Some(id) });
            return;
        };
        let (full, place) = (fills(window, room), place(window));
        let entry = self.compositor.free.entry(id).or_default();
        if !full {
            entry.back = place;
        }
        let back = entry.back;
        self.size_free_window(id, !full, back);
    }

    fn size_free_window(&self, id: u64, fill: bool, back: Option<Place>) {
        use PositionChange::SetFixed as To;
        let id = Some(id);
        let ((width, height), at) = match back {
            _ if fill => {
                let all = SizeChange::SetProportion(100.0);
                ((all, all), Some((0.0, 0.0)))
            }
            Some(Place { at, size: (w, h) }) => {
                ((SizeChange::SetFixed(w), SizeChange::SetFixed(h)), Some(at))
            }
            None => {
                let (w, h) = FALLBACK_PERCENT;
                let part = SizeChange::SetProportion;
                ((part(w), part(h)), None)
            }
        };
        self.niri_action(Action::SetWindowWidth { id, change: width });
        self.niri_action(Action::SetWindowHeight { id, change: height });
        self.niri_action(match at {
            Some((x, y)) => Action::MoveFloatingWindow {
                id,
                x: To(x),
                y: To(y),
            },
            None => Action::CenterWindow { id },
        });
    }

    /// Every window free or side by side, after the choice changed.
    pub(crate) fn place_windows(&mut self, free: bool) {
        self.compositor.free.clear();
        for window in self.compositor.model.windows() {
            let id = Some(window.id);
            if window.is_floating != free {
                self.niri_action(if free {
                    Action::MoveWindowToFloating { id }
                } else {
                    Action::MoveWindowToTiling { id }
                });
            }
        }
    }

    /// A free window that just opened exactly on another moves aside.
    pub(crate) fn cascade_window(&self, opened: u64) {
        if !crate::bar_place::free_windows() {
            return;
        }
        let by = f64::from(cascade(&self.compositor.model, opened));
        if by > 0.0 {
            self.niri_action(Action::MoveFloatingWindow {
                id: Some(opened),
                x: PositionChange::AdjustFixed(by),
                y: PositionChange::AdjustFixed(by),
            });
        }
    }
}

#[cfg(test)]
#[path = "free_windows_tests.rs"]
mod tests;

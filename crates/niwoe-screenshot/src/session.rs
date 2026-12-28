//! What the tool is set to and how keys and clicks change it: the target
//! (area, screen, window), photo or video, the pointer and sound switches,
//! the area selection and the chosen window. Pure.

use crate::geometry::{Area, Rect};
use niwoe_i18n::t;
use niwoe_tokens::Screenshot;

const T: Screenshot = Screenshot::DEFAULT;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Area,
    Screen,
    Window,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Photo,
    Video,
    /// Nothing is taken: another program gets to see what is chosen.
    Share,
}

/// A window on the screen that can be chosen.
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub id: u64,
    /// The window's own geometry, in logical pixels of the screen.
    pub rect: Rect,
    pub title: String,
    pub app_id: String,
}

/// The windows of the screen, topmost first, and the chosen one.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Windows {
    pub list: Vec<Candidate>,
    pub current: Option<usize>,
}

impl Windows {
    /// `list` topmost first; `focused` starts chosen when it is there.
    pub fn new(list: Vec<Candidate>, focused: Option<u64>) -> Windows {
        let current = focused
            .and_then(|id| list.iter().position(|c| c.id == id))
            .or(if list.is_empty() { None } else { Some(0) });
        Windows { list, current }
    }

    pub fn chosen(&self) -> Option<&Candidate> {
        self.current.and_then(|i| self.list.get(i))
    }

    /// The topmost window under the pointer becomes the chosen one; true
    /// when that changed. Off every window the choice stays.
    pub fn hover(&mut self, x: f64, y: f64) -> bool {
        match self.list.iter().position(|c| c.rect.contains(x, y)) {
            Some(i) if self.current != Some(i) => {
                self.current = Some(i);
                true
            }
            _ => false,
        }
    }

    /// Tab and Shift+Tab.
    pub fn step(&mut self, forward: bool) {
        let n = self.list.len();
        if n == 0 {
            return;
        }
        let i = self.current.unwrap_or(0);
        self.current = Some(if forward {
            (i + 1) % n
        } else {
            (i + n - 1) % n
        });
    }
}

/// A key the tool knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// A letter, lower case.
    Char(char),
    Enter,
    /// Ctrl+C.
    Copy,
    Escape,
    Tab {
        back: bool,
    },
    Arrow {
        dx: i32,
        dy: i32,
        shift: bool,
        ctrl: bool,
    },
}

/// What the Wayland side does next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    None,
    Redraw,
    /// Take the photo or start the video of what is chosen.
    Shoot,
    /// Only put the photo in the clipboard, without a file.
    Copy,
    Cancel,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Session {
    pub target: Target,
    pub kind: Kind,
    /// Include the pointer.
    pub pointer: bool,
    /// Record the system sound with a video.
    pub audio: bool,
    /// Whether videos can be made at all (the recorder is installed).
    pub video_available: bool,
    pub area: Area,
    pub windows: Windows,
}

impl Session {
    pub fn new(target: Target, width: i32, height: i32, windows: Windows) -> Session {
        let mut session = Session {
            target: Target::Area,
            kind: Kind::Photo,
            pointer: false,
            audio: false,
            video_available: false,
            area: Area::new(width, height),
            windows,
        };
        session.set_target(target);
        session
    }

    /// Whether the tool goes along when the pointer moves to another
    /// screen: always, but not away from an area the user drew.
    pub fn follows_pointer(&self) -> bool {
        self.target != Target::Area || !self.area.is_chosen()
    }

    /// The targets the bar offers: no window without windows, and none
    /// for a video (the recorder takes a region; a window that moves
    /// would leave it, so the window is offered as an area instead).
    /// Only a whole screen or window can be shared.
    pub fn offers(&self, target: Target) -> bool {
        match target {
            Target::Window => self.kind != Kind::Video && !self.windows.list.is_empty(),
            Target::Area => self.kind != Kind::Share,
            Target::Screen => true,
        }
    }

    pub fn set_target(&mut self, target: Target) -> Action {
        if !self.offers(target) || self.target == target {
            return Action::None;
        }
        self.target = target;
        Action::Redraw
    }

    /// Choose something to share, and nothing else.
    pub fn share(&mut self) {
        self.kind = Kind::Share;
        if self.target == Target::Area {
            self.target = Target::Screen;
        }
    }

    pub fn set_kind(&mut self, kind: Kind) -> Action {
        if self.kind == Kind::Share {
            return Action::None;
        }
        if self.kind == kind || (kind == Kind::Video && !self.video_available) {
            return Action::None;
        }
        self.kind = kind;
        if kind == Kind::Video && self.target == Target::Window {
            // The chosen window becomes the area to record.
            if let Some(rect) = self.windows.chosen().map(|c| c.rect) {
                self.area.select(rect);
            }
            self.target = Target::Area;
        }
        Action::Redraw
    }

    pub fn toggle_pointer(&mut self) -> Action {
        if self.kind == Kind::Share {
            return Action::None;
        }
        self.pointer = !self.pointer;
        Action::Redraw
    }

    /// The sound belongs to a video only.
    pub fn toggle_audio(&mut self) -> Action {
        if self.kind != Kind::Video {
            return Action::None;
        }
        self.audio = !self.audio;
        Action::Redraw
    }

    /// What will be in the picture, in logical pixels of the screen.
    pub fn chosen_rect(&self) -> Option<Rect> {
        let rect = match self.target {
            Target::Area => self.area.selection,
            Target::Screen => self.area.bounds,
            Target::Window => self.windows.chosen()?.rect,
        };
        let rect = rect.intersect(self.area.bounds);
        (!rect.is_empty()).then_some(rect)
    }

    /// Copy what is chosen. A video or a sharing is nothing to copy.
    pub fn copy(&self) -> Action {
        match self.chosen_rect() {
            Some(_) if self.kind == Kind::Photo => Action::Copy,
            _ => Action::None,
        }
    }

    pub fn key(&mut self, key: Key) -> Action {
        // The letters are the ones on the buttons, in the current language.
        let is = |cap: &str| matches!(key, Key::Char(c) if cap.chars().eq(c.to_uppercase()));
        match key {
            Key::Escape => Action::Cancel,
            Key::Enter => match self.chosen_rect() {
                Some(_) => Action::Shoot,
                None => Action::None,
            },
            Key::Copy => self.copy(),
            Key::Char(_) if is(t!("C##key")) => self.copy(),
            Key::Char(_) if is(t!("A##key")) => self.set_target(Target::Area),
            Key::Char(_) if is(t!("S##key")) => self.set_target(Target::Screen),
            Key::Char(_) if is(t!("W##key")) => self.set_target(Target::Window),
            Key::Char('v') => self.set_kind(match self.kind {
                Kind::Photo => Kind::Video,
                Kind::Video | Kind::Share => Kind::Photo,
            }),
            Key::Char(_) if is(t!("P##key")) => self.toggle_pointer(),
            Key::Char(_) if is(t!("O##key")) => self.toggle_audio(),
            Key::Tab { back } if self.target == Target::Window => {
                self.windows.step(!back);
                Action::Redraw
            }
            Key::Arrow {
                dx,
                dy,
                shift,
                ctrl,
            } if self.target == Target::Area => {
                let step = if ctrl { T.key_step_large } else { T.key_step };
                if shift {
                    self.area.grow(dx * step, dy * step);
                } else {
                    self.area.nudge(dx * step, dy * step);
                }
                Action::Redraw
            }
            _ => Action::None,
        }
    }
}

#[cfg(test)]
#[path = "session_tests.rs"]
mod tests;

//! The state of one "Öffnen mit" window and what pointer and keys do in
//! it. The programs are in the [`Chooser`]. Drawing reads this; nothing
//! here talks to Wayland.

use niwoe_i18n::mark;
pub use niwoe_scene::keys::Key;

use super::chooser::Chooser;
use super::layout::{Layout, Target};
use crate::portal::Answer;
use crate::worker::App;

/// Two presses on the same program within this many milliseconds open it.
const DOUBLE_CLICK_MS: u32 = 400;
pub const CANCEL: &str = mark!("Cancel");

/// What the window has to do after an event.
#[derive(Debug, PartialEq)]
pub enum Action {
    None,
    Redraw,
    Answer(Answer),
    /// Move the window (the press was on the title).
    Move,
    /// Install this package from the store.
    Install(String),
    /// Open the store in the shell.
    Store(niwoe_ctl::Command),
}

pub struct Dialog {
    pub title: String,
    /// The output's; icons are made for it.
    pub scale: niwoe_ui::Scale,
    pub chooser: Chooser,
    pub layout: Layout,
    /// The program that asks.
    pub app: Option<App>,
    pub hover: Target,
    pub pressed: Target,
    last_click: Option<(usize, u32)>,
}

impl Dialog {
    pub fn new(title: String, chooser: Chooser) -> Dialog {
        Dialog {
            title,
            scale: niwoe_ui::Scale::ONE,
            chooser,
            layout: Layout::default(),
            app: None,
            hover: Target::None,
            pressed: Target::None,
            last_click: None,
        }
    }

    pub fn resize(&mut self, width: i32, height: i32) {
        self.layout = Layout::new(width, height);
        self.relayout();
    }

    /// Lay out everything that depends on the programs, size and texts.
    pub fn relayout(&mut self) {
        let _scale = niwoe_ui::scale::enter(self.scale);
        let app = self.app.as_ref().map(|a| a.name.as_str());
        self.chooser.write_lines(app);
        self.chooser.place(self.layout.width, self.layout.height);
    }

    pub fn hit(&self, x: f64, y: f64) -> Target {
        let (c, l) = (&self.chooser, &self.layout);
        if l.close.contains(x, y) {
            Target::Close
        } else if c.cancel.contains(x, y) {
            Target::Cancel
        } else if c.accept.contains(x, y) {
            Target::Accept
        } else if (y as f32) < l.title.h {
            Target::TitleBar
        } else {
            c.hit(x, y)
        }
    }

    pub fn pointer_moved(&mut self, x: f64, y: f64) -> bool {
        let target = self.hit(x, y);
        std::mem::replace(&mut self.hover, target) != target
    }

    /// The pointer went away: nothing is under it, a press is off.
    pub fn pointer_left(&mut self) -> bool {
        let hover = std::mem::take(&mut self.hover);
        let pressed = std::mem::take(&mut self.pressed);
        (hover, pressed) != (Target::None, Target::None)
    }

    /// A press of the main button at (`x`, `y`) at `time` (ms).
    pub fn press(&mut self, x: f64, y: f64, time: u32) -> Action {
        let target = self.hit(x, y);
        let c = &mut self.chooser;
        match target {
            Target::TitleBar => Action::Move,
            Target::App(i) => {
                let last = self.last_click;
                let double =
                    last.is_some_and(|(at, t)| at == i && time.wrapping_sub(t) < DOUBLE_CLICK_MS);
                c.selected = Some(i);
                // "Trotzdem öffnen mit" has no "Öffnen": one click opens.
                let direct = c.data.as_ref().is_some_and(|d| !d.any());
                if double || direct {
                    self.last_click = None;
                    return c.answer().map_or(Action::Redraw, Action::Answer);
                }
                self.last_click = Some((i, time));
                Action::Redraw
            }
            Target::None => Action::None,
            other => {
                self.pressed = other;
                Action::Redraw
            }
        }
    }

    pub fn release(&mut self, x: f64, y: f64) -> Action {
        let pressed = std::mem::take(&mut self.pressed);
        if pressed == Target::None {
            return Action::None;
        }
        if self.hit(x, y) != pressed {
            return Action::Redraw;
        }
        self.activate(pressed)
    }

    pub fn activate(&mut self, target: Target) -> Action {
        let c = &mut self.chooser;
        match target {
            Target::Close | Target::Cancel => Action::Answer(Answer::Cancelled),
            Target::Accept => c.answer().map_or(Action::Redraw, Action::Answer),
            Target::Always => {
                c.always = !c.always;
                Action::Redraw
            }
            Target::ShowAll => {
                c.show_all = true;
                c.place(self.layout.width, self.layout.height);
                Action::Redraw
            }
            Target::Offer(i) => c.install(i),
            Target::StoreLink => Action::Store(niwoe_ctl::Command::StoreSearch(c.store_query())),
            Target::None | Target::TitleBar | Target::App(_) => Action::None,
        }
    }
}

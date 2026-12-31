//! Two folders side by side. One half is the open one: its state lies in
//! the window's own fields, so everything else works as with one folder.
//! The other half waits in [`Half`]; the two change places by swapping.

use niwoe_scene::window;
use std::mem::swap;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::Arc;

use niwoe_folder::browser::{Browser, View};
use niwoe_folder::crumbs::Crumb;
use niwoe_folder::disk;
use niwoe_folder::held::Previews;
use niwoe_scene::field::Field;

use super::app::{Action, App};
use super::layout::{Grid, Layout, Part, Target};
use crate::settings::Settings;

/// The half that is not the open one.
pub struct Half {
    /// Answers of the threads name it; never used twice in a window.
    pub id: u32,
    pub browser: Browser,
    pub layout: Layout,
    pub crumbs: Vec<Crumb>,
    pub grid: Grid,
    pub scroll: f32,
    pub search: Option<Field>,
    pub location: Option<Field>,
    pub hover: Target,
    pub previews: Previews,
    pub note: Option<(String, String)>,
}

/// A browser as the file manager wants it.
pub fn browser(settings: &Settings, dir: PathBuf) -> Browser {
    let mut browser = Browser::new(dir, Arc::from(Vec::new()), None);
    browser.multiple = true;
    browser.folders_too = true;
    browser.show_hidden = settings.hidden;
    browser.sort = settings.order.sort();
    browser.descending = settings.descending;
    browser
}

impl App {
    /// The halves change places in the fields, not on the screen. Whoever
    /// calls this twice has changed nothing.
    pub fn swap(&mut self) {
        let Some(other) = self.other.as_deref_mut() else {
            return;
        };
        swap(&mut self.id, &mut other.id);
        swap(&mut self.browser, &mut other.browser);
        swap(&mut self.layout, &mut other.layout);
        swap(&mut self.crumbs, &mut other.crumbs);
        swap(&mut self.grid, &mut other.grid);
        swap(&mut self.scroll, &mut other.scroll);
        swap(&mut self.search, &mut other.search);
        swap(&mut self.location, &mut other.location);
        swap(&mut self.hover, &mut other.hover);
        swap(&mut self.previews, &mut other.previews);
        swap(&mut self.note, &mut other.note);
        self.on_right = !self.on_right;
    }

    /// Which part of the window the open half has.
    pub fn part(&self) -> Part {
        match (&self.other, self.on_right) {
            (None, _) => Part::Whole,
            (Some(_), false) => Part::Left,
            (Some(_), true) => Part::Right,
        }
    }

    /// A second folder beside the open one, or only the open one again.
    pub fn split(&mut self) -> Action {
        self.menu = None;
        self.work.context = None;
        if let Some(gone) = self.other.take() {
            // Whatever is still read for it stops.
            gone.browser.latest.store(u64::MAX, Ordering::Relaxed);
            self.on_right = false;
            self.arrange();
            return Action::Redraw;
        }
        let mut browser = browser(&self.settings, self.browser.dir.clone());
        browser.start();
        self.halves += 1;
        self.other = Some(Box::new(Half {
            id: self.halves,
            browser,
            layout: Layout::default(),
            crumbs: Vec::new(),
            grid: Grid::default(),
            scroll: 0.0,
            search: None,
            location: None,
            hover: Target::None,
            previews: Previews::default(),
            note: None,
        }));
        self.cross();
        Action::Read
    }

    /// The other half becomes the open one.
    pub fn cross(&mut self) {
        if self.other.is_none() {
            return;
        }
        self.typing = None;
        self.location = None;
        self.band = None;
        self.grip = None;
        self.pull = None;
        self.clicked = None;
        self.swap();
        self.arrange();
    }

    /// The same by a key: something there has the focus.
    pub fn cross_by_key(&mut self) -> Action {
        if self.other.is_none() {
            return Action::None;
        }
        self.cross();
        if self.browser.focus.is_none() && !self.browser.visible.is_empty() {
            self.browser.focus_to(0, false, false);
            self.describe();
        }
        Action::Redraw
    }

    /// Whether (x, y) is in the other half, with nothing over it.
    fn is_beside(&self, x: f64, y: f64) -> bool {
        let Some(other) = &self.other else {
            return false;
        };
        other.layout.half.contains(x, y)
            && self.work.cards.is_empty()
            && self.work.context.is_none()
            && self.menu.is_none()
            && self.band.is_none()
            && self.grip.is_none()
            && self.pull.is_none()
            && !self.layout.buttons.iter().any(|b| b.contains(x, y))
            && window::at(self.frame, self.layout.width, x, y).is_none()
            && self.task_at(x, y).is_none()
    }

    /// A button went down at (x, y): that half is meant.
    pub fn enter(&mut self, x: f64, y: f64) {
        if self.is_beside(x, y) {
            self.cross();
        }
    }

    /// Do `f` in the half at (x, y) and leave the open one as it is.
    pub fn at_half<R>(&mut self, x: f64, y: f64, f: impl FnOnce(&mut App) -> R) -> R {
        let beside = self.is_beside(x, y);
        if let Some(other) = self.other.as_deref_mut() {
            other.hover = Target::None;
        }
        if beside {
            self.hover = Target::None;
            self.swap();
        }
        let out = f(self);
        if beside {
            self.swap();
        }
        out
    }

    pub fn hovers(&self) -> (Target, Option<Target>) {
        (self.hover, self.other.as_ref().map(|o| o.hover))
    }

    pub fn unhover(&mut self) {
        self.hover = Target::None;
        if let Some(other) = self.other.as_deref_mut() {
            other.hover = Target::None;
        }
    }

    /// The folder of the other half, when what is chosen here can go there.
    pub fn across(&self) -> Option<PathBuf> {
        let there = &self.other.as_ref()?.browser;
        let takes = there.view == View::Folder && !crate::net::is_list(&there.dir);
        let other = self.browser.view != View::Folder || there.dir != self.browser.dir;
        (takes && other && disk::writable(&there.dir)).then(|| there.dir.clone())
    }

    /// Order and hidden files are one choice for both.
    pub fn alike(&mut self) {
        let (hidden, order) = (self.settings.hidden, self.settings.order);
        let descending = self.settings.descending;
        // The trash and what was used last have an order of their own.
        let general = !matches!(self.browser.view, View::Trash | View::Recent);
        if let Some(other) = self.other.as_deref_mut() {
            other.browser.set_hidden(hidden);
            if general {
                other.browser.set_order(order.sort(), descending);
            }
        }
    }
}

#[cfg(test)]
#[path = "halves_tests.rs"]
mod tests;

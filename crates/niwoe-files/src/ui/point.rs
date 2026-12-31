//! What the pointer does: hovering, pressing, frames, scrolling.

use std::time::{Duration, Instant};

use niwoe_scene::input::{inner, search_text};
use niwoe_scene::keys::Mods;
use niwoe_scene::window::Button;
use niwoe_tokens::Files;

use super::app::{Action, App, Typing};
use super::card::Card;
use super::context::Do;
use super::layout::Target;

const M: Files = Files::DEFAULT;

impl App {
    // ---- the pointer ----

    fn in_files(&self, x: f64, y: f64) -> (f32, f32) {
        (x as f32, y as f32 + self.scroll)
    }

    pub fn moved(&mut self, x: f64, y: f64) -> bool {
        let entered = !std::mem::replace(&mut self.inside, true);
        if let Some(grip) = self.grip {
            return self.drag_handle(y as f32 - grip);
        }
        if self.pull.is_some() {
            return self.pull_to(x);
        }
        if let Some((from, _)) = self.band {
            let to = self.in_files(x, y);
            self.band = Some((from, to));
            let grid = self.grid;
            self.browser.choose_where(|vis| grid.touches(vis, from, to));
            self.describe();
            return true;
        }
        let before = self.hovers();
        self.at_half(x, y, |app| app.hover = app.hit(x, y));
        let changed = self.hovers() != before;
        if changed {
            self.follow_programs();
        }
        changed || entered
    }

    /// The programs open beside "Öffnen mit" and go with any other entry.
    pub fn follow_programs(&mut self) {
        let Some(context) = self.work.context.as_mut() else {
            return;
        };
        match self.hover {
            Target::Entry(Do::With) if context.programs.is_none() => self.show_programs(),
            Target::Entry(Do::With | Do::Program(_) | Do::OtherProgram) => {}
            Target::Entry(_) => context.programs = None,
            _ => {}
        }
    }

    pub fn left(&mut self) -> bool {
        self.unhover();
        self.inside = false;
        true
    }

    fn drag_handle(&mut self, top: f32) -> bool {
        let most = self.grid.most();
        let Some(handle) = self.layout.handle(self.scroll, most) else {
            return false;
        };
        let strip = self.layout.scrollbar();
        let way = (strip.h - M.pad as f32 - handle.h).max(1.0);
        self.scroll = ((top - strip.y) / way * most).clamp(0.0, most);
        true
    }

    pub fn press(&mut self, x: f64, y: f64, mods: Mods) -> Action {
        self.enter(x, y);
        let target = self.hit(x, y);
        self.pressed = target;
        self.work.press = None;
        self.work.alone = None;
        match target {
            Target::Input(i) => {
                self.press_input(i, x, mods);
                return Action::Redraw;
            }
            Target::Card | Target::Button(_) | Target::Pick(_) | Target::Switch(_) => {
                return Action::Redraw
            }
            Target::Entry(_) | Target::EntryGround => return Action::Redraw,
            Target::Stop(_) | Target::TakeBack | Target::Task => return Action::Redraw,
            _ if self.work.context.take().is_some() => {
                self.pressed = Target::None;
                self.hover = self.hit(x, y);
                return Action::Redraw;
            }
            _ => {}
        }
        let menu = matches!(
            target,
            Target::Choice(_) | Target::MenuGround | Target::Menu
        );
        let was_open = !menu && self.menu.take().is_some();
        if was_open && target != Target::Frame(Button::Close) {
            // A click beside the menu only closes it.
            self.pressed = Target::None;
            return Action::Redraw;
        }
        if target != Target::Field && self.typing == Some(Typing::Location) {
            self.location = None;
            self.typing = None;
        }
        match target {
            Target::Ground => return Action::Move,
            Target::Field => self.press_field(x, mods),
            Target::Item(vis) => {
                self.work.press = Some((x, y));
                return self.press_item(vis, mods);
            }
            Target::Files => {
                self.typing = None;
                let at = self.in_files(x, y);
                self.band = Some((at, at));
                self.browser.choose_where(|_| false);
                self.describe();
            }
            Target::Edge(edge) => self.press_edge(edge, x),
            Target::Scrollbar => {
                if let Some(h) = self.layout.handle(self.scroll, self.grid.most()) {
                    let on = h.y <= y as f32 && y as f32 <= h.bottom();
                    let grip = if on { y as f32 - h.y } else { h.h / 2.0 };
                    self.grip = Some(grip);
                    self.drag_handle(y as f32 - grip);
                }
            }
            _ => {}
        }
        Action::Redraw
    }

    fn press_field(&mut self, x: f64, mods: Mods) {
        if self.typing.is_none() {
            self.typing = Some(Typing::Search);
        }
        let Some((typing, r)) = self.field_rect() else {
            return;
        };
        let text = match typing {
            Typing::Search => search_text(r),
            _ => inner(r),
        };
        if let Some(field) = self.field_mut() {
            field.click(x as f32 - text.x, M.text, mods.shift);
        }
    }

    fn press_item(&mut self, vis: usize, mods: Mods) -> Action {
        self.typing = None;
        let twice = Duration::from_millis(M.double_click);
        // Clicks that choose more, and those that open on their own, are
        // no half of a double click.
        let plain = !mods.ctrl && !mods.shift && !self.settings.one_click;
        let now = plain.then(|| (vis, Instant::now()));
        let before = std::mem::replace(&mut self.clicked, now);
        if plain && before.is_some_and(|(v, at)| v == vis && at.elapsed() < twice) {
            self.clicked = None;
            self.pressed = Target::None;
            return self.open(vis);
        }
        let several = self.browser.chosen_sum().0 > 1;
        if several && !mods.ctrl && !mods.shift && self.browser.entry(vis).is_some_and(|e| e.chosen)
        {
            // All of them may be carried away: wait for the release.
            self.work.alone = Some(vis);
            return Action::Redraw;
        }
        self.browser.click(vis, mods.ctrl, mods.shift);
        self.describe();
        Action::Redraw
    }

    fn press_input(&mut self, i: usize, x: f64, mods: Mods) {
        let Some(card) = self.card() else {
            return;
        };
        card.on = i;
        if let Some(input) = card.input() {
            let text = inner(input.rect);
            if input.secret {
                // Dots tell no places: to the end, or all with a second click.
                input.field.select_all();
            } else {
                input.field.click(x as f32 - text.x, M.text, mods.shift);
            }
        }
    }

    pub fn release(&mut self, x: f64, y: f64, mods: Mods) -> Action {
        self.band = None;
        self.grip = None;
        if self.end_pull() {
            self.pressed = Target::None;
            self.hover = self.hit(x, y);
            return Action::Redraw;
        }
        self.work.press = None;
        if let Some(vis) = self.work.alone.take() {
            self.browser.click(vis, false, false);
            self.describe();
        }
        let pressed = std::mem::take(&mut self.pressed);
        if pressed == Target::None || self.hit(x, y) != pressed {
            return Action::Redraw;
        }
        match pressed {
            Target::Back => self.back(),
            Target::Forward => self.forward(),
            Target::Search if self.search.is_some() => self.end_search(),
            Target::Search => self.start_search(""),
            Target::Menu => {
                self.menu = match self.menu {
                    Some(_) => None,
                    None => Some(self.new_menu()),
                };
                Action::Redraw
            }
            Target::Frame(Button::Close) => Action::Close,
            Target::Frame(button) => Action::Frame(button),
            Target::Choice(choice) => self.choose(choice),
            Target::Crumb(i) => match self.crumbs.get(i).map(|c| c.path.clone()) {
                // The folder that is open: its path can be typed.
                Some(path) if path == self.browser.dir => self.start_location(),
                Some(path) => self.go(path),
                None => Action::None,
            },
            Target::Place(i) => match self.places.get(i).map(|p| p.path.clone()) {
                Some(path) => self.go(path),
                None => Action::None,
            },
            Target::Recent => self.recent(),
            Target::Browse => self.browse(),
            Target::Trash => self.trash(),
            Target::Entry(what) => self.act(what),
            Target::Button(button) => match self.card().is_some_and(Card::ready) {
                true => self.answer(button),
                false => Action::None,
            },
            Target::Switch(i) => self.turn(i),
            Target::Pick(i) => {
                if let Some(card) = self.card() {
                    card.picked = i;
                }
                Action::Redraw
            }
            Target::Stop(i) => self.stop(i),
            Target::TakeBack => self.take_back(),
            Target::Head(sort) => {
                self.browser.set_sort(sort);
                self.keep_settings();
                self.arrange();
                Action::Redraw
            }
            Target::Item(vis) if self.settings.one_click && !mods.ctrl && !mods.shift => {
                self.clicked = None;
                self.open(vis)
            }
            _ => Action::Redraw,
        }
    }

    pub fn wheel(&mut self, steps: f64, x: f64, y: f64) -> bool {
        let by = niwoe_scene::scroll::way(steps);
        if self.layout.side.contains(x, y) {
            let to = (self.side_scroll + by).clamp(0.0, self.side_most());
            let changed = to != self.side_scroll;
            self.side_scroll = to;
            return changed;
        }
        self.at_half(x, y, |app| {
            let to = (app.scroll + by).clamp(0.0, app.grid.most());
            let changed = to != app.scroll;
            app.scroll = to;
            app.hover = app.hit(x, y);
            changed
        })
    }

    /// The middle button: the folder under it in a window of its own.
    pub fn middle(&mut self, x: f64, y: f64) -> Action {
        let b = &self.browser;
        let path = match self.hit(x, y) {
            Target::Item(vis) => b.entry(vis).filter(|e| e.dir).map(|e| e.path_in(&b.dir)),
            Target::Place(i) => self.places.get(i).map(|p| p.path.clone()),
            Target::Crumb(i) => self.crumbs.get(i).map(|c| c.path.clone()),
            _ => None,
        };
        // What is not connected has no folder to show.
        let path = path.filter(|p| crate::net::is_list(p) || crate::net::of_path(p).is_none());
        path.map_or(Action::None, Action::Window)
    }
}

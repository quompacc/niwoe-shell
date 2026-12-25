//! What pointer and keyboard do.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use niwoe_folder::browser::View;
use niwoe_scene::field::{Edit, Field};
use niwoe_scene::keys::{Key, Mods};
use niwoe_tokens::Files;

use super::app::{Action, App, Typing};
use super::layout::Target;
use super::menu::{Choice, Menu};

const M: Files = Files::DEFAULT;

impl App {
    // ---- where to ----

    /// Leave whatever is typed or open over the files.
    fn settle(&mut self) {
        self.menu = None;
        self.search = None;
        self.location = None;
        self.typing = None;
        self.band = None;
        self.clicked = None;
    }

    pub fn go(&mut self, dir: PathBuf) -> Action {
        self.settle();
        self.scroll = 0.0;
        self.browser.go(dir);
        Action::Read
    }

    fn step(&mut self, forward: bool) -> Action {
        let went = if forward {
            self.browser.forward()
        } else if self.search.is_some() {
            return self.end_search();
        } else {
            self.browser.back()
        };
        if went.is_none() {
            return Action::None;
        }
        self.settle();
        self.scroll = 0.0;
        Action::Read
    }

    pub fn back(&mut self) -> Action {
        self.step(false)
    }

    pub fn forward(&mut self) -> Action {
        self.step(true)
    }

    fn up(&mut self) -> Action {
        if self.browser.up().is_none() {
            return Action::None;
        }
        self.settle();
        self.scroll = 0.0;
        Action::Read
    }

    fn recent(&mut self) -> Action {
        self.settle();
        self.scroll = 0.0;
        self.browser.recent();
        Action::Read
    }

    /// Open item `vis`: a folder here, files with their program.
    pub fn open(&mut self, vis: usize) -> Action {
        let b = &self.browser;
        let Some(e) = b.entry(vis) else {
            return Action::None;
        };
        let path = e.path_in(&b.dir);
        if e.dir {
            return self.go(path);
        }
        if !e.chosen {
            return Action::Open(vec![path]);
        }
        let files = b.chosen().filter(|e| !e.dir);
        Action::Open(files.map(|e| e.path_in(&b.dir)).collect())
    }

    // ---- typing ----

    pub fn start_search(&mut self, typed: &str) -> Action {
        self.menu = None;
        self.location = None;
        self.typing = Some(Typing::Search);
        let field = self.search.get_or_insert_with(|| Field::new(""));
        if typed.is_empty() {
            field.select_all();
            self.arrange();
            return Action::Redraw;
        }
        field.insert(typed);
        self.run_search()
    }

    fn run_search(&mut self) -> Action {
        let text = self.search.as_ref().map_or("", |f| f.text.trim());
        if text.is_empty() {
            if self.browser.view == View::Folder {
                self.arrange();
                return Action::Redraw;
            }
            self.browser.folder();
        } else {
            let (text, root) = (text.to_owned(), self.browser.dir.clone());
            self.browser.search(text, root);
        }
        self.scroll = 0.0;
        Action::Read
    }

    fn end_search(&mut self) -> Action {
        self.search = None;
        self.typing = None;
        if matches!(self.browser.view, View::Search { .. }) {
            self.browser.folder();
            self.scroll = 0.0;
            return Action::Read;
        }
        self.arrange();
        Action::Redraw
    }

    fn start_location(&mut self) -> Action {
        self.menu = None;
        let mut path = self.browser.dir.to_string_lossy().into_owned();
        if !path.ends_with('/') {
            path.push('/');
        }
        let mut field = Field::new(&path);
        field.select_all();
        self.location = Some(field);
        self.typing = Some(Typing::Location);
        Action::Redraw
    }

    /// Enter in the place typed: a folder is opened, a file shown in its
    /// folder; anything else stays to be put right.
    fn take_location(&mut self) -> Action {
        let Some(text) = self.location.as_ref().map(|f| f.text.clone()) else {
            return Action::None;
        };
        let path = self.typed_place(&text);
        if path.is_dir() {
            return self.go(path);
        }
        match (path.is_file(), path.parent(), path.file_name()) {
            (true, Some(dir), Some(name)) => {
                let (dir, name) = (dir.to_owned(), name.to_string_lossy().into());
                self.settle();
                self.scroll = 0.0;
                self.browser.reveal_in(dir, name);
                Action::Read
            }
            _ => {
                if let Some(field) = self.location.as_mut() {
                    field.select_all();
                }
                Action::Redraw
            }
        }
    }

    pub fn paste(&mut self, text: &str) -> Action {
        let line = text.lines().next().unwrap_or_default();
        let Some(field) = self.field_mut() else {
            return Action::None;
        };
        field.insert(line);
        if self.typing == Some(Typing::Search) {
            return self.run_search();
        }
        Action::Redraw
    }

    /// A key while a field has the keyboard; `None` leaves it to the files.
    fn field_key(&mut self, key: Key, mods: Mods, text: &str) -> Option<Action> {
        let typing = self.typing?;
        let search = typing == Typing::Search;
        match key {
            Key::Escape if search => return Some(self.end_search()),
            Key::Escape => {
                self.location = None;
                self.typing = None;
                return Some(Action::Redraw);
            }
            Key::Enter if !search => return Some(self.take_location()),
            // To the files found; Enter opens the first right away.
            Key::Enter | Key::Down | Key::Tab if search => {
                self.typing = None;
                if self.browser.focus.is_none() && !self.browser.visible.is_empty() {
                    self.browser.focus_to(0, false, false);
                    self.describe();
                }
                if key == Key::Enter {
                    return None;
                }
                return Some(Action::Redraw);
            }
            Key::Char('v') if mods.ctrl => return Some(Action::Paste),
            Key::Char(c @ ('c' | 'x')) if mods.ctrl => {
                let field = self.field_mut()?;
                let chosen = field.selected().to_owned();
                if chosen.is_empty() {
                    return Some(Action::None);
                }
                if c == 'x' {
                    field.insert("");
                }
                return Some(Action::Copy(chosen));
            }
            _ => {}
        }
        Some(match self.field_mut()?.key(key, mods, text) {
            Edit::Changed if search => self.run_search(),
            Edit::Changed | Edit::Moved => Action::Redraw,
            // Ctrl+W and its like still work.
            Edit::Pass if mods.ctrl || mods.alt => return None,
            Edit::Pass => Action::None,
        })
    }

    // ---- keys ----

    pub fn key(&mut self, key: Key, mods: Mods, text: &str) -> Action {
        if self.menu.is_some() && key == Key::Escape {
            self.menu = None;
            return Action::Redraw;
        }
        if let Some(action) = self.field_key(key, mods, text) {
            return action;
        }
        match key {
            Key::Char(c) if mods.ctrl => self.shortcut(c),
            Key::Left if mods.alt => self.back(),
            Key::Right if mods.alt => self.forward(),
            Key::Up if mods.alt => self.up(),
            Key::BackSpace => self.up(),
            Key::Enter => match self.browser.focus {
                Some(vis) => self.open(vis),
                None => Action::None,
            },
            Key::Escape if self.search.is_some() => self.end_search(),
            Key::Escape => {
                self.browser.choose_where(|_| false);
                self.describe();
                Action::Redraw
            }
            Key::Space if mods.ctrl => {
                self.browser.toggle_focused();
                self.describe();
                Action::Redraw
            }
            Key::Left => self.focus(-1, false, mods),
            Key::Right => self.focus(1, false, mods),
            Key::Up => self.focus(-1, true, mods),
            Key::Down => self.focus(1, true, mods),
            Key::PageUp => self.focus(-self.grid.page(), true, mods),
            Key::PageDown => self.focus(self.grid.page(), true, mods),
            Key::Home => self.focus(isize::MIN / 2, false, mods),
            Key::End => self.focus(isize::MAX / 2, false, mods),
            Key::Char(_) if !mods.alt && !text.is_empty() => self.start_search(text),
            _ => Action::None,
        }
    }

    fn shortcut(&mut self, c: char) -> Action {
        match c {
            'a' => {
                self.browser.select_all();
                self.describe();
                Action::Redraw
            }
            'f' => self.start_search(""),
            'l' => self.start_location(),
            'h' => self.choose(Choice::Hidden),
            '1' => self.choose(Choice::List(false)),
            '2' => self.choose(Choice::List(true)),
            '+' | '=' => self.choose(Choice::Tiles((self.settings.tiles + 1).min(2))),
            '-' => self.choose(Choice::Tiles(self.settings.tiles.saturating_sub(1))),
            'r' => {
                self.browser.reload();
                Action::Read
            }
            'n' => Action::Window(self.browser.dir.clone()),
            'w' | 'q' => Action::Close,
            _ => Action::None,
        }
    }

    fn focus(&mut self, by: isize, rows: bool, mods: Mods) -> Action {
        let Some(to) = self.grid.moved(self.browser.focus, by, rows) else {
            return Action::None;
        };
        self.browser.focus_to(to, mods.shift, mods.ctrl);
        self.scroll = self.grid.reveal(to, self.scroll);
        self.describe();
        Action::Redraw
    }

    // ---- the menu ----

    pub fn choose(&mut self, choice: Choice) -> Action {
        match choice {
            Choice::NewWindow => {
                self.menu = None;
                return Action::Window(self.browser.dir.clone());
            }
            Choice::List(list) => self.settings.list = list,
            Choice::Tiles(size) => self.settings.tiles = size,
            Choice::Order(order) => self.browser.set_sort(order.sort()),
            Choice::Hidden => {
                self.settings.hidden = !self.settings.hidden;
                self.browser.set_hidden(self.settings.hidden);
            }
            Choice::Details => self.settings.details = !self.settings.details,
            Choice::OneClick => self.settings.one_click = !self.settings.one_click,
        }
        self.keep_settings();
        self.arrange();
        if let Some(vis) = self.browser.focus {
            self.scroll = self.grid.reveal(vis, self.scroll);
        }
        Action::Redraw
    }

    // ---- the pointer ----

    fn in_files(&self, x: f64, y: f64) -> (f32, f32) {
        (x as f32, y as f32 + self.scroll)
    }

    pub fn moved(&mut self, x: f64, y: f64) -> bool {
        let entered = !std::mem::replace(&mut self.inside, true);
        if let Some(grip) = self.grip {
            return self.drag_handle(y as f32 - grip);
        }
        if let Some((from, _)) = self.band {
            let to = self.in_files(x, y);
            self.band = Some((from, to));
            let grid = self.grid;
            self.browser.choose_where(|vis| grid.touches(vis, from, to));
            self.describe();
            return true;
        }
        let hover = self.hit(x, y);
        let changed = hover != self.hover;
        self.hover = hover;
        changed || entered
    }

    pub fn left(&mut self) -> bool {
        self.hover = Target::None;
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
        let target = self.hit(x, y);
        self.pressed = target;
        let menu = matches!(
            target,
            Target::Choice(_) | Target::MenuGround | Target::Menu
        );
        let was_open = !menu && self.menu.take().is_some();
        if was_open && !matches!(target, Target::Close) {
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
            Target::Item(vis) => return self.press_item(vis, mods),
            Target::Files => {
                self.typing = None;
                let at = self.in_files(x, y);
                self.band = Some((at, at));
                self.browser.choose_where(|_| false);
                self.describe();
            }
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
        let text = App::field_text(r, typing == Typing::Search);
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
        self.browser.click(vis, mods.ctrl, mods.shift);
        self.describe();
        Action::Redraw
    }

    pub fn release(&mut self, x: f64, y: f64, mods: Mods) -> Action {
        self.band = None;
        self.grip = None;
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
                    None => Some(Menu::new(&self.layout, &self.settings)),
                };
                Action::Redraw
            }
            Target::Close => Action::Close,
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
        let by = (steps * M.wheel) as f32;
        if self.layout.side.contains(x, y) {
            let to = (self.side_scroll + by).clamp(0.0, self.side_most());
            let changed = to != self.side_scroll;
            self.side_scroll = to;
            return changed;
        }
        let to = (self.scroll + by).clamp(0.0, self.grid.most());
        let changed = to != self.scroll;
        self.scroll = to;
        if changed {
            self.hover = self.hit(x, y);
        }
        changed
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
        path.map_or(Action::None, Action::Window)
    }
}

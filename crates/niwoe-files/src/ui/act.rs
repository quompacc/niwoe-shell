//! What pointer and keyboard do.

use std::path::PathBuf;

use niwoe_folder::browser::View;
use niwoe_scene::field::{Edit, Field};
use niwoe_scene::keys::{Key, Mods};

use super::app::{Action, App, Typing};
use super::context::Do;
use super::layout::Target;
use super::menu::Choice;
use super::work::Errand;
use crate::net;

impl App {
    // ---- where to ----

    /// Leave whatever is typed or open over the files.
    fn settle(&mut self) {
        self.menu = None;
        self.work.context = None;
        self.search = None;
        self.location = None;
        self.typing = None;
        self.band = None;
        self.clicked = None;
    }

    pub fn go(&mut self, dir: PathBuf) -> Action {
        if !net::is_list(&dir) {
            if let Some(address) = net::of_path(&dir) {
                self.menu = None;
                self.work.context = None;
                return Action::Do(Errand::Connect(address, false));
            }
        }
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
        if self.in_net() {
            return match net::server_of(&self.browser.dir) {
                Some(_) => self.browse(),
                None => Action::None,
            };
        }
        if self.browser.up().is_none() {
            return Action::None;
        }
        self.settle();
        self.scroll = 0.0;
        Action::Read
    }

    pub fn trash(&mut self) -> Action {
        self.settle();
        self.scroll = 0.0;
        self.browser.trash();
        Action::Read
    }

    pub fn recent(&mut self) -> Action {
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
        if e.dir && b.view == View::Trash {
            // It is only looked at once it is back.
            return Action::None;
        }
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
        if self.in_net() {
            return Action::None;
        }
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

    pub fn end_search(&mut self) -> Action {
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

    pub fn start_location(&mut self) -> Action {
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
        if let Some(address) = net::parse(&text).filter(|_| text.contains("://")) {
            self.settle();
            return self.go(address.path());
        }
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
        if let Some(card) = self.card() {
            if let Some(input) = card.input() {
                input.field.insert(line);
            }
            return Action::Redraw;
        }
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
        if !self.work.cards.is_empty() {
            return self.card_key(key, mods, text);
        }
        if self.work.context.is_some() {
            return self.context_step(key);
        }
        if self.menu.is_some() && key == Key::Escape {
            self.menu = None;
            return Action::Redraw;
        }
        if let Some(action) = self.field_key(key, mods, text) {
            return action;
        }
        match key {
            Key::Char('n') if mods.ctrl && mods.shift => match self.takes_files() {
                true => self.ask_folder(self.browser.dir.clone()),
                false => Action::None,
            },
            Key::Char(c) if mods.ctrl => self.shortcut(c),
            Key::Delete => self.remove(mods.shift),
            Key::F2 => match self.picked_paths().as_slice() {
                [one] if self.browser.view != View::Trash => self.ask_name(one.clone()),
                _ => Action::None,
            },
            Key::F3 => self.split(),
            Key::Tab => self.cross_by_key(),
            Key::F5 => self.shortcut('r'),
            Key::Menu => self.context_key(),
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
            'c' => self.clip(false),
            'x' => self.clip(true),
            'v' => self.paste_files(),
            'z' => self.take_back(),
            'n' => Action::Window(self.browser.dir.clone()),
            'w' | 'q' => Action::Close,
            _ => Action::None,
        }
    }

    /// A key while the menu of the right button is open.
    fn context_step(&mut self, key: Key) -> Action {
        match (key, self.hover) {
            (Key::Down, _) => self.step_context(true),
            (Key::Up, _) => self.step_context(false),
            (Key::Enter | Key::Right, Target::Entry(Do::With)) => {
                self.show_programs();
                self.step_context(true)
            }
            (Key::Enter, Target::Entry(what)) => self.act(what),
            (Key::Left, _) => {
                if let Some(context) = self.work.context.as_mut() {
                    context.programs = None;
                }
                self.hover = Target::Entry(Do::With);
                Action::Redraw
            }
            (Key::Escape, _) => {
                self.work.context = None;
                Action::Redraw
            }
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
            Choice::NewFolder => {
                self.menu = None;
                return self.ask_folder(self.browser.dir.clone());
            }
            Choice::Undo => {
                self.menu = None;
                return self.take_back();
            }
            Choice::Connect => {
                self.menu = None;
                return self.ask_server();
            }
            Choice::NewWindow => {
                self.menu = None;
                return Action::Window(self.browser.dir.clone());
            }
            Choice::Split => return self.split(),
            Choice::Columns => {
                let from = self
                    .menu
                    .as_ref()
                    .map_or((0.0, 0.0), |m| (m.rect.right(), m.rect.y));
                self.menu = Some(self.columns_menu(from));
                return Action::Redraw;
            }
            Choice::Column(column) => {
                let all = &mut self.settings.columns;
                match all.iter().position(|c| *c == column) {
                    Some(at) => drop(all.remove(at)),
                    None => all.push(column),
                }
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
}

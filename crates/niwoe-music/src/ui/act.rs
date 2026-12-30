//! What the pointer and the keys do.

use niwoe_scene::window::{self, Button};
use std::sync::Arc;

use niwoe_scene::field::{Edit, Field};
use niwoe_scene::keys::{Key, Mods};
use niwoe_tokens::Music;

use super::app::{Action, App, Shown, Tube, View};
use super::layout::{Layout, Place, Target, KEYS, PLACES};
use crate::library::Song;
use crate::store::{self, List};
use crate::youtube::Answer;

const M: Music = Music::DEFAULT;

impl App {
    pub fn target(&self, x: f64, y: f64) -> Target {
        if let Some(menu) = &self.menu {
            let rows = 0..menu.entries.len();
            let row = rows.into_iter().find(|&i| menu.row(i).contains(x, y));
            return row.map_or(Target::None, Target::Menu);
        }
        let l = &self.layout;
        if let Some(button) = window::at(l.frame, l.width, x, y) {
            return Target::Frame(button);
        }
        if l.bar.contains(x, y) {
            if let Some(i) = l.buttons.iter().position(|r| r.contains(x, y)) {
                return KEYS[i];
            }
            return match () {
                _ if l.seek.contains(x, y) => Target::Seek,
                _ if l.volume.contains(x, y) => Target::Volume,
                _ if l.now.contains(x, y) && self.player.song().is_some() => Target::Now,
                _ => Target::Ground,
            };
        }
        if l.side.contains(x, y) {
            if l.search.contains(x, y) {
                return Target::Search;
            }
            if l.folders.contains(x, y) {
                return Target::Place(Place::Folders);
            }
            if let Some(i) = (0..PLACES.len()).find(|&i| l.place(i).contains(x, y)) {
                return Target::Place(PLACES[i]);
            }
            for row in 0..l.list_rows {
                if l.list(row).contains(x, y) {
                    let i = row + self.list_scroll;
                    return match i.cmp(&self.lists.len()) {
                        std::cmp::Ordering::Less => Target::Place(Place::List(i)),
                        std::cmp::Ordering::Equal => Target::NewList,
                        std::cmp::Ordering::Greater => Target::Ground,
                    };
                }
            }
            return Target::Ground;
        }
        if let Some(i) = self.queue_grid().at(x, y, self.queue_scroll) {
            return Target::Queued(i);
        }
        if let Some([play, shuffle]) = self.play_buttons() {
            if play.contains(x, y) {
                return Target::PlayAll;
            }
            if shuffle.contains(x, y) {
                return Target::ShuffleAll;
            }
        }
        if self.back.is_some() && l.head.contains(x, y) && x < f64::from(l.head.x) + 120.0 {
            return Target::Back;
        }
        if matches!(self.shown, Shown::Folders(_)) {
            let [add, again] = self.folder_buttons();
            if add.contains(x, y) {
                return Target::AddFolder;
            }
            if again.contains(x, y) {
                return Target::ReadAgain;
            }
            if let Some(i) = self.grid.at(x, y, self.scroll) {
                let r = self.grid.rect(i, self.scroll);
                if x > f64::from(r.right()) - f64::from(M.row) {
                    return Target::Remove(i);
                }
            }
            return Target::Ground;
        }
        match self.grid.at(x, y, self.scroll) {
            Some(i) => Target::Item(i),
            None => Target::Ground,
        }
    }

    /// Whether something looks different now.
    pub fn moved(&mut self, x: f64, y: f64) -> bool {
        match self.pressed {
            Target::Seek => {
                self.seeking = Some(Layout::share(self.layout.seek, x));
                return true;
            }
            Target::Volume => {
                let share = Layout::share(self.layout.volume, x);
                self.player.set_volume((share * 100.0).round() as u8);
                return true;
            }
            _ => {}
        }
        let hover = self.target(x, y);
        std::mem::replace(&mut self.hover, hover) != hover
    }

    pub fn left(&mut self) -> bool {
        std::mem::take(&mut self.hover) != Target::None
    }

    pub fn press(&mut self, x: f64, y: f64, shift: bool) -> Action {
        let target = self.target(x, y);
        if self.menu.is_some() && target == Target::None {
            self.menu = None;
            self.moved(x, y);
            return Action::Redraw;
        }
        self.pressed = target;
        self.typing = target == Target::Search;
        if self.naming.take().is_some() && target == Target::NewList {
            self.pressed = Target::None;
        }
        match target {
            Target::Ground => {
                self.pressed = Target::None;
                return Action::Move;
            }
            Target::Search => {
                let from = self.search_text().0;
                self.search.click(x as f32 - from, M.text, shift);
            }
            Target::Seek | Target::Volume => {
                self.moved(x, y);
            }
            _ => {}
        }
        Action::Redraw
    }

    /// Where the typed text starts, and the room for it.
    pub fn search_text(&self) -> (f32, f32) {
        let r = self.layout.search;
        let from = (M.row_pad + M.icon_small as i32 + 8) as f32;
        (r.x + from, r.w - from - M.row_pad as f32)
    }

    pub fn release(&mut self, x: f64, y: f64) -> Action {
        let pressed = std::mem::take(&mut self.pressed);
        match pressed {
            Target::None => return Action::None,
            Target::Seek => {
                if let Some(share) = self.seeking.take() {
                    self.player.seek(share * self.player.length);
                }
                return Action::Redraw;
            }
            Target::Volume => {
                self.keep_settings();
                return Action::Redraw;
            }
            _ => {}
        }
        if self.target(x, y) != pressed {
            return Action::Redraw;
        }
        let action = self.activate(pressed);
        self.moved(x, y);
        action
    }

    pub fn context(&mut self, x: f64, y: f64) -> Action {
        self.menu = None;
        let target = self.target(x, y);
        self.open_menu(target, x, y);
        self.moved(x, y);
        Action::Redraw
    }

    pub fn wheel(&mut self, steps: f64, x: f64, y: f64) -> bool {
        let by = niwoe_scene::scroll::way(steps);
        let l = &self.layout;
        if self.menu.is_some() {
            return false;
        }
        if l.bar.contains(x, y) {
            // Up is louder.
            let volume = f64::from(self.player.volume) - steps * 5.0;
            self.player.set_volume(volume.clamp(0.0, 100.0) as u8);
            self.keep_settings();
        } else if l.side.contains(x, y) {
            let most = (self.lists.len() + 1).saturating_sub(l.list_rows);
            self.list_scroll = if steps > 0.0 {
                (self.list_scroll + 1).min(most)
            } else {
                self.list_scroll.saturating_sub(1)
            };
        } else if l.queue.contains(x, y) {
            let most = self.queue_grid().most();
            self.queue_scroll = (self.queue_scroll + by).clamp(0.0, most);
        } else {
            self.scroll = (self.scroll + by).clamp(0.0, self.grid.most());
        }
        self.moved(x, y);
        true
    }

    fn keep_settings(&mut self) {
        self.settings.volume = self.player.volume;
        self.settings.shuffle = self.player.shuffle;
        self.settings.save();
    }

    fn activate(&mut self, target: Target) -> Action {
        match target {
            Target::Place(place) => match place {
                Place::Albums => self.show(View::Albums),
                Place::Artists => self.show(View::Artists),
                Place::Songs => self.show(View::Songs),
                Place::YouTube => self.show(View::YouTube),
                Place::Folders => self.show(View::Folders),
                Place::List(i) => {
                    if let Some(list) = self.lists.get(i) {
                        self.show(View::List(list.name.clone()));
                    }
                }
            },
            Target::NewList => self.start_naming(Vec::new()),
            Target::Back => {
                self.go_back();
            }
            Target::Item(i) => self.open_item(i),
            Target::Remove(i) => {
                if i < self.settings.folders.len() {
                    self.settings.folders.remove(i);
                    self.settings.save();
                    self.reading = true;
                    self.refresh();
                    return Action::Read;
                }
            }
            Target::AddFolder => return Action::ChooseFolder,
            Target::ReadAgain => {
                self.reading = true;
                return Action::Read;
            }
            Target::PlayAll => self.play_shown(0, false),
            Target::ShuffleAll => self.play_shown(0, true),
            Target::Frame(Button::Close) => return Action::Close,
            Target::Frame(button) => return Action::Frame(button),
            Target::Queue => {
                self.queue_open = !self.queue_open;
                self.arrange();
            }
            Target::Queued(i) => {
                let at = self.player.at.map_or(0, |at| at + 1);
                self.player.jump(at + i);
            }
            Target::Now => self.show_playing(),
            Target::Shuffle => {
                self.player.set_shuffle(!self.player.shuffle);
                self.keep_settings();
                self.arrange();
            }
            Target::Previous => self.player.previous(),
            Target::Next => self.player.next(),
            Target::Toggle => self.toggle(),
            Target::Menu(i) => self.choose(i),
            Target::None | Target::Ground | Target::Search | Target::Seek | Target::Volume => {}
        }
        Action::Redraw
    }

    /// Pause, go on; with nothing loaded, play what is shown.
    fn toggle(&mut self) {
        if self.player.song().is_some() {
            self.player.toggle();
        } else {
            self.play_shown(self.cursor.unwrap_or(0), false);
        }
    }

    pub fn open_item(&mut self, i: usize) {
        let view = match &self.shown {
            Shown::Albums(list) => list
                .get(i)
                .and_then(|&a| self.library.albums.get(a))
                .map(|a| View::Album(a.folder.clone(), a.name.clone(), a.artist.clone())),
            Shown::Artists(list) => list
                .get(i)
                .and_then(|&a| self.library.artists.get(a))
                .map(|a| View::Artist(a.name.clone())),
            Shown::Songs(_) => {
                self.play_shown(i, self.player.shuffle);
                None
            }
            Shown::Folders(_) | Shown::Nothing => None,
        };
        if let Some(view) = view {
            self.open(view);
        }
    }

    /// Play all songs shown, from song `i` on.
    fn play_shown(&mut self, i: usize, shuffle: bool) {
        let songs: Vec<Arc<Song>> = match &self.shown {
            Shown::Songs(list) => list.iter().map(|l| Arc::clone(&l.song)).collect(),
            Shown::Albums(list) => {
                let albums = list.iter().filter_map(|&a| self.library.albums.get(a));
                let songs = albums.flat_map(|a| &a.songs);
                songs.map(|&s| Arc::clone(&self.library.songs[s])).collect()
            }
            _ => return,
        };
        self.failed = false;
        if self.player.shuffle != shuffle {
            self.player.shuffle = shuffle;
            self.keep_settings();
        }
        let any = usize::from(std::process::id() as u16) ^ self.player.queue.len();
        let start = if shuffle && self.hover == Target::ShuffleAll {
            // Not always the first one.
            any % songs.len().max(1)
        } else {
            i
        };
        self.player.play(songs, start);
        self.queue_scroll = 0.0;
        self.arrange();
    }

    fn show_playing(&mut self) {
        let Some(song) = self.player.song() else {
            return;
        };
        if song.is_stream() {
            self.show(View::YouTube);
            return;
        }
        let album = self.library.album_of(&song.path);
        if let Some(a) = album.and_then(|i| self.library.albums.get(i)) {
            let view = View::Album(a.folder.clone(), a.name.clone(), a.artist.clone());
            if view != self.view {
                self.open(view);
            }
        }
    }

    pub fn start_naming(&mut self, songs: Vec<Arc<Song>>) {
        self.naming = Some((Field::default(), songs));
        self.typing = false;
        // The row with the field is the last one.
        self.list_scroll = (self.lists.len() + 1).saturating_sub(self.layout.list_rows);
    }

    fn name_list(&mut self) {
        let Some((field, songs)) = self.naming.take() else {
            return;
        };
        let Some(name) = store::list_name(&field.text) else {
            return;
        };
        if let Some(list) = self.lists.iter_mut().find(|l| l.name == name) {
            list.songs.extend(songs);
            store::save_list(list);
        } else {
            let list = List {
                name: name.clone(),
                songs,
            };
            store::save_list(&list);
            self.lists.push(list);
            self.lists
                .sort_by_cached_key(|l| crate::library::sort_key(&l.name));
        }
        self.show(View::List(name));
    }

    /// The field that has the keyboard.
    fn field(&mut self) -> Option<&mut Field> {
        match &mut self.naming {
            Some((field, _)) => Some(field),
            None => self.typing.then_some(&mut self.search),
        }
    }

    /// After the search changed.
    fn searched(&mut self) {
        if self.naming.is_some() || self.view == View::YouTube {
            return;
        }
        let whole = matches!(self.view, View::Albums | View::Artists | View::Songs);
        if !whole {
            self.view = View::Albums;
            self.back = None;
        }
        self.scroll = 0.0;
        self.cursor = None;
        self.refresh();
        // Nothing here, but somewhere else.
        if self.shown.len() == 0 && !self.query().is_empty() {
            let order = [(View::Songs, 2), (View::Albums, 0), (View::Artists, 1)];
            if let Some((view, _)) = order.into_iter().find(|(_, i)| self.hits[*i] > 0) {
                self.view = view;
                self.refresh();
            }
        }
    }

    pub fn paste(&mut self, text: &str) -> Action {
        let line: String = text
            .lines()
            .next()
            .unwrap_or_default()
            .chars()
            .filter(|c| !c.is_control())
            .take(200)
            .collect();
        if self.naming.is_none() {
            self.typing = true;
        }
        if let Some(field) = self.field() {
            field.insert(&line);
        }
        self.searched();
        Action::Redraw
    }

    pub fn key(&mut self, key: Key, mods: Mods, text: &str) -> Action {
        if self.menu.take().is_some() && key == Key::Escape {
            return Action::Redraw;
        }
        if mods.ctrl && !mods.alt {
            if let Some(action) = self.shortcut(key) {
                return action;
            }
        }
        if let Some(field) = self.field() {
            match field.key(key, mods, text) {
                Edit::Changed => {
                    self.searched();
                    return Action::Redraw;
                }
                Edit::Moved => return Action::Redraw,
                Edit::Pass => {}
            }
        }
        if self.naming.is_some() {
            match key {
                Key::Enter => self.name_list(),
                Key::Escape => self.naming = None,
                _ => {}
            }
            return Action::Redraw;
        }
        match key {
            Key::Enter if self.typing && self.view == View::YouTube => return self.ask_tube(),
            Key::Enter => {
                self.typing = false;
                self.open_item(self.cursor.unwrap_or(0));
            }
            Key::Escape => return self.escape(),
            Key::BackSpace => {
                self.go_back();
            }
            Key::Space if !mods.alt => self.toggle(),
            Key::Up | Key::Down | Key::Left | Key::Right => self.step(key),
            Key::PageUp | Key::PageDown | Key::Home | Key::End => self.step(key),
            Key::Tab => self.typing = !self.typing,
            Key::Char(_) if !mods.ctrl && !mods.alt => {
                // Typing anywhere searches.
                self.typing = true;
                self.search.select_all();
                self.search.insert(text);
                self.searched();
            }
            _ => return Action::None,
        }
        Action::Redraw
    }

    fn escape(&mut self) -> Action {
        if !self.search.text.is_empty() {
            self.search = Field::default();
            self.searched();
        } else if self.typing {
            self.typing = false;
        } else {
            self.go_back();
        }
        Action::Redraw
    }

    fn shortcut(&mut self, key: Key) -> Option<Action> {
        match key {
            Key::Char('f') => {
                self.naming = None;
                self.typing = true;
                self.search.select_all();
            }
            Key::Char('q' | 'w') => return Some(Action::Close),
            Key::Char('r') => return Some(self.activate(Target::ReadAgain)),
            Key::Char('v') => return Some(Action::Paste),
            Key::Char(c @ ('c' | 'x')) => {
                let field = self.field()?;
                let text = field.selected().to_owned();
                if text.is_empty() {
                    return Some(Action::None);
                }
                if c == 'x' {
                    field.insert("");
                    self.searched();
                }
                return Some(Action::Copy(text));
            }
            Key::Char(c @ '1'..='4') => {
                let place = PLACES[c as usize - '1' as usize];
                return Some(self.activate(Target::Place(place)));
            }
            Key::Left if !self.typing => self.player.previous(),
            Key::Right if !self.typing => self.player.next(),
            Key::Up | Key::Down => {
                let by = if key == Key::Up { 5 } else { -5 };
                let volume = (i32::from(self.player.volume) + by).clamp(0, 100);
                self.player.set_volume(volume as u8);
                self.keep_settings();
            }
            _ => return None,
        }
        Some(Action::Redraw)
    }

    /// Move the keyboard's mark.
    fn step(&mut self, key: Key) {
        let count = self.shown.len();
        if count == 0 || matches!(self.shown, Shown::Folders(_)) {
            return;
        }
        self.typing = false;
        let columns = self.grid.columns.max(1);
        let row = (self.grid.item.1 + self.grid.gap.1).max(1.0);
        let page = ((self.grid.area.h / row).floor() as usize).max(1) * columns;
        let last = count - 1;
        let to = match (self.cursor, key) {
            (_, Key::Home) => 0,
            (_, Key::End) => last,
            (None, _) => 0,
            (Some(i), Key::Up) => i.checked_sub(columns).unwrap_or(i),
            (Some(i), Key::Down) => (i + columns).min(last),
            (Some(i), Key::Left) if columns > 1 => i.saturating_sub(1),
            (Some(i), Key::Right) if columns > 1 => (i + 1).min(last),
            (Some(i), Key::PageUp) => i.saturating_sub(page),
            (Some(i), Key::PageDown) => (i + page).min(last),
            (Some(i), _) => i,
        };
        self.cursor = Some(to);
        self.scroll = self.grid.reveal(to, self.scroll);
    }

    fn ask_tube(&mut self) -> Action {
        let query = self.query().to_owned();
        if query.is_empty() || !self.tube_ready {
            return Action::None;
        }
        self.tube = Tube {
            number: self.tube.number + 1,
            busy: true,
            asked: query.clone(),
            ..Tube::default()
        };
        self.refresh();
        Action::SearchTube(query, self.tube.number)
    }

    pub fn tube_answers(&mut self, answer: Answer) {
        if answer.number != self.tube.number {
            return;
        }
        self.tube.busy = false;
        match answer.songs {
            Ok(songs) => self.tube.songs = songs,
            Err(_) => self.tube.failed = true,
        }
        if self.view == View::YouTube {
            self.typing = self.tube.songs.is_empty();
            self.refresh();
        }
    }
}

//! The menu of a song, an album or a list (second mouse button).

use std::sync::Arc;

use niwoe_i18n::t;
use niwoe_scene::menu::{self, item, Item};
use niwoe_ui::effect::Symbol;

use super::app::{App, Shown, View};
use super::layout::{Place, Target};
use crate::library::Song;
use crate::store;

/// Lists offered in the menu.
const MOST_LISTS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    PlayNext,
    PlayLast,
    AddTo(usize),
    NewList,
    /// Take this song off the list shown.
    TakeOut(usize),
    /// Asks once more, in place.
    DeleteList(usize),
    ReallyDelete(usize),
}

type Entries = Vec<Item<Entry>>;

pub struct Menu {
    pub menu: menu::Menu<Entry>,
    songs: Vec<Arc<Song>>,
    at: (f32, f32),
}

impl App {
    /// The menu for what lies at `target`, opened at the pointer.
    pub fn open_menu(&mut self, target: Target, x: f64, y: f64) -> bool {
        let (songs, entries) = match (target, &self.shown) {
            (Target::Item(i), Shown::Songs(list)) => {
                let Some(line) = list.get(i) else {
                    return false;
                };
                let mut entries = self.song_entries();
                if matches!(self.view, View::List(_)) {
                    let word = t!("Remove from this list");
                    entries.extend([None, item(Entry::TakeOut(i), Symbol::Close, word)]);
                }
                (vec![Arc::clone(&line.song)], entries)
            }
            (Target::Item(i), Shown::Albums(list)) => {
                let Some(album) = list.get(i).and_then(|&a| self.library.albums.get(a)) else {
                    return false;
                };
                let songs = album.songs.iter();
                let songs = songs.map(|&s| Arc::clone(&self.library.songs[s])).collect();
                (songs, self.song_entries())
            }
            (Target::Queued(i), _) => {
                let Some(song) = self.upcoming().get(i).cloned() else {
                    return false;
                };
                (vec![song], self.song_entries().split_off(3))
            }
            (Target::Place(Place::List(i)), _) => {
                let delete = item(Entry::DeleteList(i), Symbol::Trash, t!("Delete list"));
                (Vec::new(), vec![delete])
            }
            _ => return false,
        };
        self.show_menu(entries, songs, (x as f32, y as f32));
        true
    }

    fn show_menu(&mut self, entries: Entries, songs: Vec<Arc<Song>>, at: (f32, f32)) {
        let size = (self.layout.width, self.layout.height);
        let menu = menu::Menu::new(entries, at, size);
        self.menu = Some(Menu { menu, songs, at });
    }

    fn song_entries(&self) -> Entries {
        let mut entries = vec![
            item(Entry::PlayNext, Symbol::Next, t!("Play next")),
            item(Entry::PlayLast, Symbol::Queue, t!("Play last")),
            None,
        ];
        let lists = self.lists.iter().enumerate().take(MOST_LISTS);
        entries.extend(lists.map(|(i, list)| {
            let text = t!("Add to “{list}”", list = list.name);
            item(Entry::AddTo(i), Symbol::List, text)
        }));
        entries.push(item(
            Entry::NewList,
            Symbol::Plus,
            t!("Add to a new list …"),
        ));
        entries
    }

    pub fn choose(&mut self, entry: Entry) {
        let Some(Menu { songs, at, .. }) = self.menu.take() else {
            return;
        };
        match entry {
            Entry::PlayNext => self.player.enqueue(songs, false),
            Entry::PlayLast => self.player.enqueue(songs, true),
            Entry::AddTo(list) => {
                if let Some(list) = self.lists.get_mut(list) {
                    list.songs.extend(songs);
                    store::save_list(list);
                }
            }
            Entry::NewList => self.start_naming(songs),
            Entry::TakeOut(song) => {
                let View::List(name) = &self.view else {
                    return;
                };
                if let Some(list) = self.lists.iter_mut().find(|l| l.name == *name) {
                    if song < list.songs.len() {
                        list.songs.remove(song);
                        store::save_list(list);
                    }
                }
            }
            Entry::DeleteList(list) => {
                let word = t!("Really delete it? Click again");
                let sure = item(Entry::ReallyDelete(list), Symbol::Trash, word);
                return self.show_menu(vec![sure], songs, at);
            }
            Entry::ReallyDelete(list) => {
                if list < self.lists.len() {
                    let gone = self.lists.remove(list);
                    store::remove_list(&gone.name);
                    if self.view == View::List(gone.name) {
                        self.show(View::Albums);
                    }
                }
            }
        }
        self.refresh();
    }
}

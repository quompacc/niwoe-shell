//! The menu of a song, an album or a list (second mouse button).

use std::sync::Arc;

use niwoe_i18n::t;
use niwoe_scene::kit::Rect;
use niwoe_tokens::Music;

use super::app::{App, Shown, View};
use super::layout::{Place, Target};
use crate::library::Song;
use crate::store;

const M: Music = Music::DEFAULT;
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

pub struct Menu {
    pub rect: Rect,
    pub entries: Vec<(Entry, String)>,
    pub songs: Vec<Arc<Song>>,
}

impl Menu {
    fn new(songs: Vec<Arc<Song>>, entries: Vec<(Entry, String)>) -> Menu {
        Menu {
            rect: Rect::default(),
            entries,
            songs,
        }
    }

    pub fn row(&self, i: usize) -> Rect {
        let pad = M.menu_pad as f32;
        let h = M.menu_row as f32;
        Rect::new(
            self.rect.x + pad,
            self.rect.y + pad + i as f32 * h,
            self.rect.w - 2.0 * pad,
            h,
        )
    }
}

impl App {
    /// The menu for what lies at `target`, opened at the pointer.
    pub fn open_menu(&mut self, target: Target, x: f64, y: f64) -> bool {
        let menu = match (target, &self.shown) {
            (Target::Item(i), Shown::Songs(list)) => {
                let Some(line) = list.get(i) else {
                    return false;
                };
                let mut entries = self.song_entries();
                if matches!(self.view, View::List(_)) {
                    entries.push((Entry::TakeOut(i), t!("Remove from this list").to_owned()));
                }
                Menu::new(vec![Arc::clone(&line.song)], entries)
            }
            (Target::Item(i), Shown::Albums(list)) => {
                let Some(album) = list.get(i).and_then(|&a| self.library.albums.get(a)) else {
                    return false;
                };
                let songs = album.songs.iter();
                let songs = songs.map(|&s| Arc::clone(&self.library.songs[s])).collect();
                Menu::new(songs, self.song_entries())
            }
            (Target::Queued(i), _) => {
                let Some(song) = self.upcoming().get(i).cloned() else {
                    return false;
                };
                Menu::new(vec![song], self.song_entries().split_off(2))
            }
            (Target::Place(Place::List(i)), _) => {
                let delete = (Entry::DeleteList(i), t!("Delete list").to_owned());
                Menu::new(Vec::new(), vec![delete])
            }
            _ => return false,
        };
        let w = M.menu as f32;
        let h = menu.entries.len() as f32 * M.menu_row as f32 + 2.0 * M.menu_pad as f32;
        let l = &self.layout;
        let rect = Rect::new(
            (x as f32).min(l.width - w).max(0.0).round(),
            (y as f32).min(l.height - h).max(0.0).round(),
            w,
            h,
        );
        self.menu = Some(Menu { rect, ..menu });
        true
    }

    fn song_entries(&self) -> Vec<(Entry, String)> {
        let mut entries = vec![
            (Entry::PlayNext, t!("Play next").to_owned()),
            (Entry::PlayLast, t!("Play last").to_owned()),
        ];
        let lists = self.lists.iter().enumerate().take(MOST_LISTS);
        entries.extend(lists.map(|(i, list)| {
            let text = t!("Add to “{list}”", list = list.name);
            (Entry::AddTo(i), text)
        }));
        entries.push((Entry::NewList, t!("Add to a new list …").to_owned()));
        entries
    }

    pub fn choose(&mut self, i: usize) {
        let Some(mut menu) = self.menu.take() else {
            return;
        };
        let Some(&(entry, _)) = menu.entries.get(i) else {
            return;
        };
        let songs = std::mem::take(&mut menu.songs);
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
                menu.entries = vec![(
                    Entry::ReallyDelete(list),
                    t!("Really delete it? Click again").to_owned(),
                )];
                self.menu = Some(menu);
                return;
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

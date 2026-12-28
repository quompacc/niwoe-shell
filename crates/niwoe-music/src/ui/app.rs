//! What the window shows and what it does: the view, the search, the lists
//! and the player. Nothing here knows about Wayland.

use niwoe_scene::window::{Button, Buttons};
use std::path::PathBuf;
use std::sync::Arc;

use niwoe_i18n::t;
use niwoe_scene::field::Field;
use niwoe_tokens::Music;

use super::layout::{Grid, Layout, Place, Target};
use super::menu::Menu;
use crate::library::{Album, Library, Song};
use crate::player::Player;
use crate::store::{self, List, Settings};

const M: Music = Music::DEFAULT;

#[derive(Debug, Clone, PartialEq)]
pub enum View {
    Albums,
    Artists,
    Artist(String),
    Songs,
    /// An album by its folder, name and artist: places in the collection
    /// change while it is read.
    Album(PathBuf, String, String),
    List(String),
    YouTube,
    Folders,
}

/// A row of a list of songs, its texts ready to draw.
#[derive(Debug, Clone)]
pub struct Line {
    pub song: Arc<Song>,
    pub from: String,
    pub length: String,
}

/// What the middle shows.
#[derive(Debug, Clone, Default)]
pub enum Shown {
    #[default]
    Nothing,
    /// Places in [`Library::albums`] and [`Library::artists`].
    Albums(Vec<usize>),
    Artists(Vec<usize>),
    Songs(Vec<Line>),
    Folders(Vec<(PathBuf, String)>),
}

impl Shown {
    pub fn len(&self) -> usize {
        match self {
            Shown::Nothing => 0,
            Shown::Albums(list) | Shown::Artists(list) => list.len(),
            Shown::Songs(list) => list.len(),
            Shown::Folders(list) => list.len(),
        }
    }
}

/// The state of a search on YouTube.
#[derive(Debug, Default)]
pub struct Tube {
    pub number: u32,
    pub busy: bool,
    pub failed: bool,
    pub asked: String,
    pub songs: Vec<Arc<Song>>,
}

/// What the program around the window has to do.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    None,
    Redraw,
    Move,
    /// Minimise the window, or let it fill the screen.
    Frame(Button),
    Close,
    Copy(String),
    Paste,
    /// Read the folders again.
    Read,
    ChooseFolder,
    SearchTube(String, u32),
}

pub struct App {
    /// The buttons of the window.
    pub frame: Buttons,
    pub library: Library,
    pub lists: Vec<List>,
    pub settings: Settings,
    pub player: Player,
    pub view: View,
    /// Where "‹" leads, and how far it was scrolled.
    pub back: Option<(View, f32)>,
    pub search: Field,
    /// The search field (or the name of a new list) has the keyboard.
    pub typing: bool,
    pub naming: Option<(Field, Vec<Arc<Song>>)>,
    pub shown: Shown,
    /// Albums, artists and songs the search finds.
    pub hits: [usize; 3],
    pub tube: Tube,
    pub tube_ready: bool,
    pub reading: bool,
    pub away: Vec<PathBuf>,
    pub failed: bool,
    pub queue_open: bool,
    pub menu: Option<Menu>,
    pub layout: Layout,
    pub grid: Grid,
    pub scroll: f32,
    pub queue_scroll: f32,
    pub list_scroll: usize,
    pub cursor: Option<usize>,
    pub hover: Target,
    pub pressed: Target,
    /// The place in the song while its slider is dragged.
    pub seeking: Option<f64>,
    size: (i32, i32),
}

impl App {
    pub fn new(settings: Settings, lists: Vec<List>, player: Player) -> App {
        App {
            frame: Buttons::default(),
            library: Library::default(),
            lists,
            settings,
            player,
            view: View::Albums,
            back: None,
            search: Field::default(),
            typing: false,
            naming: None,
            shown: Shown::Nothing,
            hits: [0; 3],
            tube: Tube::default(),
            tube_ready: crate::youtube::available(),
            reading: true,
            away: Vec::new(),
            failed: false,
            queue_open: false,
            menu: None,
            layout: Layout::default(),
            grid: Grid::default(),
            scroll: 0.0,
            queue_scroll: 0.0,
            list_scroll: 0,
            cursor: None,
            hover: Target::None,
            pressed: Target::None,
            seeking: None,
            size: (0, 0),
        }
    }

    pub fn resize(&mut self, width: i32, height: i32) {
        self.size = (width, height);
        self.menu = None;
        self.arrange();
    }

    /// The collection was read (again).
    pub fn found(&mut self, library: Library, away: Vec<PathBuf>) {
        self.library = library;
        self.away = away;
        store::fill(&mut self.lists, &self.library);
        self.refresh();
    }

    pub fn query(&self) -> &str {
        self.search.text.trim()
    }

    /// Show `view` from its top.
    pub fn show(&mut self, view: View) {
        let tube = |v: &View| *v == View::YouTube;
        if tube(&view) != tube(&self.view) {
            // What is typed there is for YouTube, and the other way round.
            self.search = Field::default();
            if tube(&view) {
                self.search = Field::new(&self.tube.asked);
                self.typing = true;
            }
        }
        let inner = matches!(view, View::Album(..) | View::Artist(_));
        if !inner {
            self.back = None;
        }
        self.view = view;
        self.scroll = 0.0;
        self.cursor = None;
        self.failed = false;
        self.refresh();
    }

    /// Open `view` with a way back to this one.
    pub fn open(&mut self, view: View) {
        // From an artist's album one step back is the artist.
        let from = (self.view.clone(), self.scroll);
        self.show(view);
        self.back = Some(from);
    }

    pub fn go_back(&mut self) -> bool {
        let Some((view, scroll)) = self.back.take() else {
            return false;
        };
        let artists = matches!(view, View::Artist(_));
        self.show(view);
        self.scroll = scroll.clamp(0.0, self.grid.most());
        if artists {
            self.back = Some((View::Artists, 0.0));
        }
        true
    }

    /// Work out again what the view shows.
    pub fn refresh(&mut self) {
        let query = if self.view == View::YouTube {
            String::new()
        } else {
            self.query().to_owned()
        };
        let l = &self.library;
        let albums = l.find_albums(&query);
        let artists = l.find_artists(&query);
        let songs = l.find(&query);
        self.hits = [albums.len(), artists.len(), songs.len()];
        self.shown = match &self.view {
            View::Albums => Shown::Albums(albums),
            View::Artists => Shown::Artists(artists),
            View::Songs => Shown::Songs(songs.iter().map(|&i| line(&l.songs[i], true)).collect()),
            View::Artist(name) => Shown::Albums(
                l.artists
                    .iter()
                    .find(|a| a.name == *name)
                    .map(|a| a.albums.clone())
                    .unwrap_or_default(),
            ),
            View::Album(..) => Shown::Songs(self.album().map_or(Vec::new(), |a| {
                a.songs.iter().map(|&i| line(&l.songs[i], false)).collect()
            })),
            View::List(name) => {
                let list = self.lists.iter().find(|l| l.name == *name);
                Shown::Songs(list.map_or(Vec::new(), |list| {
                    list.songs.iter().map(|s| line(s, true)).collect()
                }))
            }
            View::YouTube => Shown::Songs(self.tube.songs.iter().map(|s| line(s, false)).collect()),
            View::Folders => Shown::Folders(
                self.settings
                    .folders
                    .iter()
                    .map(|f| self.about(f))
                    .collect(),
            ),
        };
        self.arrange();
    }

    fn about(&self, folder: &PathBuf) -> (PathBuf, String) {
        let songs = self.library.songs.iter();
        let count = songs.filter(|s| s.path.starts_with(folder)).count();
        let mut text = count_songs(count);
        if self.away.contains(folder) {
            text = format!("{text} · {}", t!("not reachable at the moment"));
        }
        (folder.clone(), text)
    }

    /// The album the view shows.
    pub fn album(&self) -> Option<&Album> {
        let View::Album(folder, name, artist) = &self.view else {
            return None;
        };
        let same = |a: &&Album| a.name == *name && a.artist == *artist;
        let mut all = self.library.albums.iter().filter(same);
        let first = all.clone().find(|a| a.folder == *folder);
        first.or_else(|| all.next())
    }

    pub fn arrange(&mut self) {
        let (w, h) = self.size;
        self.layout = Layout::new(w, h, self.queue_open, self.frame);
        let count = self.shown.len();
        let body = self.layout.body;
        self.grid = match &self.shown {
            Shown::Nothing => Grid::default(),
            Shown::Albums(_) => Grid::covers(body, count),
            Shown::Artists(_) => Grid::tiles(body, count),
            Shown::Songs(_) => {
                let mut area = body;
                if matches!(self.view, View::Album(..)) {
                    let beside = self.album_side() + M.album_gap as f32;
                    area.x += beside;
                    area.w -= beside;
                }
                Grid::rows(area, M.song, count)
            }
            Shown::Folders(_) => {
                let mut area = body;
                area.h -= (M.row + M.gap) as f32;
                Grid::rows(area, M.queued, count)
            }
        };
        self.scroll = self.scroll.clamp(0.0, self.grid.most());
        self.queue_scroll = self.queue_scroll.clamp(0.0, self.queue_grid().most());
        let rows = self.lists.len() + 1;
        self.list_scroll = self
            .list_scroll
            .min(rows.saturating_sub(self.layout.list_rows));
        self.cursor = self.cursor.filter(|&i| i < count);
    }

    /// How large the cover of the album page is.
    pub fn album_side(&self) -> f32 {
        let side = M.album as f32;
        if self.layout.body.w < 2.5 * side {
            (side * 0.6).round()
        } else {
            side
        }
    }

    /// What comes after the song that plays.
    pub fn upcoming(&self) -> &[Arc<Song>] {
        let from = self.player.at.map_or(0, |at| at + 1);
        self.player.queue.get(from..).unwrap_or_default()
    }

    pub fn queue_grid(&self) -> Grid {
        Grid::rows(self.layout.queue_body, M.queued, self.upcoming().len())
    }

    /// The buttons below the folders.
    pub fn folder_buttons(&self) -> [niwoe_scene::kit::Rect; 2] {
        let b = self.layout.body;
        let y = (b.y + self.shown.len() as f32 * M.queued as f32 + M.gap as f32)
            .min(b.bottom() - (M.row + M.gap) as f32);
        let w = ((b.w - M.gap as f32) / 2.0).min(M.album as f32);
        let row = M.row as f32;
        let r = |x| niwoe_scene::kit::Rect::new(x, y, w, row);
        [r(b.x), r(b.x + w + M.gap as f32)]
    }

    /// "Abspielen" and shuffled, below an album's cover or in the title of
    /// a list.
    pub fn play_buttons(&self) -> Option<[niwoe_scene::kit::Rect; 2]> {
        let some = matches!(&self.shown, Shown::Songs(list) if !list.is_empty());
        if !some || self.layout.body.w <= 0.0 {
            return None;
        }
        let (row, gap) = (M.row as f32, M.tile_gap as f32);
        let r = niwoe_scene::kit::Rect::new;
        match self.view {
            View::Album(..) => {
                let side = self.album_side();
                let b = self.layout.body;
                let y = b.y + side + M.cover_text as f32 + (M.row + M.gap) as f32;
                Some([
                    r(b.x, y, side - row - gap, row),
                    r(b.x + side - row, y, row, row),
                ])
            }
            View::Songs | View::List(_) => {
                let h = self.layout.head;
                let w = (3 * M.row) as f32;
                let x = h.right() - row - gap - w;
                Some([r(x, h.y, w, row), r(h.right() - row, h.y, row, row)])
            }
            _ => None,
        }
    }

    pub fn title(&self) -> &str {
        match &self.view {
            View::Albums => t!("Albums"),
            View::Artists => t!("Artists"),
            View::Songs => t!("Songs"),
            View::Artist(name) | View::List(name) => name,
            View::Album(_, name, _) => name,
            View::YouTube => "YouTube",
            View::Folders => t!("Music folders"),
        }
    }

    /// The quiet words beside the title.
    pub fn subtitle(&self) -> String {
        if self.failed {
            return t!("This cannot be played").to_owned();
        }
        let query = self.query();
        match &self.view {
            View::YouTube if !self.tube_ready => t!("The package yt-dlp is missing").to_owned(),
            View::YouTube if self.tube.busy => t!("Searching …").to_owned(),
            View::YouTube if self.tube.failed => t!("YouTube does not answer").to_owned(),
            View::YouTube => t!("Sound only. Type a name, then Enter").to_owned(),
            _ if self.reading => t!("Reading the folders …").to_owned(),
            View::Albums | View::Artists | View::Songs if !query.is_empty() => {
                t!("Search for “{query}”", query = query)
            }
            View::Albums => t!("Newest first").to_owned(),
            View::List(_) => count_songs(self.shown.len()),
            _ => String::new(),
        }
    }

    /// Whether the song at `path` is the one that plays.
    pub fn plays(&self, song: &Song) -> bool {
        self.player.song().is_some_and(|s| s.path == song.path)
    }

    pub fn place_shown(&self, place: Place) -> bool {
        match (&self.view, place) {
            (View::Albums, Place::Albums)
            | (View::Artists | View::Artist(_), Place::Artists)
            | (View::Songs, Place::Songs)
            | (View::YouTube, Place::YouTube)
            | (View::Folders, Place::Folders) => true,
            (View::Album(..), Place::Albums) => !matches!(self.back, Some((View::Artist(_), _))),
            (View::Album(..), Place::Artists) => matches!(self.back, Some((View::Artist(_), _))),
            (View::List(name), Place::List(i)) => {
                self.lists.get(i).is_some_and(|l| l.name == *name)
            }
            _ => false,
        }
    }
}

pub fn count_songs(count: usize) -> String {
    if count == 1 {
        t!("1 song").to_owned()
    } else {
        t!("{count} songs", count = count)
    }
}

pub fn count_albums(count: usize) -> String {
    if count == 1 {
        t!("1 album").to_owned()
    } else {
        t!("{count} albums", count = count)
    }
}

/// "4:07", "1:02:30".
pub fn clock(seconds: u32) -> String {
    let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

fn line(song: &Arc<Song>, album: bool) -> Line {
    let t = &song.tags;
    let from = match (album && !t.album.is_empty(), t.artist.is_empty()) {
        (true, true) => t.album.clone(),
        (true, false) => format!("{} · {}", t.artist, t.album),
        _ => t.artist.clone(),
    };
    Line {
        song: Arc::clone(song),
        from,
        length: if t.seconds > 0 {
            clock(t.seconds)
        } else {
            String::new()
        },
    }
}

#[cfg(test)]
#[path = "app_tests.rs"]
mod tests;

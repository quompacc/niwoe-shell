//! What the collection keeps: the folders and the player's settings
//! (`~/.config/niwoe/music.toml`), the songs it knows and the lists
//! (`~/.local/share/niwoe/music`). Lists are `.m3u8` files other players
//! read as well.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use niwoe_sys::atomic_file::{write_atomic, MODE_PRIVATE};
use serde::{Deserialize, Serialize};

use crate::library::{is_address, Library, Song};
use crate::tags::Tags;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub folders: Vec<PathBuf>,
    pub volume: u8,
    pub shuffle: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            folders: vec![music_folder()],
            volume: 100,
            shuffle: false,
        }
    }
}

fn home() -> PathBuf {
    std::env::var_os("HOME").map_or_else(|| PathBuf::from("/"), PathBuf::from)
}

fn xdg(variable: &str, fallback: &str) -> PathBuf {
    std::env::var_os(variable)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home().join(fallback))
}

/// The user's music folder (`user-dirs.dirs`).
pub fn music_folder() -> PathBuf {
    let dirs = xdg("XDG_CONFIG_HOME", ".config").join("user-dirs.dirs");
    let text = std::fs::read_to_string(dirs).unwrap_or_default();
    let value = text.lines().find_map(|l| {
        let value = l.trim().strip_prefix("XDG_MUSIC_DIR=")?;
        Some(value.trim_matches('"').to_owned())
    });
    match value {
        Some(v) => match v.strip_prefix("$HOME/") {
            Some(rest) => home().join(rest),
            None => PathBuf::from(v),
        },
        None => home().join("Music"),
    }
}

fn settings_file() -> PathBuf {
    xdg("XDG_CONFIG_HOME", ".config").join("niwoe/music.toml")
}

fn data() -> PathBuf {
    xdg("XDG_DATA_HOME", ".local/share").join("niwoe/music")
}

pub fn covers() -> PathBuf {
    xdg("XDG_CACHE_HOME", ".cache").join("niwoe/music")
}

impl Settings {
    pub fn load() -> Settings {
        let text = std::fs::read_to_string(settings_file()).unwrap_or_default();
        let mut s: Settings = toml::from_str(&text).unwrap_or_else(|e| {
            tracing::warn!("music.toml: {e}");
            Settings::default()
        });
        s.volume = s.volume.min(100);
        s
    }

    pub fn save(&self) {
        let Ok(text) = toml::to_string(self) else {
            return;
        };
        if let Err(e) = write_atomic(&settings_file(), text.as_bytes(), MODE_PRIVATE) {
            tracing::warn!("music.toml: {e}");
        }
    }
}

/// The songs known from last time.
pub fn load_songs() -> Vec<Arc<Song>> {
    let Ok(text) = std::fs::read(data().join("songs.json")) else {
        return Vec::new();
    };
    serde_json::from_slice::<Vec<Song>>(&text)
        .inspect_err(|e| tracing::warn!("songs.json: {e}"))
        .unwrap_or_default()
        .into_iter()
        .map(Arc::new)
        .collect()
}

pub fn save_songs(songs: &[Arc<Song>]) {
    let plain: Vec<&Song> = songs.iter().map(Arc::as_ref).collect();
    let saved = serde_json::to_vec(&plain)
        .map_err(std::io::Error::other)
        .and_then(|text| write_atomic(&data().join("songs.json"), &text, MODE_PRIVATE));
    if let Err(e) = saved {
        tracing::warn!("songs.json: {e}");
    }
}

/// A list of songs the user put together.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct List {
    pub name: String,
    pub songs: Vec<Arc<Song>>,
}

/// The lists by name, without songs: [`fill`] finds those.
pub fn load_lists() -> Vec<List> {
    let mut lists: Vec<List> = std::fs::read_dir(data().join("lists"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "m3u8"))
        .filter_map(|e| {
            let text = std::fs::read_to_string(e.path()).ok()?;
            Some(List {
                name: e.path().file_stem()?.to_str()?.to_owned(),
                songs: parse(&text),
            })
        })
        .collect();
    lists.sort_by_cached_key(|l| crate::library::sort_key(&l.name));
    lists
}

/// Take the collection's songs in place of what the list's file says.
pub fn fill(lists: &mut [List], library: &Library) {
    let by_path: std::collections::HashMap<&Path, &Arc<Song>> = library
        .songs
        .iter()
        .map(|s| (s.path.as_path(), s))
        .collect();
    for song in lists.iter_mut().flat_map(|l| &mut l.songs) {
        if let Some(known) = by_path.get(song.path.as_path()) {
            *song = Arc::clone(known);
        }
    }
}

fn parse(text: &str) -> Vec<Arc<Song>> {
    let mut songs = Vec::new();
    let mut said: Option<(u32, String)> = None;
    for line in text.lines().map(str::trim) {
        if let Some(info) = line.strip_prefix("#EXTINF:") {
            let (seconds, name) = info.split_once(',').unwrap_or((info, ""));
            said = Some((seconds.trim().parse().unwrap_or(0), name.to_owned()));
        } else if !line.is_empty() && !line.starts_with('#') {
            let path = PathBuf::from(line);
            if !path.is_absolute() && !is_address(&path) {
                said = None;
                continue;
            }
            let (seconds, name) = said.take().unwrap_or_default();
            let (artist, title) = match name.split_once(" - ") {
                Some((artist, title)) => (artist.trim().to_owned(), title.trim().to_owned()),
                None => (String::new(), name.trim().to_owned()),
            };
            let title = if title.is_empty() {
                path.file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned()
            } else {
                title
            };
            songs.push(Arc::new(Song {
                path,
                tags: Tags {
                    title,
                    artist,
                    seconds,
                    ..Tags::default()
                },
                ..Song::default()
            }));
        }
    }
    songs
}

fn write(list: &List) -> String {
    let mut text = String::from("#EXTM3U\n");
    for s in &list.songs {
        let artist = s.tags.artist.replace(" - ", " – ");
        text.push_str(&format!(
            "#EXTINF:{},{} - {}\n{}\n",
            s.tags.seconds,
            artist,
            s.tags.title,
            s.path.display()
        ));
    }
    text
}

fn list_file(name: &str) -> PathBuf {
    data().join("lists").join(format!("{name}.m3u8"))
}

pub fn save_list(list: &List) {
    if let Err(e) = write_atomic(&list_file(&list.name), write(list).as_bytes(), MODE_PRIVATE) {
        tracing::warn!("list: {e}");
    }
}

pub fn remove_list(name: &str) {
    if let Err(e) = std::fs::remove_file(list_file(name)) {
        tracing::warn!("list: {e}");
    }
}

/// `name` as a list can be called: it becomes a file's name.
pub fn list_name(name: &str) -> Option<String> {
    let name: String = name
        .trim()
        .trim_start_matches('.')
        .chars()
        .filter(|c| !c.is_control())
        .map(|c| if c == '/' { '-' } else { c })
        .take(60)
        .collect();
    (!name.is_empty()).then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_survives_its_file() {
        let song = |path: &str, artist: &str| {
            Arc::new(Song {
                path: path.into(),
                tags: Tags {
                    title: "Lied - Teil 2".into(),
                    artist: artist.into(),
                    seconds: 61,
                    ..Tags::default()
                },
                ..Song::default()
            })
        };
        let list = List {
            name: "Nacht".into(),
            songs: vec![
                song("/m/ä b.mp3", "Ida"),
                song("https://www.youtube.com/watch?v=x", ""),
            ],
        };
        assert_eq!(parse(&write(&list)), list.songs);
    }

    #[test]
    fn a_foreign_list_only_names_files_and_https() {
        let songs = parse("a.mp3\nhttp://x/y\n/m/Lied.mp3\n#x\nhttps://a/b\nfile:///etc/x\n");
        let paths: Vec<_> = songs.iter().map(|s| s.path.to_str().unwrap()).collect();
        assert_eq!(paths, ["/m/Lied.mp3", "https://a/b"]);
        assert_eq!(songs[0].tags.title, "Lied");
    }

    #[test]
    fn a_name_cannot_leave_the_folder() {
        assert_eq!(list_name(" ../x ").as_deref(), Some("-x"));
        assert_eq!(list_name("AC/DC").as_deref(), Some("AC-DC"));
        assert_eq!(list_name(" . "), None);
    }
}

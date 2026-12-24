//! The collection: every song of the user's folders, sorted into albums and
//! artists, and the search over all of it.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::tags::Tags;

/// One song: a file of the collection, or a stream.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Song {
    /// The file, or the address of a stream.
    pub path: PathBuf,
    #[serde(flatten)]
    pub tags: Tags,
    /// When the file changed last, and its size: unchanged ones are not
    /// read again.
    pub changed: u64,
    pub size: u64,
    /// When the collection first saw it.
    pub added: u64,
}

impl Song {
    pub fn is_stream(&self) -> bool {
        is_address(&self.path)
    }

    /// Who the album is filed under.
    pub fn album_artist(&self) -> &str {
        if self.tags.album_artist.is_empty() {
            &self.tags.artist
        } else {
            &self.tags.album_artist
        }
    }
}

pub fn is_address(path: &Path) -> bool {
    path.to_str().is_some_and(|p| p.starts_with("https://"))
}

#[derive(Debug, Clone, PartialEq)]
pub struct Album {
    pub name: String,
    pub artist: String,
    pub year: u16,
    pub added: u64,
    /// Places in [`Library::songs`], in playing order.
    pub songs: Vec<usize>,
    /// The folder of its first song: covers go by it.
    pub folder: PathBuf,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Artist {
    pub name: String,
    /// Places in [`Library::albums`].
    pub albums: Vec<usize>,
}

#[derive(Debug, Default)]
pub struct Library {
    pub songs: Vec<Arc<Song>>,
    /// The newest first.
    pub albums: Vec<Album>,
    /// By name.
    pub artists: Vec<Artist>,
    /// All songs by title.
    pub by_title: Vec<usize>,
    /// What the search looks through, per song: lower case.
    words: Vec<String>,
}

/// Compare names as people sort them: without case, and "Ä" beside "A".
pub fn sort_key(name: &str) -> String {
    let mut key = String::with_capacity(name.len());
    for c in name.chars().flat_map(char::to_lowercase) {
        match c {
            'ä' | 'à' | 'á' | 'â' | 'ã' | 'å' => key.push('a'),
            'ö' | 'ò' | 'ó' | 'ô' | 'õ' | 'ø' => key.push('o'),
            'ü' | 'ù' | 'ú' | 'û' => key.push('u'),
            'è' | 'é' | 'ê' | 'ë' => key.push('e'),
            'ì' | 'í' | 'î' | 'ï' => key.push('i'),
            'ß' => key.push_str("ss"),
            'ç' => key.push('c'),
            'ñ' => key.push('n'),
            c => key.push(c),
        }
    }
    key
}

impl Library {
    pub fn new(songs: Vec<Arc<Song>>) -> Library {
        let mut by_album: HashMap<(String, String), Vec<usize>> = HashMap::new();
        for (i, song) in songs.iter().enumerate() {
            // Without an album artist the songs of one folder belong
            // together, whoever sings them.
            let who = if song.tags.album_artist.is_empty() {
                song.path
                    .parent()
                    .unwrap_or(Path::new(""))
                    .to_string_lossy()
                    .into_owned()
            } else {
                sort_key(&song.tags.album_artist)
            };
            let key = (who, sort_key(&song.tags.album));
            by_album.entry(key).or_default().push(i);
        }
        let mut albums: Vec<Album> = by_album
            .into_values()
            .map(|mut list| {
                list.sort_by_key(|&i| {
                    let s = &songs[i];
                    (s.tags.disc, s.tags.number, s.path.clone())
                });
                album(&songs, list)
            })
            .collect();
        albums.sort_by_cached_key(|a| (std::cmp::Reverse(a.added), sort_key(&a.name)));

        let mut by_artist: HashMap<String, Artist> = HashMap::new();
        for (i, a) in albums.iter().enumerate() {
            let entry = by_artist.entry(sort_key(&a.artist));
            let artist = entry.or_insert_with(|| Artist {
                name: a.artist.clone(),
                albums: Vec::new(),
            });
            artist.albums.push(i);
        }
        let mut artists: Vec<Artist> = by_artist.into_values().collect();
        artists.sort_by_cached_key(|a| sort_key(&a.name));
        for artist in &mut artists {
            artist
                .albums
                .sort_by_key(|&i| std::cmp::Reverse(albums[i].year));
        }

        let mut by_title: Vec<usize> = (0..songs.len()).collect();
        by_title.sort_by_cached_key(|&i| sort_key(&songs[i].tags.title));
        let words = songs
            .iter()
            .map(|s| {
                let t = &s.tags;
                sort_key(&format!(
                    "{}\n{}\n{}\n{}",
                    t.title, t.artist, t.album, t.album_artist
                ))
            })
            .collect();
        Library {
            songs,
            albums,
            artists,
            by_title,
            words,
        }
    }

    /// The songs with every word of `query`, by title.
    pub fn find(&self, query: &str) -> Vec<usize> {
        let query = sort_key(query);
        let words: Vec<&str> = query.split_whitespace().collect();
        let fits = |&i: &usize| words.iter().all(|w| self.words[i].contains(w));
        self.by_title.iter().copied().filter(fits).collect()
    }

    /// The albums with every word of `query` in their name or artist.
    pub fn find_albums(&self, query: &str) -> Vec<usize> {
        let query = sort_key(query);
        let fits = |a: &Album| {
            let text = sort_key(&format!("{}\n{}", a.name, a.artist));
            query.split_whitespace().all(|w| text.contains(w))
        };
        (0..self.albums.len())
            .filter(|&i| fits(&self.albums[i]))
            .collect()
    }

    pub fn find_artists(&self, query: &str) -> Vec<usize> {
        let query = sort_key(query);
        (0..self.artists.len())
            .filter(|&i| {
                let name = sort_key(&self.artists[i].name);
                query.split_whitespace().all(|w| name.contains(w))
            })
            .collect()
    }

    pub fn album_of(&self, path: &Path) -> Option<usize> {
        self.albums
            .iter()
            .position(|a| a.songs.iter().any(|&i| self.songs[i].path == path))
    }
}

fn album(songs: &[Arc<Song>], list: Vec<usize>) -> Album {
    let first = &songs[list[0]];
    let one_artist = list
        .iter()
        .all(|&i| songs[i].album_artist() == first.album_artist());
    Album {
        name: first.tags.album.clone(),
        artist: if one_artist {
            first.album_artist().to_owned()
        } else {
            niwoe_i18n::t!("Various artists").to_owned()
        },
        year: list.iter().map(|&i| songs[i].tags.year).max().unwrap_or(0),
        added: list.iter().map(|&i| songs[i].added).min().unwrap_or(0),
        folder: first.path.parent().unwrap_or(Path::new("")).to_owned(),
        songs: list,
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn song(path: &str, title: &str, artist: &str, album: &str, number: u32) -> Arc<Song> {
        Arc::new(Song {
            path: path.into(),
            tags: Tags {
                title: title.into(),
                artist: artist.into(),
                album: album.into(),
                number,
                year: 2020,
                seconds: 200 + number,
                ..Tags::default()
            },
            added: 10,
            ..Song::default()
        })
    }

    #[test]
    fn songs_become_albums_in_their_order() {
        let l = Library::new(vec![
            song("/m/a/2.mp3", "Zwei", "Ida Falk", "Berge", 2),
            song("/m/a/1.mp3", "Eins", "Ida Falk", "Berge", 1),
            song("/m/b/1.mp3", "Drei", "Ärzte", "Berge", 1),
        ]);
        assert_eq!(l.albums.len(), 2, "same name, two folders");
        let ida = l.albums.iter().find(|a| a.artist == "Ida Falk").unwrap();
        assert_eq!(ida.songs, [1, 0]);
        let names: Vec<&str> = l.artists.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["Ärzte", "Ida Falk"], "Ä sorts beside A");
        assert_eq!(l.by_title, [2, 1, 0]);
    }

    #[test]
    fn a_sampler_is_one_album() {
        let l = Library::new(vec![
            song("/m/s/1.mp3", "A", "Eine", "Sampler", 1),
            song("/m/s/2.mp3", "B", "Andere", "Sampler", 2),
        ]);
        assert_eq!(l.albums.len(), 1);
        assert_eq!(l.albums[0].artist, "Verschiedene Künstler");
    }

    #[test]
    fn an_album_on_two_discs_stays_one() {
        let disc = |path: &str, disc| {
            let mut s = (*song(path, "T", "Ida", "Live", 1)).clone();
            s.tags.album_artist = "Ida".into();
            s.tags.disc = disc;
            Arc::new(s)
        };
        let l = Library::new(vec![disc("/m/CD2/1.mp3", 2), disc("/m/CD1/1.mp3", 1)]);
        assert_eq!(l.albums.len(), 1);
        assert_eq!(l.albums[0].songs, [1, 0]);
    }

    #[test]
    fn the_search_takes_every_word_from_anywhere() {
        let l = Library::new(vec![
            song("/m/a/1.mp3", "Nachtzug", "Ida Falk", "Hinter den Bergen", 1),
            song("/m/a/2.mp3", "Übermut", "Ida Falk", "Hinter den Bergen", 2),
        ]);
        assert_eq!(l.find("falk nacht"), [0]);
        assert_eq!(l.find("ubermut"), [1]);
        assert_eq!(l.find("").len(), 2);
        assert_eq!(l.find_albums("berg ida"), [0]);
        assert!(l.find_artists("nachtzug").is_empty());
    }
}

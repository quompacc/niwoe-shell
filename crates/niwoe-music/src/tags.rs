//! What a music file says about itself: title, artist, album, cover.

use std::path::Path;

use lofty::config::{ParseOptions, ParsingMode};
use lofty::file::{AudioFile, FileType, TaggedFileExt};
use lofty::picture::PictureType;
use lofty::probe::Probe;
use lofty::tag::{Accessor, ItemKey};
use serde::{Deserialize, Serialize};

/// File names the collection reads.
const ENDINGS: &[&str] = &[
    "aac", "aif", "aiff", "ape", "flac", "m4a", "m4b", "mp3", "mpc", "oga", "ogg", "opus", "wav",
    "wma", "wv",
];

/// Pictures beside the songs, in the order they are taken.
pub const COVER_FILES: &[&str] = &["cover", "folder", "front", "album"];

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tags {
    pub title: String,
    pub artist: String,
    pub album: String,
    /// Who the album is filed under; empty when the file does not say.
    pub album_artist: String,
    pub year: u16,
    pub disc: u32,
    pub number: u32,
    pub seconds: u32,
}

pub fn is_music(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| ENDINGS.contains(&e.to_ascii_lowercase().as_str()))
}

fn open(path: &Path, covers: bool) -> Option<lofty::file::TaggedFile> {
    let mut options = ParseOptions::new();
    options
        .parsing_mode(ParsingMode::Relaxed)
        .read_cover_art(covers);
    let probe = Probe::open(path).ok()?.options(options);
    // A wrong ending is common; the content decides.
    let probe = probe.guess_file_type().ok()?;
    probe.read().ok()
}

/// The file's tags. One that says nothing goes by its names: the folder is
/// the album, the folder above it the artist.
pub fn read(path: &Path) -> Tags {
    let mut tags = Tags::default();
    if let Some(file) = open(path, false) {
        tags.seconds = file.properties().duration().as_secs_f64().round() as u32;
        if let Some(tag) = file.primary_tag().or_else(|| file.first_tag()) {
            let clean = |s: &str| {
                let words = s.split(|c: char| c.is_control() || c.is_whitespace());
                words
                    .filter(|w| !w.is_empty())
                    .collect::<Vec<_>>()
                    .join(" ")
            };
            tags.title = clean(&tag.title().unwrap_or_default());
            tags.artist = clean(&tag.artist().unwrap_or_default());
            tags.album = clean(&tag.album().unwrap_or_default());
            tags.album_artist = clean(tag.get_string(ItemKey::AlbumArtist).unwrap_or_default());
            tags.year = tag.date().map_or(0, |d| d.year);
            tags.disc = tag.disk().unwrap_or(0);
            tags.number = tag.track().unwrap_or(0);
        }
    }
    let name = |p: Option<&Path>| {
        p.and_then(Path::file_name)
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    };
    if tags.title.is_empty() {
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        let (number, title) = split_number(&stem);
        tags.title = title.to_owned();
        if tags.number == 0 {
            tags.number = number;
        }
    }
    if tags.album.is_empty() {
        tags.album = name(path.parent());
        if tags.artist.is_empty() {
            tags.artist = name(path.parent().and_then(Path::parent));
        }
    }
    tags
}

/// "03 - Lied" is the third song "Lied".
fn split_number(stem: &str) -> (u32, &str) {
    let digits = stem.bytes().take_while(u8::is_ascii_digit).count();
    let rest = stem[digits..].trim_start_matches([' ', '.', '-', '_']);
    if digits == 0 || digits > 3 || rest.is_empty() || rest.len() == stem.len() - digits {
        return (0, stem);
    }
    (stem[..digits].parse().unwrap_or(0), rest)
}

/// The kind of file, as the album page names it.
pub fn format(path: &Path) -> &'static str {
    match FileType::from_path(path) {
        Some(FileType::Flac) => "FLAC",
        Some(FileType::Mpeg) => "MP3",
        Some(FileType::Mp4 | FileType::Aac) => "AAC",
        Some(FileType::Opus) => "Opus",
        Some(FileType::Vorbis) => "Ogg",
        Some(FileType::Wav) => "WAV",
        Some(FileType::Aiff) => "AIFF",
        Some(FileType::Ape) => "APE",
        Some(FileType::WavPack) => "WavPack",
        _ => "",
    }
}

/// The cover inside the file: the front, else the first picture.
pub fn cover(path: &Path) -> Option<Vec<u8>> {
    let file = open(path, true)?;
    let pictures = || file.tags().iter().flat_map(|t| t.pictures());
    pictures()
        .find(|p| p.pic_type() == PictureType::CoverFront)
        .or_else(|| pictures().next())
        .map(|p| p.data().to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_gives_number_and_title() {
        assert_eq!(split_number("03 - Nachtzug"), (3, "Nachtzug"));
        assert_eq!(split_number("12. Lied"), (12, "Lied"));
        assert_eq!(split_number("99Luftballons"), (0, "99Luftballons"));
        assert_eq!(split_number("1999 - Party"), (0, "1999 - Party"));
        assert_eq!(split_number("7"), (0, "7"));
    }

    #[test]
    fn a_file_without_tags_goes_by_its_folders() {
        let tags = read(Path::new("/m/Ida Falk/Hinter den Bergen/02 Nachtzug.mp3"));
        assert_eq!(tags.title, "Nachtzug");
        assert_eq!(tags.album, "Hinter den Bergen");
        assert_eq!(tags.artist, "Ida Falk");
        assert_eq!(tags.number, 2);
    }

    #[test]
    fn only_music_counts() {
        assert!(is_music(Path::new("a/B.FLAC")));
        assert!(!is_music(Path::new("a/cover.jpg")));
        assert!(!is_music(Path::new("a/mp3")));
    }
}

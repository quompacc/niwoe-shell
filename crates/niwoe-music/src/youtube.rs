//! Music from YouTube, sound only: yt-dlp searches, and mpv has it find the
//! stream when a song plays. Nothing is kept but names and addresses.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;

use serde_json::Value;
use smithay_client_toolkit::reexports::calloop::channel;

use crate::library::Song;
use crate::tags::Tags;

const HITS: u32 = 30;
const WATCH: &str = "https://www.youtube.com/watch?v=";

/// The answer to the search with this number.
pub struct Answer {
    pub number: u32,
    pub songs: Result<Vec<Arc<Song>>, String>,
}

pub fn available() -> bool {
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path).any(|dir| dir.join("yt-dlp").is_file())
}

/// Search on a thread of its own.
pub fn search(query: &str, number: u32, out: channel::Sender<Answer>) {
    let query = format!("ytsearch{HITS}:{query}");
    let spawned = std::thread::Builder::new()
        .name("youtube".into())
        .spawn(move || {
            let songs = ask(&query);
            if let Err(e) = &songs {
                tracing::warn!("yt-dlp: {e}");
            }
            let _ = out.send(Answer { number, songs });
        });
    if let Err(e) = spawned {
        tracing::warn!("thread: {e}");
    }
}

fn ask(query: &str) -> Result<Vec<Arc<Song>>, String> {
    let out = Command::new("timeout")
        .args(["40", "yt-dlp", "--ignore-config", "--no-warnings"])
        .args(["--flat-playlist", "--dump-single-json", "--", query])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        let text = String::from_utf8_lossy(&out.stderr);
        return Err(text.lines().last().unwrap_or("no answer").to_owned());
    }
    let answer = serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())?;
    Ok(read(&answer))
}

fn read(answer: &Value) -> Vec<Arc<Song>> {
    let entries = answer["entries"].as_array().map_or(&[][..], Vec::as_slice);
    entries
        .iter()
        .filter_map(|e| {
            let id = e["id"].as_str().filter(|id| is_id(id))?;
            // Without a length it is a live broadcast.
            let seconds = e["duration"].as_f64()? as u32;
            let clean = |v: &Value| -> String {
                let text = v.as_str().unwrap_or_default();
                text.chars().filter(|c| !c.is_control()).collect()
            };
            let mut artist = clean(&e["channel"]);
            // YouTube's own music channels are called so.
            if let Some(name) = artist.strip_suffix(" - Topic") {
                artist = name.to_owned();
            }
            Some(Arc::new(Song {
                path: PathBuf::from(format!("{WATCH}{id}")),
                tags: Tags {
                    title: clean(&e["title"]),
                    artist,
                    seconds,
                    ..Tags::default()
                },
                ..Song::default()
            }))
        })
        .collect()
}

fn is_id(id: &str) -> bool {
    id.len() == 11
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
}

/// The address of the picture of the song at `path`.
pub fn picture(path: &Path) -> Option<String> {
    let id = path.to_str()?.strip_prefix(WATCH).filter(|id| is_id(id))?;
    Some(format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn hits_become_songs() {
        let songs = read(&json!({"entries": [
            {"id": "abcdefghi-_", "title": "Nachtzug", "duration": 211.0, "channel": "Ida Falk - Topic"},
            {"id": "abcdefghijk", "title": "Live", "duration": null, "channel": "x"},
            {"id": "../../etc/x", "title": "Falsch", "duration": 3.0},
        ]}));
        assert_eq!(songs.len(), 1);
        assert_eq!(songs[0].tags.artist, "Ida Falk");
        assert!(songs[0].is_stream());
        assert_eq!(
            picture(&songs[0].path).unwrap(),
            "https://i.ytimg.com/vi/abcdefghi-_/mqdefault.jpg"
        );
        assert_eq!(picture(Path::new("https://example.org/watch?v=x")), None);
    }
}

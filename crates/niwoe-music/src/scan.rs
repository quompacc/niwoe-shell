//! Reading the folders, on a thread of its own. Files that did not change
//! are not opened again. A folder that cannot be reached (the NAS is off)
//! keeps its songs: they show, and play once it is back.

use std::collections::{HashMap, HashSet};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant, UNIX_EPOCH};

use smithay_client_toolkit::reexports::calloop::channel;

use crate::library::{Library, Song};
use crate::{store, tags};

/// While a large folder is read for the first time, what was found so far
/// shows this often.
const SHOW_EVERY: Duration = Duration::from_secs(2);

pub enum Found {
    /// The collection as it is now; the folders that could not be reached.
    Library(Library, Vec<PathBuf>),
    /// The folders were read.
    Done,
}

pub struct Scanner(Sender<Vec<PathBuf>>);

impl Scanner {
    pub fn spawn(out: channel::Sender<Found>) -> std::io::Result<Scanner> {
        let (send, jobs) = mpsc::channel();
        std::thread::Builder::new()
            .name("music-scan".into())
            .spawn(move || work(&jobs, &out))?;
        Ok(Scanner(send))
    }

    pub fn read(&self, folders: &[PathBuf]) {
        let _ = self.0.send(folders.to_vec());
    }
}

fn work(jobs: &Receiver<Vec<PathBuf>>, out: &channel::Sender<Found>) {
    let mut songs = store::load_songs();
    let _ = out.send(Found::Library(Library::new(songs.clone()), Vec::new()));
    while let Ok(mut folders) = jobs.recv() {
        // Only the newest wish counts.
        while let Ok(newer) = jobs.try_recv() {
            folders = newer;
        }
        let mut last = Instant::now();
        let (new, away) = read(&folders, &songs, |so_far| {
            if last.elapsed() > SHOW_EVERY {
                last = Instant::now();
                let _ = out.send(Found::Library(Library::new(so_far.to_vec()), Vec::new()));
            }
        });
        if new != songs {
            store::save_songs(&new);
        }
        songs = new;
        let library = Library::new(songs.clone());
        if out.send(Found::Library(library, away)).is_err() || out.send(Found::Done).is_err() {
            return;
        }
    }
}

type Songs = Vec<Arc<Song>>;

fn read(folders: &[PathBuf], old: &Songs, mut show: impl FnMut(&Songs)) -> (Songs, Vec<PathBuf>) {
    let known: HashMap<&Path, &Arc<Song>> = old.iter().map(|s| (s.path.as_path(), s)).collect();
    let now = UNIX_EPOCH.elapsed().map_or(0, |d| d.as_secs());
    let (mut songs, mut away) = (Songs::new(), Vec::new());
    let mut seen = HashSet::new();
    for folder in folders {
        niwoe_backup::places::reopen(folder);
        let had = || old.iter().filter(|s| s.path.starts_with(folder));
        let mut files = Vec::new();
        let walked = walk(folder, &mut files, &mut HashSet::new());
        // An empty mount point is a drive that is not there.
        let empty = files.is_empty() && had().next().is_some() && *folder != store::music_folder();
        if walked.is_err() || empty {
            away.push(folder.clone());
            songs.extend(had().filter(|s| seen.insert(s.path.clone())).cloned());
            continue;
        }
        files.sort();
        for (path, changed, size) in files {
            if !seen.insert(path.clone()) {
                continue;
            }
            let before = known.get(path.as_path());
            if let Some(same) = before.filter(|s| (s.changed, s.size) == (changed, size)) {
                songs.push(Arc::clone(same));
                continue;
            }
            songs.push(Arc::new(Song {
                tags: tags::read(&path),
                path,
                changed,
                size,
                // Retagging does not make a song new.
                added: before.map_or(now, |s| s.added),
            }));
            show(&songs);
        }
    }
    (songs, away)
}

/// The music below `dir`. An error means it could not be reached; what may
/// not be read is left out.
fn walk(
    dir: &Path,
    files: &mut Vec<(PathBuf, u64, u64)>,
    seen: &mut HashSet<(u64, u64)>,
) -> std::io::Result<()> {
    use std::io::ErrorKind::{NotFound, PermissionDenied};
    let top = seen.is_empty();
    let about = std::fs::metadata(dir)?;
    // A link to a folder above would lead in circles.
    if !seen.insert((about.dev(), about.ino())) {
        return Ok(());
    }
    let entries = match std::fs::read_dir(dir) {
        Err(e) if !top && matches!(e.kind(), NotFound | PermissionDenied) => return Ok(()),
        entries => entries?,
    };
    for entry in entries {
        let path = entry?.path();
        let hidden = path
            .file_name()
            .is_some_and(|n| n.as_encoded_bytes().starts_with(b"."));
        // Names that are no text cannot be kept in lists.
        if hidden || path.to_str().is_none() {
            continue;
        }
        let about = match std::fs::metadata(&path) {
            Err(e) if matches!(e.kind(), NotFound | PermissionDenied) => continue,
            about => about?,
        };
        if about.is_dir() {
            walk(&path, files, seen)?;
        } else if about.is_file() && tags::is_music(&path) {
            let changed = u64::try_from(about.mtime()).unwrap_or(0);
            files.push((path, changed, about.len()));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("niwoe-music-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Ida/Berge")).unwrap();
        dir
    }

    #[test]
    fn only_changed_files_are_read_again_and_gone_ones_leave() {
        let dir = folder("scan");
        let file = |name: &str| dir.join("Ida/Berge").join(name);
        std::fs::write(file("01 Eins.mp3"), "x").unwrap();
        std::fs::write(file("02 Zwei.mp3"), "x").unwrap();
        std::fs::write(file("cover.jpg"), "x").unwrap();
        std::os::unix::fs::symlink(&dir, file("Kreis")).unwrap();
        let folders = [dir.clone()];
        let (first, away) = read(&folders, &Songs::new(), |_| {});
        assert!(away.is_empty());
        let titles: Vec<&str> = first.iter().map(|s| s.tags.title.as_str()).collect();
        assert_eq!(titles, ["Eins", "Zwei"]);

        std::fs::remove_file(file("01 Eins.mp3")).unwrap();
        std::fs::write(file("02 Zwei.mp3"), "xyz").unwrap();
        std::fs::write(file("03 Drei.mp3"), "x").unwrap();
        let mut read_again = 0;
        let (second, _) = read(&folders, &first, |_| read_again += 1);
        assert_eq!((second.len(), read_again), (2, 2));
        let (third, _) = read(&folders, &second, |_| panic!("nothing changed"));
        assert_eq!(third, second);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_folder_out_of_reach_keeps_its_songs() {
        let dir = folder("away");
        std::fs::write(dir.join("Ida/Berge/01 Eins.mp3"), "x").unwrap();
        let folders = [dir.clone()];
        let (songs, _) = read(&folders, &Songs::new(), |_| {});
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(
            read(&folders, &songs, |_| {}),
            (songs.clone(), vec![dir.clone()])
        );
        // The mount point is there, the drive is not.
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(
            read(&folders, &songs, |_| {}),
            (songs.clone(), vec![dir.clone()])
        );
        // Taken off the list: its songs go.
        assert!(read(&[], &songs, |_| {}).0.is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

//! Covers: beside the songs, inside them, or a stream's picture. Decoded on
//! a thread of its own, kept small on disk and few in memory.

use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;

use image::imageops::FilterType;
use image::{DynamicImage, ImageReader, Limits};
use smithay_client_toolkit::reexports::calloop::channel;
use tiny_skia::Pixmap;

use crate::library::Song;
use crate::{store, tags};

/// The side of a cover kept on disk.
const KEPT: u32 = 512;
/// Covers held in memory, and at least those the window shows.
const MOST: usize = 120;
/// Larger files are not covers.
const MAX_BYTES: u64 = 32 << 20;
const MAX_SIDE: u32 = 12_000;

/// Which cover: the song it is taken from.
pub type Key = PathBuf;

struct Job {
    song: Arc<Song>,
    side: u32,
}

pub struct Ready {
    key: Key,
    side: u32,
    image: Option<Arc<Pixmap>>,
}

/// A cover, or that there is none, and the last picture with it.
type Held = (Option<Arc<Pixmap>>, u64);

pub struct Covers {
    jobs: Sender<Job>,
    ready: HashMap<(Key, u32), Held>,
    asked: HashSet<(Key, u32)>,
    clock: u64,
}

impl Covers {
    pub fn spawn(out: channel::Sender<Ready>) -> std::io::Result<Covers> {
        let (jobs, work) = mpsc::channel();
        std::thread::Builder::new()
            .name("music-covers".into())
            .spawn(move || run(&work, &out))?;
        Ok(Covers {
            jobs,
            ready: HashMap::new(),
            asked: HashSet::new(),
            clock: 0,
        })
    }

    /// A new picture is drawn.
    pub fn begin(&mut self) {
        self.clock += 1;
    }

    /// The cover of `song` with `side` pixels. `None` while it is read, or
    /// when there is none.
    pub fn get(&mut self, song: &Arc<Song>, side: u32) -> Option<Arc<Pixmap>> {
        let key = (song.path.clone(), side);
        if let Some((image, used)) = self.ready.get_mut(&key) {
            *used = self.clock;
            return image.clone();
        }
        if self.asked.insert(key) {
            let _ = self.jobs.send(Job {
                song: Arc::clone(song),
                side,
            });
        }
        None
    }

    /// Whether something new can be drawn.
    pub fn take(&mut self, ready: Ready) -> bool {
        let key = (ready.key, ready.side);
        self.asked.remove(&key);
        let new = ready.image.is_some();
        self.ready.insert(key, (ready.image, self.clock));
        if self.ready.len() > MOST {
            // Those of the last picture stay, however many: they would only
            // be read again.
            let old = self.ready.iter().filter(|(_, held)| held.1 < self.clock);
            let oldest = old.min_by_key(|(_, held)| held.1);
            if let Some(key) = oldest.map(|(key, _)| key.clone()) {
                self.ready.remove(&key);
            }
        }
        new
    }

    /// The songs were read again: a missing cover may be there now.
    pub fn forget_missing(&mut self) {
        self.ready.retain(|_, (image, _)| image.is_some());
    }
}

fn run(jobs: &Receiver<Job>, out: &channel::Sender<Ready>) {
    while let Ok(job) = jobs.recv() {
        let image = load(&job.song).and_then(|i| pixmap(&i, job.side));
        let ready = Ready {
            key: job.song.path.clone(),
            side: job.side,
            image: image.map(Arc::new),
        };
        if out.send(ready).is_err() {
            return;
        }
    }
}

/// The cover at [`KEPT`], from the cache or its source.
fn load(song: &Song) -> Option<DynamicImage> {
    let mut hash = DefaultHasher::new();
    (&song.path, song.changed, song.size).hash(&mut hash);
    let kept = store::covers().join(format!("{:016x}.jpg", hash.finish()));
    if let Some(image) = std::fs::read(&kept).ok().and_then(|b| decode(&b)) {
        return Some(image);
    }
    let bytes = if song.is_stream() {
        download(&crate::youtube::picture(&song.path)?)?
    } else {
        beside(&song.path).or_else(|| tags::cover(&song.path))?
    };
    let small = square(&decode(&bytes)?);
    let mut jpeg = Vec::new();
    let written = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 90)
        .encode_image(&small.to_rgb8());
    if written.is_ok() {
        let _ = std::fs::create_dir_all(store::covers());
        let _ = niwoe_sys::atomic_file::write_atomic(
            &kept,
            &jpeg,
            niwoe_sys::atomic_file::MODE_PRIVATE,
        );
    }
    Some(small)
}

/// `cover.jpg` and its like in the song's folder.
fn beside(song: &Path) -> Option<Vec<u8>> {
    let mut best: Option<(usize, PathBuf)> = None;
    for entry in std::fs::read_dir(song.parent()?).ok()?.flatten() {
        let path = entry.path();
        let ending = path.extension().and_then(|e| e.to_str());
        let picture = ending.is_some_and(|e| {
            ["jpg", "jpeg", "png", "webp"].contains(&e.to_ascii_lowercase().as_str())
        });
        let stem = path.file_stem().and_then(|s| s.to_str());
        let Some(stem) = stem.filter(|_| picture).map(str::to_ascii_lowercase) else {
            continue;
        };
        let rank = tags::COVER_FILES.iter().position(|name| *name == stem);
        if let Some(rank) = rank.filter(|r| best.as_ref().is_none_or(|(b, _)| r < b)) {
            best = Some((rank, path));
        }
    }
    let (_, path) = best?;
    niwoe_sys::regular::read(&path, MAX_BYTES)
}

/// A stream's picture; only with curl, only over TLS, only up to a size.
fn download(address: &str) -> Option<Vec<u8>> {
    let out = Command::new("curl")
        .args(["-q", "-fsS", "--proto", "=https", "--max-time", "15"])
        .args(["--max-filesize", "4194304", "--", address])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    out.status.success().then_some(out.stdout)
}

fn decode(bytes: &[u8]) -> Option<DynamicImage> {
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    reader.limits(limits);
    reader.decode().ok()
}

/// The middle of the picture, at most [`KEPT`] wide.
fn square(image: &DynamicImage) -> DynamicImage {
    let side = image.width().min(image.height());
    let (x, y) = ((image.width() - side) / 2, (image.height() - side) / 2);
    let cut = image.crop_imm(x, y, side, side);
    if side > KEPT {
        cut.resize_exact(KEPT, KEPT, FilterType::Lanczos3)
    } else {
        cut
    }
}

fn pixmap(image: &DynamicImage, side: u32) -> Option<Pixmap> {
    if side == 0 || side > 2 * KEPT {
        return None;
    }
    let filter = if side < image.width() {
        FilterType::Lanczos3
    } else {
        FilterType::CatmullRom
    };
    let scaled = image.resize_exact(side, side, filter).to_rgb8();
    let mut out = Pixmap::new(side, side)?;
    let pixels = out.data_mut().as_chunks_mut::<4>().0;
    for (to, from) in pixels.iter_mut().zip(scaled.pixels()) {
        *to = [from[0], from[1], from[2], 255];
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cover_is_the_middle_square() {
        let mut wide = image::RgbImage::new(300, 100);
        for (x, _, px) in wide.enumerate_pixels_mut() {
            *px = image::Rgb(if (100..200).contains(&x) {
                [250, 0, 0]
            } else {
                [0, 0, 250]
            });
        }
        let cover = square(&DynamicImage::ImageRgb8(wide));
        assert_eq!((cover.width(), cover.height()), (100, 100));
        let map = pixmap(&cover, 40).unwrap();
        let corner = map.pixel(1, 1).unwrap();
        assert!(corner.red() > 200 && corner.blue() < 50);
    }

    #[test]
    fn the_file_named_cover_comes_first() {
        let dir = std::env::temp_dir().join(format!("niwoe-cover-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["Front.PNG", "Folder.jpg", "back.jpg", "folder.txt"] {
            std::fs::write(dir.join(name), name).unwrap();
        }
        assert_eq!(beside(&dir.join("1.mp3")).unwrap(), b"Folder.jpg");
        std::fs::write(dir.join("Cover.jpeg"), "c").unwrap();
        assert_eq!(beside(&dir.join("1.mp3")).unwrap(), b"c");
        std::fs::remove_dir_all(&dir).unwrap();
    }
    #[test]
    fn a_pipe_named_like_a_cover_holds_nothing_up() {
        let dir = niwoe_sys::scrap::Scrap::new("cover-pipe");
        std::fs::create_dir_all(&dir).unwrap();
        let made = Command::new("mkfifo").arg(dir.join("cover.jpg")).status();
        assert!(made.unwrap().success());
        assert_eq!(beside(&dir.join("1.mp3")), None);
    }

    #[test]
    fn what_is_in_sight_is_kept_however_much_it_is() {
        let (out, _in) = channel::channel();
        let mut covers = Covers::spawn(out).unwrap();
        let ready = |n: usize| Ready {
            key: PathBuf::from(format!("/m/{n}")),
            side: 8,
            image: None,
        };
        covers.begin();
        for n in 0..MOST + 40 {
            covers.take(ready(n));
        }
        assert_eq!(covers.ready.len(), MOST + 40);
        // Another picture: those of the last one may go, one for each new.
        covers.begin();
        for n in 1000..1010 {
            covers.take(ready(n));
        }
        assert_eq!(covers.ready.len(), MOST + 40);
        assert!((0..10).all(|n| covers
            .ready
            .contains_key(&(format!("/m/{}", 1000 + n).into(), 8))));
    }
}

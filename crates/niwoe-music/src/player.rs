//! Playing: mpv as a process of its own, spoken to over a pair of sockets
//! only the two of them hold. It ends with this program. The queue is
//! mpv's playlist, so media keys (mpv-mpris) move through it too.

use std::io::{BufRead, BufReader, Write};
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::sync::Arc;
use std::time::Instant;

use serde_json::{json, Value};
use smithay_client_toolkit::reexports::calloop::channel;

use crate::library::Song;

/// Media keys and the shell see the player through this one.
const MPRIS: &str = "/usr/lib/mpv-mpris/mpris.so";
/// So many songs in a row that cannot be played: the folder is gone.
const MAX_FAILED: u32 = 3;
/// The answer to "where are we" carries this number.
const ASK_TIME: u64 = 7;
/// The answer after a change of the playlist: which song plays now. What
/// mpv reports in between counts half a playlist.
const ASK_PLACE: u64 = 8;

/// What mpv says; from the reading thread.
pub enum Said {
    Line(Value),
    Gone,
    /// mpv could not be started.
    Missing,
}

pub struct Player {
    out: channel::Sender<Said>,
    mpv: Option<(Child, mpsc::Sender<String>)>,
    /// What plays, in the order it plays.
    pub queue: Vec<Arc<Song>>,
    /// The same as it was before shuffling.
    plain: Vec<Arc<Song>>,
    pub at: Option<usize>,
    pub paused: bool,
    waiting: bool,
    /// Seconds into the song, and when that was so; `None` while it stands.
    time: f64,
    since: Option<Instant>,
    pub length: f64,
    pub volume: u8,
    pub shuffle: bool,
    failed: u32,
    /// Changes of the playlist mpv has not confirmed.
    moving: u32,
}

/// What changed for the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Nothing,
    Redraw,
    /// Another song.
    Song,
    /// It cannot be played.
    Failed,
}

impl Player {
    pub fn new(out: channel::Sender<Said>, volume: u8, shuffle: bool) -> Player {
        Player {
            out,
            mpv: None,
            queue: Vec::new(),
            plain: Vec::new(),
            at: None,
            paused: false,
            waiting: false,
            time: 0.0,
            since: None,
            length: 0.0,
            volume,
            shuffle,
            failed: 0,
            moving: 0,
        }
    }

    pub fn song(&self) -> Option<&Arc<Song>> {
        self.queue.get(self.at?)
    }

    /// The seconds played.
    pub fn time(&self) -> f64 {
        let on = self.since.map_or(0.0, |s| s.elapsed().as_secs_f64());
        let time = self.time + on;
        if self.length > 0.0 {
            time.min(self.length)
        } else {
            time
        }
    }

    /// Whether the time goes on: only then the window counts seconds.
    pub fn runs(&self) -> bool {
        self.since.is_some()
    }

    /// Chosen, but not to be heard yet: a stream is being fetched.
    pub fn loading(&self) -> bool {
        self.at.is_some() && !self.paused && self.since.is_none()
    }

    /// Play `songs`, starting with the one at `start`.
    pub fn play(&mut self, songs: Vec<Arc<Song>>, start: usize) {
        if songs.is_empty() || !self.start() {
            return;
        }
        let start = start.min(songs.len() - 1);
        self.plain.clone_from(&songs);
        self.queue = songs;
        let mut at = start;
        if self.shuffle {
            self.queue.swap(0, start);
            shuffle(&mut self.queue[1..]);
            at = 0;
        }
        self.failed = 0;
        self.at = Some(at);
        self.stands_at(0.0);
        self.length = f64::from(self.queue[at].tags.seconds);
        self.send(&json!(["stop"]));
        self.send(&json!(["set_property", "pause", false]));
        for i in 0..self.queue.len() {
            self.load(i, &json!("append"));
        }
        self.send(&json!(["playlist-play-index", at]));
        self.moved();
    }

    fn moved(&mut self) {
        self.moving += 1;
        self.send_as(&json!(["get_property", "playlist-pos"]), ASK_PLACE);
    }

    /// Put `songs` behind the one that plays, or (`last`) at the end.
    pub fn enqueue(&mut self, songs: Vec<Arc<Song>>, last: bool) {
        let Some(at) = self.at else {
            self.play(songs, 0);
            return;
        };
        for (i, song) in songs.into_iter().enumerate() {
            let to = if last { self.queue.len() } else { at + 1 + i };
            self.plain.push(Arc::clone(&song));
            self.queue.insert(to, song);
            self.load(to, &json!("insert-at"));
        }
        self.moved();
    }

    fn load(&self, i: usize, how: &Value) {
        let song = &self.queue[i];
        let mut options = json!({});
        if song.is_stream() {
            // The address says nothing; media keys show the name.
            options["force-media-title"] = json!(song.tags.title);
        }
        let path = song.path.to_string_lossy();
        let at = if how == "insert-at" { i as i64 } else { -1 };
        self.send(&json!(["loadfile", path, how, at, options]));
    }

    pub fn jump(&mut self, i: usize) {
        if i < self.queue.len() {
            self.failed = 0;
            self.send(&json!(["playlist-play-index", i]));
            self.send(&json!(["set_property", "pause", false]));
        }
    }

    pub fn toggle(&mut self) {
        if self.at.is_some() {
            self.send(&json!(["set_property", "pause", !self.paused]));
        }
    }

    pub fn next(&mut self) {
        if let Some(at) = self.at.filter(|at| at + 1 < self.queue.len()) {
            self.jump(at + 1);
        }
    }

    /// The start of the song; within its first seconds the song before.
    pub fn previous(&mut self) {
        match self.at {
            Some(at) if at > 0 && self.time() < 3.0 => self.jump(at - 1),
            Some(_) => self.seek(0.0),
            None => {}
        }
    }

    pub fn seek(&mut self, seconds: f64) {
        if self.at.is_some() {
            self.send(&json!(["seek", seconds, "absolute"]));
            let runs = self.since.is_some();
            self.stands_at(seconds);
            self.since = runs.then(Instant::now);
        }
    }

    pub fn set_volume(&mut self, percent: u8) {
        self.volume = percent.min(100);
        self.send(&json!(["set_property", "volume", self.volume]));
    }

    /// Mix what comes after the song that plays, or put it back in order.
    pub fn set_shuffle(&mut self, on: bool) {
        self.shuffle = on;
        let Some(now) = self.song().cloned() else {
            return;
        };
        let mut order = self.plain.clone();
        let here = order.iter().position(|s| *s == now).unwrap_or(0);
        let mut at = here;
        if on && !order.is_empty() {
            order.swap(0, here);
            shuffle(&mut order[1..]);
            at = 0;
        }
        self.queue = order;
        self.at = Some(at);
        // Clearing keeps what plays; the others go around it.
        self.send(&json!(["playlist-clear"]));
        for i in (0..self.queue.len()).filter(|&i| i != at) {
            self.load(i, &json!("insert-at"));
        }
        self.moved();
    }

    fn stands_at(&mut self, seconds: f64) {
        self.time = seconds;
        self.since = None;
    }

    fn send(&self, command: &Value) {
        self.send_as(command, 0);
    }

    fn send_as(&self, command: &Value, id: u64) {
        if let Some((_, lines)) = &self.mpv {
            let _ = lines.send(json!({"command": command, "request_id": id}).to_string());
        }
    }

    /// Start mpv if it does not run.
    fn start(&mut self) -> bool {
        if self.mpv.is_some() {
            return true;
        }
        match launch(self.volume, self.out.clone()) {
            Ok(mpv) => self.mpv = Some(mpv),
            Err(e) => {
                tracing::error!("mpv: {e}");
                let _ = self.out.send(Said::Missing);
                return false;
            }
        }
        for name in ["playlist-pos", "pause", "duration", "paused-for-cache"] {
            self.send(&json!(["observe_property", 1, name]));
        }
        true
    }

    pub fn said(&mut self, said: Said) -> Change {
        let line = match said {
            Said::Line(line) => line,
            Said::Missing => return Change::Failed,
            Said::Gone => {
                if let Some((mut child, _)) = self.mpv.take() {
                    let _ = child.kill();
                    let _ = child.wait();
                }
                self.at = None;
                self.queue.clear();
                self.moving = 0;
                self.stands_at(0.0);
                return Change::Song;
            }
        };
        if line["request_id"] == ASK_TIME {
            if let Some(time) = line["data"].as_f64() {
                self.stands_at(time.max(0.0));
                self.since = (!self.paused && !self.waiting).then(Instant::now);
            }
            return Change::Redraw;
        }
        if line["request_id"] == ASK_PLACE {
            self.moving = self.moving.saturating_sub(1);
            return self.place(&line["data"]);
        }
        match line["event"].as_str() {
            Some("property-change") => self.property(&line),
            // A song began, or a jump ended.
            Some("playback-restart") => {
                self.failed = 0;
                self.ask_time();
                Change::Nothing
            }
            Some("end-file") if line["reason"] == "error" => {
                self.failed += 1;
                tracing::warn!("mpv: {}", line["file_error"]);
                if self.failed == MAX_FAILED {
                    self.send(&json!(["stop"]));
                }
                Change::Failed
            }
            _ => Change::Nothing,
        }
    }

    fn ask_time(&self) {
        self.send_as(&json!(["get_property", "time-pos"]), ASK_TIME);
    }

    /// mpv is at song `data` of its playlist, or at its end.
    fn place(&mut self, data: &Value) -> Change {
        if self.moving > 0 {
            return Change::Nothing;
        }
        let at = data
            .as_u64()
            .map(|i| i as usize)
            .filter(|&i| i < self.queue.len());
        if at == self.at {
            return Change::Nothing;
        }
        self.at = at;
        self.stands_at(0.0);
        self.length = self.song().map_or(0.0, |s| f64::from(s.tags.seconds));
        Change::Song
    }

    fn property(&mut self, line: &Value) -> Change {
        let data = &line["data"];
        match line["name"].as_str() {
            Some("playlist-pos") => self.place(data),
            Some("duration") => {
                if let Some(length) = data.as_f64() {
                    self.length = length;
                }
                Change::Redraw
            }
            Some(name @ ("pause" | "paused-for-cache")) => {
                let on = data.as_bool().unwrap_or(false);
                let flag = if name == "pause" {
                    &mut self.paused
                } else {
                    &mut self.waiting
                };
                if *flag == on {
                    return Change::Nothing;
                }
                *flag = on;
                let time = self.time();
                self.stands_at(time);
                self.ask_time();
                Change::Redraw
            }
            _ => Change::Nothing,
        }
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        // mpv ends by itself when the sockets close; it is not left behind.
        if let Some((mut child, _)) = self.mpv.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn arguments(volume: u8, streams: bool) -> Vec<String> {
    let mut list: Vec<String> = [
        // Settings for films do not concern the collection.
        "--no-config",
        "--idle=yes",
        "--no-video",
        "--audio-display=no",
        "--no-terminal",
        "--input-default-bindings=no",
        "--gapless-audio=weak",
        "--audio-client-name=NIWOE Musik",
        "--ytdl-format=bestaudio/best",
        // yt-dlp needs a JavaScript engine; the small one is enough.
        "--ytdl-raw-options=ignore-config=,no-playlist=,js-runtimes=quickjs",
    ]
    .map(String::from)
    .to_vec();
    list.push(format!("--volume={volume}"));
    list.push(format!("--ytdl={}", if streams { "yes" } else { "no" }));
    if Path::new(MPRIS).exists() {
        list.push(format!("--script={MPRIS}"));
    }
    list
}

fn launch(
    volume: u8,
    out: channel::Sender<Said>,
) -> std::io::Result<(Child, mpsc::Sender<String>)> {
    let (ours, theirs) = UnixStream::pair()?;
    let theirs: OwnedFd = theirs.into();
    let fd = theirs.as_raw_fd();
    let mut command = Command::new("mpv");
    command
        .args(arguments(volume, crate::youtube::available()))
        .arg(format!("--input-ipc-client=fd://{fd}"))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // SAFETY: only fcntl on a descriptor that is open until the spawn.
    unsafe {
        command.pre_exec(move || {
            if libc::fcntl(fd, libc::F_SETFD, 0) == -1 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let child = command.spawn()?;
    drop(theirs);
    let reader = BufReader::new(ours.try_clone()?);
    std::thread::Builder::new()
        .name("mpv-read".into())
        .spawn(move || {
            for line in reader.lines().map_while(Result::ok) {
                let Ok(value) = serde_json::from_str::<Value>(&line) else {
                    continue;
                };
                if out.send(Said::Line(value)).is_err() {
                    return;
                }
            }
            let _ = out.send(Said::Gone);
        })?;
    let (lines, work) = mpsc::channel::<String>();
    let mut writer = ours;
    std::thread::Builder::new()
        .name("mpv-write".into())
        .spawn(move || {
            while let Ok(mut line) = work.recv() {
                line.push('\n');
                if writer.write_all(line.as_bytes()).is_err() {
                    return;
                }
            }
        })?;
    Ok((child, lines))
}

/// Fisher–Yates with a small generator seeded by the system's.
fn shuffle<T>(list: &mut [T]) {
    use std::hash::{BuildHasher, Hasher};
    let mut state = std::hash::RandomState::new().build_hasher().finish() | 1;
    for i in (1..list.len()).rev() {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        list.swap(i, (state % (i as u64 + 1)) as usize);
    }
}

#[cfg(test)]
#[path = "player_tests.rs"]
mod tests;

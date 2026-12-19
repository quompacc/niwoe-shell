//! niri's event stream on its own thread.
//!
//! The reader blocks on the socket until niri writes the next event. When
//! the shell's model can no longer follow (an event it could not read, or
//! one that does not fit the model), the reader connects again: niri opens
//! every stream with its full state, which replaces the model.

use std::io::{self, BufReader};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use niri_ipc::{Event, Request, Response};

use crate::{connect, read_bounded_line, send_on, unexpected};

/// Longest event line accepted. A `WindowsChanged` with hundreds of
/// windows stays far below it.
const MAX_EVENT_BYTES: u64 = 16 << 20;

/// Events that change [`niri_ipc::state::EventStreamState`]. Missing one of
/// them leaves the model behind niri, so a line naming one that cannot be
/// read asks for a fresh stream. Any other name is an event from a newer
/// niri that the model does not track and is skipped.
const STATE_EVENTS: &[&str] = &[
    "WorkspacesChanged",
    "WorkspaceUrgencyChanged",
    "WorkspaceActivated",
    "WorkspaceActiveWindowChanged",
    "WindowsChanged",
    "WindowOpenedOrChanged",
    "WindowClosed",
    "WindowFocusChanged",
    "WindowFocusTimestampChanged",
    "WindowUrgencyChanged",
    "WindowLayoutsChanged",
    "KeyboardLayoutsChanged",
    "KeyboardLayoutSwitched",
    "OverviewOpenedOrClosed",
    "ConfigLoaded",
    "CastsChanged",
    "CastStartedOrChanged",
    "CastStopped",
];

/// What one line of the stream holds.
#[derive(Debug)]
pub(crate) enum Line {
    Event(Event),
    /// An event this version does not know; safe to skip.
    Unknown,
    /// A known event (or no JSON at all) that could not be read: the
    /// model may now be behind niri.
    Broken,
}

pub(crate) fn classify(line: &str) -> Line {
    let error = match serde_json::from_str::<Event>(line) {
        Ok(event) => return Line::Event(event),
        Err(error) => error,
    };
    let name = match serde_json::from_str::<serde_json::Value>(line) {
        Ok(serde_json::Value::Object(map)) if map.len() == 1 => map.into_iter().next().map(|e| e.0),
        Ok(serde_json::Value::String(name)) => Some(name),
        _ => None,
    };
    match name {
        Some(name) if !STATE_EVENTS.contains(&name.as_str()) => {
            tracing::debug!(%name, "unknown niri event skipped");
            Line::Unknown
        }
        _ => {
            tracing::warn!(%error, "niri event not readable; reconnecting for a full resync");
            Line::Broken
        }
    }
}

/// Handle to the reader thread.
pub struct EventStream {
    thread: std::thread::JoinHandle<()>,
    shared: Arc<Shared>,
}

/// What the shell's thread and the reader share.
#[derive(Default)]
struct Shared {
    /// A second handle on the current socket, to wake the reader.
    stream: Mutex<Option<UnixStream>>,
    /// The end of the current stream was asked for by [`EventStream::resync`].
    resync: AtomicBool,
}

impl Shared {
    fn set_stream(&self, stream: &BufReader<UnixStream>) {
        *self.stream.lock().unwrap_or_else(PoisonError::into_inner) =
            stream.get_ref().try_clone().ok();
    }
}

impl EventStream {
    /// Drop the current stream and connect again; niri then sends its full
    /// state. For a model that found an event it could not apply.
    pub fn resync(&self) {
        let stream = self
            .shared
            .stream
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(stream) = stream.as_ref() {
            self.shared.resync.store(true, Ordering::SeqCst);
            // Wakes the blocked reader with an end of stream.
            let _ = stream.shutdown(Shutdown::Both);
        }
    }

    /// Wait until the reader ends.
    pub fn join(self) -> std::thread::Result<()> {
        self.thread.join()
    }
}

/// Why one stream ended.
#[derive(Debug, PartialEq, Eq)]
enum Ended {
    /// `on_event` returned `false`: nobody listens any more.
    Receiver,
    /// The model may be behind niri; a fresh stream brings it back.
    Resync,
    /// niri closed the stream or reading it failed.
    Lost,
}

/// Pauses between reconnects: they grow while streams keep failing, so a
/// niri that accepts and drops at once is not hammered.
struct Backoff {
    next: Duration,
}

impl Backoff {
    const FIRST: Duration = Duration::from_millis(100);
    const MAX: Duration = Duration::from_secs(5);
    /// A stream that lived this long counts as healthy again.
    const HEALTHY: Duration = Duration::from_secs(10);

    fn new() -> Self {
        Self { next: Self::FIRST }
    }

    fn wait(&mut self) {
        std::thread::sleep(self.next);
        self.next = (self.next * 2).min(Self::MAX);
    }

    fn stream_lived(&mut self, lived: Duration) {
        if lived >= Self::HEALTHY {
            self.next = Self::FIRST;
        }
    }
}

/// Subscribe to niri's event stream and hand every event to `on_event` on a
/// background thread. Connecting happens before returning, so a missing
/// niri is reported to the caller. A lost stream is connected again with a
/// growing pause. The thread ends when `on_event` returns `false` or
/// niri's socket is gone.
pub fn spawn_event_stream(
    path: &Path,
    mut on_event: impl FnMut(Event) -> bool + Send + 'static,
) -> io::Result<EventStream> {
    let first = subscribe(path)?;
    let shared = Arc::new(Shared::default());
    shared.set_stream(&first);
    let reader = Arc::clone(&shared);
    let path: PathBuf = path.to_path_buf();
    let thread = std::thread::Builder::new()
        .name("niwoe-niri-events".into())
        .spawn(move || {
            let mut stream = first;
            let mut backoff = Backoff::new();
            loop {
                let started = Instant::now();
                let mut ended = follow(&mut stream, &mut on_event);
                if reader.resync.swap(false, Ordering::SeqCst) && ended == Ended::Lost {
                    ended = Ended::Resync;
                }
                match ended {
                    Ended::Receiver => return,
                    // niri restarted its IPC or is on its way out; the
                    // socket file tells which (see `reconnect`).
                    Ended::Lost => tracing::warn!("niri closed the event stream"),
                    Ended::Resync => {}
                }
                backoff.stream_lived(started.elapsed());
                let Some(next) = reconnect(&path, &mut backoff) else {
                    return;
                };
                stream = next;
                reader.set_stream(&stream);
            }
        })?;
    Ok(EventStream { thread, shared })
}

/// Connect again after a pause; `None` once niri's socket is gone. niri
/// removes it when it exits, and the shell loses its Wayland connection
/// then anyway.
fn reconnect(path: &Path, backoff: &mut Backoff) -> Option<BufReader<UnixStream>> {
    loop {
        backoff.wait();
        match subscribe(path) {
            Ok(stream) => {
                tracing::info!("niri event stream connected again");
                return Some(stream);
            }
            Err(error) if !path.exists() => {
                tracing::info!(%error, "niri socket gone; event stream ends");
                return None;
            }
            Err(error) => tracing::warn!(%error, "niri event stream reconnect failed"),
        }
    }
}

/// Connect and ask for the event stream.
fn subscribe(path: &Path) -> io::Result<BufReader<UnixStream>> {
    let mut stream = connect(path)?;
    match send_on(&mut stream, &Request::EventStream)? {
        Ok(Response::Handled) => {}
        Ok(other) => return Err(unexpected(other)),
        Err(message) => return Err(io::Error::other(message)),
    }
    let _ = stream.get_ref().shutdown(Shutdown::Write);
    // Events come whenever niri has one: the reader waits without a
    // limit, only the handshake above was bounded.
    stream.get_ref().set_read_timeout(None)?;
    Ok(stream)
}

/// Hand events to `on_event` until the stream ends or needs a resync.
fn follow(stream: &mut BufReader<UnixStream>, on_event: &mut impl FnMut(Event) -> bool) -> Ended {
    let mut line = String::new();
    loop {
        line.clear();
        if let Err(error) = read_bounded_line(stream, MAX_EVENT_BYTES, &mut line) {
            tracing::debug!(%error, "niri event stream ended");
            return Ended::Lost;
        }
        match classify(&line) {
            Line::Event(event) => {
                if !on_event(event) {
                    return Ended::Receiver;
                }
            }
            Line::Unknown => {}
            Line::Broken => return Ended::Resync,
        }
    }
}

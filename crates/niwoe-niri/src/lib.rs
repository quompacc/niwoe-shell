//! Thin adapter between niri's IPC socket and the shell.
//!
//! niri owns workspaces, windows and focus. The shell follows niri's event
//! stream on one background thread and sends actions over short-lived
//! connections. Nothing here polls: the reader blocks on the socket until
//! niri writes the next event.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub mod binds;
pub mod config;
mod events;
pub mod kdl;

pub use events::{spawn_event_stream, EventStream};

pub use niri_ipc::state::EventStreamStatePart;
use niri_ipc::{state::EventStreamState, Reply, Request, Response};
pub use niri_ipc::{
    Action, Event, PositionChange, SizeChange, Window, WindowLayout, Workspace,
    WorkspaceReferenceArg,
};
pub use niri_ipc::{
    Cast, CastKind, ConfiguredMode, ConfiguredPosition, LogicalOutput, Mode, ModeToSet, Output,
    OutputAction, OutputConfigChanged, PositionToSet, ScaleToSet, Transform,
};

/// How long one request may wait for niri to take or answer it. niri
/// answers within milliseconds; a hung niri must not freeze the shell.
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(1);

/// Longest reply line accepted. The outputs reply of a large setup is a
/// few kilobytes; anything near this limit is not niri talking.
const MAX_REPLY_BYTES: u64 = 1 << 20;

/// Which part of the model an event touched, so the shell only redraws
/// what changed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Change {
    pub workspaces: bool,
    pub windows: bool,
}

/// niri's state as seen through the event stream.
#[derive(Debug, Default)]
pub struct Model {
    state: EventStreamState,
    /// An event did not fit the model; a fresh stream must replace it.
    stale: bool,
}

impl Model {
    pub fn apply(&mut self, event: Event) -> Change {
        // niri-ipc's state panics on an event for an id it never saw. That
        // only happens after a lost event, so such an event is dropped and
        // the caller asks niri for its full state again.
        if !self.fits(&event) {
            tracing::warn!(?event, "niri event does not fit the model; resync needed");
            self.stale = true;
            return Change::default();
        }
        let change = Change {
            workspaces: matches!(
                event,
                Event::WorkspacesChanged { .. }
                    | Event::WorkspaceActivated { .. }
                    | Event::WorkspaceActiveWindowChanged { .. }
                    | Event::WorkspaceUrgencyChanged { .. }
            ),
            windows: matches!(
                event,
                Event::WindowsChanged { .. }
                    | Event::WindowOpenedOrChanged { .. }
                    | Event::WindowClosed { .. }
                    | Event::WindowFocusChanged { .. }
                    | Event::WindowUrgencyChanged { .. }
            ),
        };
        let _ = self.state.apply(event);
        change
    }

    /// True once after an event did not fit: the caller should resync
    /// (see [`EventStream::resync`]).
    pub fn take_resync(&mut self) -> bool {
        std::mem::take(&mut self.stale)
    }

    /// Whether `event` names only what the model knows. These are exactly
    /// the cases niri-ipc 26.4.0 `expect`s (`state.rs`); the crate is
    /// pinned, so a new case comes only with a deliberate update.
    fn fits(&self, event: &Event) -> bool {
        let workspaces = &self.state.workspaces.workspaces;
        let windows = &self.state.windows.windows;
        match event {
            Event::WorkspaceActivated { id, .. } => workspaces.contains_key(id),
            Event::WorkspaceActiveWindowChanged { workspace_id, .. } => {
                workspaces.contains_key(workspace_id)
            }
            Event::WindowClosed { id } => windows.contains_key(id),
            Event::WindowLayoutsChanged { changes } => {
                changes.iter().all(|(id, _)| windows.contains_key(id))
            }
            Event::KeyboardLayoutSwitched { .. } => {
                self.state.keyboard_layouts.keyboard_layouts.is_some()
            }
            Event::CastStopped { stream_id } => self.state.casts.casts.contains_key(stream_id),
            _ => true,
        }
    }

    /// Workspaces ordered by output name, then by niri's index on it.
    pub fn workspaces(&self) -> Vec<&Workspace> {
        let mut list: Vec<_> = self.state.workspaces.workspaces.values().collect();
        list.sort_by(|a, b| (&a.output, a.idx).cmp(&(&b.output, b.idx)));
        list
    }

    /// What is shown to others by way of the desktop portal, with `direct`
    /// also to programs that copy the screen themselves. niri could not
    /// stop those, NIWOE's own compositor can.
    pub fn casts(&self, direct: bool) -> impl Iterator<Item = &Cast> {
        let all = self.state.casts.casts.values();
        all.filter(move |cast| direct || cast.kind == CastKind::PipeWire)
    }

    pub fn focused_workspace(&self) -> Option<&Workspace> {
        self.state
            .workspaces
            .workspaces
            .values()
            .find(|workspace| workspace.is_focused)
    }

    /// Windows ordered by workspace position, then by id (opening order).
    pub fn windows(&self) -> Vec<&Window> {
        let position = |window: &Window| {
            window
                .workspace_id
                .and_then(|id| self.state.workspaces.workspaces.get(&id))
                .map(|workspace| (workspace.output.clone(), workspace.idx))
        };
        let mut list: Vec<_> = self.state.windows.windows.values().collect();
        list.sort_by_key(|window| (position(window), window.id));
        list
    }

    pub fn focused_window(&self) -> Option<&Window> {
        self.state
            .windows
            .windows
            .values()
            .find(|window| window.is_focused)
    }
}

/// Path of niri's socket from `$NIRI_SOCKET`.
pub fn socket_path() -> io::Result<PathBuf> {
    std::env::var_os(niri_ipc::socket::SOCKET_PATH_ENV)
        .map(PathBuf::from)
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "NIRI_SOCKET is not set"))
}

/// Run one niri action over its own connection.
pub fn run_action(path: &Path, action: Action) -> io::Result<()> {
    match request(path, &Request::Action(action))? {
        Ok(Response::Handled) => Ok(()),
        Ok(other) => Err(unexpected(other)),
        Err(message) => Err(io::Error::other(message)),
    }
}

/// A window whose picture NIWOE's own compositor shows on a surface of ours.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Preview {
    pub id: u64,
    /// Left, top, width and height, as parts of the surface.
    pub part: [f64; 4],
}

/// Whether NIWOE's own compositor is behind this socket. It speaks niri's
/// language, but keeps windows in its own way.
pub fn is_niwoe(path: &Path) -> bool {
    let name = path.file_name().and_then(|name| name.to_str());
    name.is_some_and(|name| name.starts_with("niwoe-compositor."))
}

/// A key of NIWOE's own compositor and what it does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Key {
    /// The way niri writes it: `Mod+Shift+F`.
    pub key: String,
    /// In English.
    pub title: String,
    pub group: String,
}

/// All keys of NIWOE's own compositor.
pub fn keys(path: &Path) -> io::Result<Vec<Key>> {
    let mut stream = connect(path)?;
    let line = r#""NiwoeKeys""#.to_owned();
    keys_of(&ask(&mut stream, line)?)
}

fn keys_of(reply: &str) -> io::Result<Vec<Key>> {
    type Told = std::collections::HashMap<String, String>;
    let reply: Result<Vec<Told>, String> = serde_json::from_str(reply)?;
    let mut keys = reply.map_err(io::Error::other)?;
    let mut told = keys.iter_mut().map(|key| {
        Some(Key {
            key: key.remove("key")?,
            title: key.remove("title")?,
            group: key.remove("group")?,
        })
    });
    let all: Option<Vec<Key>> = told.by_ref().collect();
    all.ok_or_else(|| io::ErrorKind::InvalidData.into())
}

/// Show these windows on the layer surface with the namespace `surface`,
/// and no others any more.
pub fn show_previews(path: &Path, surface: &str, windows: &[Preview]) -> io::Result<()> {
    let windows: Vec<_> = windows
        .iter()
        .map(|w| serde_json::json!({ "id": w.id, "part": w.part }))
        .collect();
    let ask = serde_json::json!({ "NiwoePreviews": { "surface": surface, "windows": windows } });
    match send_line(&mut connect(path)?, ask.to_string())? {
        Ok(_) => Ok(()),
        Err(message) => Err(io::Error::other(message)),
    }
}

/// All outputs niri knows, sorted by name. niri sends no event when they
/// change, so callers ask again when they need fresh values.
pub fn outputs(path: &Path) -> io::Result<Vec<Output>> {
    match request(path, &Request::Outputs)? {
        Ok(Response::Outputs(map)) => {
            let mut outputs: Vec<Output> = map.into_values().collect();
            outputs.sort_by(|a, b| a.name.cmp(&b.name));
            Ok(outputs)
        }
        Ok(other) => Err(unexpected(other)),
        Err(message) => Err(io::Error::other(message)),
    }
}

/// All windows niri knows (the screenshot tool asks once when it opens).
pub fn windows(path: &Path) -> io::Result<Vec<Window>> {
    match request(path, &Request::Windows)? {
        Ok(Response::Windows(windows)) => Ok(windows),
        Ok(other) => Err(unexpected(other)),
        Err(message) => Err(io::Error::other(message)),
    }
}

/// All workspaces niri knows.
pub fn workspaces(path: &Path) -> io::Result<Vec<Workspace>> {
    match request(path, &Request::Workspaces)? {
        Ok(Response::Workspaces(workspaces)) => Ok(workspaces),
        Ok(other) => Err(unexpected(other)),
        Err(message) => Err(io::Error::other(message)),
    }
}

/// The output with the keyboard focus, if any.
pub fn focused_output(path: &Path) -> io::Result<Option<Output>> {
    match request(path, &Request::FocusedOutput)? {
        Ok(Response::FocusedOutput(output)) => Ok(output),
        Ok(other) => Err(unexpected(other)),
        Err(message) => Err(io::Error::other(message)),
    }
}

/// Change one output until niri's config next changes. This is a preview:
/// only a written `outputs.kdl` makes it last.
pub fn configure_output(
    path: &Path,
    output: &str,
    action: OutputAction,
) -> io::Result<OutputConfigChanged> {
    let output = Request::Output {
        output: output.to_string(),
        action,
    };
    match request(path, &output)? {
        Ok(Response::OutputConfigChanged(changed)) => Ok(changed),
        Ok(other) => Err(unexpected(other)),
        Err(message) => Err(io::Error::other(message)),
    }
}

/// Connect with [`REQUEST_TIMEOUT`] on both directions.
fn connect(path: &Path) -> io::Result<BufReader<UnixStream>> {
    let stream = UnixStream::connect(path)?;
    stream.set_read_timeout(Some(REQUEST_TIMEOUT))?;
    stream.set_write_timeout(Some(REQUEST_TIMEOUT))?;
    Ok(BufReader::new(stream))
}

/// One request over its own bounded connection.
fn request(path: &Path, request: &Request) -> io::Result<Reply> {
    send_on(&mut connect(path)?, request)
}

fn send_on(stream: &mut BufReader<UnixStream>, request: &Request) -> io::Result<Reply> {
    send_line(stream, serde_json::to_string(request)?)
}

fn send_line(stream: &mut BufReader<UnixStream>, line: String) -> io::Result<Reply> {
    Ok(serde_json::from_str(&ask(stream, line)?)?)
}

fn ask(stream: &mut BufReader<UnixStream>, mut line: String) -> io::Result<String> {
    line.push('\n');
    stream
        .get_mut()
        .write_all(line.as_bytes())
        .map_err(timed_out)?;
    line.clear();
    read_bounded_line(stream, MAX_REPLY_BYTES, &mut line).map_err(timed_out)?;
    Ok(line)
}

/// Read one `\n`-terminated line of at most `limit` bytes.
fn read_bounded_line(
    reader: &mut impl BufRead,
    limit: u64,
    line: &mut String,
) -> io::Result<usize> {
    let read = reader.by_ref().take(limit).read_line(line)?;
    if read == 0 {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "niri closed the connection without an answer",
        ));
    }
    if !line.ends_with('\n') {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "niri reply too long or cut off",
        ));
    }
    Ok(read)
}

/// A socket timeout reads as `WouldBlock`; name it for the log.
fn timed_out(error: io::Error) -> io::Error {
    match error.kind() {
        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut => io::Error::new(
            io::ErrorKind::TimedOut,
            format!("niri did not answer within {REQUEST_TIMEOUT:?}"),
        ),
        _ => error,
    }
}

fn unexpected(response: Response) -> io::Error {
    io::Error::other(format!("unexpected niri response: {response:?}"))
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

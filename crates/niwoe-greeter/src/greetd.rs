//! greetd's IPC (greetd-ipc(7), checked against `greetd_ipc` 0.10 in the
//! greetd sources): a Unix socket at `$GREETD_SOCK`, every message a
//! 32-bit length in native byte order followed by that many bytes of JSON.
//! The greeter sends `create_session`, `post_auth_message_response`,
//! `start_session` and `cancel_session`; greetd answers each with
//! `success`, `error` or `auth_message`.
//!
//! The socket is non-blocking and sits in the main loop's `poll`; a reply
//! is read in pieces as it arrives. Requests may carry the password: they
//! are encoded into a zeroizing buffer sized up front, so no copy is left
//! behind by a reallocation.

use std::io::{self, Read, Write};
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

/// Longest reply accepted. greetd's replies are a few hundred bytes; a PAM
/// message is short text.
pub const MAX_RESPONSE: usize = 64 * 1024;

/// How long a request may wait for room in the socket.
const WRITE_TIMEOUT: Duration = Duration::from_secs(2);

/// A request to greetd. Borrowed, so the password is never copied into a
/// request of its own.
#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Request<'a> {
    CreateSession {
        username: &'a str,
    },
    PostAuthMessageResponse {
        response: Option<&'a str>,
    },
    StartSession {
        cmd: &'a [String],
        env: &'a [String],
    },
    CancelSession,
}

/// What kind of message PAM sends through greetd.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthKind {
    /// A question whose answer may be seen while typing.
    Visible,
    /// A question whose answer stays hidden (the password).
    Secret,
    Info,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorKind {
    /// Authentication failed (wrong password, locked account).
    AuthError,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Response {
    Success,
    Error {
        error_type: ErrorKind,
        description: String,
    },
    AuthMessage {
        auth_message_type: AuthKind,
        auth_message: String,
    },
}

/// What can go wrong on the socket.
#[derive(Debug)]
pub enum IpcError {
    Io(io::Error),
    /// greetd closed the connection.
    Closed,
    /// A reply longer than [`MAX_RESPONSE`].
    TooLarge(usize),
    /// A reply that is not one of greetd's.
    Malformed(String),
}

impl std::fmt::Display for IpcError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            IpcError::Io(error) => write!(f, "greetd socket: {error}"),
            IpcError::Closed => write!(f, "greetd closed the connection"),
            IpcError::TooLarge(len) => write!(f, "greetd reply of {len} bytes is too large"),
            IpcError::Malformed(error) => write!(f, "greetd reply not understood: {error}"),
        }
    }
}

impl From<io::Error> for IpcError {
    fn from(error: io::Error) -> Self {
        IpcError::Io(error)
    }
}

/// Bytes of JSON one string can take at most: every byte escaped as
/// `\u00XX`, plus the quotes.
fn json_room(s: &str) -> usize {
    6 * s.len() + 2
}

/// `request` as it goes on the wire: length, then JSON.
pub fn encode(request: &Request) -> Zeroizing<Vec<u8>> {
    let strings = match request {
        Request::CreateSession { username } => json_room(username),
        Request::PostAuthMessageResponse { response } => response.map_or(0, json_room),
        Request::StartSession { cmd, env } => {
            cmd.iter().chain(env.iter()).map(|s| json_room(s) + 1).sum()
        }
        Request::CancelSession => 0,
    };
    // Keys, type name and punctuation stay well below 96 bytes.
    let mut out = Zeroizing::new(Vec::with_capacity(4 + 96 + strings));
    let capacity = out.capacity();
    out.extend_from_slice(&[0; 4]);
    // Writing JSON into a Vec cannot fail for these plain types.
    let _ = serde_json::to_writer(&mut *out, request);
    debug_assert_eq!(out.capacity(), capacity, "the request buffer grew");
    let len = (out.len() - 4) as u32;
    out[..4].copy_from_slice(&len.to_ne_bytes());
    out
}

/// Collects one reply from the pieces the socket hands out.
#[derive(Debug, Default)]
pub struct Reader {
    buf: Vec<u8>,
}

impl Reader {
    /// Take what `stream` has now; `Ok(Some)` once a whole reply is in,
    /// `Ok(None)` while it is still incomplete.
    pub fn read_from(&mut self, stream: &mut impl Read) -> Result<Option<Response>, IpcError> {
        loop {
            if let Some(response) = self.take()? {
                return Ok(Some(response));
            }
            let want = match self.expected() {
                Some(len) => 4 + len - self.buf.len(),
                None => 4 - self.buf.len(),
            };
            let mut chunk = [0u8; 4096];
            let want = want.min(chunk.len());
            match stream.read(&mut chunk[..want]) {
                Ok(0) => return Err(IpcError::Closed),
                Ok(n) => self.buf.extend_from_slice(&chunk[..n]),
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => return Ok(None),
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error) => return Err(error.into()),
            }
        }
    }

    /// The announced length, once its four bytes are in.
    fn expected(&self) -> Option<usize> {
        let head: [u8; 4] = self.buf.get(..4)?.try_into().ok()?;
        Some(u32::from_ne_bytes(head) as usize)
    }

    fn take(&mut self) -> Result<Option<Response>, IpcError> {
        let Some(len) = self.expected() else {
            return Ok(None);
        };
        if len > MAX_RESPONSE {
            return Err(IpcError::TooLarge(len));
        }
        if self.buf.len() < 4 + len {
            return Ok(None);
        }
        let parsed = serde_json::from_slice(&self.buf[4..4 + len]);
        self.buf.drain(..4 + len);
        parsed
            .map(Some)
            .map_err(|error| IpcError::Malformed(error.to_string()))
    }
}

/// Something requests can be sent to: the greetd connection, or a
/// recorder in tests.
pub trait Sink {
    fn send(&mut self, request: &Request) -> io::Result<()>;
}

/// The connection to greetd.
pub struct Client {
    stream: UnixStream,
    reader: Reader,
}

impl Client {
    /// Connect to greetd's socket at `path`.
    pub fn connect(path: &Path) -> io::Result<Client> {
        Client::from_stream(UnixStream::connect(path)?)
    }

    pub fn from_stream(stream: UnixStream) -> io::Result<Client> {
        stream.set_nonblocking(true)?;
        Ok(Client {
            stream,
            reader: Reader::default(),
        })
    }

    pub fn fd(&self) -> RawFd {
        self.stream.as_raw_fd()
    }

    /// The reply, once it is complete; call when the socket is readable.
    pub fn receive(&mut self) -> Result<Option<Response>, IpcError> {
        self.reader.read_from(&mut self.stream)
    }
}

impl Sink for Client {
    fn send(&mut self, request: &Request) -> io::Result<()> {
        let bytes = encode(request);
        let mut rest: &[u8] = &bytes;
        while !rest.is_empty() {
            match self.stream.write(rest) {
                Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
                Ok(n) => rest = &rest[n..],
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                    wait_writable(self.fd(), WRITE_TIMEOUT)?;
                }
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }
}

/// Wait until `fd` takes more bytes, at most `timeout`.
fn wait_writable(fd: RawFd, timeout: Duration) -> io::Result<()> {
    let mut pfd = libc::pollfd {
        fd,
        events: libc::POLLOUT,
        revents: 0,
    };
    // SAFETY: one valid pollfd on the stack.
    let ready = unsafe { libc::poll(&mut pfd, 1, timeout.as_millis() as libc::c_int) };
    match ready {
        1 => Ok(()),
        0 => Err(io::ErrorKind::TimedOut.into()),
        _ => Err(io::Error::last_os_error()),
    }
}

#[cfg(test)]
#[path = "greetd_tests.rs"]
mod tests;

// Authenticate via polkit's setuid helper `polkit-agent-helper-1`.
//
// The agent process itself runs as the user (non-root), so it cannot
// call `org.freedesktop.PolicyKit1.Authority.AuthenticationAgentResponse2`
// directly — polkitd refuses with "Only uid 0 may invoke this method."
// Every standard polkit agent (polkit-gnome, polkit-kde, mate-polkit,
// lxqt-policykit) shells out to the setuid helper instead. The helper
// owns the PAM conversation AND the Response call on polkitd, both as
// root.
//
// Protocol (stable since polkit 0.105):
//
//   spawn  /usr/lib/polkit-1/polkit-agent-helper-1 <username>
//   write  <cookie>\n        — on helper's stdin
//   loop   read line from helper's stdout
//           "PAM_PROMPT_ECHO_OFF <prompt>\n" → write password + \n
//           "PAM_PROMPT_ECHO_ON  <prompt>\n" → write text + \n
//           "PAM_TEXT_INFO <line>\n"          → log only
//           "PAM_ERROR_MSG <line>\n"          → log only
//           "SUCCESS\n"                       → helper already called
//                                              Response on polkitd
//           "FAILURE\n"                       → bad password / cancelled
//
// With a YubiKey enrolled (docs/yubikey.md) PAM asks for a touch first, says so
// with PAM_TEXT_INFO, and only then for the password.
//
// We only support a single ECHO_OFF prompt (password). ECHO_ON would
// indicate the PAM stack wants extra input we don't have a UI for; we
// answer with an empty line so the helper can fail cleanly instead of
// hanging.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::process::{Child, Command, Stdio};
use std::sync::{mpsc, Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use zeroize::Zeroizing;

const HELPER_PATHS: &[&str] = &[
    "/usr/lib/polkit-1/polkit-agent-helper-1",
    "/usr/libexec/polkit-agent-helper-1",
    "/usr/lib/policykit-1/polkit-agent-helper-1",
];
/// Of what `pam_u2f` says then; it is never translated.
const CUE: &str = "touch the FIDO";
const HELPER_IDLE_TIMEOUT: Duration = Duration::from_secs(60);

fn find_helper() -> Option<&'static str> {
    HELPER_PATHS
        .iter()
        .copied()
        .find(|p| std::path::Path::new(p).exists())
}

/// Where the helper listens when systemd starts it (polkit 126 and newer, e.g.
/// Arch, where the program has no setuid bit). The folder belongs to root.
const HELPER_SOCKET: &str = "/run/polkit/agent-helper.socket";

/// The way to end a helper from outside. It waits as root for a password
/// that nobody will type any more, and systemd only allows so many of them.
#[derive(Clone, Default)]
pub struct Line(Arc<Mutex<(Option<UnixStream>, bool)>>);

impl Line {
    fn lock(&self) -> MutexGuard<'_, (Option<UnixStream>, bool)> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Nobody needs an answer any more, now or later.
    pub fn hang_up(&self) {
        let mut line = self.lock();
        line.1 = true;
        if let Some(socket) = line.0.take() {
            let _ = socket.shutdown(Shutdown::Both);
        }
    }

    /// Whether it is still wanted.
    fn connect(&self, socket: UnixStream) -> bool {
        let mut line = self.lock();
        line.0 = Some(socket);
        !line.1
    }
}

/// Ends the connection whichever way the attempt ends: a copy of it is held
/// by the thread that reads.
struct HangUp(Option<UnixStream>);

impl Drop for HangUp {
    fn drop(&mut self) {
        if let Some(socket) = &self.0 {
            let _ = socket.shutdown(Shutdown::Both);
        }
    }
}

/// A helper that waits for the password: what it says, what it hears, and the
/// process when it is ours.
struct Helper {
    says: Box<dyn Read + Send>,
    hears: Box<dyn Write>,
    child: Option<Child>,
    socket: Option<UnixStream>,
}

/// Through systemd's socket, else by starting the setuid program, as polkit's
/// own library does it.
fn open(username: &str, cookie: &str) -> std::io::Result<Helper> {
    if let Ok(socket) = UnixStream::connect(HELPER_SOCKET) {
        let mut hears = socket.try_clone()?;
        write!(hears, "{username}\n{cookie}\n")?;
        return Ok(Helper {
            says: Box::new(socket.try_clone()?),
            hears: Box::new(hears),
            child: None,
            socket: Some(socket),
        });
    }
    let helper = find_helper().ok_or(std::io::ErrorKind::NotFound)?;
    let mut child = Command::new(helper)
        .arg(username)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let says = child.stdout.take().expect("piped stdout");
    let mut hears = child.stdin.take().expect("piped stdin");
    // The helper waits for the cookie before starting PAM.
    if let Err(error) = writeln!(hears, "{cookie}") {
        let _ = child.kill();
        let _ = child.wait();
        return Err(error);
    }
    Ok(Helper {
        says: Box::new(says),
        hears: Box::new(hears),
        child: Some(child),
        socket: None,
    })
}

/// Drive the helper for a single auth attempt. Blocking.
/// Returns `true` if the helper reported SUCCESS (and therefore already
/// invoked `AuthenticationAgentResponse` on polkitd).
///
/// `password` is called when it is asked for, and may wait for somebody to
/// type it; None ends the attempt. `touch` is
/// called when a YubiKey waits for one.
pub fn authenticate_via_helper(
    username: &str,
    cookie: &str,
    line: &Line,
    password: impl Fn() -> Option<Zeroizing<String>>,
    touch: impl Fn(),
) -> bool {
    // A line break would answer more than was asked.
    if username.contains('\n') || cookie.contains('\n') {
        return false;
    }
    let Helper {
        says: stdout,
        hears: mut stdin,
        mut child,
        socket,
    } = match open(username, cookie) {
        Ok(helper) => helper,
        Err(error) => {
            tracing::error!(%error, "polkit-agent-helper-1 did not start");
            return false;
        }
    };
    let ours = socket.as_ref().and_then(|s| s.try_clone().ok());
    let _end = HangUp(socket);
    if ours.is_some_and(|socket| !line.connect(socket)) {
        return false;
    }
    let (line_tx, line_rx) = mpsc::channel::<Result<Option<String>, String>>();
    std::thread::spawn(move || {
        let mut reader = BufReader::new(stdout);
        loop {
            let mut line = String::new();
            match reader.read_line(&mut line) {
                Ok(0) => {
                    let _ = line_tx.send(Ok(None));
                    break;
                }
                Ok(_) => {
                    if line_tx.send(Ok(Some(line))).is_err() {
                        break;
                    }
                }
                Err(err) => {
                    let _ = line_tx.send(Err(err.to_string()));
                    break;
                }
            }
        }
    });
    let mut password_sent = false;

    loop {
        let line = match line_rx.recv_timeout(HELPER_IDLE_TIMEOUT) {
            Ok(Ok(Some(line))) => line,
            Ok(Ok(None)) => {
                tracing::warn!("polkit-agent-helper-1 closed stdout without SUCCESS/FAILURE");
                break;
            }
            Ok(Err(err)) => {
                tracing::error!(error = %err, "read from helper failed");
                break;
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                tracing::warn!(
                    timeout_secs = HELPER_IDLE_TIMEOUT.as_secs(),
                    "polkit-agent-helper-1 timed out waiting for PAM conversation"
                );
                break;
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                tracing::warn!("polkit-agent-helper-1 reader thread stopped");
                break;
            }
        };
        let trimmed = line.trim_end_matches(|c| c == char::from(13) || c == char::from(10));
        tracing::trace!(line = %trimmed, "helper >");

        if let Some(_prompt) = trimmed.strip_prefix("PAM_PROMPT_ECHO_OFF ") {
            if password_sent {
                tracing::debug!("helper asked for a second ECHO_OFF; sending empty");
                let _ = writeln!(stdin);
            } else {
                let Some(password) = password() else {
                    break;
                };
                if let Err(e) = writeln!(stdin, "{}", password.as_str()) {
                    tracing::error!(error = %e, "write password to helper failed");
                    break;
                }
                password_sent = true;
            }
        } else if let Some(_prompt) = trimmed.strip_prefix("PAM_PROMPT_ECHO_ON ") {
            tracing::debug!(prompt = %_prompt, "helper requested ECHO_ON input; sending empty");
            let _ = writeln!(stdin);
        } else if let Some(msg) = trimmed.strip_prefix("PAM_TEXT_INFO ") {
            tracing::debug!(msg = %msg, "PAM info");
            if msg.contains(CUE) {
                touch();
            }
        } else if let Some(msg) = trimmed.strip_prefix("PAM_ERROR_MSG ") {
            tracing::debug!(msg = %msg, "PAM error message");
        } else if trimmed == "SUCCESS" {
            finish(&mut child, false);
            return true;
        } else if trimmed == "FAILURE" {
            finish(&mut child, false);
            return false;
        } else if !trimmed.is_empty() {
            tracing::warn!(line = %trimmed, "unexpected helper line");
        }
    }

    finish(&mut child, true);
    false
}

fn finish(child: &mut Option<Child>, kill: bool) {
    if let Some(child) = child {
        if kill {
            let _ = child.kill();
        }
        let _ = child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hanging_up_ends_the_helper_also_when_it_comes_late() {
        let (ours, mut helper) = UnixStream::pair().unwrap();
        let line = Line::default();
        assert!(line.connect(ours.try_clone().unwrap()));
        line.hang_up();
        // `ours` is still open, like the copy of the thread that reads.
        assert_eq!(helper.read(&mut [0; 1]).unwrap(), 0);
        assert!(!line.connect(ours));
    }

    #[test]
    fn helper_candidates_start_with_void_path() {
        // Arch (and Fedora) install the helper here.
        assert_eq!(
            HELPER_PATHS.first().copied(),
            Some("/usr/lib/polkit-1/polkit-agent-helper-1")
        );
    }
}

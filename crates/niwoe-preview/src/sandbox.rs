//! A program that reads a file of a stranger, in a sandbox of its own
//! (`bwrap`): it sees the programs, the fonts and this one file, no home,
//! no network, no other process, and has limits on time and memory.

use std::ffi::OsStr;
use std::io::BufReader;
use std::path::Path;
use std::process::{Child, ChildStdout, Command, Stdio};

/// The file's name in the sandbox.
pub const FILE: &str = "/in.file";
/// The memory that is enough for documents.
pub const MEMORY: u64 = 4 << 30;

/// `tool` with `path` as [`FILE`]; it may compute for `seconds` and take
/// `memory` bytes.
pub fn boxed(path: &Path, tool: &str, seconds: u64, memory: u64) -> Option<Command> {
    let path = std::path::absolute(path).ok()?;
    let mut command = Command::new("bwrap");
    command
        .args(["--unshare-all", "--die-with-parent", "--new-session"])
        .args(["--cap-drop", "ALL", "--clearenv"])
        .args(["--setenv", "PATH", "/usr/bin"])
        .args(["--setenv", "LANG", "C.UTF-8"])
        .args(["--ro-bind", "/usr", "/usr"])
        .args(["--symlink", "usr/bin", "/bin"])
        .args(["--symlink", "usr/lib", "/lib"])
        .args(["--symlink", "usr/lib", "/lib64"])
        .args(["--ro-bind-try", "/etc/fonts", "/etc/fonts"])
        .args(["--ro-bind-try", "/var/cache/fontconfig"])
        .args(["/var/cache/fontconfig", "--dev", "/dev", "--tmpfs", "/tmp"])
        .args([OsStr::new("--ro-bind"), path.as_os_str(), OsStr::new(FILE)])
        .args(["--", tool])
        .stdin(Stdio::null());
    niwoe_sys::limits::within(&mut command, seconds, memory);
    Some(command)
}

/// The program's output; it is stopped when this goes.
pub struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub fn run(mut command: Command) -> Option<(Running, BufReader<ChildStdout>)> {
    let child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .inspect_err(|e| tracing::warn!("bwrap: {e}"));
    let mut child = child.ok()?;
    let out = child.stdout.take()?;
    Some((Running(child), BufReader::with_capacity(1 << 18, out)))
}

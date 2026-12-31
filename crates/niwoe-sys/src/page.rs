//! A page from the net, for the few places that need one: only with curl,
//! only over TLS, only up to a size, and with nothing that says who asks.

use std::process::{Command, Stdio};

/// Waits up to ten seconds: call it on a worker.
pub fn read(address: &str, longest: usize) -> Option<String> {
    let out = Command::new("curl")
        .args(["-q", "-fsSL", "--proto", "=https", "--max-redirs", "3"])
        .args(["--connect-timeout", "5", "--max-time", "10"])
        .args(["--max-filesize", &longest.to_string(), "--", address])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let good = out.status.success().then_some(out.stdout)?;
    String::from_utf8(good).ok()
}

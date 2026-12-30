//! The shared sandbox, with a line in the log when it cannot start.

use std::io::BufReader;
use std::process::{ChildStdout, Command};

pub use niwoe_sys::sandbox::{boxed, Running, FILE, MEMORY};

pub fn run(command: Command) -> Option<(Running, BufReader<ChildStdout>)> {
    let running = niwoe_sys::sandbox::run(command);
    running.inspect_err(|e| tracing::warn!("bwrap: {e}")).ok()
}

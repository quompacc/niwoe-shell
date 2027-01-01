//! A YubiKey (or another FIDO2 key) through the programs of `libfido2` and
//! `pam-u2f`. What they say goes through pipes, never through arguments. Also
//! used by root (`niwoe-yubikey`): fixed paths, and nothing of the caller's
//! environment.

use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use zeroize::Zeroizing;

/// Where the programs are.
const PROGRAMS: &str = "/usr/bin";
/// The key itself gives up after half a minute.
const PATIENCE: Duration = Duration::from_secs(35);
const LOOK: Duration = Duration::from_millis(40);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trouble {
    /// `libfido2` is not installed.
    NoPrograms,
    NotPluggedIn,
    /// One is plugged in, but not the one that sealed it.
    Another,
    NotTouched,
    /// It wants its PIN, which nobody can be asked for here.
    WantsPin,
    Stopped,
    /// It answered, but what it said does not open it.
    Wrong,
    Failed,
}

/// Ends the waiting for a touch.
#[derive(Debug, Clone, Default)]
pub struct Stop(Arc<AtomicBool>);

impl Stop {
    pub fn stop(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub fn stopped(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// The devices, as `fido2-token -L` names them.
pub fn plugged_in(stop: &Stop) -> Result<Vec<String>, Trouble> {
    let said = ask("fido2-token", &["-L"], "", stop)?;
    Ok(devices(&said))
}

fn devices(said: &str) -> Vec<String> {
    let path = |line: &str| {
        let (path, _) = line.split_once(": ")?;
        path.starts_with("/dev/").then(|| path.to_owned())
    };
    said.lines().filter_map(path).collect()
}

/// Run one of the programs. What it says is a few lines: they fit in the pipe.
pub fn ask(
    program: &str,
    args: &[&str],
    question: &str,
    stop: &Stop,
) -> Result<Zeroizing<String>, Trouble> {
    if stop.stopped() {
        return Err(Trouble::Stopped);
    }
    // In a session of its own it has no terminal to ask for a PIN.
    let started = Command::new(format!("{PROGRAMS}/setsid"))
        .arg("-w")
        .arg(format!("{PROGRAMS}/{program}"))
        .args(args)
        .env_clear()
        .env("LC_ALL", "C")
        .current_dir("/")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    let mut child = started.map_err(|_| Trouble::NoPrograms)?;
    if let Some(mut hears) = child.stdin.take() {
        let _ = hears.write_all(question.as_bytes());
    }
    let started = Instant::now();
    let ended = loop {
        match child.try_wait() {
            Ok(Some(ended)) => break ended,
            Ok(None) if !stop.stopped() && started.elapsed() < PATIENCE => {
                std::thread::sleep(LOOK);
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(match stop.stopped() {
                    true => Trouble::Stopped,
                    false => Trouble::NotTouched,
                });
            }
        }
    };
    let mut said = Zeroizing::new(String::with_capacity(4096));
    let mut wrong = String::new();
    if let Some(mut out) = child.stdout.take() {
        let _ = out.read_to_string(&mut said);
    }
    if let Some(mut out) = child.stderr.take() {
        let _ = out.read_to_string(&mut wrong);
    }
    match ended.success() {
        true => Ok(said),
        false => Err(trouble(ended.code(), &wrong)),
    }
}

fn trouble(code: Option<i32>, said: &str) -> Trouble {
    let says = |words: &[&str]| words.iter().any(|w| said.contains(w));
    if code == Some(127) || says(&["failed to execute"]) {
        Trouble::NoPrograms
    } else if says(&[
        "ACTION_TIMEOUT",
        "UP_REQUIRED",
        "KEEPALIVE_CANCEL",
        "ERR_TIMEOUT",
    ]) {
        Trouble::NotTouched
    } else if says(&["ERR_PIN", "ERR_UV", "PUAT_REQUIRED", "failed to read pin"]) {
        Trouble::WantsPin
    } else if says(&["NO_CREDENTIALS", "INVALID_CREDENTIAL"]) {
        Trouble::Another
    } else {
        Trouble::Failed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn devices_and_troubles_are_understood() {
        let said = "/dev/hidraw6: vendor=0x1050, product=0x0407 (Yubico YubiKey)\nrubbish\n";
        assert_eq!(devices(said), ["/dev/hidraw6"]);
        let of = |said| trouble(Some(1), said);
        assert_eq!(
            of("fido_dev_get_assert: FIDO_ERR_NO_CREDENTIALS"),
            Trouble::Another
        );
        assert_eq!(
            of("fido_dev_get_assert: FIDO_ERR_ACTION_TIMEOUT"),
            Trouble::NotTouched
        );
        assert_eq!(
            of("fido_dev_make_cred: FIDO_ERR_PIN_REQUIRED"),
            Trouble::WantsPin
        );
        assert_eq!(of("error: failed to read pin"), Trouble::WantsPin);
        assert_eq!(of("fido_dev_open: FIDO_ERR_TX"), Trouble::Failed);
        assert_eq!(trouble(Some(127), ""), Trouble::NoPrograms);
    }
}

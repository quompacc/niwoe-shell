//! "Testen" for the microphone: a few seconds are recorded and played back.
//! The recording stays in this process's memory; no file is written.

use std::io::{Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::time::Duration;

const RATE: usize = 48_000;
const SECONDS: usize = 4;
/// 16 bits, one channel.
const WANTED: usize = RATE * SECONDS * 2;
/// Headphones first switch to their headset mode.
const DEADLINE: Duration = Duration::from_secs(10);
/// Quieter than this at its loudest is nothing heard (of 32767).
const SILENCE: u16 = 160;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum MicTest {
    #[default]
    Idle,
    Recording,
    Playing,
    /// The microphone gave nothing but silence.
    Silent,
    Failed,
}

impl MicTest {
    pub(crate) fn busy(self) -> bool {
        matches!(self, Self::Recording | Self::Playing)
    }
}

static STATE: AtomicU8 = AtomicU8::new(MicTest::Idle as u8);
static RUNNING: AtomicBool = AtomicBool::new(false);

pub(super) fn state() -> MicTest {
    let now = STATE.load(Ordering::Acquire);
    [
        MicTest::Recording,
        MicTest::Playing,
        MicTest::Silent,
        MicTest::Failed,
    ]
    .into_iter()
    .find(|state| *state as u8 == now)
    .unwrap_or_default()
}

fn set(state: MicTest) {
    STATE.store(state as u8, Ordering::Release);
    super::show_state();
}

/// Record and play back on a thread of its own; one test at a time.
pub(crate) fn start() {
    if RUNNING.swap(true, Ordering::AcqRel) {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("niwoe-mic-test".into())
        .spawn(|| {
            set(MicTest::Recording);
            let end = run();
            RUNNING.store(false, Ordering::Release);
            set(end);
        });
    if let Err(error) = spawned {
        RUNNING.store(false, Ordering::Release);
        tracing::warn!("microphone test not started: {error}");
    }
}

fn run() -> MicTest {
    let Some(sound) = record() else {
        return MicTest::Failed;
    };
    if loudest(&sound) < SILENCE {
        return MicTest::Silent;
    }
    set(MicTest::Playing);
    if play(&sound) {
        MicTest::Idle
    } else {
        MicTest::Failed
    }
}

fn pw(program: &str) -> Command {
    let mut command = Command::new(program);
    command
        .args(["--raw", "--format=s16", "--rate=48000", "--channels=1", "-"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command
}

fn record() -> Option<Vec<u8>> {
    let mut child = pw("pw-record").stdout(Stdio::piped()).spawn().ok()?;
    let mut stdout = child.stdout.take()?;
    let (done, end) = std::sync::mpsc::channel::<()>();
    let guard = std::thread::spawn(move || {
        // Ends the recording when it is complete, or gives none in time.
        let _ = end.recv_timeout(DEADLINE);
        stop(child);
    });
    let mut sound = vec![0; WANTED];
    let read = stdout.read_exact(&mut sound);
    let _ = done.send(());
    let _ = guard.join();
    read.ok().map(|()| sound)
}

fn stop(mut child: Child) {
    let _ = child.kill();
    let _ = child.wait();
}

fn play(sound: &[u8]) -> bool {
    let Ok(mut child) = pw("pw-play").stdin(Stdio::piped()).spawn() else {
        return false;
    };
    let written = child
        .stdin
        .take()
        .is_some_and(|mut stdin| stdin.write_all(sound).is_ok());
    if !written {
        stop(child);
        return false;
    }
    child.wait().is_ok_and(|status| status.success())
}

fn loudest(sound: &[u8]) -> u16 {
    let (samples, _) = sound.as_chunks::<2>();
    samples
        .iter()
        .map(|sample| i16::from_le_bytes(*sample).unsigned_abs())
        .max()
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_is_told_from_sound() {
        assert_eq!(loudest(&[]), 0);
        assert!(loudest(&[3, 0, 250, 255]) < SILENCE);
        // The lowest value has no positive counterpart.
        assert_eq!(loudest(&[0, 0, 0, 128]), 32768);
    }

    #[test]
    fn only_a_running_test_is_busy() {
        assert!(MicTest::Recording.busy() && MicTest::Playing.busy());
        assert!(!MicTest::Idle.busy() && !MicTest::Silent.busy() && !MicTest::Failed.busy());
    }
}

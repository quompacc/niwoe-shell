//! Follows `pw-dump --monitor`, so the bar and the status menu show another
//! output or a volume set elsewhere (on the headphones, in a program) at
//! once. PipeWire reports; nothing polls.

use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::os::unix::process::CommandExt;
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::{mpsc, Mutex};
use std::time::{Duration, Instant};

/// One change arrives in several reports; one read for all.
const SETTLE: Duration = Duration::from_millis(150);
/// Before following again: PipeWire may start after the shell.
const PAUSE: Duration = Duration::from_secs(5);

/// After a device or a stream came or went, its volume is set by PipeWire
/// and not by a person. Headphones over Bluetooth change to their headset
/// mode while a program records and have another volume in it; the output
/// that comes back can even have the number of the one that left.
const REARRANGED: Duration = Duration::from_secs(2);

/// When a device or a stream came or went last.
static MOVED: Mutex<Option<Instant>> = Mutex::new(None);

/// Whether the volume may be another one without anybody having turned it.
pub(crate) fn is_rearranging() -> bool {
    let moved = MOVED.lock().ok().and_then(|moved| *moved);
    moved.is_some_and(|at| at.elapsed() < REARRANGED)
}

pub(crate) fn start() {
    let (news, changes) = mpsc::channel();
    let follow = move || loop {
        match follow_once(&news) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                tracing::warn!("pw-dump not found; changes of the sound show late");
                return;
            }
            Err(error) => tracing::warn!("pw-dump not started: {error}"),
            Ok(()) => tracing::debug!("pw-dump ended; following again"),
        }
        std::thread::sleep(PAUSE);
    };
    let read = move || {
        let mut headphones = super::headphones::Headphones::default();
        while changes.recv().is_ok() {
            std::thread::sleep(SETTLE);
            while changes.try_recv().is_ok() {}
            headphones.follow();
            super::show_state();
        }
    };
    for (name, work) in [
        ("niwoe-audio", Box::new(follow) as Box<dyn FnOnce() + Send>),
        ("niwoe-audio-read", Box::new(read)),
    ] {
        if let Err(error) = std::thread::Builder::new().name(name.into()).spawn(work) {
            tracing::warn!("{name} not started: {error}");
        }
    }
}

fn follow_once(news: &mpsc::Sender<()>) -> std::io::Result<()> {
    let (mut child, stdout) = monitor()?;
    let mut filter = Filter::default();
    for line in BufReader::new(stdout).lines().map_while(Result::ok) {
        let Some(report) = filter.report(&line) else {
            continue;
        };
        if report == Report::Moved {
            if let Ok(mut moved) = MOVED.lock() {
                *moved = Some(Instant::now());
            }
        }
        if news.send(()).is_err() {
            break;
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    Ok(())
}

fn monitor() -> std::io::Result<(Child, ChildStdout)> {
    let mut command = Command::new("pw-dump");
    command
        .args(["--monitor", "--color=never"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    // SAFETY: prctl is async-signal-safe; it only ties the monitor's life
    // to the shell so it never outlives a crash.
    unsafe {
        command.pre_exec(|| {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
            Ok(())
        });
    }
    let mut child = command.spawn()?;
    let stdout = child.stdout.take().ok_or(std::io::ErrorKind::BrokenPipe)?;
    Ok((child, stdout))
}

/// Picks the reports about devices, their nodes and the chosen defaults.
/// Programs that come and go are none: our own `wpctl` is one of them, and
/// reading would report itself without end.
#[derive(Default)]
struct Filter {
    id: u32,
    /// What was reported, and whether sound goes through it.
    known: HashMap<u32, bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Report {
    /// Something there is another than before.
    Changed,
    /// A device or a stream came or went.
    Moved,
}

impl Filter {
    fn report(&mut self, line: &str) -> Option<Report> {
        // An object's own fields stand four spaces deep.
        let field = line.strip_prefix("    \"")?;
        if let Some(id) = field.strip_prefix("id\": ") {
            self.id = id.trim_end_matches(',').parse().unwrap_or(0);
            return None;
        }
        let moved = |sound| {
            if sound {
                Report::Moved
            } else {
                Report::Changed
            }
        };
        if let Some(kind) = field.strip_prefix("type\": \"PipeWire:Interface:") {
            let sound = ["Node\"", "Device\""].iter().any(|n| kind.starts_with(n));
            if !sound && !kind.starts_with("Metadata\"") {
                return None;
            }
            let new = self.known.insert(self.id, sound).is_none();
            return Some(moved(sound && new));
        }
        // Gone: only its number is reported.
        if !field.starts_with("info\": null") {
            return None;
        }
        self.known.remove(&self.id).map(moved)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a whole report says: the most of its lines.
    fn read(filter: &mut Filter, report: &str) -> Option<Report> {
        let said: Vec<_> = report.lines().filter_map(|l| filter.report(l)).collect();
        let moved = said.iter().find(|r| **r == Report::Moved);
        moved.or(said.first()).copied()
    }

    fn there(id: u32, kind: &str) -> String {
        format!("    \"id\": {id},\n    \"type\": \"PipeWire:Interface:{kind}\",\n")
    }

    fn gone(id: u32) -> String {
        format!("    \"id\": {id},\n    \"info\": null\n")
    }

    #[test]
    fn our_own_reading_is_no_news() {
        let mut filter = Filter::default();
        assert_eq!(read(&mut filter, &there(80, "Client")), None);
        assert_eq!(read(&mut filter, &gone(80)), None);
    }

    #[test]
    fn devices_and_defaults_are_news_also_when_they_leave() {
        let mut filter = Filter::default();
        for (id, kind) in [(73, "Node"), (70, "Device"), (42, "Metadata")] {
            assert!(read(&mut filter, &there(id, kind)).is_some(), "{kind}");
        }
        assert!(read(&mut filter, &gone(73)).is_some());
        assert_eq!(read(&mut filter, &gone(73)), None);
    }

    #[test]
    fn a_volume_somebody_turns_is_told_from_an_output_that_comes_back() {
        let mut filter = Filter::default();
        let mut says = |report: String| read(&mut filter, &report);
        assert_eq!(says(there(41, "Node")), Some(Report::Moved));
        // Turned on the headphones: the same output again.
        assert_eq!(says(there(41, "Node")), Some(Report::Changed));
        // The headset mode: it goes, and comes with the same number.
        assert_eq!(says(gone(41)), Some(Report::Moved));
        assert_eq!(says(there(41, "Node")), Some(Report::Moved));
        // Another default is no device that moved.
        assert_eq!(says(there(42, "Metadata")), Some(Report::Changed));
        assert_eq!(says(there(42, "Metadata")), Some(Report::Changed));
    }
}

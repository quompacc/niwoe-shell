//! Follows `pw-dump --monitor`, so the bar and the status menu show another
//! output or a volume set elsewhere (on the headphones, in a program) at
//! once. PipeWire reports; nothing polls.

use std::collections::HashSet;
use std::io::{BufRead, BufReader};
use std::os::unix::process::CommandExt;
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

/// One change arrives in several reports; one read for all.
const SETTLE: Duration = Duration::from_millis(150);
/// Before following again: PipeWire may start after the shell.
const PAUSE: Duration = Duration::from_secs(5);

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
        if filter.is_news(&line) && news.send(()).is_err() {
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
    known: HashSet<u32>,
}

impl Filter {
    fn is_news(&mut self, line: &str) -> bool {
        // An object's own fields stand four spaces deep.
        let Some(field) = line.strip_prefix("    \"") else {
            return false;
        };
        if let Some(id) = field.strip_prefix("id\": ") {
            self.id = id.trim_end_matches(',').parse().unwrap_or(0);
            return false;
        }
        if let Some(kind) = field.strip_prefix("type\": \"PipeWire:Interface:") {
            let news = ["Node\"", "Device\"", "Metadata\""]
                .iter()
                .any(|name| kind.starts_with(name));
            if news {
                self.known.insert(self.id);
            }
            return news;
        }
        // Gone: only its number is reported.
        field.starts_with("info\": null") && self.known.remove(&self.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn news(filter: &mut Filter, report: &str) -> bool {
        report
            .lines()
            .fold(false, |news, line| filter.is_news(line) | news)
    }

    #[test]
    fn our_own_reading_is_no_news() {
        let mut filter = Filter::default();
        let came = "[\n  {\n    \"id\": 80,\n    \"type\": \"PipeWire:Interface:Client\",\n    \"info\": {\n";
        assert!(!news(&mut filter, came));
        let left = "[\n  {\n    \"id\": 80,\n    \"info\": null\n  }\n]\n";
        assert!(!news(&mut filter, left));
    }

    #[test]
    fn devices_and_defaults_are_news_also_when_they_leave() {
        let mut filter = Filter::default();
        for (id, kind) in [(73, "Node"), (70, "Device"), (42, "Metadata")] {
            let came = format!("    \"id\": {id},\n    \"type\": \"PipeWire:Interface:{kind}\",\n");
            assert!(news(&mut filter, &came), "{kind}");
        }
        let left = "    \"id\": 73,\n    \"info\": null\n";
        assert!(news(&mut filter, left));
        assert!(!news(&mut filter, left));
    }
}

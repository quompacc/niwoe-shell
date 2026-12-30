//! Follows one run of pacman line by line: the phase, a progress
//! fraction, the point of no return, the packages done and the errors.
//! Pure, so it is tested with recorded output.

use crate::parse::{classify, ErrorKind, Line};
use crate::runner::Flow;

/// What the service is doing; sent as the `Phase` signal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Idle,
    Refreshing,
    Resolving,
    Snapshot,
    /// The keys that packages are checked with come first.
    SelfUpdate,
    Downloading,
    Unpacking,
    Configuring,
    Removing,
    /// The system returns to a snapshot.
    Restoring,
}

impl Phase {
    pub fn id(self) -> &'static str {
        match self {
            Phase::Idle => "idle",
            Phase::Refreshing => "refreshing",
            Phase::Resolving => "resolving",
            Phase::Snapshot => "snapshot",
            Phase::SelfUpdate => "self-update",
            Phase::Downloading => "downloading",
            Phase::Unpacking => "unpacking",
            Phase::Configuring => "configuring",
            Phase::Removing => "removing",
            Phase::Restoring => "restoring",
        }
    }
}

/// Shares of the bar: downloading up to 40 %, changing up to 90 %, then the
/// hooks. Removing has no download.
const DOWNLOAD_SHARE: f64 = 0.4;
const HOOKS_AT: f64 = 0.9;

#[derive(Debug, Default, PartialEq)]
pub struct Step {
    pub phase: Option<Phase>,
    pub progress: Option<(f64, String)>,
    pub flow: Option<Flow>,
    /// Worth showing in the log (download progress lines are not).
    pub log: bool,
}

#[derive(Debug)]
pub struct Tracker {
    total: usize,
    removing: bool,
    files: usize,
    changing: usize,
    pub committed: bool,
    pub locked: bool,
    hooks: bool,
    /// Packages whose change began.
    pub done: Vec<String>,
    pub errors: Vec<(ErrorKind, String)>,
    pub last_err_line: Option<String>,
}

impl Tracker {
    pub fn new(total: usize, removing: bool) -> Self {
        Self {
            total: total.max(1),
            removing,
            files: 0,
            changing: 0,
            committed: false,
            locked: false,
            hooks: false,
            done: Vec::new(),
            errors: Vec::new(),
            last_err_line: None,
        }
    }

    fn fraction(&self, part: f64) -> f64 {
        (part / self.total as f64).clamp(0.0, 1.0)
    }

    fn commit(&mut self, step: &mut Step) {
        if !self.committed {
            self.committed = true;
            step.flow = Some(Flow::Committed);
        }
    }

    pub fn feed(&mut self, line: &str, from_stderr: bool) -> Step {
        let mut step = Step {
            // A question pacman answers itself (`--noconfirm`) tells nothing.
            log: !line.trim().is_empty() && !line.trim_end().ends_with("[Y/n]"),
            ..Step::default()
        };
        if from_stderr && step.log {
            self.last_err_line = Some(line.trim().to_string());
        }
        match classify(line) {
            Line::Download(name) => {
                step.phase = (self.files == 0).then_some(Phase::Downloading);
                let done = self.fraction(self.files as f64);
                self.files += 1;
                step.progress = Some((DOWNLOAD_SHARE * done, name.to_string()));
            }
            Line::Verifying => {
                if self.files > 0 {
                    step.progress = Some((DOWNLOAD_SHARE, String::new()));
                }
            }
            Line::Processing => {
                step.phase = Some(if self.removing {
                    Phase::Removing
                } else {
                    Phase::Unpacking
                });
                self.commit(&mut step);
            }
            Line::Changing(name) => {
                self.commit(&mut step);
                self.changing += 1;
                let from = if self.removing { 0.0 } else { DOWNLOAD_SHARE };
                let done = self.fraction(self.changing as f64);
                step.progress = Some((from + (HOOKS_AT - from) * done, name.to_string()));
                if !self.done.iter().any(|n| n == name) {
                    self.done.push(name.to_string());
                }
            }
            Line::Hooks => {
                self.hooks = true;
                step.phase = Some(Phase::Configuring);
            }
            Line::Hook { number, of } if self.hooks => {
                let done = (f64::from(number) / f64::from(of)).clamp(0.0, 1.0);
                step.progress = Some((HOOKS_AT + (1.0 - HOOKS_AT) * done, String::new()));
            }
            Line::Locked => {
                self.locked = true;
                step.flow = Some(Flow::Abort);
            }
            Line::Error(kind) => {
                if self.errors.len() < 32 {
                    let text = line.trim();
                    let text = text.strip_prefix("error: ").unwrap_or(text);
                    self.errors.push((kind, text.to_string()));
                }
            }
            Line::Hook { .. } | Line::Other => {}
        }
        step
    }

    /// The error that explains the failure best, with its line.
    pub fn worst_error(&self) -> Option<&(ErrorKind, String)> {
        self.errors.iter().min_by_key(|(kind, _)| *kind)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INSTALL_OK: &str = include_str!("../tests/fixtures/install-ok.txt");
    const DOWNLOAD_UPDATE: &str = include_str!("../tests/fixtures/download-update.txt");
    const UPDATE_OK: &str = include_str!("../tests/fixtures/update-ok.txt");
    const REMOVE_OK: &str = include_str!("../tests/fixtures/remove-ok.txt");

    fn feed_all(tracker: &mut Tracker, text: &str) -> Vec<Step> {
        text.lines().map(|l| tracker.feed(l, false)).collect()
    }

    fn fractions(steps: &[Step]) -> Vec<f64> {
        steps
            .iter()
            .filter_map(|s| s.progress.as_ref().map(|p| p.0))
            .collect()
    }

    #[test]
    fn a_recorded_update_walks_through_the_phases() {
        let mut download = Tracker::new(2, false);
        let mut all = fractions(&feed_all(&mut download, DOWNLOAD_UPDATE));
        assert!(!download.committed && download.done.is_empty());
        let mut t = Tracker::new(2, false);
        let steps = feed_all(&mut t, UPDATE_OK);
        let phases: Vec<_> = steps.iter().filter_map(|s| s.phase).collect();
        assert_eq!(phases, [Phase::Unpacking, Phase::Configuring]);
        let commits = steps
            .iter()
            .filter(|s| s.flow == Some(Flow::Committed))
            .count();
        assert_eq!(commits, 1);
        all.extend(fractions(&steps));
        assert!(all.windows(2).all(|w| w[0] <= w[1]), "{all:?}");
        assert_eq!(all.first(), Some(&0.0));
        assert_eq!(all.last(), Some(&1.0));
        assert_eq!(t.done, ["archlinux-keyring", "nano"]);
    }

    #[test]
    fn recorded_install_and_remove() {
        let mut t = Tracker::new(1, false);
        feed_all(&mut t, INSTALL_OK);
        assert_eq!(t.done, ["sl"]);
        assert!(t.committed && t.errors.is_empty());
        assert!(!t.feed(":: Proceed with installation? [Y/n] ", false).log);
        let mut t = Tracker::new(1, true);
        let steps = feed_all(&mut t, REMOVE_OK);
        assert_eq!(steps.iter().find_map(|s| s.phase), Some(Phase::Removing));
        assert_eq!(t.done, ["sl"]);
    }

    #[test]
    fn a_lock_aborts_and_errors_rank() {
        let mut t = Tracker::new(2, false);
        let step = t.feed(
            "error: failed to init transaction (unable to lock database)",
            true,
        );
        assert_eq!(step.flow, Some(Flow::Abort));
        assert!(t.locked);
        t.feed(
            "error: failed to commit transaction (unexpected error)",
            true,
        );
        t.feed("error: sl: signature from \"x\" is invalid", true);
        let (kind, text) = t.worst_error().unwrap();
        assert_eq!(*kind, ErrorKind::Signature);
        assert_eq!(text, "sl: signature from \"x\" is invalid");
    }

    #[test]
    fn progress_never_exceeds_one_with_more_packages_than_planned() {
        let mut t = Tracker::new(1, false);
        for i in 0..5 {
            let step = t.feed(&format!("installing p{i}..."), false);
            assert!(step.progress.unwrap().0 <= 1.0);
        }
    }
}

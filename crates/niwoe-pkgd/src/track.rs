//! Follows one xbps transaction line by line: the phase, a progress
//! fraction, the point of no return, the packages done and the errors.
//! Pure, so it is tested with recorded output.

use crate::parse::{classify, split_pkgver, ErrorKind, Line};
use crate::runner::Flow;

/// What the service is doing; sent as the `Phase` signal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Idle,
    Refreshing,
    Resolving,
    Snapshot,
    SelfUpdate,
    Downloading,
    Unpacking,
    Configuring,
    Removing,
    Reconfiguring,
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
            Phase::Reconfiguring => "reconfiguring",
            Phase::Restoring => "restoring",
        }
    }
}

/// Shares of the bar: downloading up to 40 %, unpacking up to 80 %, then
/// configuring. Removing has only one part.
const DOWNLOAD_SHARE: f64 = 0.4;
const UNPACK_SHARE: f64 = 0.4;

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
    files: Vec<String>,
    changing: usize,
    configured: usize,
    pub committed: bool,
    pub lock_wait: bool,
    pub done: Vec<String>,
    pub errors: Vec<(ErrorKind, String)>,
    pub last_err_line: Option<String>,
}

impl Tracker {
    pub fn new(total: usize, removing: bool) -> Self {
        Self {
            total: total.max(1),
            removing,
            files: Vec::new(),
            changing: 0,
            configured: 0,
            committed: false,
            lock_wait: false,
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
            log: !line.trim().is_empty(),
            ..Step::default()
        };
        if from_stderr && step.log {
            self.last_err_line = Some(line.trim().to_string());
        }
        match classify(line) {
            Line::Downloading => step.phase = Some(Phase::Downloading),
            Line::DownloadProgress { file, percent } => {
                step.log = false;
                if let Some(pkgver) = file.strip_suffix(".xbps").and_then(|f| f.rsplit_once('.')) {
                    let pkgver = pkgver.0;
                    if !self.files.iter().any(|f| f == pkgver) && self.files.len() < self.total {
                        self.files.push(pkgver.to_string());
                    }
                    let done =
                        self.files.len().saturating_sub(1) as f64 + f64::from(percent) / 100.0;
                    step.progress = Some((
                        DOWNLOAD_SHARE * self.fraction(done),
                        name_of(pkgver).to_string(),
                    ));
                }
            }
            Line::Unpacking => {
                step.phase = Some(Phase::Unpacking);
                self.commit(&mut step);
            }
            Line::PkgdbUpgrade => self.commit(&mut step),
            Line::Changing(pkgver) => {
                self.commit(&mut step);
                if self.removing {
                    step.phase = Some(Phase::Removing);
                }
                self.changing += 1;
                let share = if self.removing {
                    self.fraction(self.changing as f64)
                } else {
                    DOWNLOAD_SHARE + UNPACK_SHARE * self.fraction(self.changing as f64)
                };
                step.progress = Some((share, name_of(pkgver).to_string()));
            }
            Line::Configuring => step.phase = Some(Phase::Configuring),
            Line::Configure(pkgver) => {
                self.configured += 1;
                let rest = 1.0 - DOWNLOAD_SHARE - UNPACK_SHARE;
                step.progress = Some((
                    DOWNLOAD_SHARE + UNPACK_SHARE + rest * self.fraction(self.configured as f64),
                    name_of(pkgver).to_string(),
                ));
            }
            Line::Done(pkgver) => {
                let name = name_of(pkgver).to_string();
                if !self.done.contains(&name) {
                    self.done.push(name);
                }
            }
            Line::LockWait => {
                self.lock_wait = true;
                step.flow = Some(Flow::Abort);
            }
            Line::Error(kind) => {
                if self.errors.len() < 32 {
                    let text = line.trim();
                    let text = text.strip_prefix("ERROR: ").unwrap_or(text);
                    self.errors.push((kind, text.to_string()));
                }
            }
            Line::Syncing | Line::Verifying | Line::Collecting | Line::Other => {}
        }
        step
    }

    /// The error that explains the failure best, with its line.
    pub fn worst_error(&self) -> Option<&(ErrorKind, String)> {
        self.errors.iter().min_by_key(|(kind, _)| *kind)
    }
}

fn name_of(pkgver: &str) -> &str {
    split_pkgver(pkgver).map(|(n, _)| n).unwrap_or(pkgver)
}

#[cfg(test)]
mod tests {
    use super::*;

    const INSTALL_OK: &str = include_str!("../tests/fixtures/install-ok.txt");
    const REMOVE_OK: &str = include_str!("../tests/fixtures/remove-ok.txt");
    /// The full update of 20.12.2026 in the VM (glib and a kernel, with the
    /// output of dracut and GRUB in between), from the `Log` signals.
    const UPDATE_KERNEL: &str = include_str!("../tests/fixtures/update-kernel-glib-recorded.txt");

    fn feed_all(tracker: &mut Tracker, text: &str) -> Vec<Step> {
        text.lines().map(|l| tracker.feed(l, false)).collect()
    }

    #[test]
    fn recorded_install_walks_through_the_phases() {
        let mut t = Tracker::new(1, false);
        let steps = feed_all(&mut t, INSTALL_OK);
        let phases: Vec<_> = steps.iter().filter_map(|s| s.phase).collect();
        assert_eq!(
            phases,
            [Phase::Downloading, Phase::Unpacking, Phase::Configuring]
        );
        let commits = steps
            .iter()
            .filter(|s| s.flow == Some(Flow::Committed))
            .count();
        assert_eq!(commits, 1, "committed exactly once, at unpacking");
        let fractions: Vec<f64> = steps
            .iter()
            .filter_map(|s| s.progress.as_ref().map(|p| p.0))
            .collect();
        assert!(fractions.windows(2).all(|w| w[0] <= w[1]), "{fractions:?}");
        assert_eq!(*fractions.last().unwrap(), 1.0);
        assert_eq!(t.done, ["sl"]);
        assert!(t.errors.is_empty());
        // Download progress is for the bar, not for the log.
        assert!(steps.iter().any(|s| s.progress.is_some() && !s.log));
    }

    #[test]
    fn recorded_kernel_update_reads_cleanly() {
        let mut t = Tracker::new(2, false);
        let steps = feed_all(&mut t, UPDATE_KERNEL);
        let phases: Vec<_> = steps.iter().filter_map(|s| s.phase).collect();
        assert_eq!(
            phases,
            [Phase::Downloading, Phase::Unpacking, Phase::Configuring]
        );
        let commits = steps
            .iter()
            .filter(|s| s.flow == Some(Flow::Committed))
            .count();
        assert_eq!(commits, 1, "committed once, at unpacking");
        let fractions: Vec<f64> = steps
            .iter()
            .filter_map(|s| s.progress.as_ref().map(|p| p.0))
            .collect();
        assert!(fractions.windows(2).all(|w| w[0] <= w[1]), "{fractions:?}");
        assert_eq!(*fractions.last().unwrap(), 1.0);
        assert_eq!(t.done, ["glib", "linux6.18"]);
        // dracut ("Could not find …") and GRUB ("Warning: os-prober …")
        // talk a lot; none of it is an xbps error.
        assert!(t.errors.is_empty(), "{:?}", t.errors);
        assert!(!t.lock_wait);
        assert_eq!(
            crate::parse::restart_reason(&t.done),
            Some("Neuer Kernel installiert")
        );
    }

    #[test]
    fn recorded_remove_commits_at_the_first_removal() {
        let mut t = Tracker::new(1, true);
        let steps = feed_all(&mut t, REMOVE_OK);
        assert!(steps.iter().any(|s| s.phase == Some(Phase::Removing)));
        assert!(t.committed);
        assert_eq!(t.done, ["sl"]);
    }

    #[test]
    fn lock_wait_aborts_and_errors_rank() {
        let mut t = Tracker::new(2, false);
        let step = t.feed("WARNING: package database locked, waiting...", true);
        assert_eq!(step.flow, Some(Flow::Abort));
        assert!(t.lock_wait);
        t.feed("ERROR: Transaction failed! see above for errors.", true);
        t.feed(
            "ERROR: cairo-1.18.6_1: the RSA signature is not valid!",
            true,
        );
        let (kind, text) = t.worst_error().unwrap();
        assert_eq!(*kind, ErrorKind::Signature);
        assert_eq!(text, "cairo-1.18.6_1: the RSA signature is not valid!");
        assert_eq!(
            t.last_err_line.as_deref(),
            Some("ERROR: cairo-1.18.6_1: the RSA signature is not valid!")
        );
    }

    #[test]
    fn progress_never_exceeds_one_with_more_packages_than_planned() {
        let mut t = Tracker::new(1, false);
        for i in 0..5 {
            let step = t.feed(&format!("p{i}-1.0_1: unpacking ..."), false);
            assert!(step.progress.unwrap().0 <= 1.0);
        }
    }
}

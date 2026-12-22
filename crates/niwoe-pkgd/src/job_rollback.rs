//! Back to a snapshot, and what follows from snapshots coming and going:
//! the entries in the boot menu and the systems set aside. The work is done
//! by the script `niwoe-rollback`, the same one the boot menu and the live
//! system use. Part of `job.rs`.

use super::{Fail, Job, Outcome, Stoppable, Tools};
use crate::parse::Effect;
use crate::track::{Phase, Tracker};

/// A system set aside stays this many days, then the next successful update
/// deletes it: it holds as much disk space as differs from the running one.
const KEEP_DAYS: &str = "14";

impl Job<'_> {
    /// After a return the running system is the old one, set aside: what is
    /// changed now would be gone after the restart.
    pub(super) fn not_set_aside(&self) -> Result<(), Fail> {
        if self.snapshots.set_aside() {
            return Err(Fail::new(
                "restart-first",
                "the system returned to a snapshot",
            ));
        }
        Ok(())
    }

    /// Never stopped once it runs. The name must be in the list: the script
    /// gets nothing else.
    pub(super) fn rollback(&self, name: &str) -> Result<Outcome, Fail> {
        self.not_set_aside()?;
        self.database_free()?;
        if !self.snapshots.list().iter().any(|n| n == name) {
            return Err(Fail::new("no-snapshot", name));
        }
        self.sink.phase(Phase::Restoring, false);
        let program = Tools::program(&self.tools.rollback, &[name, "--ja"], &[]);
        let ran = self.exec(&program, Stoppable::No, Tracker::new(1, false), false)?;
        if !ran.finished.success() {
            return Err(Fail::new(
                "rollback-failed",
                ran.tracker.last_err_line.clone().unwrap_or_default(),
            ));
        }
        let reason = "Snapshot wiederhergestellt";
        if let Err(e) = crate::marker::write(&self.tools.marker_dir, reason) {
            self.log(&format!("Neustart-Hinweis nicht geschrieben: {e}"));
        }
        Ok(Outcome {
            success: true,
            snapshot: name.to_string(),
            effect: Effect::Restart,
            ..Outcome::default()
        })
    }

    /// The boot menu names the snapshots that are there now. Only logged
    /// when it fails: the change itself is done.
    pub(super) fn renew_boot_menu(&self) {
        self.helper(&["--startmenue"], "Startmenü nicht erneuert");
    }

    pub(super) fn remove_old_systems(&self) {
        self.helper(
            &["--aufraeumen", "--ja", "--tage", KEEP_DAYS],
            "Beiseitegelegte Systeme nicht aufgeräumt",
        );
    }

    fn helper(&self, args: &[&str], problem: &str) {
        if self.snapshots.support().is_err() || !self.tools.rollback.exists() {
            return;
        }
        let program = Tools::program(&self.tools.rollback, args, &[]);
        if let Err(fail) = self.simple(program, Stoppable::No, false) {
            self.log(&format!("{problem}: {}", fail.detail));
        }
    }
}

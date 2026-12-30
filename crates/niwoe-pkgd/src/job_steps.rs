//! The steps of a change that touch the system or prepare it: download,
//! transaction, the kernel's files, protected packages.
//! Part of `job.rs`.

use super::{Fail, Job, Kind, Stoppable, DOWNLOAD_LIMIT, QUERY_LIMIT};
use crate::names;
use crate::parse::{self, Planned};
use crate::runner::Program;
use crate::track::{Phase, Tracker};

/// A new kernel with its initramfs beside the old ones, and some reserve.
const KERNEL_BYTES: u64 = 300 << 20;

impl Job<'_> {
    /// Fetches what `kind` needs into pacman's cache and checks every
    /// signature, so the transaction that follows finds the files there.
    /// May be cancelled and has a time limit.
    pub(super) fn download(&self, kind: Kind, names: &[String], total: usize) -> Result<(), Fail> {
        let Some(program) = kind.download(self.tools, names) else {
            return Ok(());
        };
        if kind == Kind::Update {
            self.own_db()?;
        }
        self.fetch(program, total).map_err(|fail| {
            // The system's index is as old as the last update; the servers
            // keep only the newest version of a package.
            if kind == Kind::Install && fail.gone {
                Fail::new("update-first", fail.detail)
            } else {
                fail
            }
        })
    }

    pub(super) fn fetch(&self, program: Program, total: usize) -> Result<(), Fail> {
        self.sink.phase(Phase::Downloading, true);
        let tracker = Tracker::new(total, false);
        let ran = self.exec(&program, Stoppable::Yes(DOWNLOAD_LIMIT), tracker, false)?;
        Self::verdict(&ran)
    }

    /// The refreshed index takes the place of the system's.
    pub(super) fn adopt(&self) -> Result<(), Fail> {
        self.database_free()?;
        crate::pacman::adopt(self.tools)
            .map_err(|e| Fail::new("internal", format!("Paketverzeichnis: {e}")))
    }

    /// The transaction itself. Never stopped (see the module comment).
    pub(super) fn transact(
        &self,
        program: Program,
        total: usize,
        kind: Kind,
        changed: &mut Vec<String>,
    ) -> Result<(), Fail> {
        self.database_free()?;
        let phase = if kind == Kind::Remove {
            Phase::Removing
        } else {
            Phase::Unpacking
        };
        self.sink.phase(phase, false);
        self.begun.set(true);
        let tracker = Tracker::new(total, kind == Kind::Remove);
        let ran = self.exec(&program, Stoppable::No, tracker, false)?;
        changed.extend(ran.tracker.done.iter().cloned());
        Self::verdict(&ran)?;
        // pacman goes on when a package's script fails, and so do we; the
        // log says it. Whether the kernel starts is checked on its own.
        for (_, text) in &ran.tracker.errors {
            self.log(&format!("Nicht alles eingerichtet: {text}"));
        }
        self.sink.progress(1.0, "");
        Ok(())
    }

    /// An update that did not get to its end left an index newer than the
    /// system. Installing from it could break what is there: first the rest
    /// of the update.
    pub(super) fn nothing_pending(&self) -> Result<(), Fail> {
        // pacman's exit status is 1 when there is nothing to tell.
        let ran = self.exec(
            &self.tools.outdated(),
            Stoppable::Yes(QUERY_LIMIT),
            Tracker::new(1, false),
            true,
        )?;
        if ran.finished.stopped.is_some() || ran.tracker.worst_error().is_some() {
            Self::verdict(&ran)?;
        }
        let open = parse::parse_outdated(&ran.stdout);
        if open.is_empty() {
            Ok(())
        } else {
            Err(Fail::new("update-first", open.join(", ")))
        }
    }

    /// pacman also takes a group or something a package provides for a name.
    /// The administrator was asked about these names only.
    pub(super) fn exactly_these(&self, names: &[String], plan: &[Planned]) -> Result<(), Fail> {
        let missing: Vec<&String> = names
            .iter()
            .filter(|n| !plan.iter().any(|p| p.name == **n))
            .collect();
        if missing.is_empty() {
            return Ok(());
        }
        let installed = self.installed()?;
        let unknown: Vec<&str> = missing
            .into_iter()
            .filter(|n| !installed.iter().any(|(name, _)| name == *n))
            .map(String::as_str)
            .collect();
        if unknown.is_empty() {
            Ok(())
        } else {
            Err(Fail::new("not-found", unknown.join(", ")))
        }
    }

    /// Room for the snapshot and the update after it.
    pub(super) fn room_for_snapshot(&self) -> Result<(), Fail> {
        if self.snapshots.support().is_err() {
            return Ok(());
        }
        let free = self.snapshots.free_bytes().unwrap_or(0);
        if free < crate::snapshot::MIN_FREE_BYTES {
            return Err(Fail::new("low-space", format!("{} MiB free", free >> 20)));
        }
        Ok(())
    }

    /// pacman looks at the room for its own files only. When `/boot` is a
    /// file system of its own (encrypted installation) and full, a hook
    /// cannot write the initramfs and pacman still reports success.
    pub(super) fn room_for_kernels(&self, plan: &[Planned]) -> Result<(), Fail> {
        let kernels = plan.iter().filter(|p| parse::is_kernel(&p.name)).count() as u64;
        let Some(free) = self.snapshots.boot_free_bytes() else {
            return Ok(());
        };
        if kernels > 0 && free < kernels * KERNEL_BYTES {
            return Err(Fail::new(
                "boot-full",
                format!("/boot: {} MiB free", free >> 20),
            ));
        }
        Ok(())
    }

    /// Every kernel of `plan` is in `/boot` with its initramfs. The hook
    /// `niwoe-kernel` puts them there under their version. pacman's list of
    /// the package's files names that version; the folders beside it do not
    /// do, as the modules of the kernel that runs stay until the restart.
    pub(super) fn kernels_can_start(&self, plan: &[Planned]) -> Result<(), Fail> {
        let boot = &self.tools.boot;
        let filled = |name: String| boot.join(name).metadata().is_ok_and(|m| m.len() > 0);
        let mut broken = Vec::new();
        for p in plan.iter().filter(|p| parse::is_kernel(&p.name)) {
            let entry = format!("local/{}-{}/files", p.name, p.version);
            let Ok(files) = std::fs::read_to_string(self.tools.db.join(entry)) else {
                continue; // removed, or no kernel at all
            };
            let versions = files.lines().filter_map(|line| {
                line.strip_prefix("usr/lib/modules/")?
                    .strip_suffix("/vmlinuz")
            });
            broken.extend(
                versions
                    .filter(|v| {
                        !filled(format!("vmlinuz-{v}")) || !filled(format!("initramfs-{v}.img"))
                    })
                    .map(String::from),
            );
        }
        if broken.is_empty() {
            Ok(())
        } else {
            Err(Fail::new("kernel-not-ready", broken.join(", ")))
        }
    }

    /// After the change: old snapshots go only once it succeeded. A failed
    /// one keeps more, as the newest may already hold the broken state.
    /// When no transaction began, the new snapshot has no use.
    pub(super) fn tidy_snapshots(&self, taken: &mut String, success: bool) {
        use crate::snapshot::{KEEP, KEEP_AFTER_FAILURE};
        if taken.is_empty() {
            return;
        }
        if !self.begun.get() {
            match self.snapshots.discard(taken) {
                Ok(()) => {
                    self.log(&format!("Snapshot wieder entfernt: {taken}"));
                    taken.clear();
                }
                Err(e) => self.log(&format!("Snapshot {taken} nicht entfernt: {e}")),
            }
            return;
        }
        let keep = if success { KEEP } else { KEEP_AFTER_FAILURE };
        for note in self.snapshots.prune(keep, taken) {
            self.log(&note);
        }
    }

    /// Removing never takes away a package the system needs to start, to
    /// update itself or to show the desktop (`names.rs`). Checked against
    /// the plan, so it also covers what `-s` would take along. An
    /// installation removes nothing: pacman asks before it replaces a
    /// package, and without an answer it does not.
    pub(super) fn protect(kind: Kind, plan: &[Planned]) -> Result<(), Fail> {
        if kind != Kind::Remove {
            return Ok(());
        }
        let hit: Vec<&str> = plan
            .iter()
            .map(|p| p.name.as_str())
            .filter(|n| names::is_protected(n))
            .collect();
        if hit.is_empty() {
            Ok(())
        } else {
            Err(Fail::new("protected", hit.join(", ")))
        }
    }
}

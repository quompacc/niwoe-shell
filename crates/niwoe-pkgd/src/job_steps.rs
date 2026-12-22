//! The steps of a change that touch the system or prepare it: download,
//! transaction, configuring what is left, repair, protected packages.
//! Part of `job.rs`.

use super::{Fail, Job, Kind, Stoppable, Tools, DOWNLOAD_LIMIT, QUERY_LIMIT};
use crate::names;
use crate::parse::{self, Planned};
use crate::runner::Program;
use crate::track::{Phase, Tracker};

/// A kernel with its initramfs (up to 235 MB seen), and some reserve.
const KERNEL_BYTES: u64 = 300 << 20;

impl Job<'_> {
    /// Fetches the plan's packages into xbps' cache, so the transaction
    /// that follows finds them there. May be cancelled and has a time
    /// limit; xbps checks every file's signature again before it unpacks.
    /// When the files cannot go to the cache, xbps downloads them inside
    /// the transaction (then without cancel and time limit).
    pub(super) fn download(&self, plan: &[Planned]) -> Result<(), Fail> {
        let files: Vec<(String, String)> = crate::xbps::download_files(plan)
            .into_iter()
            .filter(|(_, file)| {
                let cached = self.tools.cache.join(file);
                !(cached.exists() && self.tools.cache.join(format!("{file}.sig2")).exists())
            })
            .collect();
        if files.is_empty() {
            return Ok(());
        }
        if let Some(conf) = crate::xbps::own_cachedir(&self.tools.conf_dirs) {
            self.log(&format!(
                "Eigener Paket-Cache in {}: xbps lädt selbst (ohne Abbruch).",
                conf.display()
            ));
            return Ok(());
        }
        if let Err(e) = crate::xbps::cache_dir(&self.tools.cache) {
            self.log(&format!(
                "Paket-Cache nicht nutzbar ({e}): xbps lädt selbst."
            ));
            return Ok(());
        }
        self.sink.phase(Phase::Downloading, true);
        let mut args = Vec::with_capacity(files.len() * 2);
        for (url, _) in &files {
            args.push(url.clone());
            args.push(format!("{url}.sig2"));
        }
        let mut program = Program::new(&self.tools.fetch, args);
        program.dir = self.tools.cache.clone();
        let ran = self.exec(
            &program,
            Stoppable::Yes(DOWNLOAD_LIMIT),
            Tracker::new(files.len(), false),
            false,
        )?;
        Self::verdict(&ran)
    }

    /// The transaction itself. Never stopped (see the module comment); on
    /// failure what xbps left unconfigured is configured.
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
        let ran = self.exec(
            &program,
            Stoppable::No,
            Tracker::new(total, kind == Kind::Remove),
            false,
        )?;
        changed.extend(ran.tracker.done.iter().cloned());
        if let Err(fail) = Self::verdict(&ran) {
            // xbps may have changed part of the system before it failed.
            let _ = self.configure_rest();
            return Err(fail);
        }
        // The plan may have counted packages xbps then left alone (held).
        self.sink.progress(1.0, "");
        Ok(())
    }

    /// `xbps-reconfigure -a` when packages were left unpacked. Never
    /// stopped.
    pub(super) fn configure_rest(&self) -> Result<(), Fail> {
        let open = parse::unconfigured(&self.installed(Stoppable::No)?);
        if open.is_empty() {
            return Ok(());
        }
        self.sink.phase(Phase::Reconfiguring, false);
        self.log(&format!("Nicht fertig eingerichtet: {}", open.join(", ")));
        let program = Tools::program(&self.tools.reconfigure, &["-a"], &[]);
        let ran = self.exec(
            &program,
            Stoppable::No,
            Tracker::new(open.len(), false),
            false,
        )?;
        let still = parse::unconfigured(&self.installed(Stoppable::No)?);
        if still.is_empty() && ran.finished.success() {
            return Ok(());
        }
        Err(Fail::new(
            "configure-failed",
            if still.is_empty() {
                ran.tracker.last_err_line.clone().unwrap_or_default()
            } else {
                still.join(", ")
            },
        ))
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

    /// xbps looks at the room on `/` only. When `/boot` is a file system
    /// of its own (encrypted installation) and full, the initramfs is not
    /// written and xbps still reports success.
    pub(super) fn room_for_kernels(&self, plan: &[Planned]) -> Result<(), Fail> {
        let kernels = plan
            .iter()
            .filter(|p| p.action != "remove" && parse::is_kernel(&p.name))
            .count() as u64;
        let Some(mut free) = self.snapshots.boot_free_bytes() else {
            return Ok(());
        };
        if kernels > 0 && free < kernels * KERNEL_BYTES {
            self.remove_old_kernels();
            free = self.snapshots.boot_free_bytes().unwrap_or(0);
        }
        if kernels > 0 && free < kernels * KERNEL_BYTES {
            return Err(Fail::new(
                "boot-full",
                format!("/boot: {} MiB free", free >> 20),
            ));
        }
        Ok(())
    }

    /// Removes the kernels nothing needs any more (`kernels.rs`) with
    /// Void's `vkpurge`, which also renews the boot menu. A problem here is
    /// only logged: the update itself is done.
    pub(super) fn remove_old_kernels(&self) {
        if !self.tools.vkpurge.exists() {
            return;
        }
        let needed =
            if self.snapshots.boot_free_bytes().is_some() && self.snapshots.support().is_ok() {
                match self.snapshots.kernels() {
                    Ok(needed) => needed,
                    Err(e) => {
                        self.log(&format!("Alte Kernel bleiben, Snapshots nicht lesbar: {e}"));
                        return;
                    }
                }
            } else {
                Vec::new()
            };
        let result = self
            .simple(
                Tools::program(&self.tools.vkpurge, &["list"], &[]),
                Stoppable::No,
                true,
            )
            .and_then(|listed| {
                let old = crate::kernels::to_remove(&listed, &needed);
                if old.is_empty() {
                    return Ok(());
                }
                self.log(&format!("Alte Kernel werden entfernt: {}", old.join(", ")));
                self.sink.phase(Phase::Removing, false);
                let mut args = vec!["rm"];
                args.extend(old.iter().map(String::as_str));
                self.simple(
                    Tools::program(&self.tools.vkpurge, &args, &[]),
                    Stoppable::No,
                    false,
                )
                .map(|_| ())
            });
        if let Err(fail) = result {
            self.log(&format!("Alte Kernel nicht entfernt: {}", fail.detail));
        }
    }

    /// Every kernel of `plan` that is now in `/boot` has its initramfs.
    /// Meta packages (`linux`) have no file there and are passed over.
    pub(super) fn kernels_can_start(&self, plan: &[Planned]) -> Result<(), Fail> {
        let boot = &self.tools.boot;
        let filled = |path: std::path::PathBuf| path.metadata().is_ok_and(|m| m.len() > 0);
        let broken: Vec<&str> = plan
            .iter()
            .filter(|p| p.action != "remove" && parse::is_kernel(&p.name))
            .map(|p| p.version.as_str())
            .filter(|v| boot.join(format!("vmlinuz-{v}")).exists())
            .filter(|v| !filled(boot.join(format!("initramfs-{v}.img"))))
            .collect();
        if broken.is_empty() {
            Ok(())
        } else {
            Err(Fail::new("kernel-not-ready", broken.join(", ")))
        }
    }

    /// `xbps-install -u NAME` installs a package that is not there yet. The
    /// question to the administrator speaks of updates only.
    pub(super) fn only_installed(&self, names: &[String]) -> Result<(), Fail> {
        if names.is_empty() {
            return Ok(());
        }
        let installed = self.installed(Stoppable::Yes(QUERY_LIMIT))?;
        let new: Vec<&str> = names
            .iter()
            .map(String::as_str)
            .filter(|n| !installed.iter().any(|(_, name, _)| name == n))
            .collect();
        if new.is_empty() {
            Ok(())
        } else {
            Err(Fail::new("not-installed", new.join(", ")))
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

    /// Packages a former run left half done (the service or the machine
    /// died during a transaction) are finished first. If that fails,
    /// nothing new is installed on top; updating and removing go on.
    pub(super) fn repair(&self) -> Result<(), Fail> {
        let open = parse::unconfigured(&self.installed(Stoppable::Yes(QUERY_LIMIT))?);
        if open.is_empty() {
            return Ok(());
        }
        self.log(&format!(
            "Von einem früheren Lauf nicht fertig: {}",
            open.join(", ")
        ));
        self.configure_rest()
    }

    /// Installing or removing never takes away a package the system needs
    /// to start, to update itself or to show the desktop (`names.rs`).
    /// Checked against the plan, so it also covers what `-R` would take
    /// along and virtual names. System updates are not checked: they come
    /// from the configured, signed repositories as they are.
    pub(super) fn protect(kind: Kind, plan: &[Planned]) -> Result<(), Fail> {
        if kind == Kind::Update {
            return Ok(());
        }
        let hit: Vec<&str> = plan
            .iter()
            .filter(|p| p.action == "remove" && names::is_protected(&p.name))
            .map(|p| p.name.as_str())
            .collect();
        if hit.is_empty() {
            Ok(())
        } else {
            Err(Fail::new("protected", hit.join(", ")))
        }
    }
}

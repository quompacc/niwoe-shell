//! Fake xbps programs for the job tests: shell scripts that answer each
//! argument vector with recorded (or, where marked `constructed`,
//! source-derived) output and log how they were called.

use super::*;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub(super) const SYNC_OK: &str = include_str!("../tests/fixtures/sync-ok.txt");
pub(super) const SYNC_FAIL: &str = include_str!("../tests/fixtures/sync-network-fail.txt");
pub(super) const DRY_UPDATE: &str = include_str!("../tests/fixtures/dryrun-update.txt");
pub(super) const DRY_INSTALL: &str = include_str!("../tests/fixtures/dryrun-install.txt");
pub(super) const DRY_REMOVE: &str = include_str!("../tests/fixtures/dryrun-remove.txt");
pub(super) const INSTALL_OK: &str = include_str!("../tests/fixtures/install-ok.txt");
pub(super) const REMOVE_OK: &str = include_str!("../tests/fixtures/remove-ok.txt");
pub(super) const UPDATE_OK: &str = include_str!("../tests/fixtures/update-constructed.txt");
pub(super) const CONFIGURE_FAIL: &str =
    include_str!("../tests/fixtures/configure-fail-constructed.txt");
pub(super) const XBPS_OUTDATED: &str =
    include_str!("../tests/fixtures/xbps-outdated-constructed.txt");

pub(super) const INSTALLED: &str = "ii cairo-1.18.4_1 Vector graphics\nii linux6.18-6.18.68_1 Kernel\nii xbps-0.60.6_1 pkg\nexit=0\n";
pub(super) const INSTALLED_OPEN: &str =
    "ii linux6.18-6.18.69_1 Kernel\nuu cairo-1.18.6_1 Vector graphics\nexit=0\n";
pub(super) const EMPTY_OK: &str = "exit=0\n";

/// One fake program: `(argument string, output file, condition)`.
pub(super) struct Fake {
    pub(super) dir: PathBuf,
    pub(super) log: PathBuf,
    pub(super) tools: Tools,
}

/// An answer: the arguments as one string, the fixture, flag files that
/// must exist (`+flag`) or not exist (`-flag`), a flag file the call
/// creates, and seconds to wait before answering (xbps' output then comes
/// all at once at the end, as glibc's buffer does).
pub(super) struct Answer<'a> {
    pub(super) args: &'a str,
    pub(super) fixture: &'a str,
    pub(super) when: &'a [&'a str],
    pub(super) sets: Option<&'a str>,
    pub(super) delay: u32,
}

pub(super) fn answer<'a>(args: &'a str, fixture: &'a str) -> Answer<'a> {
    Answer {
        args,
        fixture,
        when: &[],
        sets: None,
        delay: 0,
    }
}

impl Fake {
    pub(super) fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("niwoe-pkgd-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("calls.log");
        let tools = Tools {
            install: dir.join("xbps-install"),
            remove: dir.join("xbps-remove"),
            query: dir.join("xbps-query"),
            reconfigure: dir.join("xbps-reconfigure"),
            fetch: dir.join("xbps-fetch"),
            lock: dir.join("lock"),
            marker_dir: dir.join("run-niwoe"),
            output: dir.join("out"),
            cache: dir.join("cache"),
            conf_dirs: vec![dir.join("xbps.d")],
            boot: dir.join("boot"),
            vkpurge: dir.join("vkpurge"),
            rollback: dir.join("niwoe-rollback"),
        };
        Self { dir, log, tools }
    }

    pub(super) fn program(&self, path: &Path, answers: &[Answer<'_>]) {
        use std::os::unix::fs::PermissionsExt;
        let name = path.file_name().unwrap().to_str().unwrap();
        let mut script = format!(
            "#!/bin/sh\necho \"{name} $*\" >> '{}'\ncase \"$*\" in\n",
            self.log.display()
        );
        let mut by_args: Vec<(&str, Vec<&Answer<'_>>)> = Vec::new();
        for a in answers {
            match by_args.iter_mut().find(|(args, _)| *args == a.args) {
                Some((_, list)) => list.push(a),
                None => by_args.push((a.args, vec![a])),
            }
        }
        for (i, (args, list)) in by_args.iter().enumerate() {
            script.push_str(&format!("'{args}')\n"));
            for (j, a) in list.iter().enumerate() {
                let file = self.dir.join(format!("{name}-{i}-{j}.out"));
                let (body, code) = a.fixture.trim_end().rsplit_once("exit=").unwrap();
                std::fs::write(&file, body).unwrap();
                let mut test = vec!["true".to_string()];
                for flag in a.when {
                    let path = self.dir.join(&flag[1..]);
                    test.push(if flag.starts_with('+') {
                        format!("[ -e '{}' ]", path.display())
                    } else {
                        format!("[ ! -e '{}' ]", path.display())
                    });
                }
                let test = test.join(" && ");
                let set = a
                    .sets
                    .map(|f| format!("touch '{}'; ", self.dir.join(f).display()))
                    .unwrap_or_default();
                let delay = if a.delay > 0 {
                    format!("sleep {}; ", a.delay)
                } else {
                    String::new()
                };
                script.push_str(&format!(
                    "  if {test}; then {set}{delay}cat '{}'; exit {}; fi\n",
                    file.display(),
                    code.trim()
                ));
            }
            script.push_str("  exit 99;;\n");
        }
        script.push_str("*) echo \"unexpected: $*\" >&2; exit 98;;\nesac\n");
        std::fs::write(path, script).unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// `xbps-fetch`: logs the call, writes each URL's file into its
    /// working directory and shows progress; `slow` waits first.
    pub(super) fn fetcher(&self, slow: bool) {
        use std::os::unix::fs::PermissionsExt;
        let wait = if slow { "sleep 30\n" } else { "" };
        let script = format!(
            "#!/bin/sh\necho \"xbps-fetch $*\" >> '{}'\n{wait}for u in \"$@\"; do f=${{u##*/}}; echo data > \"$f\"; echo \"$f: [1KB 100%] 1MB/s ETA: 00m00s\"; done\n",
            self.log.display()
        );
        std::fs::write(&self.tools.fetch, script).unwrap();
        std::fs::set_permissions(&self.tools.fetch, std::fs::Permissions::from_mode(0o755))
            .unwrap();
    }

    pub(super) fn calls(&self) -> Vec<String> {
        std::fs::read_to_string(&self.log)
            .unwrap_or_default()
            .lines()
            .map(String::from)
            .collect()
    }

    pub(super) fn marker(&self) -> Option<String> {
        std::fs::read_to_string(self.tools.marker_dir.join(crate::marker::FILE)).ok()
    }
}

impl Drop for Fake {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[derive(Default)]
pub(super) struct Recorder {
    pub(super) phases: Mutex<Vec<(Phase, bool)>>,
    pub(super) progress: Mutex<Vec<f64>>,
    pub(super) log: Mutex<Vec<String>>,
    /// Asks for cancel as soon as this phase is reported (like a user who
    /// presses "Abbrechen" then).
    pub(super) cancel_at: Option<(Phase, std::sync::Arc<Control>)>,
}

impl Sink for Recorder {
    fn phase(&self, phase: Phase, cancellable: bool) {
        self.phases.lock().unwrap().push((phase, cancellable));
        if let Some((at, control)) = &self.cancel_at {
            if *at == phase {
                control.request_cancel();
            }
        }
    }
    fn progress(&self, fraction: f64, _item: &str) {
        self.progress.lock().unwrap().push(fraction);
    }
    fn log(&self, line: &str) {
        self.log.lock().unwrap().push(line.to_string());
    }
}

pub(super) struct FakeSnapshots {
    pub(super) btrfs: bool,
    pub(super) list: Vec<String>,
    pub(super) aside: bool,
    pub(super) free: u64,
    pub(super) fail: bool,
    pub(super) boot_free: Option<u64>,
    /// `None`: the snapshots cannot be read.
    pub(super) kernels: Option<Vec<String>>,
    pub(super) taken: Mutex<Vec<Reason>>,
    /// `prune KEEP` and `discard`, in order.
    pub(super) tidied: Mutex<Vec<String>>,
}

impl FakeSnapshots {
    pub(super) fn none() -> Self {
        Self {
            btrfs: false,
            list: Vec::new(),
            aside: false,
            free: u64::MAX,
            fail: false,
            boot_free: None,
            kernels: Some(Vec::new()),
            taken: Mutex::default(),
            tidied: Mutex::default(),
        }
    }
    pub(super) fn btrfs() -> Self {
        Self {
            btrfs: true,
            ..Self::none()
        }
    }
}

impl Snapshots for FakeSnapshots {
    fn support(&self) -> Result<(), String> {
        if self.btrfs {
            Ok(())
        } else {
            Err("ext4".into())
        }
    }
    fn list(&self) -> Vec<String> {
        self.list.clone()
    }
    fn set_aside(&self) -> bool {
        self.aside
    }
    fn free_bytes(&self) -> Option<u64> {
        Some(self.free)
    }
    fn boot_free_bytes(&self) -> Option<u64> {
        self.boot_free
    }
    fn kernels(&self) -> Result<Vec<String>, String> {
        self.kernels.clone().ok_or_else(|| "unreadable".into())
    }
    fn prune(&self, keep: usize, _taken: &str) -> Vec<String> {
        self.tidied.lock().unwrap().push(format!("prune {keep}"));
        Vec::new()
    }
    fn discard(&self, _taken: &str) -> Result<(), String> {
        self.tidied.lock().unwrap().push("discard".into());
        Ok(())
    }
    fn take(&self, reason: Reason) -> Result<String, String> {
        if self.fail {
            return Err("No space left on device (os error 28)".into());
        }
        self.taken.lock().unwrap().push(reason);
        Ok(format!("niwoe-20261220-143005-{}", reason.word()))
    }
}

pub(super) fn run(fake: &Fake, snaps: &FakeSnapshots, op: Operation) -> (Outcome, Recorder) {
    let sink = Recorder::default();
    let control = Control::default();
    let outcome = Job::new(&fake.tools, snaps, &sink, &control).run(&op);
    (outcome, sink)
}

/// Runs `op` and presses "cancel" when `phase` is reported.
pub(super) fn run_cancel_at(fake: &Fake, op: Operation, phase: Phase) -> (Outcome, Recorder) {
    cancel_at(fake, &FakeSnapshots::none(), op, phase)
}

pub(super) fn cancel_at(
    fake: &Fake,
    snaps: &FakeSnapshots,
    op: Operation,
    phase: Phase,
) -> (Outcome, Recorder) {
    let control = std::sync::Arc::new(Control::default());
    let sink = Recorder {
        cancel_at: Some((phase, control.clone())),
        ..Recorder::default()
    };
    let outcome = Job::new(&fake.tools, snaps, &sink, &control).run(&op);
    (outcome, sink)
}

pub(super) fn standard_update(fake: &Fake) {
    fake.fetcher(false);
    fake.program(
        &fake.tools.install,
        &[
            answer("-S", SYNC_OK),
            answer("-n -u", DRY_UPDATE),
            answer("-y -u", UPDATE_OK),
        ],
    );
    fake.program(&fake.tools.query, &[answer("-l", INSTALLED)]);
}

pub(super) const FETCH_UPDATE: &str = "xbps-fetch \
https://repo-de.voidlinux.org/current/cairo-1.18.6_1.x86_64.xbps \
https://repo-de.voidlinux.org/current/cairo-1.18.6_1.x86_64.xbps.sig2 \
https://repo-de.voidlinux.org/current/glib-2.88.3_3.x86_64.xbps \
https://repo-de.voidlinux.org/current/glib-2.88.3_3.x86_64.xbps.sig2 \
https://repo-de.voidlinux.org/current/linux6.18-6.18.69_1.x86_64.xbps \
https://repo-de.voidlinux.org/current/linux6.18-6.18.69_1.x86_64.xbps.sig2";

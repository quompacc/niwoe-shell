//! Whole operations against fake xbps programs: shell scripts that answer
//! each argument vector with recorded (or, where marked `constructed`,
//! source-derived) output and log how they were called.

use super::*;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const SYNC_OK: &str = include_str!("../tests/fixtures/sync-ok.txt");
const SYNC_FAIL: &str = include_str!("../tests/fixtures/sync-network-fail.txt");
const DRY_UPDATE: &str = include_str!("../tests/fixtures/dryrun-update.txt");
const DRY_INSTALL: &str = include_str!("../tests/fixtures/dryrun-install.txt");
const DRY_REMOVE: &str = include_str!("../tests/fixtures/dryrun-remove.txt");
const INSTALL_OK: &str = include_str!("../tests/fixtures/install-ok.txt");
const REMOVE_OK: &str = include_str!("../tests/fixtures/remove-ok.txt");
const UPDATE_OK: &str = include_str!("../tests/fixtures/update-constructed.txt");
const CONFIGURE_FAIL: &str = include_str!("../tests/fixtures/configure-fail-constructed.txt");
const XBPS_OUTDATED: &str = include_str!("../tests/fixtures/xbps-outdated-constructed.txt");

const INSTALLED: &str = "ii cairo-1.18.4_1 Vector graphics\nii linux6.18-6.18.68_1 Kernel\nii xbps-0.60.6_1 pkg\nexit=0\n";
const INSTALLED_OPEN: &str =
    "ii linux6.18-6.18.69_1 Kernel\nuu cairo-1.18.6_1 Vector graphics\nexit=0\n";
const EMPTY_OK: &str = "exit=0\n";

/// One fake program: `(argument string, output file, condition)`.
struct Fake {
    dir: PathBuf,
    log: PathBuf,
    tools: Tools,
}

/// An answer: the arguments as one string, the fixture, and optionally a
/// flag file that must exist (`+flag`) or not exist (`-flag`), and a flag
/// file the call creates.
struct Answer<'a> {
    args: &'a str,
    fixture: &'a str,
    when: Option<&'a str>,
    sets: Option<&'a str>,
}

fn answer<'a>(args: &'a str, fixture: &'a str) -> Answer<'a> {
    Answer {
        args,
        fixture,
        when: None,
        sets: None,
    }
}

impl Fake {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("niwoe-pkgd-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("calls.log");
        let tools = Tools {
            install: dir.join("xbps-install"),
            remove: dir.join("xbps-remove"),
            query: dir.join("xbps-query"),
            reconfigure: dir.join("xbps-reconfigure"),
            lock: dir.join("lock"),
            marker_dir: dir.join("run-niwoe"),
        };
        Self { dir, log, tools }
    }

    fn program(&self, path: &Path, answers: &[Answer<'_>]) {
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
                let test = match a.when {
                    Some(flag) if flag.starts_with('+') => {
                        format!("[ -e '{}' ]", self.dir.join(&flag[1..]).display())
                    }
                    Some(flag) => format!("[ ! -e '{}' ]", self.dir.join(&flag[1..]).display()),
                    None => "true".into(),
                };
                let set = a
                    .sets
                    .map(|f| format!("touch '{}'; ", self.dir.join(f).display()))
                    .unwrap_or_default();
                script.push_str(&format!(
                    "  if {test}; then {set}cat '{}'; exit {}; fi\n",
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

    fn calls(&self) -> Vec<String> {
        std::fs::read_to_string(&self.log)
            .unwrap_or_default()
            .lines()
            .map(String::from)
            .collect()
    }

    fn marker(&self) -> Option<String> {
        std::fs::read_to_string(self.tools.marker_dir.join(crate::marker::FILE)).ok()
    }
}

impl Drop for Fake {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[derive(Default)]
struct Recorder {
    phases: Mutex<Vec<(Phase, bool)>>,
    progress: Mutex<Vec<f64>>,
    log: Mutex<Vec<String>>,
}

impl Sink for Recorder {
    fn phase(&self, phase: Phase, cancellable: bool) {
        self.phases.lock().unwrap().push((phase, cancellable));
    }
    fn progress(&self, fraction: f64, _item: &str) {
        self.progress.lock().unwrap().push(fraction);
    }
    fn log(&self, line: &str) {
        self.log.lock().unwrap().push(line.to_string());
    }
}

struct FakeSnapshots {
    btrfs: bool,
    free: u64,
    fail: bool,
    taken: Mutex<Vec<Reason>>,
}

impl FakeSnapshots {
    fn none() -> Self {
        Self {
            btrfs: false,
            free: u64::MAX,
            fail: false,
            taken: Mutex::default(),
        }
    }
    fn btrfs() -> Self {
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
    fn free_bytes(&self) -> Option<u64> {
        Some(self.free)
    }
    fn take(&self, reason: Reason) -> Result<(String, Vec<String>), String> {
        if self.fail {
            return Err("No space left on device (os error 28)".into());
        }
        self.taken.lock().unwrap().push(reason);
        Ok((
            format!("niwoe-20261220-143005-{}", reason.word()),
            vec!["Alter Snapshot entfernt: niwoe-20261101-100000-update".into()],
        ))
    }
}

fn run(fake: &Fake, snaps: &FakeSnapshots, op: Operation) -> (Outcome, Recorder) {
    let sink = Recorder::default();
    let control = Control::default();
    let outcome = Job::new(&fake.tools, snaps, &sink, &control).run(&op);
    (outcome, sink)
}

fn standard_update(fake: &Fake) {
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

#[test]
fn check_lists_updates_with_versions_and_effects() {
    let fake = Fake::new("check");
    standard_update(&fake);
    let (outcome, sink) = run(&fake, &FakeSnapshots::none(), Operation::Check);
    assert!(outcome.success, "{outcome:?}");
    let names: Vec<_> = outcome.entries.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["cairo", "glib", "linux6.18"]);
    assert_eq!(outcome.entries[0].current, "1.18.4_1");
    assert_eq!(outcome.entries[0].new, "1.18.6_1");
    assert_eq!(outcome.entries[1].current, "");
    assert_eq!(outcome.entries[2].effect, Effect::Restart);
    assert_eq!(
        fake.calls(),
        ["xbps-install -S", "xbps-query -l", "xbps-install -n -u"]
    );
    let phases: Vec<_> = sink.phases.lock().unwrap().iter().map(|p| p.0).collect();
    assert_eq!(phases, [Phase::Refreshing, Phase::Resolving, Phase::Idle]);
}

#[test]
fn update_without_btrfs_says_so_and_marks_the_restart() {
    let fake = Fake::new("update");
    standard_update(&fake);
    let (outcome, sink) = run(&fake, &FakeSnapshots::none(), Operation::Update(vec![]));
    assert!(outcome.success, "{outcome:?}");
    assert_eq!(outcome.snapshot, "");
    assert_eq!(outcome.changed, ["cairo", "linux6.18"]);
    assert_eq!(outcome.effect, Effect::Restart);
    assert_eq!(fake.marker().as_deref(), Some("Neuer Kernel installiert\n"));
    let log = sink.log.lock().unwrap();
    assert!(log
        .iter()
        .any(|l| l.contains("Kein Snapshot: / liegt auf ext4")));
    assert!(log.iter().any(|l| l == "[*] Unpacking packages"));
    assert!(
        !log.iter().any(|l| l.contains("ETA:")),
        "progress lines stay out"
    );
    let phases = sink.phases.lock().unwrap();
    // Cancellable until unpacking, then no more.
    let unpack = phases.iter().position(|p| p.0 == Phase::Unpacking).unwrap();
    assert!(phases[..unpack].iter().all(|p| p.1));
    assert!(phases[unpack..].iter().all(|p| !p.1));
    let progress = sink.progress.lock().unwrap();
    assert!(progress.windows(2).all(|w| w[0] <= w[1]));
    assert_eq!(progress.last().copied(), Some(1.0));
    assert_eq!(
        fake.calls(),
        [
            "xbps-install -S",
            "xbps-install -n -u",
            "xbps-install -y -u",
            "xbps-query -l"
        ]
    );
}

#[test]
fn selected_updates_go_after_the_separator() {
    let fake = Fake::new("selected");
    fake.program(
        &fake.tools.install,
        &[
            answer("-S", SYNC_OK),
            answer("-n -u -- cairo", DRY_UPDATE),
            answer("-y -u -- cairo", UPDATE_OK),
        ],
    );
    fake.program(&fake.tools.query, &[answer("-l", INSTALLED)]);
    let (outcome, _) = run(
        &fake,
        &FakeSnapshots::btrfs(),
        Operation::Update(vec!["cairo".into()]),
    );
    assert!(outcome.success, "{outcome:?}");
    assert_eq!(outcome.snapshot, "niwoe-20261220-143005-update");
}

#[test]
fn a_failed_snapshot_stops_before_anything_changes() {
    let fake = Fake::new("snapfail");
    standard_update(&fake);
    let snaps = FakeSnapshots {
        fail: true,
        ..FakeSnapshots::btrfs()
    };
    let (outcome, _) = run(&fake, &snaps, Operation::Update(vec![]));
    assert!(!outcome.success);
    assert_eq!(outcome.code, "snapshot-failed");
    assert!(outcome.detail.contains("No space left"));
    assert!(!fake.calls().iter().any(|c| c.contains("-y")));

    let low = FakeSnapshots {
        free: 100 << 20,
        ..FakeSnapshots::btrfs()
    };
    let (outcome, _) = run(&fake, &low, Operation::Update(vec![]));
    assert_eq!(outcome.code, "low-space");
    assert!(low.taken.lock().unwrap().is_empty());
    assert!(!fake.calls().iter().any(|c| c.contains("-y")));
}

#[test]
fn outdated_xbps_is_updated_first() {
    let fake = Fake::new("selfupdate");
    fake.program(
        &fake.tools.install,
        &[
            answer("-S", SYNC_OK),
            Answer {
                when: Some("-xbps-done"),
                ..answer("-n -u", XBPS_OUTDATED)
            },
            Answer {
                when: Some("+xbps-done"),
                ..answer("-n -u", DRY_UPDATE)
            },
            Answer {
                sets: Some("xbps-done"),
                ..answer("-y -u -- xbps", EMPTY_OK)
            },
            answer("-y -u", UPDATE_OK),
        ],
    );
    fake.program(&fake.tools.query, &[answer("-l", INSTALLED)]);
    let snaps = FakeSnapshots::btrfs();
    let (outcome, sink) = run(&fake, &snaps, Operation::Update(vec![]));
    assert!(outcome.success, "{outcome:?}");
    assert_eq!(
        fake.calls(),
        [
            "xbps-install -S",
            "xbps-install -n -u",
            "xbps-install -y -u -- xbps",
            "xbps-install -n -u",
            "xbps-install -y -u",
            "xbps-query -l"
        ]
    );
    // The snapshot comes before xbps changes anything.
    assert_eq!(*snaps.taken.lock().unwrap(), [Reason::Update]);
    let phases: Vec<_> = sink.phases.lock().unwrap().iter().map(|p| p.0).collect();
    let snap = phases.iter().position(|p| *p == Phase::Snapshot).unwrap();
    let selfup = phases.iter().position(|p| *p == Phase::SelfUpdate).unwrap();
    assert!(snap < selfup);
}

#[test]
fn network_failure_while_refreshing() {
    let fake = Fake::new("network");
    fake.program(&fake.tools.install, &[answer("-S", SYNC_FAIL)]);
    let (outcome, _) = run(&fake, &FakeSnapshots::none(), Operation::Check);
    assert!(!outcome.success);
    assert_eq!(outcome.code, "network");
    assert!(outcome.detail.contains("Connection refused"));
    assert_eq!(fake.calls(), ["xbps-install -S"]);
}

#[test]
fn a_held_package_database_is_reported_without_waiting() {
    use std::os::fd::AsRawFd;
    let fake = Fake::new("locked");
    standard_update(&fake);
    let lock = std::fs::File::create(&fake.tools.lock).unwrap();
    assert_eq!(
        unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) },
        0
    );
    // flock locks belong to the open file description: a second open in
    // this process conflicts just like another program would.
    let (outcome, _) = run(&fake, &FakeSnapshots::none(), Operation::Update(vec![]));
    assert_eq!(outcome.code, "locked");
    assert!(fake.calls().is_empty());
    // Unlock explicitly: a child forked by a parallel test may hold a copy
    // of the descriptor for a moment, so dropping it is not enough.
    assert_eq!(unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_UN) }, 0);
    assert!(!lock_held(&fake.tools.lock));
    assert!(!lock_held(&fake.dir.join("missing")));
}

#[test]
fn cancel_before_the_transaction_changes_nothing() {
    let fake = Fake::new("cancel");
    standard_update(&fake);
    let sink = Recorder::default();
    let control = Control::default();
    control.request_cancel();
    let snaps = FakeSnapshots::none();
    let outcome = Job::new(&fake.tools, &snaps, &sink, &control).run(&Operation::Update(vec![]));
    assert_eq!(outcome.code, "cancelled");
    assert!(!fake.calls().iter().any(|c| c.contains("-y")));
}

#[test]
fn a_failed_configure_step_is_retried_with_reconfigure() {
    let fake = Fake::new("configure");
    fake.program(
        &fake.tools.install,
        &[
            answer("-S", SYNC_OK),
            answer("-n -u", DRY_UPDATE),
            answer("-y -u", CONFIGURE_FAIL),
        ],
    );
    fake.program(
        &fake.tools.query,
        &[
            Answer {
                when: Some("-reconfigured"),
                ..answer("-l", INSTALLED_OPEN)
            },
            Answer {
                when: Some("+reconfigured"),
                ..answer("-l", INSTALLED)
            },
        ],
    );
    fake.program(
        &fake.tools.reconfigure,
        &[Answer {
            sets: Some("reconfigured"),
            ..answer("-a", EMPTY_OK)
        }],
    );
    let (outcome, sink) = run(&fake, &FakeSnapshots::none(), Operation::Update(vec![]));
    assert!(!outcome.success);
    assert_eq!(outcome.code, "configure-failed");
    assert!(outcome.detail.contains("INSTALL script failed"));
    assert!(fake.calls().contains(&"xbps-reconfigure -a".to_string()));
    assert!(sink
        .phases
        .lock()
        .unwrap()
        .contains(&(Phase::Reconfiguring, false)));
    assert!(sink
        .log
        .lock()
        .unwrap()
        .iter()
        .any(|l| l == "Nicht fertig eingerichtet: cairo"));
}

#[test]
fn install_and_remove_with_snapshots_of_their_own_reason() {
    let fake = Fake::new("store");
    fake.program(
        &fake.tools.install,
        &[
            answer("-S", SYNC_OK),
            answer("-n -- sl", DRY_INSTALL),
            answer("-y -- sl", INSTALL_OK),
        ],
    );
    fake.program(
        &fake.tools.remove,
        &[
            answer("-n -R -- sl", DRY_REMOVE),
            answer("-y -R -- sl", REMOVE_OK),
        ],
    );
    fake.program(&fake.tools.query, &[answer("-l", INSTALLED)]);
    let snaps = FakeSnapshots::btrfs();
    let (installed, _) = run(&fake, &snaps, Operation::Install(vec!["sl".into()]));
    assert!(installed.success, "{installed:?}");
    assert_eq!(installed.changed, ["sl"]);
    assert_eq!(installed.effect, Effect::None);
    let (removed, sink) = run(&fake, &snaps, Operation::Remove(vec!["sl".into()]));
    assert!(removed.success, "{removed:?}");
    assert_eq!(removed.snapshot, "niwoe-20261220-143005-remove");
    assert_eq!(
        *snaps.taken.lock().unwrap(),
        [Reason::Install, Reason::Remove]
    );
    // Removing needs no repository index.
    assert_eq!(
        fake.calls()
            .iter()
            .filter(|c| c.as_str() == "xbps-install -S")
            .count(),
        1
    );
    assert!(sink
        .phases
        .lock()
        .unwrap()
        .contains(&(Phase::Removing, false)));
    assert!(fake.marker().is_none());
}

#[test]
fn nothing_to_do_is_a_success_without_snapshot() {
    let fake = Fake::new("uptodate");
    fake.program(
        &fake.tools.install,
        &[answer("-S", SYNC_OK), answer("-n -u", EMPTY_OK)],
    );
    let snaps = FakeSnapshots::btrfs();
    let (outcome, _) = run(&fake, &snaps, Operation::Update(vec![]));
    assert!(outcome.success);
    assert_eq!(outcome.code, "up-to-date");
    assert!(snaps.taken.lock().unwrap().is_empty());
}

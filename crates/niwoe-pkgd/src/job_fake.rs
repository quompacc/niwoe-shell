//! A fake pacman for the job tests: a shell script that answers each
//! argument vector with recorded (or, where a test writes it, derived)
//! output and logs how it was called.

use super::*;
use std::path::PathBuf;
use std::sync::Mutex;

macro_rules! recorded {
    ($($name:ident $file:literal),* $(,)?) => {
        $(pub(super) const $name: &str =
            include_str!(concat!("../tests/fixtures/", $file, ".txt"));)*
    };
}
recorded! {
    SYNC_OK "sync-ok", SYNC_FAIL "sync-fail", PLAN_UPDATE "plan-update",
    PLAN_INSTALL "plan-install", PLAN_REMOVE "plan-remove", NOT_FOUND "not-found",
    DOWNLOAD_INSTALL "download-install", DOWNLOAD_UPDATE "download-update",
    DOWNLOAD_GONE "download-gone", INSTALL_OK "install-ok", REMOVE_OK "remove-ok",
    UPDATE_OK "update-ok", OUTDATED "outdated", OUTDATED_NONE "outdated-none",
    DAMAGED "damaged", FILE_CONFLICT "file-conflict", LOCK_BUSY "lock-busy",
    SCRIPT_FAIL "scriptlet-fail",
}

pub(super) const INSTALLED: &str = "linux 7.3.10.arch1-1\nnano 8.6-1\nexit=0\n";
pub(super) const EMPTY_OK: &str = "exit=0\n";
/// An update without new keys: a kernel and a program.
pub(super) const PLAN: &str =
    "linux|7.3.11.arch1-2|core|151000000\nnano|9.4-1|core|661059\nexit=0\n";
pub(super) const DONE: &str = ":: Processing package changes...\nupgrading linux...\nupgrading nano...\n:: Running post-transaction hooks...\n(1/1) Updating linux initcpios...\nexit=0\n";

// The argument vectors; OWN is the copy of the database.
const PRINT: &str = "--print-format %n|%v|%r|%s";
pub(super) const REFRESH: &str = "-Sy --logfile /dev/null --dbpath OWN";
pub(super) const DOWNLOAD: &str = "-Suw --noconfirm --dbpath OWN";
pub(super) const UPDATE: &str = "-Su --noconfirm";
pub(super) fn plan_update() -> String {
    format!("-Sup {PRINT} --dbpath OWN")
}
pub(super) fn plan_install(name: &str) -> String {
    format!("-Sp --needed {PRINT} -- {name}")
}
pub(super) fn plan_remove(name: &str) -> String {
    format!("-Rsp {PRINT} -- {name}")
}
pub(super) const GET_SL: &str = "-Sw --needed --noconfirm -- sl";
pub(super) const INSTALL_SL: &str = "-S --needed --noconfirm -- sl";
pub(super) const REMOVE_SL: &str = "-Rs --noconfirm -- sl";

pub(super) struct Fake {
    pub(super) dir: PathBuf,
    pub(super) log: PathBuf,
    pub(super) tools: Tools,
}

/// An answer: the arguments as one string, the fixture, flag files that
/// must exist (`+flag`) or not exist (`-flag`), a flag file the call
/// creates, and seconds to wait before answering (pacman's output then comes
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
        std::fs::create_dir_all(dir.join("own/sync")).unwrap();
        std::fs::create_dir_all(dir.join("db/local")).unwrap();
        let log = dir.join("calls.log");
        let tools = Tools {
            pacman: dir.join("pacman"),
            db: dir.join("db"),
            own_db: dir.join("own"),
            marker_dir: dir.join("run-niwoe"),
            output: dir.join("out"),
            boot: dir.join("boot"),
            modules: dir.join("modules"),
            rollback: dir.join("niwoe-rollback"),
        };
        Self { dir, log, tools }
    }

    pub(super) fn program(&self, path: &std::path::Path, answers: &[Answer<'_>]) {
        use std::os::unix::fs::PermissionsExt;
        let name = path.file_name().unwrap().to_str().unwrap();
        let mut script = format!(
            "#!/bin/sh\nargs=$(echo \"$*\" | sed 's|{}|OWN|')\necho \"{name} $args\" >> '{}'\ncase \"$args\" in\n",
            self.tools.own_db.display(),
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

    pub(super) fn pacman(&self, answers: &[Answer<'_>]) {
        self.program(&self.tools.pacman, answers);
    }

    /// The system changed: a call without `p` (plan), `w` (download) or `Q`.
    pub(super) fn changed(&self) -> bool {
        self.calls().iter().any(|c| {
            ["pacman -Su --", "pacman -S --", "pacman -Rs --"]
                .iter()
                .any(|start| c.starts_with(start))
        })
    }

    pub(super) fn adopted(&self) -> bool {
        self.tools.db.join("sync/core.db").exists()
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

/// Refreshing leaves an index in the copy.
pub(super) fn refresh() -> Answer<'static> {
    Answer {
        sets: Some("own/sync/core.db"),
        ..answer(REFRESH, SYNC_OK)
    }
}

pub(super) fn standard_update(fake: &Fake) {
    fake.pacman(&[
        refresh(),
        answer("-Q", INSTALLED),
        answer(&plan_update(), PLAN),
        answer(DOWNLOAD, DOWNLOAD_UPDATE),
        answer(UPDATE, DONE),
    ]);
}

//! Tests of `job_rollback.rs`.

use super::fake::*;
use super::*;

const NAME: &str = "niwoe-20261222-122829-update";

fn with_list() -> FakeSnapshots {
    FakeSnapshots {
        list: vec![NAME.into()],
        ..FakeSnapshots::btrfs()
    }
}

#[test]
fn a_return_runs_the_script_and_asks_for_a_restart() {
    let fake = Fake::new("rollback");
    fake.program(
        &fake.tools.rollback,
        &[answer(&format!("{NAME} --ja"), "Fertig.\nexit=0\n")],
    );
    let (outcome, sink) = run(&fake, &with_list(), Operation::Rollback(NAME.into()));
    assert!(outcome.success, "{outcome:?}");
    assert_eq!(outcome.snapshot, NAME);
    assert_eq!(outcome.effect, Effect::Restart);
    assert_eq!(*sink.phases.lock().unwrap(), [(Phase::Restoring, false)]);
    assert_eq!(
        fake.marker().as_deref(),
        Some("Snapshot wiederhergestellt\n")
    );
}

#[test]
fn only_a_listed_snapshot_reaches_the_script() {
    let fake = Fake::new("rollbackname");
    fake.program(&fake.tools.rollback, &[]);
    for name in ["--aufraeumen", "niwoe-20261221-122829-update"] {
        let (outcome, _) = run(&fake, &with_list(), Operation::Rollback(name.into()));
        assert_eq!(outcome.code, "no-snapshot");
    }
    assert!(fake.calls().is_empty());
}

#[test]
fn a_failed_return_leaves_no_restart_mark() {
    let fake = Fake::new("rollbackfail");
    fake.program(
        &fake.tools.rollback,
        &[answer(&format!("{NAME} --ja"), "exit=1\n")],
    );
    let (outcome, _) = run(&fake, &with_list(), Operation::Rollback(NAME.into()));
    assert_eq!(outcome.code, "rollback-failed");
    assert_eq!(fake.marker(), None);
}

#[test]
fn nothing_changes_between_a_return_and_the_restart() {
    let fake = Fake::new("setaside");
    standard_update(&fake);
    let snaps = FakeSnapshots {
        aside: true,
        ..with_list()
    };
    for op in [
        Operation::Update(vec![]),
        Operation::Install(vec!["sl".into()]),
        Operation::Remove(vec!["sl".into()]),
        Operation::Rollback(NAME.into()),
    ] {
        assert_eq!(run(&fake, &snaps, op).0.code, "restart-first");
    }
    assert!(fake.calls().is_empty());
}

#[test]
fn an_update_renews_the_boot_menu_and_a_problem_there_is_no_failure() {
    let fake = Fake::new("bootmenu");
    standard_update(&fake);
    fake.program(
        &fake.tools.rollback,
        &[
            answer("--aufraeumen --ja --tage 14", EMPTY_OK),
            answer("--startmenue", "exit=1\n"),
        ],
    );
    let (outcome, sink) = run(&fake, &with_list(), Operation::Update(vec![]));
    assert!(outcome.success, "{outcome:?}");
    let calls = fake.calls();
    assert_eq!(
        calls[calls.len() - 2..],
        [
            "niwoe-rollback --aufraeumen --ja --tage 14",
            "niwoe-rollback --startmenue"
        ]
    );
    assert!(sink
        .log
        .lock()
        .unwrap()
        .iter()
        .any(|l| l.starts_with("Startmenü nicht erneuert")));
}

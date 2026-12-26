use super::archive::stem;
use super::*;
use std::cell::RefCell;
use std::os::unix::fs::{symlink, MetadataExt, PermissionsExt};

/// A folder of its own; `far` on another file system.
fn root(name: &str, far: bool) -> PathBuf {
    let base = match far {
        true => PathBuf::from("/dev/shm"),
        false => std::env::temp_dir(),
    };
    let root = base.join(format!("niwoe-ops-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    root
}

/// Run a task that asks for passwords: these, in turn.
fn unlock(task: Task, passwords: &[&str]) -> Outcome {
    let left = RefCell::new(passwords.to_vec());
    let tell = |event| {
        if let Event::Password(_, wrong, reply) = event {
            let mut left = left.borrow_mut();
            assert_eq!(wrong, left.len() < passwords.len());
            let word = (!left.is_empty()).then(|| Secret(left.remove(0).into()));
            reply.send(word).unwrap();
        }
    };
    let mut run = Run::new(1, Arc::default(), &tell);
    run.task(task);
    let out = run.outcome();
    assert!(left.borrow().is_empty(), "not asked");
    out
}

/// Run a task, answering its questions with `answers` in turn.
fn run(task: Task, answers: &[(Answer, bool)]) -> Outcome {
    let left = RefCell::new(answers.to_vec());
    let tell = |event| {
        if let Event::Ask(_, question) = event {
            let answer = left.borrow_mut().remove(0);
            question.reply.send(answer).unwrap();
        }
    };
    let mut run = Run::new(1, Arc::default(), &tell);
    run.task(task);
    let out = run.outcome();
    assert!(left.borrow().is_empty(), "a question was not asked");
    out
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn text(path: impl AsRef<Path>) -> String {
    std::fs::read_to_string(path).unwrap()
}

/// No half files are left behind.
fn clean(dir: &Path) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        assert!(!name.ends_with(".part"), "{name}");
        if e.file_type().unwrap().is_dir() {
            clean(&e.path());
        }
    }
}

fn copy(items: &[&Path], to: &Path) -> Task {
    Task::Copy {
        items: items.iter().map(|p| p.to_path_buf()).collect(),
        to: to.to_owned(),
    }
}

fn mv(items: &[&Path], to: &Path) -> Task {
    Task::Move {
        items: items.iter().map(|p| p.to_path_buf()).collect(),
        to: to.to_owned(),
    }
}

/// A folder with a file, a folder that may not be written to, a link in it
/// and one out of it.
fn tree(dir: &Path) {
    write(&dir.join("a.txt"), "eins");
    write(&dir.join("tief/b.sh"), "zwei");
    let run = std::fs::Permissions::from_mode(0o750);
    std::fs::set_permissions(dir.join("tief/b.sh"), run).unwrap();
    symlink("a.txt", dir.join("zu a")).unwrap();
    symlink("/nirgendwo", dir.join("kaputt")).unwrap();
}

fn is_tree(dir: &Path) {
    assert_eq!(text(dir.join("a.txt")), "eins");
    assert_eq!(text(dir.join("tief/b.sh")), "zwei");
    let mode = std::fs::metadata(dir.join("tief/b.sh")).unwrap().mode();
    assert_eq!(mode & 0o777, 0o750);
    assert_eq!(
        std::fs::read_link(dir.join("zu a")).unwrap(),
        Path::new("a.txt")
    );
    assert!(exists(&dir.join("kaputt")));
}

#[test]
fn a_folder_is_copied_with_all_that_is_in_it_and_the_copy_can_be_undone() {
    for far in [false, true] {
        let (here, there) = (root("copy-a", false), root("copy-b", far));
        tree(&here.join("Ordner"));
        let old = std::fs::metadata(here.join("Ordner/a.txt")).unwrap();
        let out = run(copy(&[&here.join("Ordner")], &there), &[]);
        assert_eq!(out.failed, []);
        assert_eq!(out.made, [there.join("Ordner")]);
        assert_eq!(out.undo, Some(Undo::Throw(vec![there.join("Ordner")])));
        is_tree(&here.join("Ordner"));
        is_tree(&there.join("Ordner"));
        let new = std::fs::metadata(there.join("Ordner/a.txt")).unwrap();
        assert_eq!(new.mtime(), old.mtime());
        clean(&there);
        for dir in [here, there] {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

#[test]
fn moving_works_on_one_drive_and_to_another_and_back() {
    for far in [false, true] {
        let (here, there) = (root("move-a", false), root("move-b", far));
        tree(&here.join("Ordner"));
        let out = run(mv(&[&here.join("Ordner")], &there), &[]);
        assert_eq!(out.failed, []);
        assert!(!exists(&here.join("Ordner")));
        is_tree(&there.join("Ordner"));
        let out = run(Task::Undo(out.undo.unwrap()), &[]);
        assert_eq!((out.failed, out.undo), (vec![], None));
        is_tree(&here.join("Ordner"));
        assert!(!exists(&there.join("Ordner")));
        for dir in [here, there] {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

#[test]
fn every_answer_does_what_it_says_and_holds_for_all() {
    let (here, there) = (root("ask-a", false), root("ask-b", false));
    let names = ["1.txt", "2.txt", "3.txt"];
    let items: Vec<PathBuf> = names.iter().map(|n| here.join(n)).collect();
    let refs: Vec<&Path> = items.iter().map(PathBuf::as_path).collect();
    for n in names {
        write(&here.join(n), "neu");
        write(&there.join(n), "alt");
    }
    let out = run(
        copy(&refs, &there),
        &[
            (Answer::Skip, false),
            (Answer::KeepBoth, false),
            (Answer::Replace, true),
        ],
    );
    assert_eq!(out.failed, []);
    assert_eq!(text(there.join("1.txt")), "alt");
    assert_eq!(text(there.join("2.txt")), "alt");
    assert_eq!(text(there.join("2 (2).txt")), "neu");
    assert_eq!(text(there.join("3.txt")), "neu");
    // Undo throws away only what did not exist before.
    assert_eq!(out.undo, Some(Undo::Throw(vec![there.join("2 (2).txt")])));
    let out = run(copy(&refs, &there), &[(Answer::Skip, true)]);
    assert_eq!((out.undo, out.cancelled), (None, false));
    let out = run(copy(&refs, &there), &[(Answer::Cancel, false)]);
    assert!(out.cancelled);
    clean(&there);
    for dir in [here, there] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn folders_merge_and_keep_what_was_left_out() {
    for far in [false, true] {
        let (here, there) = (root("merge-a", false), root("merge-b", far));
        write(&here.join("F/gleich"), "neu");
        write(&here.join("F/nur hier"), "x");
        write(&there.join("F/gleich"), "alt");
        write(&there.join("F/nur dort"), "y");
        let out = run(
            mv(&[&here.join("F")], &there),
            &[(Answer::Replace, false), (Answer::Skip, false)],
        );
        assert_eq!(out.failed, []);
        assert_eq!(text(there.join("F/gleich")), "alt");
        assert_eq!(text(there.join("F/nur dort")), "y");
        assert_eq!(text(there.join("F/nur hier")), "x");
        // What was skipped is still where it was.
        assert_eq!(text(here.join("F/gleich")), "neu");
        assert!(!exists(&here.join("F/nur hier")));
        run(Task::Undo(out.undo.unwrap()), &[]);
        assert_eq!(text(here.join("F/nur hier")), "x");
        assert_eq!(text(there.join("F/nur dort")), "y");
        for dir in [here, there] {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

#[test]
fn a_folder_never_goes_into_itself_and_a_copy_beside_gets_a_number() {
    let here = root("self", false);
    write(&here.join("F/a"), "a");
    symlink(here.join("F"), here.join("L")).unwrap();
    for to in ["F", "L"] {
        for task in [
            copy(&[&here.join("F")], &here.join(to)),
            mv(&[&here.join("F")], &here.join(to)),
        ] {
            let out = run(task, &[]);
            assert_eq!(out.failed.len(), 1);
            assert_eq!(std::fs::read_dir(here.join("F")).unwrap().count(), 1);
        }
    }
    let out = run(copy(&[&here.join("F")], &here), &[]);
    assert_eq!(out.made, [here.join("F (2)")]);
    let out = run(mv(&[&here.join("F")], &here), &[]);
    assert_eq!((out.failed, out.undo), (vec![], None));
    let _ = std::fs::remove_dir_all(here);
}

#[test]
fn a_file_that_cannot_be_read_stays_and_so_does_its_folder() {
    let (here, there) = (root("fail-a", false), root("fail-b", true));
    write(&here.join("F/gut"), "gut");
    write(&here.join("F/zu"), "zu");
    let shut = std::fs::Permissions::from_mode(0o0);
    std::fs::set_permissions(here.join("F/zu"), shut).unwrap();
    // SAFETY: cannot fail.
    if unsafe { libc::getuid() } == 0 {
        return;
    }
    let out = run(mv(&[&here.join("F")], &there), &[]);
    assert_eq!(out.failed.len(), 1);
    assert_eq!(text(here.join("F/gut")), "gut");
    assert!(exists(&here.join("F/zu")));
    clean(&there);
    for dir in [here, there] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn stopping_leaves_no_half_folder_and_the_original_whole() {
    let (here, there) = (root("stop-a", false), root("stop-b", true));
    tree(&here.join("F"));
    std::fs::write(here.join("F/gross"), vec![7u8; 30_000_000]).unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&stop);
    let tell = move |event| {
        if matches!(event, Event::Progress(_, p) if p.name != "F") {
            flag.store(true, Ordering::Relaxed);
        }
    };
    let mut run = Run::new(1, stop, &tell);
    // Every step reports.
    run.told = None;
    run.stop.store(false, Ordering::Relaxed);
    run.task(mv(&[&here.join("F")], &there));
    let out = run.outcome();
    if out.cancelled {
        is_tree(&here.join("F"));
        assert!(!exists(&there.join("F")));
    }
    for dir in [here, there] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn a_new_folder_and_a_new_name_can_be_taken_back() {
    let here = root("name", false);
    let out = run(Task::Folder(here.join("Neu")), &[]);
    run(Task::Undo(out.undo.unwrap()), &[]);
    assert!(!exists(&here.join("Neu")));
    write(&here.join("a"), "a");
    write(&here.join("b"), "b");
    let rename = |from: &str, to: &str| Task::Rename {
        from: here.join(from),
        to: here.join(to),
    };
    assert_eq!(run(rename("a", "b"), &[]).failed.len(), 1);
    assert_eq!(text(here.join("b")), "b");
    let out = run(rename("a", "c"), &[]);
    assert_eq!(out.made, [here.join("c")]);
    run(Task::Undo(out.undo.unwrap()), &[]);
    assert_eq!(text(here.join("a")), "a");
    let _ = std::fs::remove_dir_all(here);
}

#[test]
fn deleting_opens_shut_folders_and_never_follows_a_link() {
    let here = root("delete", false);
    write(&here.join("bleibt/a"), "a");
    write(&here.join("weg/zu/b"), "b");
    symlink(here.join("bleibt"), here.join("weg/link")).unwrap();
    let shut = std::fs::Permissions::from_mode(0o500);
    std::fs::set_permissions(here.join("weg/zu"), shut).unwrap();
    let out = run(Task::Delete(vec![here.join("weg")]), &[]);
    assert_eq!(out.failed, []);
    assert!(!exists(&here.join("weg")));
    assert_eq!(text(here.join("bleibt/a")), "a");
    let _ = std::fs::remove_dir_all(here);
}

#[test]
fn the_progress_is_told_in_words() {
    niwoe_i18n::set(niwoe_i18n::Language::German);
    let p = Progress {
        done: 1_000_000,
        total: 100_000_000,
        name: String::new(),
        speed: 1_000_000,
        percent: false,
    };
    let text = written(&p);
    assert!(
        text.contains("noch 2 min") || text.contains("noch 99 s"),
        "{text}"
    );
    assert_eq!(written(&Progress::default()), "");
}

fn pack(from: &Path, to: PathBuf, password: Option<&str>) -> Task {
    Task::Pack {
        items: vec![from.join("F"), from.join("-x"), from.join("@y")],
        to,
        password: password.map(|p| Secret(p.into())),
    }
}

fn extract(archive: &Path, to: &Path, own: bool) -> Task {
    Task::Extract {
        archives: vec![archive.to_owned()],
        to: to.to_owned(),
        own,
    }
}

/// The tools are part of NIWOE; a bare build machine may lack them.
fn tools() -> bool {
    std::process::Command::new("7z").arg("i").output().is_ok()
}

#[test]
fn what_is_packed_comes_out_again_in_every_kind() {
    if !tools() {
        return;
    }
    for end in ["zip", "7z", "tar.gz"] {
        let here = root(&format!("pack-{end}"), false);
        let from = here.join("von");
        tree(&from.join("F"));
        write(&from.join("-x"), "x");
        write(&from.join("@y"), "y");
        let archive = from.join(format!("Mein Archiv.{end}"));
        let out = run(pack(&from, archive.clone(), None), &[]);
        assert_eq!(out.failed, [], "{end}");
        assert_eq!(out.made, std::slice::from_ref(&archive));
        clean(&from);
        let out = run(extract(&archive, &here, true), &[]);
        assert_eq!(out.failed, [], "{end}");
        let own = here.join("Mein Archiv");
        assert_eq!(out.undo, Some(Undo::Throw(vec![own.clone()])));
        assert_eq!(text(own.join("F/a.txt")), "eins");
        assert_eq!(text(own.join("F/tief/b.sh")), "zwei");
        assert_eq!(text(own.join("-x")), "x");
        assert_eq!(text(own.join("@y")), "y");
        // Here: what is there already is asked about.
        write(&here.join("-x"), "alt");
        let out = run(extract(&archive, &here, false), &[(Answer::Skip, false)]);
        assert_eq!(out.failed, [], "{end}");
        assert_eq!(text(here.join("-x")), "alt");
        assert_eq!(text(here.join("F/a.txt")), "eins");
        assert_eq!(out.made.len(), 2);
        clean(&here);
        let _ = std::fs::remove_dir_all(here);
    }
}

#[test]
fn a_password_is_asked_for_until_it_is_right_or_given_up() {
    if !tools() {
        return;
    }
    for (end, word) in [("zip", "lang & gut"), ("7z", "schön & lang")] {
        let here = root(&format!("lock-{end}"), false);
        let from = here.join("von");
        write(&from.join("F/a"), "geheim");
        write(&from.join("-x"), "x");
        write(&from.join("@y"), "y");
        let archive = from.join(format!("zu.{end}"));
        let out = run(pack(&from, archive.clone(), Some(word)), &[]);
        assert_eq!(out.failed, [], "{end}");
        let out = unlock(extract(&archive, &here, true), &["falsch", word]);
        assert_eq!(out.failed, [], "{end}");
        assert_eq!(text(here.join("zu/F/a")), "geheim");
        let _ = std::fs::remove_dir_all(here.join("zu"));
        let out = unlock(extract(&archive, &here, true), &[]);
        assert!(out.cancelled && out.made.is_empty());
        assert_eq!(std::fs::read_dir(&here).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(here);
    }
}

#[test]
fn an_archive_with_one_folder_needs_no_second_and_a_broken_one_leaves_nothing() {
    if !tools() {
        return;
    }
    let here = root("single", false);
    write(&here.join("von/F/a"), "a");
    let archive = here.join("von/b.zip");
    let task = Task::Pack {
        items: vec![here.join("von/F")],
        to: archive.clone(),
        password: None,
    };
    run(task, &[]);
    let out = run(extract(&archive, &here, true), &[]);
    assert_eq!(out.made, [here.join("F")]);
    for name in ["kaputt.zip", "kaputt.tar.gz"] {
        let broken = here.join(name);
        std::fs::write(&broken, b"PK nichts davon ist ein Archiv").unwrap();
        let out = run(extract(&broken, &here, true), &[]);
        assert_eq!(out.failed.len(), 1, "{name}");
        assert!(out.made.is_empty());
    }
    clean(&here);
    assert_eq!(std::fs::read_dir(&here).unwrap().count(), 4);
    let _ = std::fs::remove_dir_all(here);
}

#[test]
fn an_archive_cannot_write_outside_of_its_folder() {
    if !tools() {
        return;
    }
    let here = root("escape", false);
    std::fs::create_dir_all(here.join("ziel")).unwrap();
    // A link out of the folder, and a file that wants to go through it.
    let script = "import tarfile,io,sys\n\
        t=tarfile.open(sys.argv[1],'w')\n\
        l=tarfile.TarInfo('l'); l.type=tarfile.SYMTYPE; l.linkname=sys.argv[2]; t.addfile(l)\n\
        for n in ('l/boese','../boese'):\n \
        f=tarfile.TarInfo(n); f.size=1; t.addfile(f,io.BytesIO(b'x'))\n\
        t.close()";
    let archive = here.join("a.tar");
    let made = std::process::Command::new("python3")
        .args(["-c", script])
        .args([&archive, &here])
        .status();
    if !made.is_ok_and(|s| s.success()) {
        return;
    }
    run(extract(&archive, &here.join("ziel"), false), &[]);
    assert!(!exists(&here.join("boese")));
    clean(&here);
    let _ = std::fs::remove_dir_all(here);
}

#[test]
fn the_name_of_an_archive_loses_its_whole_ending() {
    for (name, expected) in [
        ("Fotos.tar.gz", "Fotos"),
        ("a.b.zip", "a.b"),
        ("Paket.TGZ", "Paket"),
        (".zip", ".zip"),
        ("ohne", "ohne"),
    ] {
        assert_eq!(stem(Path::new(name)), expected);
    }
}

#[test]
fn a_file_is_not_replaced_by_a_link_to_itself() {
    for moving in [false, true] {
        let here = root("itself", false);
        write(&here.join("echt/brief.txt"), "wichtig");
        std::fs::create_dir_all(here.join("tisch")).unwrap();
        let link = here.join("tisch/brief.txt");
        symlink(here.join("echt/brief.txt"), &link).unwrap();
        let task = match moving {
            true => mv(&[&link], &here.join("echt")),
            false => copy(&[&link], &here.join("echt")),
        };
        let out = run(task, &[(Answer::Replace, false)]);
        assert_eq!(out.failed.len(), 1);
        assert_eq!(text(here.join("echt/brief.txt")), "wichtig");
        assert!(exists(&link));
        let _ = std::fs::remove_dir_all(here);
    }
}

#[test]
fn what_came_or_changed_during_a_move_to_another_drive_stays() {
    let (here, there) = (root("late-a", false), root("late-b", true));
    for name in ["F/gleich", "F/anders", "F/innen/x"] {
        write(&here.join(name), "alt");
    }
    let mut run = Run::new(1, Arc::default(), &|_| {});
    let (from, to) = (here.join("F"), there.join("F"));
    let whole = run.place(&from, &to, false, &mut Vec::new());
    assert!(whole == super::place::Placed::Whole);
    write(&here.join("F/neu"), "neu");
    write(&here.join("F/anders"), "neuer Stand");
    // A copy that is not all of it does not count either.
    write(&there.join("F/innen/x"), "");
    assert!(run.leave(&from, &to) == super::place::Placed::Part);
    let out = run.outcome();
    assert_eq!((out.failed.len(), out.undo), (1, None));
    assert!(!exists(&here.join("F/gleich")));
    assert_eq!(text(here.join("F/anders")), "neuer Stand");
    assert_eq!(text(here.join("F/neu")), "neu");
    assert_eq!(text(here.join("F/innen/x")), "alt");
    assert_eq!(text(there.join("F/gleich")), "alt");
    for dir in [here, there] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn an_archive_without_everything_in_it_is_none() {
    for end in ["zip", "7z", "tar.gz"] {
        let here = root("part", false);
        write(&here.join("F/gut"), "gut");
        write(&here.join("F/zu"), "geheim");
        let shut = std::fs::Permissions::from_mode(0o000);
        std::fs::set_permissions(here.join("F/zu"), shut).unwrap();
        if std::fs::read(here.join("F/zu")).is_ok() {
            // Root reads everything.
            return;
        }
        let to = here.join(format!("F.{end}"));
        let items = vec![here.join("F")];
        let pack = Task::Pack {
            items,
            to: to.clone(),
            password: None,
        };
        let out = run(pack, &[]);
        assert_eq!((out.failed.len(), exists(&to)), (1, false), "{end}");
        assert_eq!(out.undo, None);
        let _ = std::fs::remove_dir_all(here);
    }
}

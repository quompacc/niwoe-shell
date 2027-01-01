//! The calls against the real restic. Without it these tests say so and
//! pass; the build container and the CI have it.

use niwoe_backup::restic::{shown_at, Running};
use niwoe_backup::{Every, Failure, Keep, Repo};
use std::path::{Path, PathBuf};
use std::process::Command;

struct Place(PathBuf);

impl Place {
    fn new(name: &str) -> Option<Self> {
        if Command::new("restic").arg("version").output().is_err() {
            assert!(std::env::var_os("CI").is_none(), "the CI needs restic");
            eprintln!("restic is not installed, not tested: {name}");
            return None;
        }
        let dir = std::env::temp_dir().join(format!("niwoe-backup-{name}-{}", std::process::id()));
        let place = Self(dir);
        place.write("home/Dokumente/brief.txt", "alt");
        place.write("home/.cache/x", "cache");
        place.write("home/Down[1]loads/gross", "weg");
        place.write("home/Down1loads/klein", "bleibt");
        niwoe_backup::key::write(&place.at("key"), "abcd").unwrap();
        Some(place)
    }

    fn at(&self, path: &str) -> PathBuf {
        self.0.join(path)
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.at(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn repo<'a>(&self, running: &'a Running) -> Repo<'a> {
        Repo::new(self.at("repo"), self.at("key"), running)
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[test]
fn a_backup_comes_back_without_caches_and_excluded_folders() {
    let Some(place) = Place::new("round") else {
        return;
    };
    let running = Running::new();
    let repo = place.repo(&running);
    let home = place.at("home");
    assert_eq!(repo.check_key(), Err(Failure::Missing));
    assert_eq!(repo.backup(&home, &[], |_| {}), Err(Failure::Missing));
    assert!(!repo.path.exists(), "a missing place is never filled");
    repo.create().unwrap();
    assert!(repo.create().is_err(), "never over one that is there");
    repo.check_key().unwrap();
    repo.unlock().unwrap();
    assert_eq!(
        repo.backup(&home, &[home.join("Down[1]loads")], |_| {}),
        Ok(0)
    );
    let wrong = Repo::with_key(place.at("repo"), "falsch".into(), &running);
    assert_eq!(wrong.check_key(), Err(Failure::WrongKey));
    let typed = Repo::with_key(place.at("repo"), "abcd".into(), &running);
    typed.check_key().unwrap();

    let list = repo.snapshots().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].paths, [home]);
    let out = place.at("zurueck");
    repo.restore(&list[0], &out, |_| {}).unwrap();
    assert_eq!(read(&out.join("Dokumente/brief.txt")), "alt");
    assert_eq!(read(&out.join("Down1loads/klein")), "bleibt");
    assert!(!out.join(".cache").exists());
    assert!(!out.join("Down[1]loads").exists());
    let shown = shown_at(Path::new("/m"), &list[0]);
    assert!(shown.starts_with(format!("/m/ids/{}", list[0].id)));
    assert!(shown.ends_with("home"));
}

#[test]
fn cleaning_up_leaves_backups_that_are_not_ours() {
    let Some(place) = Place::new("keep") else {
        return;
    };
    let running = Running::new();
    let repo = place.repo(&running);
    let home = place.at("home");
    repo.create().unwrap();
    // From before: another tool, no tag.
    for time in ["2020-01-01 10:00:00", "2020-01-01 11:00:00"] {
        let done = Command::new("restic")
            .args(["backup", "--quiet", "--time", time])
            .arg(&home)
            .env("RESTIC_REPOSITORY", place.at("repo"))
            .env("RESTIC_PASSWORD", "abcd")
            .status();
        assert!(done.unwrap().success());
    }
    for text in ["1", "2", "3"] {
        place.write("home/Dokumente/brief.txt", text);
        repo.backup(&home, &[], |_| {}).unwrap();
    }
    assert_eq!(repo.snapshots().unwrap().len(), 5);
    repo.clean_up(&home, Keep::default(), Every::Day).unwrap();
    let list = repo.snapshots().unwrap();
    // restic also keeps the oldest one while the numbers are not reached.
    assert_eq!(
        list.len(),
        4,
        "our newest and oldest, and the two from before"
    );
    let out = place.at("zurueck");
    repo.restore(&list[0], &out, |_| {}).unwrap();
    assert_eq!(read(&out.join("Dokumente/brief.txt")), "3");
}

#[test]
fn unreadable_files_are_counted_and_a_wish_to_stop_counts() {
    use std::os::unix::fs::PermissionsExt;
    let Some(place) = Place::new("stop") else {
        return;
    };
    let running = Running::new();
    let repo = place.repo(&running);
    let home = place.at("home");
    repo.create().unwrap();
    place.write("home/zu", "geheim");
    let mode = std::fs::Permissions::from_mode(0o000);
    std::fs::set_permissions(home.join("zu"), mode).unwrap();
    // Root reads everything.
    let unread = u64::from(std::fs::read(home.join("zu")).is_err());
    assert_eq!(repo.backup(&home, &[], |_| {}), Ok(unread));
    running.cancel();
    assert_eq!(repo.backup(&home, &[], |_| {}), Err(Failure::Cancelled));
    running.reset();
    repo.check_key().unwrap();
}

#[test]
fn cleaning_up_leaves_the_backups_of_another_account_alone() {
    let Some(place) = Place::new("two") else {
        return;
    };
    place.write("home2/bilder/foto.jpg", "von B");
    let running = Running::new();
    let repo = place.repo(&running);
    repo.create().unwrap();
    let (ours, theirs) = (place.at("home"), place.at("home2"));
    for home in [&ours, &theirs, &ours, &theirs, &theirs, &ours] {
        assert_eq!(repo.backup(home, &[], |_| {}), Ok(0));
    }
    repo.clean_up(&ours, Keep::default(), Every::Day).unwrap();
    let left = repo.snapshots().unwrap();
    let of = |home: &PathBuf| left.iter().filter(|s| s.paths.contains(home)).count();
    // Our newest and oldest.
    assert_eq!((of(&ours), of(&theirs)), (2, 3));
}

/// Every pack is damaged, or the place went away: only the first is told as
/// damage.
#[test]
fn reading_it_again_tells_damage_from_a_missing_drive() {
    let Some(place) = Place::new("damage") else {
        return;
    };
    let running = Running::new();
    let repo = place.repo(&running);
    repo.create().unwrap();
    repo.backup(&place.at("home"), &[], |_| {}).unwrap();
    assert_eq!(repo.test(), Ok(true));

    let packs = packs(&place.at("repo/data"));
    assert!(!packs.is_empty());
    // One of them gone: restic says the same as for a damaged one.
    std::fs::rename(&packs[0], place.at("pack")).unwrap();
    assert_eq!(repo.test(), Ok(false));
    std::fs::rename(place.at("pack"), &packs[0]).unwrap();
    assert_eq!(repo.test(), Ok(true));

    std::fs::rename(place.at("repo"), place.at("away")).unwrap();
    assert_eq!(repo.test(), Err(Failure::Missing));
}

fn packs(data: &Path) -> Vec<PathBuf> {
    let folders = std::fs::read_dir(data).unwrap().flatten();
    let files = folders.flat_map(|f| std::fs::read_dir(f.path()).unwrap().flatten());
    files.map(|file| file.path()).collect()
}

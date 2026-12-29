use super::*;

fn entry(name: &str, dir: bool, size: u64, mtime: i64, filters: u64) -> Entry {
    Entry {
        theme: None,
        name: name.into(),
        key: name.to_lowercase().into(),
        dir,
        size,
        mtime,
        mime: Arc::from(if dir { "inode/directory" } else { "text/plain" }),
        kind: Arc::from(""),
        hidden: name.starts_with('.'),
        filters: if dir { u64::MAX } else { filters },
        date: "".into(),
        amount: "".into(),
        chosen: false,
        from: None,
        place: Box::from(""),
        hit: None,
        used: 0,
        stored: None,
        more: Default::default(),
    }
}

fn names(b: &Browser) -> Vec<&str> {
    b.visible
        .iter()
        .map(|&i| &*b.entries[i as usize].name)
        .collect()
}

fn browser() -> Browser {
    let filters: Arc<[Filter]> = vec![Filter::new("PDF", [(0, "*.pdf".into())])].into();
    let mut b = Browser::new(PathBuf::from("/home/ed"), filters, None);
    let g = b.start();
    b.receive(
        g,
        vec![
            entry("b.pdf", false, 300, 3, 1),
            entry("Archiv", true, 0, 1, 0),
            entry("a.txt", false, 100, 5, 0),
        ],
        false,
        None,
    );
    b.receive(
        g,
        vec![
            entry(".versteckt", false, 1, 1, 0),
            entry("C.pdf", false, 200, 4, 1),
        ],
        true,
        None,
    );
    b
}

#[test]
fn folders_first_then_by_name_without_case() {
    let b = browser();
    assert_eq!(names(&b), ["Archiv", "a.txt", "b.pdf", "C.pdf"]);
    assert!(!b.loading);
}

#[test]
fn sorting_by_size_and_date_turns_around() {
    let mut b = browser();
    b.set_sort(Sort::Size);
    assert_eq!(names(&b), ["Archiv", "b.pdf", "C.pdf", "a.txt"]);
    b.set_sort(Sort::Size);
    assert_eq!(names(&b), ["Archiv", "a.txt", "C.pdf", "b.pdf"]);
    b.set_sort(Sort::Modified);
    assert_eq!(names(&b), ["Archiv", "a.txt", "C.pdf", "b.pdf"]);
}

#[test]
fn the_filter_hides_files_and_counts_them() {
    let mut b = browser();
    b.set_filter(Some(0));
    assert_eq!(names(&b), ["Archiv", "b.pdf", "C.pdf"]);
    assert_eq!(b.filtered_out, 1);
    b.set_hidden(true);
    assert_eq!(b.filtered_out, 2, "the hidden file counts once shown");
    b.set_filter(None);
    assert_eq!(
        names(&b),
        ["Archiv", ".versteckt", "a.txt", "b.pdf", "C.pdf"]
    );
}

#[test]
fn one_or_many_with_ctrl_and_shift() {
    let mut b = browser();
    b.click(1, true, false);
    b.click(3, true, false);
    assert_eq!(b.chosen_sum(), (1, 200), "one only when the app wants one");
    b.multiple = true;
    b.click(1, false, false);
    b.click(3, false, true);
    assert_eq!(b.chosen_sum(), (3, 600));
    b.click(2, true, false);
    assert_eq!(b.chosen_sum(), (2, 300));
    assert_eq!(
        b.accept(),
        Outcome::Choose(vec!["/home/ed/a.txt".into(), "/home/ed/C.pdf".into()])
    );
    assert_eq!(b.accept_count(), 2);
}

#[test]
fn keys_move_the_focus_and_the_choice() {
    let mut b = browser();
    b.multiple = true;
    b.focus_to(1, false, false);
    b.focus_to(2, true, false);
    assert_eq!(b.chosen_sum().0, 2);
    b.focus_to(3, false, true);
    assert_eq!(b.chosen_sum().0, 2, "Ctrl moves without choosing");
    b.toggle_focused();
    assert_eq!(b.chosen_sum().0, 3);
    b.focus_to(99, false, false);
    assert_eq!(b.focus, Some(3));
    b.select_all();
    assert_eq!(b.chosen_sum().0, 3, "folders are not chosen with Ctrl+A");
}

#[test]
fn opening_folders_and_files() {
    let mut b = browser();
    assert_eq!(b.open(0), Outcome::Enter("/home/ed/Archiv".into()));
    assert_eq!(b.open(1), Outcome::Choose(vec!["/home/ed/a.txt".into()]));
    b.click(0, false, false);
    assert_eq!(b.accept(), Outcome::Enter("/home/ed/Archiv".into()));
    assert_eq!(b.accept_count(), 0);
    b.focus = None;
    for e in &mut b.entries {
        e.chosen = false;
    }
    assert_eq!(b.accept(), Outcome::Nothing);
}

#[test]
fn a_folder_dialog_shows_folders_and_answers_the_open_one() {
    let mut b = browser();
    b.folders_only = true;
    b.set_filter(None);
    assert_eq!(names(&b), ["Archiv"]);
    assert_eq!(b.accept(), Outcome::Choose(vec!["/home/ed".into()]));
    b.click(0, false, false);
    assert_eq!(b.accept(), Outcome::Choose(vec!["/home/ed/Archiv".into()]));
    // Read again: the choice comes back with the listing. Until then the
    // open folder is no answer.
    b.reload();
    assert_eq!(b.accept(), Outcome::Nothing);
}

#[test]
fn history_and_up_focus_where_we_came_from() {
    let mut b = browser();
    let g = b.go("/home/ed/Archiv".into());
    assert!(b.loading && b.entries.is_empty());
    assert!(!b.receive(g - 1, vec![entry("alt", false, 0, 0, 0)], true, None));
    b.receive(g, vec![], true, None);
    let g = b.up().expect("parent");
    assert_eq!(b.dir, Path::new("/home/ed"));
    b.receive(
        g,
        vec![entry("Archiv", true, 0, 0, 0), entry("x", false, 0, 0, 0)],
        true,
        None,
    );
    assert_eq!(b.focused().map(|e| &*e.name), Some("Archiv"));
    assert!(b.can_go_back());
    b.back().expect("back");
    assert_eq!(b.dir, Path::new("/home/ed/Archiv"));
    assert!(b.can_go_forward());
    b.forward().expect("forward");
    assert_eq!(b.dir, Path::new("/home/ed"));
}

#[test]
fn a_reload_keeps_choice_and_focus() {
    let mut b = browser();
    b.multiple = true;
    b.click(1, false, false);
    b.click(2, true, false);
    let g = b.reload();
    b.receive(
        g,
        vec![
            entry("a.txt", false, 100, 5, 0),
            entry("b.pdf", false, 300, 3, 1),
            entry("neu.txt", false, 1, 1, 0),
        ],
        true,
        None,
    );
    assert_eq!(b.chosen_sum(), (2, 400));
    assert_eq!(b.focused().map(|e| &*e.name), Some("b.pdf"));
}

#[test]
fn counts_fill_in_the_folders() {
    let mut b = browser();
    let g = b.generation;
    assert!(b.counted(g, vec![("Archiv".into(), "8 Objekte".into())]));
    assert_eq!(&*b.entries[0].amount, "8 Objekte");
    assert!(!b.counted(g + 1, Vec::new()));
}

#[test]
fn a_frame_chooses_what_it_holds_and_a_click_beside_nothing() {
    let mut b = browser();
    b.multiple = true;
    b.click(0, false, false);
    b.choose_where(|vis| vis == 1 || vis == 2);
    assert_eq!(b.chosen_sum().0, 2);
    assert!(b.focus.is_none());
    b.choose_where(|_| false);
    assert_eq!(b.chosen_sum().0, 0);
    b.folders_too = true;
    b.select_all();
    assert_eq!(b.chosen_sum().0, b.visible.len());
}

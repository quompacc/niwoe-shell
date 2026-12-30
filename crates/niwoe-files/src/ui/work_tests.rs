use std::path::PathBuf;

use niwoe_scene::keys::{Key, Mods};

use super::app::{Action, App};
use super::app_tests::app;
use super::ask::Asking;
use super::card::Button;
use super::carry::{moves, Onto};
use super::context::Do;
use super::layout::Target;
use super::work::Errand;
use crate::ops::{Answer, Clash, Event, Outcome, Question, Task, Undo};
use crate::settings::Settings;

const NONE: Mods = Mods {
    ctrl: false,
    shift: false,
    alt: false,
};
const CTRL: Mods = Mods { ctrl: true, ..NONE };

/// The window at a real folder with a file, a picture and a folder.
fn real(name: &str) -> (App, PathBuf) {
    let root = std::env::temp_dir().join(format!("niwoe-work-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("Ordner")).unwrap();
    std::fs::write(root.join("a.txt"), "a").unwrap();
    std::fs::write(root.join("b.png"), "b").unwrap();
    let mut app = app(Settings::default());
    let g = app.browser.go(root.clone());
    let entry = super::app_tests::entry;
    let list = vec![
        entry("Ordner", "inode/directory", 0, "", ""),
        entry("a.txt", "text/plain", 1, "1 B", ""),
        entry("b.png", "image/png", 1, "1 B", ""),
    ];
    app.browser.receive(g, list, true, None);
    app.arrange();
    (app, root)
}

fn middle(app: &App, vis: usize) -> (f64, f64) {
    let r = app.grid.rect(vis, app.scroll);
    (f64::from(r.x + r.w / 2.0), f64::from(r.middle()))
}

#[test]
fn the_right_button_opens_a_menu_and_an_entry_does_its_work() {
    let (mut app, root) = real("menu");
    let (x, y) = middle(&app, 2);
    let action = app.right(x, y);
    assert!(matches!(action, Action::Do(Errand::Programs(m)) if &*m == "image/png"));
    let entries = app.work.context.as_ref().unwrap().menu.entries();
    assert!(entries.contains(&Do::Wallpaper) && entries.contains(&Do::Trash));
    assert!(!entries.contains(&Do::ExtractHere) && !entries.contains(&Do::Paste));
    let wallpaper = app.act(Do::Wallpaper);
    assert_eq!(wallpaper, Action::Do(Errand::Wallpaper(root.join("b.png"))));
    assert!(app.work.context.is_none());
    // With the keyboard: menu key, down, Enter opens.
    app.key(Key::Menu, NONE, "");
    app.key(Key::Down, NONE, "");
    let open = app.key(Key::Enter, NONE, "");
    assert_eq!(open, Action::Open(vec![root.join("b.png")]));
    // Escape and a click beside it only close it.
    app.key(Key::Menu, NONE, "");
    app.key(Key::Escape, NONE, "");
    assert!(app.work.context.is_none());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn programs_are_offered_by_name_and_open_the_file() {
    let (mut app, root) = real("programs");
    let (x, y) = middle(&app, 1);
    app.right(x, y);
    app.programs_known(vec![("org.x.Edit".into(), "Editor".into())]);
    app.act(Do::With);
    let entries = app.work.context.as_mut().unwrap().front().entries();
    assert_eq!(entries, [Do::Program(0), Do::OtherProgram]);
    let action = app.act(Do::Program(0));
    let expected = Errand::With("org.x.Edit".into(), vec![root.join("a.txt")]);
    assert_eq!(action, Action::Do(expected));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn keys_cut_copy_throw_away_and_rename() {
    let (mut app, root) = real("keys");
    let file = root.join("a.txt");
    app.browser.click(1, false, false);
    let clip = |cut| Action::Do(Errand::Clip(vec![file.clone()], cut));
    assert_eq!(app.key(Key::Char('c'), CTRL, ""), clip(false));
    assert_eq!(app.key(Key::Char('x'), CTRL, ""), clip(true));
    assert_eq!(app.key(Key::Char('v'), CTRL, ""), Action::None);
    app.work.paste = true;
    let paste = Action::Do(Errand::PasteInto(root.clone()));
    assert_eq!(app.key(Key::Char('v'), CTRL, ""), paste);
    let trash = Action::Do(Errand::Run(Task::Trash(vec![file.clone()])));
    assert_eq!(app.key(Key::Delete, NONE, ""), trash);
    // For good only after a yes.
    let shift = Mods {
        shift: true,
        ..NONE
    };
    assert_eq!(app.key(Key::Delete, shift, ""), Action::Redraw);
    app.key(Key::Escape, NONE, "");
    assert!(app.work.cards.is_empty());
    app.key(Key::Delete, shift, "");
    let gone = Action::Do(Errand::Run(Task::Delete(vec![file.clone()])));
    assert_eq!(app.key(Key::Enter, NONE, ""), gone);
    // The name without its ending is chosen and typed over.
    app.key(Key::F2, NONE, "");
    app.key(Key::Char('n'), NONE, "neu");
    let to = root.join("neu.txt");
    let rename = Action::Do(Errand::Run(Task::Rename { from: file, to }));
    assert_eq!(app.key(Key::Enter, NONE, ""), rename);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_taken_or_wrong_name_is_told_and_the_card_stays() {
    let (mut app, root) = real("names");
    app.browser.click(1, false, false);
    app.key(Key::F2, NONE, "");
    for wrong in ["b.png", "x/y", ".."] {
        let card = app.card().unwrap();
        card.inputs[0].field.set(wrong);
        assert_eq!(app.answer(Button::Go), Action::Redraw);
        assert!(!app.card().unwrap().problem.is_empty(), "{wrong}");
    }
    app.card().unwrap().inputs[0].field.set("a.txt");
    assert_eq!(app.answer(Button::Go), Action::Redraw);
    assert!(app.work.cards.is_empty());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_question_reaches_its_task_and_undo_takes_the_last_step() {
    let (mut app, root) = real("ask");
    let (reply, answer) = std::sync::mpsc::channel();
    app.event(Event::Ask(
        1,
        Question {
            clash: Clash::File,
            name: "a.txt".into(),
            place: root.clone(),
            old: (1, 1),
            new: (2, 2),
            reply,
        },
    ));
    app.turn(0);
    app.answer(Button::KeepBoth);
    assert_eq!(answer.recv(), Ok((Answer::KeepBoth, true)));
    let task = Task::Trash(vec![root.join("a.txt")]);
    app.started(7, &task, Default::default());
    let undo = Undo::Restore(vec!["/t/a.txt".into()]);
    let out = Outcome {
        undo: Some(undo.clone()),
        ..Outcome::default()
    };
    assert_eq!(app.event(Event::Done(7, out)), Action::ReadBoth);
    assert!(app.work.told.is_some());
    let back = app.key(Key::Char('z'), CTRL, "");
    assert_eq!(back, Action::Do(Errand::Run(Task::Undo(undo))));
    assert_eq!(app.key(Key::Char('z'), CTRL, ""), Action::Redraw);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn several_chosen_are_carried_together_and_a_click_chooses_one() {
    let (mut app, root) = real("carry");
    app.browser.select_all();
    let (x, y) = middle(&app, 1);
    app.press(x, y, NONE);
    assert_eq!(app.carries(x + 2.0, y), None);
    assert_eq!(app.carries(x + 9.0, y).unwrap().len(), 3);
    app.press(x, y, NONE);
    app.release(x, y, NONE);
    assert_eq!(app.browser.chosen_sum().0, 1);
    // Onto a folder, onto the ground, never into itself.
    let file = [root.join("a.txt")];
    let (x, y) = middle(&app, 0);
    let into = Some(Onto::Folder(root.join("Ordner")));
    assert_eq!(app.onto(x, y, &file), into);
    assert_eq!(app.hover, Target::Item(0));
    let itself = app.onto(x, y, &[root.join("Ordner")]);
    assert_eq!(itself, Some(Onto::Folder(root.clone())));
    let none = false;
    assert!(moves(&file, &root, none, none));
    assert!(!moves(&file, &root, true, none));
    assert!(!moves(&file, std::path::Path::new("/dev/shm"), none, none));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_window_at_work_asks_before_it_closes() {
    let (mut app, root) = real("leave");
    assert!(app.may_close());
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    app.started(1, &Task::Empty, stop.clone());
    assert!(!app.may_close());
    assert!(matches!(app.work.cards.front(), Some((_, Asking::Leave))));
    app.answer(Button::Go);
    assert!(stop.load(std::sync::atomic::Ordering::Relaxed));
    let done = app.event(Event::Done(1, Outcome::default()));
    assert_eq!(done, Action::Close);
    assert!(app.may_close());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_key_meant_for_the_files_does_not_answer_a_sudden_question() {
    let (mut app, root) = real("sudden");
    let (reply, answer) = std::sync::mpsc::channel();
    let question = Question {
        clash: Clash::File,
        name: "a.txt".into(),
        place: root.clone(),
        old: (1, 1),
        new: (2, 2),
        reply,
    };
    app.event(Event::Ask(1, question));
    // Whoever holds the key down has not read it either.
    let nearly = super::card::GRACE * 3 / 4;
    for _ in 0..2 {
        assert_eq!(app.key(Key::Enter, NONE, "\r"), Action::None);
        std::thread::sleep(nearly);
    }
    assert!(answer.try_recv().is_err());
    let long_ago = std::time::Instant::now() - super::card::GRACE * 2;
    app.card().unwrap().since = Some(long_ago);
    app.key(Key::Enter, NONE, "\r");
    assert_eq!(answer.recv(), Ok((Answer::KeepBoth, false)));
    // Enter alone never deletes what was only to be thrown away.
    app.ask_no_trash(vec![root.join("a.txt")]);
    app.card().unwrap().since = Some(long_ago);
    assert_eq!(app.key(Key::Enter, NONE, "\r"), Action::Redraw);
    let _ = std::fs::remove_dir_all(root);
}

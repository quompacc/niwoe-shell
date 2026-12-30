use niwoe_folder::browser::Sort;
use niwoe_scene::keys::{Key, Mods};
use niwoe_tokens::Files;

use super::super::app_tests::{app, entry};
use super::super::carry::Onto;
use super::super::context::Do;
use super::super::menu::Choice;
use super::super::work::Errand;
use super::*;
use crate::ops::Task;

const M: Files = Files::DEFAULT;

fn none() -> Mods {
    Mods::default()
}

/// Two halves: pictures at the left, an empty folder at the right and open.
fn two(right: &str) -> App {
    let mut a = app(Settings::default());
    assert_eq!(a.key(Key::F3, none(), ""), Action::Read);
    a.go(right.into());
    let g = a.browser.generation;
    let folder = entry("Neu", "inode/directory", 0, "", "");
    a.browser.receive(g, vec![folder], true, None);
    a.arrange();
    a
}

fn middle(r: niwoe_scene::kit::Rect) -> (f64, f64) {
    (f64::from(r.x + r.w / 2.0), f64::from(r.middle()))
}

#[test]
fn a_second_folder_opens_and_closes_beside_the_first() {
    let mut a = app(Settings::default());
    let before = a.browser.dir.clone();
    assert_eq!(a.choose(Choice::Split), Action::Read);
    assert!(a.on_right && a.browser.dir == before);
    let left = a.other.as_ref().unwrap();
    assert_eq!(left.browser.dir, before);
    assert_eq!(left.layout.half.right(), a.layout.half.x);
    assert_eq!(left.layout.half.w, a.layout.half.w);
    let latest = std::sync::Arc::clone(&left.browser.latest);
    a.go("/home/mara/Downloads".into());
    assert_eq!(a.split(), Action::Redraw);
    // The one that was open stays, over the whole width.
    assert_eq!(a.browser.dir, std::path::Path::new("/home/mara/Downloads"));
    assert!(a.other.is_none() && !a.on_right);
    assert_eq!(a.layout.half.right(), a.layout.width - facts(&a));
    assert_eq!(latest.load(Ordering::Relaxed), u64::MAX);
    // Late answers for the one that is gone find no half.
    a.split();
    assert!(a.id == 2 && a.other.as_ref().unwrap().id == 1);
}

fn facts(a: &App) -> f32 {
    match a.layout.details.w > 0.0 {
        true => a.layout.details.w + M.pad as f32,
        false => 0.0,
    }
}

#[test]
fn halves_never_overlap_and_the_places_give_way() {
    for w in (M.min_width..2600).step_by(60) {
        let mut a = two("/tmp");
        a.resize(w, 700);
        let (l, r) = (a.other.as_ref().unwrap().layout, a.layout);
        assert!(l.files.right() < r.files.x, "{w}");
        assert!(l.path.right() < r.path.x && l.path.w > 0.0, "{w}");
        assert!(r.path.right() <= r.buttons[0].x && r.path.w > 0.0, "{w}");
        assert!(l.files.x >= l.side.right() && l.files.w >= 240.0, "{w}");
        assert_eq!(l.side.w > 0.0, w - M.side >= 2 * M.files_min, "{w}");
        assert!(l.handle(5.0, 50.0).unwrap().right() <= r.half.x, "{w}");
    }
}

#[test]
fn a_click_and_tab_change_the_half() {
    let mut a = two("/tmp");
    let r = a.other.as_ref().unwrap().grid.rect(2, 0.0);
    let (x, y) = middle(r);
    // Looking is not choosing: the pointer alone changes nothing.
    assert!(a.moved(x, y));
    assert_eq!(a.hovers(), (Target::None, Some(Target::Item(2))));
    assert!(a.on_right);
    a.press(x, y, none());
    assert!(!a.on_right);
    assert_eq!(a.browser.chosen_sum().0, 1);
    a.release(x, y, none());
    assert_eq!(a.title, "Abendlicht.jpg");
    assert_eq!(a.key(Key::Tab, none(), "\t"), Action::Redraw);
    assert!(a.on_right && a.browser.focus == Some(0));
    // What was chosen at the left still is.
    assert_eq!(a.other.as_ref().unwrap().browser.chosen_sum().0, 1);
    let mut one = app(Settings::default());
    assert_eq!(one.key(Key::Tab, none(), "\t"), Action::None);
}

#[test]
fn the_wheel_and_the_buttons_leave_the_open_half_open() {
    let mut a = two("/tmp");
    a.resize(M.min_width, M.min_height);
    let (x, y) = middle(a.other.as_ref().unwrap().layout.files);
    assert!(a.wheel(1.0, x, y));
    assert!(a.on_right && a.scroll == 0.0);
    assert!(a.other.as_ref().unwrap().scroll > 0.0);
    // The buttons lie over the right half and act on the open one.
    a.key(Key::Tab, none(), "");
    let (x, y) = middle(a.layout.buttons[2]);
    a.press(x, y, none());
    a.release(x, y, none());
    assert!(!a.on_right && a.search.is_some());
    // A menu that is open is only closed by a click beside it.
    a.menu = Some(a.new_menu());
    a.press(f64::from(a.layout.half.right()) + 40.0, 480.0, none());
    assert!(a.menu.is_none() && !a.on_right);
}

#[test]
fn files_go_across_by_menu_and_by_hand() {
    let there = niwoe_sys::scrap::Scrap::new("halves");
    std::fs::create_dir_all(&there).unwrap();
    let mut a = two(there.to_str().unwrap());
    a.cross();
    let (x, y) = middle(a.grid.rect(2, 0.0));
    a.right(x, y);
    let entries = a.work.context.as_ref().unwrap().menu.entries();
    assert!(entries.contains(&Do::CopyOver) && !entries.contains(&Do::CopyTo));
    let file = PathBuf::from("/home/mara/Bilder/Abendlicht.jpg");
    let copy = Task::Copy {
        items: vec![file.clone()],
        to: there.to_owned(),
    };
    assert_eq!(a.act(Do::CopyOver), Action::Do(Errand::Run(copy)));
    // By hand onto the ground there, and into the folder there.
    let other = a.other.as_ref().unwrap();
    let (gx, gy) = middle(other.layout.files);
    let (fx, fy) = middle(other.grid.rect(0, 0.0));
    let ground = a.onto(gx, gy, std::slice::from_ref(&file));
    assert_eq!(ground, Some(Onto::Folder(there.to_owned())));
    let inside = a.onto(fx, fy, &[file]);
    assert_eq!(inside, Some(Onto::Folder(there.join("Neu"))));
    assert_eq!(a.hovers().1, Some(Target::Item(0)));
    assert!(!a.on_right);
    // The same folder twice, or one that is no folder: nowhere to go.
    a.cross();
    a.go("/home/mara/Bilder".into());
    assert_eq!(a.across(), None);
    a.trash();
    a.cross();
    assert_eq!(a.across(), None);
}

#[test]
fn what_is_new_is_chosen_in_the_half_it_came_to() {
    let mut a = two("/tmp/dort");
    let made = vec![PathBuf::from("/tmp/dort/Abendlicht.jpg")];
    a.cross();
    let out = crate::ops::Outcome {
        made,
        ..Default::default()
    };
    let done = a.event(crate::ops::Event::Done(1, out));
    assert_eq!(done, Action::ReadBoth);
    let there = &mut a.other.as_mut().unwrap().browser;
    let g = there.generation;
    let new = entry("Abendlicht.jpg", "image/jpeg", 39, "", "");
    assert!(there.receive(g, vec![new], true, None));
    assert_eq!(there.chosen_sum().0, 1);
}

#[test]
fn order_and_hidden_files_are_the_same_in_both() {
    let mut a = two("/tmp");
    a.choose(Choice::Hidden);
    a.choose(Choice::Order(crate::settings::Order::Size));
    let there = &a.other.as_ref().unwrap().browser;
    assert!(there.show_hidden && there.descending);
    assert_eq!(there.sort, Sort::Size);
    assert_eq!(there.visible.len(), 9);
    // The trash keeps its own order, also from the other half.
    a.cross();
    a.trash();
    a.cross();
    a.choose(Choice::Order(crate::settings::Order::Name));
    a.cross();
    assert_eq!(a.browser.sort, Sort::Modified);
    a.back();
    assert_eq!(a.browser.sort, Sort::Name);
}

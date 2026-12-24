use niwoe_scene::keys::{Key, Mods};
use smithay_client_toolkit::reexports::calloop::channel;

use super::*;
use crate::library::tests::song;

fn app() -> App {
    let (out, _) = channel::channel();
    let settings = Settings {
        folders: vec!["/m".into(), "/nas".into()],
        ..Settings::default()
    };
    let mut app = App::new(settings, Vec::new(), Player::new(out, 50, false));
    app.reading = false;
    app.resize(M.width, M.height);
    let mut songs = vec![
        song("/m/a/1.mp3", "Aufbruch", "Ida Falk", "Hinter den Bergen", 1),
        song("/m/a/2.mp3", "Nachtzug", "Ida Falk", "Hinter den Bergen", 2),
        song("/m/b/1.mp3", "Welle", "Nordlicht", "Tiefer Grund", 1),
    ];
    for i in 0..40 {
        let album = format!("Folge {i:02}");
        songs.push(song(&format!("/nas/{i}/1.mp3"), "Teil", "Serie", &album, 1));
    }
    app.found(Library::new(songs), vec!["/nas".into()]);
    app
}

fn click(app: &mut App, target: Target) -> Action {
    let l = app.layout;
    let points = (0..l.height as i32).step_by(6).flat_map(|y| {
        (0..l.width as i32)
            .step_by(6)
            .map(move |x| (f64::from(x), f64::from(y)))
    });
    let (x, y) = points
        .into_iter()
        .find(|&(x, y)| app.target(x, y) == target)
        .unwrap_or_else(|| panic!("{target:?} is nowhere"));
    app.moved(x, y);
    app.press(x, y, false);
    app.release(x, y)
}

fn types(app: &mut App, text: &str) {
    for c in text.chars() {
        app.key(Key::Char(c), Mods::default(), &c.to_string());
    }
}

#[test]
fn an_album_opens_and_leads_back_to_the_same_place() {
    let mut app = app();
    app.wheel(3.0, 600.0, 300.0);
    let scrolled = app.scroll;
    assert!(scrolled > 0.0);
    let i = app.grid.visible(scrolled).start + 5;
    click(&mut app, Target::Item(i));
    assert!(app.album().is_some());
    assert!(app.place_shown(Place::Albums));
    click(&mut app, Target::Back);
    assert_eq!((app.view.clone(), app.scroll), (View::Albums, scrolled));
}

#[test]
fn from_an_artists_album_back_goes_through_the_artist() {
    let mut app = app();
    click(&mut app, Target::Place(Place::Artists));
    click(&mut app, Target::Item(0));
    assert_eq!(app.title(), "Ida Falk");
    click(&mut app, Target::Item(0));
    assert!(app.place_shown(Place::Artists));
    app.key(Key::BackSpace, Mods::default(), "");
    assert_eq!(app.title(), "Ida Falk");
    app.key(Key::BackSpace, Mods::default(), "");
    assert_eq!(app.view, View::Artists);
}

#[test]
fn typing_searches_everything_and_goes_where_something_is() {
    let mut app = app();
    types(&mut app, "nachtzug");
    assert_eq!(app.hits, [0, 0, 1]);
    assert_eq!(app.view, View::Songs);
    app.key(Key::Escape, Mods::default(), "");
    assert_eq!(app.shown.len(), 43);
}

#[test]
fn the_search_on_youtube_is_its_own() {
    let mut app = app();
    types(&mut app, "ida");
    app.tube_ready = true;
    click(&mut app, Target::Place(Place::YouTube));
    assert!(app.query().is_empty() && app.typing);
    types(&mut app, "ida falk");
    let action = app.key(Key::Enter, Mods::default(), "");
    assert_eq!(action, Action::SearchTube("ida falk".into(), 1));
    let answer = |number| crate::youtube::Answer {
        number,
        songs: Ok(vec![song("https://x", "A", "B", "", 0)]),
    };
    app.tube_answers(answer(0));
    assert!(app.tube.busy, "an old answer");
    app.tube_answers(answer(1));
    assert_eq!(app.shown.len(), 1);
    click(&mut app, Target::Place(Place::Albums));
    assert!(app.query().is_empty());
}

#[test]
fn the_keys_walk_through_the_grid_and_it_follows() {
    let mut app = app();
    for _ in 0..5 {
        app.key(Key::Down, Mods::default(), "");
    }
    assert_eq!(app.cursor, Some(20));
    let r = app.grid.rect(20, app.scroll);
    assert!(app.scroll > 0.0 && r.bottom() <= app.layout.bar.y);
    app.key(Key::Home, Mods::default(), "");
    assert_eq!((app.cursor, app.scroll), (Some(0), 0.0));
}

#[test]
fn a_folder_says_how_much_is_in_it_and_if_it_is_away() {
    let mut app = app();
    click(&mut app, Target::Place(Place::Folders));
    let Shown::Folders(list) = &app.shown else {
        panic!()
    };
    assert_eq!(list[0].1, "3 Titel");
    assert_eq!(list[1].1, "40 Titel · im Moment nicht erreichbar");
    assert_eq!(click(&mut app, Target::AddFolder), Action::ChooseFolder);
}

#[test]
fn every_control_is_reachable_in_the_smallest_window() {
    let mut app = app();
    app.resize(M.min_width, M.min_height);
    app.queue_open = true;
    app.arrange();
    let l = app.layout;
    let on =
        |r: niwoe_scene::kit::Rect| app.target(f64::from(r.x + r.w / 2.0), f64::from(r.middle()));
    for (r, target) in l.buttons.iter().zip(super::super::layout::KEYS) {
        assert_eq!(on(*r), target);
    }
    assert_eq!(on(l.seek), Target::Seek);
    assert_eq!(on(l.volume), Target::Volume);
    assert_eq!(on(l.search), Target::Search);
    assert_eq!(on(l.folders), Target::Place(Place::Folders));
}

#[test]
fn times_read_like_a_clock() {
    assert_eq!(clock(247), "4:07");
    assert_eq!(clock(3750), "1:02:30");
}

use niwoe_scene::keys::{Key, Mods};
use niwoe_scene::window::Button;

use super::*;
use crate::bar::Item;
use crate::card::Answer;
use crate::file::{self, Loaded};

pub const REGAL: &str = "# Regal für die Werkstatt\n\nVier Böden an der Rückwand, getragen von \
**acht gedruckten Haltern**. Belastung höchstens *40 kg je Boden*.\n\n## Material\n\n\
- Böden aus Multiplex, 18 mm\n- Halter aus PETG, siehe `Halter.stl`\n\
- Schrauben 5 × 60 mit [Dübeln](https://example.org/duebel)\n\n## Reihenfolge\n\n\
- [x] Halter zur Probe drucken\n- [x] Wand auf Leitungen prüfen\n\
- [ ] Löcher anzeichnen und bohren\n- [ ] Böden ölen, trocknen lassen\n\n\
> Die Halter mit 5 Wänden drucken, sonst reißt die Rippe.\n";

const PLAIN: Mods = Mods {
    ctrl: false,
    shift: false,
    alt: false,
};
const CTRL: Mods = Mods {
    ctrl: true,
    ..PLAIN
};

pub fn app(name: &str, text: &str) -> App {
    let faces = Faces::load("Inter 11").unwrap();
    let mut app = App::new(Some(PathBuf::from("/nirgends").join(name)), faces);
    app.resize(M.width as f32, M.height as f32);
    app.loaded(Ok(Loaded {
        text: text.into(),
        format: Format::default(),
        stamp: Stamp::of(Path::new("/")),
    }));
    app
}

fn typed(app: &mut App, s: &str) {
    for c in s.chars() {
        match c {
            '\n' => app.key(Key::Enter, PLAIN, "\r"),
            _ => app.key(Key::Char(c), PLAIN, &c.to_string()),
        };
    }
}

fn ctrl(app: &mut App, c: char) -> Action {
    app.key(Key::Char(c), CTRL, "")
}

/// A click in the middle of a button of the bar.
fn click(app: &mut App, item: Item) -> Action {
    app.moved(100.0, 300.0);
    let r = {
        let _scale = app.scaled();
        bar::layout(app)
            .of(item)
            .unwrap_or_else(|| panic!("{item:?}"))
    };
    let (x, y) = (f64::from(r.x + r.w / 2.0), f64::from(r.middle()));
    app.moved(x, y);
    app.press(x, y, 0, PLAIN);
    app.release(x, y)
}

#[test]
fn markdown_opens_as_a_page_and_is_edited_as_text() {
    let mut a = app("Regal.md", REGAL);
    assert!(a.shown && !a.dirty());
    typed(&mut a, "x");
    assert!(!a.dirty(), "a page is not typed into");
    click(&mut a, Item::Edit);
    assert!(!a.shown);
    ctrl(&mut a, 'a');
    typed(&mut a, "# Neu");
    assert_eq!(a.editor.text(), "# Neu");
    assert!(a.dirty());
    click(&mut a, Item::View);
    assert_eq!(a.page.as_ref().unwrap().plain.trim(), "Neu");
    ctrl(&mut a, 'e');
    ctrl(&mut a, 'z');
    ctrl(&mut a, 'z');
    assert_eq!(a.editor.text(), REGAL);
    assert!(!a.dirty());
    click(&mut a, Item::Head);
    assert!(a.editor.text().starts_with("## Regal"));
}

#[test]
fn an_empty_markdown_file_opens_as_text() {
    assert!(!app("Neu.md", "").shown);
    assert!(!app("Neu.txt", REGAL).shown);
    let source = app("a.rs", "fn main() {}");
    assert!(source.numbered() && !source.wrapped);
}

#[test]
fn changes_are_not_lost_by_closing() {
    let mut a = app("a.txt", "alt");
    assert_eq!(ctrl(&mut a, 'w'), Action::Close);
    typed(&mut a, "x");
    assert_eq!(ctrl(&mut a, 'w'), Action::Redraw);
    assert!(a.card.is_some());
    // While it asks, nothing else happens.
    typed(&mut a, "y");
    assert_eq!(a.editor.text(), "xalt");
    assert_eq!(a.key(Key::Escape, PLAIN, ""), Action::Redraw);
    assert!(a.card.is_none());
    assert_eq!(click(&mut a, Item::Frame(Button::Close)), Action::Redraw);
    assert_eq!(a.answer(Answer::Discard), Action::Close);
}

#[test]
fn saving_and_closing_follow_the_file() {
    let dir = std::env::temp_dir().join(format!("niwoe-preview-app-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("a.txt");
    std::fs::write(&path, "alt").unwrap();
    let mut a = App::new(Some(path.clone()), Faces::load("Inter").unwrap());
    a.resize(700.0, 600.0);
    a.loaded(file::load(&path));
    typed(&mut a, "x");
    assert_eq!(ctrl(&mut a, 's'), Action::Save);
    let (to, text, format) = a.writes().unwrap();
    // Typed while it is written: still not saved.
    typed(&mut a, "y");
    assert!(a.writes().is_none());
    a.saved(file::save(&to, &text, format));
    assert_eq!(std::fs::read(&path).unwrap(), b"xalt");
    assert!(a.dirty());
    assert_eq!(a.looked(), Action::None, "our own writing is no news");

    // Someone else writes: it is not simply replaced.
    std::fs::write(&path, "von anderswo").unwrap();
    assert_eq!(a.looked(), Action::Redraw);
    assert_eq!(ctrl(&mut a, 's'), Action::Redraw);
    assert!(a.card.is_some());
    assert_eq!(a.answer(Answer::Reload), Action::Load);
    a.loaded(file::load(&path));
    assert_eq!(
        (a.editor.text().as_str(), a.dirty()),
        ("von anderswo", false)
    );
    std::fs::write(&path, "noch einmal").unwrap();
    assert_eq!(a.looked(), Action::Load, "nothing of ours is lost");
    // Typed while the file is read: that stays, and is still unsaved.
    typed(&mut a, "x");
    a.loaded(file::load(&path));
    assert!(a.editor.text().contains('x') && a.dirty());
    assert_eq!(ctrl(&mut a, 's'), Action::Redraw);
    assert_eq!(a.answer(Answer::Reload), Action::Load);
    a.loaded(file::load(&path));
    assert_eq!(
        (a.editor.text().as_str(), a.dirty()),
        ("noch einmal", false)
    );

    std::fs::remove_file(&path).unwrap();
    a.looked();
    assert!(a.dirty(), "only the window has the text now");
    ctrl(&mut a, 'w');
    assert_eq!(a.answer(Answer::Save), Action::Save);
    let (to, text, format) = a.writes().unwrap();
    assert_eq!(a.saved(file::save(&to, &text, format)), Action::Close);
    assert_eq!(std::fs::read(&path).unwrap(), b"noch einmal");

    // What failed stays open and says so.
    typed(&mut a, "z");
    assert_eq!(a.save_and_close(), Action::Save);
    a.writes();
    assert_eq!(a.saved(Err("voll".into())), Action::Redraw);
    assert!(a.dirty() && a.told.is_some());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_new_text_asks_for_its_name() {
    let mut a = App::new(None, Faces::load("Inter").unwrap());
    a.resize(700.0, 600.0);
    assert!(a.ready() && !a.dirty());
    typed(&mut a, "x");
    assert_eq!(ctrl(&mut a, 's'), Action::SaveAs);
    assert_eq!(a.save_to("/nirgends/Neu.rs".into()), Action::Save);
    assert!(a.numbered() && a.writes().is_some());
}

#[test]
fn search_finds_steps_and_leaves() {
    let mut a = app(
        "Drucker.toml",
        "[druck]\nwände = 5\n\n[halter]\nWände = 6\n",
    );
    ctrl(&mut a, 'f');
    typed(&mut a, "wände");
    let search = a.search.as_ref().unwrap();
    assert_eq!((search.found.len(), search.at), (2, 0));
    assert_eq!(a.editor.selected_text(), "wände");
    a.key(Key::Enter, PLAIN, "\r");
    assert_eq!(a.editor.selected_text(), "Wände");
    a.key(Key::Enter, PLAIN, "\r");
    assert_eq!(a.editor.selected_text(), "wände");
    a.key(Key::Escape, PLAIN, "");
    assert!(a.search.is_none());
    typed(&mut a, "x");
    assert!(a.editor.text().starts_with("[druck]\nx = 5"));
    let mut a = app("Regal.md", REGAL);
    ctrl(&mut a, 'f');
    typed(&mut a, "halter");
    assert_eq!(a.search.as_ref().unwrap().shown.len(), 5);
}

#[test]
fn the_pointer_selects_words_and_follows_links() {
    let mut a = app("a.txt", "eins zwei drei\nvier");
    let x = f64::from(a.text_left() + 6.0 * a.cell);
    let y = f64::from(M.top) + 4.0;
    a.press(x, y, 100, PLAIN);
    a.release(x, y);
    a.press(x, y, 200, PLAIN);
    assert_eq!(a.editor.selected_text(), "zwei");
    a.moved(x + f64::from(5.0 * a.cell), y);
    assert_eq!(a.editor.selected_text(), "zwei drei");
    a.moved(x, y + f64::from(M.code_line));
    assert_eq!(a.editor.selected_text(), "zwei drei\nvier");
    a.release(x, y);

    let mut a = app("Regal.md", REGAL);
    let page = a.page.as_ref().unwrap();
    let row = |r: &&page::Row| {
        let mut pieces = page.pieces[r.pieces.clone()].iter();
        pieces.any(|p| p.look.link.is_some())
    };
    let row = page.rows.iter().find(row).unwrap();
    let mut pieces = page.pieces[row.pieces.clone()].iter();
    let piece = pieces.find(|p| p.look.link.is_some()).unwrap();
    let x = f64::from(a.page_left() + piece.x + 4.0);
    let y = f64::from(M.top as f32 + row.top + 8.0);
    a.moved(x, y);
    assert_eq!(a.link.as_deref(), Some("https://example.org/duebel"));
    a.press(x, y, 0, PLAIN);
    let to = Action::Follow("https://example.org/duebel".into());
    assert_eq!(a.release(x, y), to);
}

#[test]
fn only_files_of_this_machine_are_near() {
    let dir = Path::new("/a");
    assert_eq!(near(dir, "b/c%20d.png"), Some("/a/b/c d.png".into()));
    assert_eq!(near(dir, "../x.md#oben"), Some("/a/../x.md".into()));
    assert_eq!(near(dir, "file:///x.png"), Some("/x.png".into()));
    for far in [
        "http://a.b/c.png",
        "//a.b/c.png",
        "javascript:x",
        "data:,x",
        "#a",
        "",
    ] {
        assert_eq!(near(dir, far), None, "{far}");
    }
}

#[test]
fn the_bar_fits_every_width() {
    for name in [
        "Regal.md",
        "ein sehr langer Name einer Datei mit allem.toml",
        "a.txt",
    ] {
        for text in ["", "x"] {
            for search in [false, true] {
                let mut a = app(name, REGAL);
                a.show(false);
                typed(&mut a, text);
                if search {
                    a.find();
                }
                for width in [M.min_width, 460, 560, 720, 1400] {
                    a.resize(width as f32, 400.0);
                    let bar = bar::layout(&a);
                    assert!(bar.name.w > 20.0, "{name} {width} {search} {:?}", bar.name);
                    assert!(bar.of(Item::Frame(Button::Close)).is_some());
                    for (_, r) in &bar.items {
                        assert!(r.x >= bar.name.right() && r.right() <= bar.area.right());
                    }
                }
            }
        }
    }
}

/// Keys, clicks and sizes in any order: never a panic, and undo leads
/// back to the file.
#[test]
fn nothing_the_user_does_breaks_it() {
    let mut seed = 11u64;
    let mut next = move |n: usize| {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) as usize % n
    };
    let keys = [
        Key::Left,
        Key::Right,
        Key::Up,
        Key::Down,
        Key::Home,
        Key::End,
        Key::PageUp,
        Key::PageDown,
        Key::BackSpace,
        Key::Delete,
        Key::Enter,
        Key::Tab,
        Key::Escape,
    ];
    let typed = ["ä", "*", "#", " ", "日", "-", "`", "|", ">", "\u{301}"];
    for name in ["Regal.md", "a.py", "a.txt"] {
        let mut a = app(name, REGAL);
        for _ in 0..1500 {
            let mods = Mods {
                ctrl: next(5) == 0,
                shift: next(4) == 0,
                alt: false,
            };
            let (x, y) = (next(760) as f64, next(700) as f64);
            match next(8) {
                0 | 1 => drop(a.key(keys[next(keys.len())], mods, "")),
                2 | 3 => {
                    let s = typed[next(typed.len())];
                    a.key(Key::Char(s.chars().next().unwrap()), PLAIN, s);
                }
                4 => {
                    let c = ['a', 'b', 'i', 'z', 'y', 'f', 'e', 'x', 'c'][next(9)];
                    a.key(Key::Char(c), Mods { ctrl: true, ..mods }, "");
                }
                5 => {
                    a.press(x, y, next(300) as u32, mods);
                    a.moved(y, x);
                    a.pulled();
                    a.release(y, x);
                }
                6 => drop(a.scrolled(mods.shift, x as f32 - 380.0)),
                _ => match next(12) {
                    0 => a.resize(400.0 + x as f32, 280.0 + y as f32),
                    1 => a.pasted("eins\r\n\tzwei\n"),
                    _ => drop(a.moved(x, y)),
                },
            }
            a.card = None;
            a.shape();
        }
        a.card = None;
        a.search = None;
        while a.editor.undo() {}
        a.sync();
        assert_eq!(a.editor.text(), REGAL);
    }
}

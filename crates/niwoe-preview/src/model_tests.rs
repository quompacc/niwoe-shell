use super::*;
use crate::app::tests::app;
use crate::bar::Item;
use crate::solid::tests::{ring, shell};

const PLAIN: Mods = Mods {
    ctrl: false,
    shift: false,
    alt: false,
};

pub fn body() -> App {
    let mut a = app("Ring.stl", "");
    a.opened_solid(Ok(Opened {
        solid: shell(&ring(48, 24)),
        stamp: None,
    }));
    a
}

fn view(a: &App) -> View {
    a.model.as_ref().unwrap().view
}

/// Draw all that is wanted, as the window does; how many pictures.
fn drawn(a: &mut App) -> usize {
    drawn_with(a, niwoe_tokens::Preview::PAPER)
}

pub fn drawn_with(a: &mut App, ink: Color) -> usize {
    let mut count = 0;
    while let Some(wanted) = a.wanted_view() {
        let shown = wanted.draw(ink);
        assert!(a.viewed(shown));
        a.model.as_mut().unwrap().seen.as_mut().unwrap().shown = true;
        count += 1;
    }
    count
}

#[test]
fn the_pointer_turns_moves_and_enlarges_it() {
    let mut a = body();
    a.moved(300.0, 300.0);
    a.press(300.0, 300.0, 0, PLAIN);
    assert_eq!(a.moved(350.0, 280.0), Action::View);
    let v = view(&a);
    assert!((v.turn - START.turn - 50.0 * M.solid_speed).abs() < 1e-5);
    assert!((v.tilt - START.tilt + 20.0 * M.solid_speed).abs() < 1e-5);
    a.moved(350.0, 9000.0);
    assert_eq!(view(&a).tilt, std::f32::consts::FRAC_PI_2);
    a.release(350.0, 9000.0);
    // The other buttons move it, but not from the bar on.
    a.moved(300.0, 300.0);
    a.side_button(true);
    a.moved(310.0, 330.0);
    a.side_button(false);
    assert_eq!(view(&a).shift, (10.0, 30.0));
    assert_eq!(a.moved(400.0, 400.0), Action::None);
    a.moved(300.0, 20.0);
    a.side_button(true);
    assert_eq!(a.drag, Drag::None);
    // What is under the pointer stays there.
    a.view_again();
    a.zoom_solid(2.0, (a.width / 2.0 + 60.0, a.height / 2.0));
    assert_eq!((view(&a).zoom, view(&a).shift), (2.0, (-60.0, 0.0)));
    // A double click shows it as at first.
    a.press(300.0, 300.0, 9000, PLAIN);
    a.release(300.0, 300.0);
    a.press(300.0, 300.0, 9100, PLAIN);
    assert_eq!(view(&a), START);
}

#[test]
fn it_is_quick_on_the_move_and_smooth_in_rest() {
    let mut a = body();
    assert_eq!(drawn(&mut a), 2);
    a.moved(300.0, 300.0);
    a.press(300.0, 300.0, 0, PLAIN);
    a.moved(320.0, 300.0);
    assert_eq!(drawn(&mut a), 1);
    a.release(320.0, 300.0);
    // The smooth one is given up when it moves on.
    let late = a.wanted_view().unwrap();
    a.key(Key::Left, PLAIN, "");
    assert!(a.wanted_view().is_none());
    assert!(!a.viewed(late.draw(niwoe_tokens::Preview::PAPER)));
    assert_eq!(drawn(&mut a), 2);
    // One that has not been seen yet is not followed by the next.
    a.key(Key::Left, PLAIN, "");
    let shown = a.wanted_view().unwrap().draw(niwoe_tokens::Preview::PAPER);
    a.viewed(shown);
    assert!(a.wanted_view().is_none());
}

#[test]
fn a_body_is_no_text() {
    niwoe_i18n::set(niwoe_i18n::Language::German);
    let mut a = body();
    let ctrl = Mods {
        ctrl: true,
        ..PLAIN
    };
    for c in ['f', 's', 'v', 'a', 'x', 'z', 'e'] {
        assert_eq!(a.key(Key::Char(c), ctrl, ""), Action::None, "{c}");
    }
    a.key(Key::Char('x'), PLAIN, "x");
    a.pasted("x");
    assert!(!a.dirty() && a.search.is_none() && a.writes().is_none());
    assert_eq!(a.depth(), 0.0);
    assert_eq!(a.measures().unwrap(), "82 × 82 × 22 mm");
    assert_eq!([1.0, 22.5, 0.126].map(measure), ["1", "22,5", "0,13"]);
    let items = bar::layout(&a).items;
    assert!(items.iter().any(|i| i.0 == Item::Again));
    assert!(!items.iter().any(|i| i.0 == Item::Search));
    // Written anew by the slicer: it is still seen from the same side.
    a.key(Key::Left, PLAIN, "");
    let before = view(&a);
    a.opened_solid(Ok(Opened {
        solid: shell(&ring(12, 6)),
        stamp: None,
    }));
    assert_eq!(view(&a), before);
    a.opened_solid(Err("kaputt".into()));
    assert!(a.ready() && a.told.is_some());
    assert_eq!(a.key(Key::Escape, PLAIN, ""), Action::Close);
}

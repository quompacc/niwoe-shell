use super::*;
use crate::ui::tests::{german, open, spot};

fn plugged(serial: u32, used: [bool; 2]) -> Result<Vec<Found>, Error> {
    Ok(vec![Found {
        serial,
        answers: Vec::new(),
        used,
    }])
}

fn started(name: &str) -> App {
    let mut app = open(name);
    app.start_rekey();
    app.pasted("only a test");
    assert!(matches!(spot(&mut app, Spot::SetUp), Action::FindStick));
    app
}

fn it(app: &mut App) -> &mut Setup {
    app.setup().unwrap()
}

fn stored(action: Action) -> Store {
    match action {
        Action::SetUpStick(store) => store,
        _ => panic!("nothing is stored"),
    }
}

#[test]
fn a_free_slot_is_set_up_and_a_spare_one_gets_the_same() {
    german(|| {
        let mut app = started("setup");
        app.found_sticks(plugged(7, [true, false]));
        assert_eq!(it(&mut app).slot, Some(1), "the free one");
        spot(&mut app, Spot::Touch);
        assert!(matches!(spot(&mut app, Spot::Do), Action::Redraw));
        let shown = it(&mut app).secret();
        let store = stored(spot(&mut app, Spot::Do));
        let new = SetUp {
            serial: 7,
            slot: Slot::Slot2,
            touch: true,
            over: false,
        };
        assert_eq!((store.new, store.secret.lines()), (new, shown.clone()));
        // Nothing else happens while it is stored.
        assert!(matches!(spot(&mut app, Spot::Do), Action::None));
        assert!(matches!(spot(&mut app, Spot::Back), Action::None));
        app.stick_set_up(Ok(true));
        assert_eq!(it(&mut app).stage, Stage::Done);

        spot(&mut app, Spot::Back);
        assert!(matches!(spot(&mut app, Spot::Do), Action::FindStick));
        app.found_sticks(plugged(7, [true, true]));
        assert!(it(&mut app).found.is_none(), "the same one again");
        spot(&mut app, Spot::Do);
        app.found_sticks(plugged(8, [false, false]));
        spot(&mut app, Spot::Do);
        let store = stored(spot(&mut app, Spot::Do));
        assert_eq!((store.new.serial, store.secret.lines()), (8, shown));
        app.stick_set_up(Ok(true));

        // Back where it began, with what was typed there.
        spot(&mut app, Spot::Do);
        let State::Open(o) = &app.state else { panic!() };
        let Some(Sheet::Key(rekey)) = &o.sheet else {
            panic!()
        };
        assert_eq!(rekey.yubikey, Some(Yubikey { serial: 7, slot: 2 }));
        assert_eq!(rekey.typed[0].as_str(), "only a test");
        assert!(app.settings.yubikey.is_none(), "not before it is saved");
    });
}

#[test]
fn a_slot_in_use_goes_only_when_it_was_said_twice() {
    german(|| {
        let mut app = started("setup-used");
        app.found_sticks(plugged(7, [true, true]));
        assert_eq!(it(&mut app).slot, None, "none is proposed");
        spot(&mut app, Spot::Do);
        assert_eq!(it(&mut app).stage, Stage::Slot);
        let key = |app: &mut App, key| app.key(key, Mods::default(), "");
        key(&mut app, Key::Enter);
        assert_eq!(it(&mut app).stage, Stage::Slot);

        spot(&mut app, Spot::Place(0));
        assert_eq!(it(&mut app).text(false).1, Tone::Warning);
        spot(&mut app, Spot::Do);
        assert_eq!(it(&mut app).words().1, "Platz 1 überschreiben");
        assert_eq!(it(&mut app).text(false).1, Tone::Warning);
        assert!(matches!(key(&mut app, Key::Enter), Action::None));
        let store = stored(spot(&mut app, Spot::Do));
        assert_eq!((store.new.slot, store.new.over), (Slot::Slot1, true));

        app.stick_set_up(Err(Error::Refused));
        let setup = it(&mut app);
        assert!(setup.found.is_none() && setup.error.is_some());
        // Left without having set one up.
        key(&mut app, Key::Escape);
        let State::Open(o) = &app.state else { panic!() };
        assert!(matches!(&o.sheet, Some(Sheet::Key(k)) if k.yubikey.is_none()));
    });
}

#[test]
fn a_secret_from_paper_is_taken_only_whole() {
    german(|| {
        let mut app = started("setup-own");
        app.found_sticks(plugged(7, [false, false]));
        spot(&mut app, Spot::Do);
        spot(&mut app, Spot::Own);
        app.pasted("0011 2233 4455 6677 8899");
        assert!(matches!(spot(&mut app, Spot::Do), Action::Redraw));
        assert!(it(&mut app).error.is_some());
        app.key(Key::Other, Mods::default(), "A");
        app.pasted("abb ccdd eeff 0011 2233");
        let store = stored(spot(&mut app, Spot::Do));
        assert_eq!(*store.secret.lines()[1], "aabb ccdd eeff 0011 2233");
    });
}

#[test]
fn only_one_may_be_plugged_in_and_a_lock_ends_it() {
    german(|| {
        let mut app = started("setup-two");
        let mut two = plugged(7, [false; 2]).unwrap();
        two.extend(plugged(8, [false; 2]).unwrap());
        app.found_sticks(Ok(two));
        assert!(it(&mut app).found.is_none() && it(&mut app).error.is_some());
        spot(&mut app, Spot::Do);
        app.found_sticks(plugged(7, [false; 2]));
        spot(&mut app, Spot::Do);
        stored(spot(&mut app, Spot::Do));
        app.lock();
        app.stick_set_up(Ok(true));
        assert!(matches!(app.state, State::Locked(_)));
        assert!(app.settings.yubikey.is_none());
    });
}

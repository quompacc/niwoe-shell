use super::*;

fn view(users: &[&str]) -> View {
    named(users, None)
}

fn named(users: &[&str], last: Option<&str>) -> View {
    let users: Vec<String> = users.iter().map(|u| u.to_string()).collect();
    let shown = users.iter().map(|u| u.to_uppercase()).collect();
    View::new(users, shown, last)
}

#[test]
fn the_remembered_user_comes_first() {
    let v = named(&["eduard", "gast"], Some("gast"));
    // greetd gets the login name, the card the other one.
    assert_eq!((v.user(), v.shown()), ("gast", "GAST"));
    let v = named(&["eduard"], Some("weg"));
    assert_eq!(v.user(), "eduard");
}

#[test]
fn typing_fills_the_field_and_enter_submits() {
    let mut v = view(&["eduard"]);
    assert_eq!(v.key(Key::Enter, Phase::Idle), Command::None);
    for ch in "ab".chars() {
        assert_eq!(v.key(Key::Char(ch), Phase::Idle), Command::Redraw);
    }
    assert_eq!(v.key(Key::Char('\u{7}'), Phase::Idle), Command::None);
    assert_eq!(&*v.field, "ab");
    assert_eq!(v.field_text(None), FieldText::Dots(2));
    assert_eq!(v.key(Key::Backspace, Phase::Idle), Command::Redraw);
    assert_eq!(v.key(Key::Enter, Phase::Idle), Command::Submit);
    assert_eq!(v.key(Key::Escape, Phase::Idle), Command::Redraw);
    assert!(v.field.is_empty());
    assert_eq!(v.field_text(None), FieldText::Placeholder("Passwort"));
}

#[test]
fn nothing_is_taken_while_greetd_works() {
    let mut v = view(&["eduard", "gast"]);
    for phase in [Phase::Waiting(Pending::Create), Phase::Started] {
        assert_eq!(v.key(Key::Char('x'), phase), Command::None);
        assert_eq!(v.key(Key::Down, phase), Command::None);
        assert_eq!(v.click(Some(Target::SwitchUser), phase), Command::None);
    }
    assert!(v.field.is_empty());
    assert_eq!(v.user(), "eduard");
}

#[test]
fn arrows_and_the_button_switch_users_and_clear_the_field() {
    let mut v = view(&["eduard", "gast", "kind"]);
    v.key(Key::Char('x'), Phase::Idle);
    assert_eq!(v.key(Key::Up, Phase::Idle), Command::UserChanged);
    assert_eq!(v.user(), "kind");
    assert!(v.field.is_empty());
    assert_eq!(
        v.click(Some(Target::SwitchUser), Phase::Idle),
        Command::UserChanged
    );
    assert_eq!(v.user(), "eduard");
    let mut single = view(&["eduard"]);
    assert!(!single.can_switch());
    assert_eq!(single.key(Key::Down, Phase::Idle), Command::None);
}

#[test]
fn power_needs_two_choices_and_anything_else_disarms() {
    let mut v = view(&["eduard"]);
    let reboot = Some(Target::Power(Power::Reboot));
    assert_eq!(v.click(reboot, Phase::Idle), Command::Redraw);
    assert_eq!(v.armed, Some(Power::Reboot));
    assert_eq!(v.click(reboot, Phase::Idle), Command::Power(Power::Reboot));
    assert_eq!(v.armed, None);
    // Armed, then the other pill: that one is armed instead.
    v.click(reboot, Phase::Idle);
    let off = Some(Target::Power(Power::PowerOff));
    assert_eq!(v.click(off, Phase::Idle), Command::Redraw);
    assert_eq!(v.armed, Some(Power::PowerOff));
    // A key or a click beside disarms.
    assert_eq!(v.key(Key::Escape, Phase::Idle), Command::Redraw);
    assert_eq!(v.armed, None);
    v.click(off, Phase::Idle);
    assert_eq!(v.click(None, Phase::Idle), Command::Redraw);
    assert_eq!(v.armed, None);
}

#[test]
fn escape_cancels_a_question() {
    let mut v = view(&["eduard"]);
    let asking = Phase::Asking(Echo::Visible);
    assert_eq!(v.key(Key::Escape, asking), Command::Cancel);
    v.key(Key::Char('1'), asking);
    assert_eq!(
        v.field_text(Some((Echo::Visible, "Code:"))),
        FieldText::Visible("1")
    );
    v.key(Key::Backspace, asking);
    assert_eq!(
        v.field_text(Some((Echo::Visible, "Code:"))),
        FieldText::Placeholder("Code")
    );
}

#[test]
fn the_line_speaks_in_order() {
    let mut v = view(&["eduard"]);
    assert_eq!(v.line(Phase::Idle, None), ("", Tone::Dim));
    assert_eq!(
        v.line(Phase::Idle, Some(("Willkommen", false))),
        ("Willkommen", Tone::Dim)
    );
    v.caps_lock = true;
    assert_eq!(
        v.line(Phase::Idle, Some(("Willkommen", false))),
        ("Feststelltaste ist an", Tone::Warning)
    );
    assert_eq!(
        v.line(Phase::Idle, Some(("Konto gesperrt", true))),
        ("Konto gesperrt", Tone::Error)
    );
    v.status = Status::Failed(Failure::Denied);
    assert_eq!(v.line(Phase::Idle, None).1, Tone::Error);
    assert_eq!(
        v.line(Phase::Waiting(Pending::Answer), None),
        ("Wird geprüft …", Tone::Dim)
    );
    // Typing again clears the failure.
    v.key(Key::Char('x'), Phase::Idle);
    assert_eq!(v.status, Status::Ready);
    v.status = Status::Preview;
    assert_eq!(v.line(Phase::Idle, None).1, Tone::Warning);
}

#[test]
fn the_session_is_chosen_with_mouse_and_keyboard() {
    let mut v = view(&["eduard", "gast"]);
    // Nothing to choose: neither does anything.
    assert_eq!(v.key(Key::Sideways, Phase::Idle), Command::None);
    assert_eq!(v.click(Some(Target::Session), Phase::Idle), Command::None);
    v.offer(vec![Session::Niri, Session::Own]);
    v.key(Key::Char('x'), Phase::Idle);
    assert_eq!(v.click(Some(Target::Session), Phase::Idle), Command::Redraw);
    assert_eq!(v.session(), Some(Session::Own));
    assert_eq!(v.key(Key::Sideways, Phase::Idle), Command::Redraw);
    assert_eq!(v.session(), Some(Session::Niri));
    // What is typed stays, and nothing changes while greetd works.
    assert_eq!(&*v.field, "x");
    let busy = Phase::Waiting(Pending::Create);
    assert_eq!(v.click(Some(Target::Session), busy), Command::None);
    // The other user's own choice comes with that user.
    v.key(Key::Down, Phase::Idle);
    assert_eq!(v.session(), Some(Session::Own));
}

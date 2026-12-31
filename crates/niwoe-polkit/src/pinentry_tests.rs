use super::*;
use std::cell::RefCell;

/// What is said to `lines` when each question gets the next of `answers`,
/// and the questions.
fn talk(lines: &str, answers: Vec<Option<&str>>) -> (String, Vec<Question>) {
    let asked = RefCell::new(Vec::new());
    let answers = RefCell::new(answers.into_iter());
    let mut out = Vec::new();
    serve(lines.as_bytes(), &mut out, |make| {
        asked.borrow_mut().push(make(oneshot::channel().0));
        match answers.borrow_mut().next().flatten() {
            Some(word) => Answer::Yes(Zeroizing::new(word.to_owned())),
            None => Answer::No,
        }
    })
    .unwrap();
    (String::from_utf8(out).unwrap(), asked.into_inner())
}

#[test]
fn gpg_gets_the_password_it_asks_for() {
    let (said, asked) = talk(
        "OPTION grab\nSETDESC Schl%C3%BCssel%0A%22NIWOE%22\nSETPROMPT Passphrase:\nGETPIN\nBYE\n",
        vec![Some("50 % für\u{e4}")],
    );
    assert_eq!(
        said,
        "OK Pleased to meet you\nOK\nOK\nOK\nD 50 %25 für\u{e4}\nOK\nOK closing connection\n"
    );
    assert_eq!(asked[0].paragraphs, ["Schlüssel", "\"NIWOE\""]);
    assert_eq!(asked[0].subline, "GnuPG · Passphrase");
    assert!(asked[0].kind == Kind::Password && asked[0].wrong.is_empty());
}

#[test]
fn a_wrong_one_is_named_once_and_no_is_no() {
    let (said, asked) = talk(
        "SETERROR Falsch\nGETPIN\nGETPIN\nCONFIRM\nMESSAGE\n",
        vec![],
    );
    assert_eq!(asked[0].wrong, "Falsch");
    assert_eq!(asked[1].wrong, "");
    assert_eq!(said.matches(CANCELLED).count(), 2);
    assert_eq!(said.matches(NOT_CONFIRMED).count(), 1);
    assert!(said.ends_with("Not confirmed <Pinentry>\nOK\n"));
}

#[test]
fn a_new_one_is_typed_twice_here() {
    let (said, asked) = talk("SETREPEAT x\nGETPIN\nGETPIN\n", vec![Some("a"), Some("b")]);
    assert!(asked[0].kind == Kind::New && asked[1].kind == Kind::Password);
    assert!(
        said.ends_with("S PIN_REPEATED\nD a\nOK\nD b\nOK\n"),
        "{said}"
    );
}

#[test]
fn an_endless_line_ends_the_talk() {
    let line = vec![b'A'; LINE as usize + 1];
    assert!(serve(&line[..], Vec::new(), |_| Answer::No).is_err());
    assert_eq!(decode("50%, 100%2"), "50%, 100%2");
    let (said, _) = talk("MACH WAS\n", vec![]);
    assert!(said.ends_with(&format!("{UNKNOWN}\n")));
}

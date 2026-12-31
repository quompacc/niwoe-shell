//! Questions of other programs, shown by the same dialog as polkit's: gpg's
//! through `niwoe-pinentry` (`pinentry.rs`), the keyring's and ssh's through
//! GNOME's prompter (`prompter.rs`). The answer goes back to who asked and
//! nowhere else.

use tokio::sync::oneshot;
use zeroize::Zeroizing;

use crate::details::sanitize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Password,
    /// A new one, typed twice.
    New,
    /// Yes or no.
    Confirm,
}

pub enum Answer {
    /// Empty for [`Kind::Confirm`].
    Yes(Zeroizing<String>),
    No,
}

pub struct Question {
    /// Names it when it is taken back.
    pub id: String,
    pub kind: Kind,
    pub title: String,
    pub paragraphs: Vec<String>,
    /// Who asks.
    pub subline: String,
    /// Why it is asked again.
    pub wrong: String,
    pub reply: oneshot::Sender<Answer>,
}

/// Somebody else's text as paragraphs that hide nothing.
pub fn paragraphs(text: &str) -> Vec<String> {
    text.lines()
        .map(|line| sanitize(line.trim()))
        .filter(|line| !line.is_empty())
        .take(6)
        .collect()
}

/// What a password typed once more says about the first.
pub enum Typed {
    Answer(Zeroizing<String>),
    /// Kept; the same again, please.
    Again,
    Differs,
}

pub fn typed(kind: Kind, first: &mut Option<Zeroizing<String>>, now: Zeroizing<String>) -> Typed {
    if kind != Kind::New {
        return Typed::Answer(now);
    }
    match first.take() {
        None => {
            *first = Some(now);
            Typed::Again
        }
        Some(before) if *before == *now => Typed::Answer(now),
        Some(_) => Typed::Differs,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(text: &str) -> Zeroizing<String> {
        Zeroizing::new(text.to_owned())
    }

    #[test]
    fn a_new_password_counts_only_when_typed_twice_alike() {
        let mut first = None;
        assert!(matches!(
            typed(Kind::New, &mut first, word("a")),
            Typed::Again
        ));
        assert!(matches!(
            typed(Kind::New, &mut first, word("b")),
            Typed::Differs
        ));
        // Differing starts anew, so the second one is a first one again.
        assert!(matches!(
            typed(Kind::New, &mut first, word("b")),
            Typed::Again
        ));
        let Typed::Answer(given) = typed(Kind::New, &mut first, word("b")) else {
            panic!("typed twice alike");
        };
        assert_eq!(*given, "b");
        let one = typed(Kind::Password, &mut None, word("x"));
        assert!(matches!(one, Typed::Answer(_)));
    }

    #[test]
    fn foreign_text_hides_nothing() {
        assert_eq!(paragraphs("a\n\n b\u{202e}c \n"), ["a", "b\\u{202e}c"]);
    }
}

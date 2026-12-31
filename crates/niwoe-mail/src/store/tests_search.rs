use super::super::tests::{account, message, store};
use super::super::ListScope;
use super::*;
use crate::mime::BodyTexts;

fn subjects(store: &Store, text: &str, folders: &[i64], also: &[i64]) -> Vec<String> {
    let found = store.find(text, folders, also, 50).unwrap();
    found.into_iter().map(|r| r.message.subject).collect()
}

#[test]
fn every_word_is_found_wherever_it_stands() {
    let (_dir, mut store) = store();
    let (a, inbox, archive) = account(&mut store, 1);
    let mut one = message(1, 10);
    one.subject = "Ihre Stromrechnung für Müller".into();
    let mut two = message(2, 20);
    (two.subject, two.from_name) = ("Urlaub".into(), "Zoë Weiß".into());
    two.from_address = "zoe@example.net".into();
    store.save_messages(a, inbox, &[one, two]).unwrap();
    store.save_messages(a, archive, &[message(1, 30)]).unwrap();
    let both = [inbox, archive];
    let find = |store: &Store, text| subjects(store, text, &both, &[]);

    // Within a word, in any case, without the dots, and in any order.
    for text in [
        "rechnung",
        "MULLER",
        "müller strom",
        "u\u{308} mu\u{308}ller",
    ] {
        assert_eq!(
            find(&store, text),
            ["Ihre Stromrechnung für Müller"],
            "{text}"
        );
    }
    assert_eq!(find(&store, "zoe weiss"), ["Urlaub"]);
    assert_eq!(
        find(&store, "anna@example"),
        ["Nachricht 1", "Ihre Stromrechnung für Müller"]
    );
    assert!(find(&store, "rechnung urlaub").is_empty());
    for nothing in ["", "  ", "100%", "_"] {
        assert!(find(&store, nothing).is_empty(), "{nothing}");
    }
    // Only where it is looked for.
    assert!(subjects(&store, "rechnung", &[archive], &[]).is_empty());

    // The text counts once it was here, also when the mail itself is not.
    let id = store.message_id_by_uid(inbox, 2).unwrap().unwrap();
    let texts = BodyTexts {
        snippet: "Hallo".into(),
        search: "Hallo, die Fähre geht um acht".into(),
    };
    assert!(store.save_body(id, b"x", &texts, 1, 0).unwrap());
    assert!(!store.message(id).unwrap().unwrap().has_body);
    assert_eq!(find(&store, "weiß fähre"), ["Urlaub"]);

    // What the server found is among them, though nothing here says why.
    assert_eq!(subjects(&store, "strom", &both, &[id]).len(), 2);
    store.delete_messages(inbox, &[1]).unwrap();
    assert!(find(&store, "strom").is_empty());
}

#[test]
fn what_a_search_brought_is_in_no_list_until_the_list_gets_there() {
    let (dir, mut store) = store();
    let (a, inbox, _) = account(&mut store, 1);
    store.save_messages(a, inbox, &[message(9, 90)]).unwrap();
    store
        .save_apart(a, inbox, &[message(2, 20), message(3, 30), message(9, 90)])
        .unwrap();
    let listed = |store: &Store| {
        let all = [ListScope::Folder(inbox), ListScope::Unified];
        all.map(|scope| store.list_messages(scope, None, 9).unwrap().len())
    };
    let unread = |store: &Store| store.unread_counts(a).unwrap()[0].1;
    assert_eq!((listed(&store), unread(&store)), ([1, 1], 1));
    assert_eq!(store.cached_uids(inbox, 0).unwrap(), [9]);
    assert_eq!(subjects(&store, "nachricht", &[inbox], &[]).len(), 3);

    // The list goes on to where one of them is.
    store.save_messages(a, inbox, &[message(3, 30)]).unwrap();
    assert_eq!((listed(&store), unread(&store)), ([2, 2], 2));
    // The next time the other one is gone.
    drop(store);
    let store = super::super::tests::again(&dir);
    assert_eq!(subjects(&store, "nachricht", &[inbox], &[]).len(), 2);
}

/// How long looking through many mails takes:
/// `cargo test --release -p niwoe-mail --lib -- --ignored --nocapture finding_speed`.
#[test]
#[ignore = "measures"]
fn finding_speed() {
    let (_dir, mut store) = store();
    let (a, inbox, _) = account(&mut store, 1);
    let all: Vec<_> = (1..=30_000).map(|i| message(i, i64::from(i))).collect();
    store.save_messages(a, inbox, &all).unwrap();
    let texts = BodyTexts {
        snippet: String::new(),
        search: "Guten Tag, wir treffen uns am Samstag. ".repeat(100),
    };
    for id in 1..=5_000 {
        store.save_body(id, b"x", &texts, 1, 0).unwrap();
    }
    for text in ["nachricht", "nirgends", "nir gen ds"] {
        let from = std::time::Instant::now();
        let found = store.find(text, &[inbox], &[], 101).unwrap().len();
        println!("{text}: {found} in {:?}", from.elapsed());
    }
}

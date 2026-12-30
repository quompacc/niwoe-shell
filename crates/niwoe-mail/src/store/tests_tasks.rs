use super::tests::{account, message, store};
use super::*;

fn mails(store: &mut Store) -> (i64, i64, Vec<i64>) {
    let (id, inbox, other) = account(store, 1);
    let all = [message(1, 10), message(2, 20)];
    store.save_messages(id, inbox, &all).unwrap();
    let rows = store
        .list_messages(ListScope::Folder(inbox), None, 9)
        .unwrap();
    (inbox, other, rows.iter().map(|r| r.id).collect())
}

#[test]
fn a_change_holds_against_the_server_until_it_is_told() {
    let (_dir, mut store) = store();
    let (inbox, _, ids) = mails(&mut store);
    let before = store.message(ids[0]).unwrap().unwrap().message;
    let seen = !before.flags.seen;
    assert!(store.change(ids[0], Change::Seen(seen)).unwrap());
    assert!(!store.change(ids[0], Change::Seen(seen)).unwrap());
    let now = |s: &Store| s.message(ids[0]).unwrap().unwrap().message.flags;
    // Both ways the server's flags come in.
    store
        .set_flags(inbox, &[(before.uid, before.flags)])
        .unwrap();
    store
        .save_messages(1, inbox, std::slice::from_ref(&before))
        .unwrap();
    assert_eq!(now(&store).seen, seen);
    let task = store.next_task(1).unwrap().unwrap();
    // Changed back while it was on its way: that has to be told as well.
    assert!(store.change(ids[0], Change::Seen(!seen)).unwrap());
    store.task_done(&task).unwrap();
    let again = store.next_task(1).unwrap().unwrap();
    assert_eq!(again.change, Change::Seen(!seen));
    store.task_undone(&again).unwrap();
    assert_eq!(
        (now(&store).seen, store.next_task(1).unwrap()),
        (seen, None)
    );
}

#[test]
fn a_mail_that_leaves_is_out_of_sight_and_comes_back() {
    let (_dir, mut store) = store();
    let (inbox, other, ids) = mails(&mut store);
    let listed = |s: &Store| {
        s.list_messages(ListScope::Folder(inbox), None, 9)
            .unwrap()
            .len()
    };
    assert!(!store.change(ids[0], Change::Move(inbox)).unwrap());
    assert!(!store.change(ids[0], Change::Move(999)).unwrap());
    assert!(store.change(ids[0], Change::Move(other)).unwrap());
    // Nothing can be done with it any more.
    assert!(!store.change(ids[0], Change::Erase).unwrap());
    assert_eq!(listed(&store), 1);
    let task = store.next_task(1).unwrap().unwrap();
    assert_eq!((task.folder.id, task.change), (inbox, Change::Move(other)));
    store.task_undone(&task).unwrap();
    assert_eq!(listed(&store), 2);

    // Its folder is gone: it stays where it is.
    store.change(ids[0], Change::Move(other)).unwrap();
    store
        .conn
        .execute("DELETE FROM folder WHERE id = ?1", [other])
        .unwrap();
    assert_eq!((listed(&store), store.next_task(1).unwrap()), (2, None));

    store.change(ids[0], Change::Erase).unwrap();
    let task = store.next_task(1).unwrap().unwrap();
    store.task_rests(&task).unwrap();
    assert_eq!((listed(&store), store.next_task(1).unwrap()), (1, None));
    store.task_done(&task).unwrap();
    assert!(store.message(ids[0]).unwrap().is_none());
    // Its number is not given to another mail.
    store.save_messages(1, inbox, &[message(9, 90)]).unwrap();
    let new = store.message_id_by_uid(inbox, 9).unwrap().unwrap();
    assert!(!ids.contains(&new));
}

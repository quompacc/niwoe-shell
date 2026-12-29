//! Which passwords are due for a change.

use keepass::db::{fields, Entry, Times};

/// A password older than this is worth a reminder.
const OLD_DAYS: i64 = 365;
/// An expiry this close is named.
const SOON_DAYS: i64 = 14;
const DAY_SECONDS: i64 = 86_400;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Due {
    Expired,
    /// Days until it does.
    Expires(i64),
    /// Days since the password was last another one.
    Old(i64),
}

/// Whether `entry` is due. Times are those of the file, in UTC.
pub fn due(entry: &Entry) -> Option<Due> {
    let now = Times::now();
    if entry.times.expires == Some(true) {
        let left = entry.times.expiry - now;
        if entry.times.expiry <= now {
            return Some(Due::Expired);
        }
        if left.num_days() <= SOON_DAYS {
            return Some(Due::Expires(left.num_days()));
        }
    }
    let days = (now.and_utc().timestamp() - changed(entry)?) / DAY_SECONDS;
    (days > OLD_DAYS).then_some(Due::Old(days))
}

/// When the password became the one it is, in seconds since 1970. None
/// without a password.
pub fn changed(entry: &Entry) -> Option<i64> {
    let password = entry.get(fields::PASSWORD).filter(|p| !p.is_empty())?;
    // Newest first, as the order in the file cannot be relied on.
    let mut past: Vec<&Entry> = entry.history.iter().flat_map(|h| h.get_entries()).collect();
    past.sort_by_key(|e| std::cmp::Reverse(e.times.last_modification));
    let same = past
        .into_iter()
        .take_while(|e| e.get(fields::PASSWORD) == Some(password))
        .filter_map(|e| e.times.last_modification)
        .last();
    let since = same.or(entry.times.last_modification)?;
    Some(since.and_utc().timestamp())
}

#[cfg(test)]
mod tests {
    use super::*;
    use keepass::Database;

    const DAY: std::time::Duration = std::time::Duration::from_secs(86_400);

    /// What `due` says of an entry whose states are given as days ago and
    /// password, oldest first.
    fn of(states: &[(u32, &str)], expires_in: Option<i32>) -> Option<Due> {
        let mut db = Database::new();
        let mut root = db.root_mut();
        let mut entry = root.add_entry();
        for (i, (ago, password)) in states.iter().enumerate() {
            if i > 0 {
                let before = (*entry).clone();
                entry.history.get_or_insert_default().add_entry(before);
            }
            entry.set_protected(fields::PASSWORD, *password);
            entry.times.last_modification = Some(Times::now() - DAY * *ago);
        }
        if let Some(days) = expires_in {
            entry.times.expires = Some(true);
            let far = DAY * days.unsigned_abs();
            let hour = DAY / 24;
            entry.times.expiry = match days < 0 {
                true => Times::now() - far,
                false => Times::now() + far + hour,
            };
        }
        due(&entry)
    }

    #[test]
    fn an_old_password_is_due_even_when_the_entry_was_changed_since() {
        assert_eq!(of(&[(500, "a"), (3, "a")], None), Some(Due::Old(500)));
        assert_eq!(of(&[(500, "a"), (3, "b")], None), None);
        assert_eq!(
            of(&[(900, "b"), (500, "a"), (400, "b")], None),
            Some(Due::Old(400))
        );
    }

    #[test]
    fn an_expiry_counts_before_the_age() {
        assert_eq!(of(&[(500, "a")], Some(-1)), Some(Due::Expired));
        assert_eq!(of(&[(1, "a")], Some(6)), Some(Due::Expires(6)));
        assert_eq!(of(&[(1, "a")], Some(60)), None);
    }

    #[test]
    fn an_entry_without_a_password_is_never_due() {
        assert_eq!(of(&[(900, "")], None), None);
    }
}

//! Intake limits for notifications from arbitrary D-Bus clients: bounded
//! text, no control characters, and replace-by-id only for the sender that
//! created the notification.

use std::collections::HashMap;

use super::state::Action;

pub(crate) const MAX_APP_BYTES: usize = 64;
pub(crate) const MAX_SUMMARY_BYTES: usize = 256;
pub(crate) const MAX_BODY_BYTES: usize = 4096;
pub(crate) const MAX_LABEL_BYTES: usize = 64;
/// Longer action keys are not kept: a key must go back to its sender
/// unchanged.
pub(crate) const MAX_KEY_BYTES: usize = 128;
/// Bound on the `actions` list looked at.
const MAX_ACTION_WORDS: usize = 32;
/// Bound on remembered id -> sender pairs.
const MAX_TRACKED_IDS: usize = 2048;

/// Replaces control characters (tab becomes a space, newline is kept when
/// `keep_newlines`, everything else is dropped) and truncates to at most
/// `max_bytes` on a char boundary.
pub(crate) fn sanitize_text(input: &str, max_bytes: usize, keep_newlines: bool) -> String {
    let mut out = String::with_capacity(input.len().min(max_bytes));
    for ch in input.chars() {
        let mapped = match ch {
            '\t' => ' ',
            '\n' if keep_newlines => '\n',
            c if c.is_control() => continue,
            c => c,
        };
        if out.len() + mapped.len_utf8() > max_bytes {
            break;
        }
        out.push(mapped);
    }
    out
}

/// The `actions` list of a `Notify` call (key, label, key, label, …):
/// the buttons, at most `max`, and whether a `default` action was offered.
pub(crate) fn parse_actions(words: &[String], max: usize) -> (Vec<Action>, bool) {
    let mut actions = Vec::new();
    let mut default = false;
    for pair in words[..words.len().min(MAX_ACTION_WORDS)]
        .as_chunks::<2>()
        .0
    {
        let (key, label) = (&pair[0], &pair[1]);
        if key.is_empty() || key.len() > MAX_KEY_BYTES {
            continue;
        }
        if key == "default" {
            default = true;
            continue;
        }
        let label = sanitize_text(label, MAX_LABEL_BYTES, false);
        if label.trim().is_empty() || actions.len() >= max {
            continue;
        }
        actions.push(Action {
            key: key.clone(),
            label,
        });
    }
    (actions, default)
}

/// Which D-Bus sender (unique name) created each live notification id.
#[derive(Default)]
pub(crate) struct SenderTracker {
    owners: HashMap<u32, String>,
}

impl SenderTracker {
    /// True when `id` may be replaced by `sender`.
    pub(crate) fn may_replace(&self, id: u32, sender: Option<&str>) -> bool {
        match (self.owners.get(&id), sender) {
            (Some(owner), Some(sender)) => owner == sender,
            _ => false,
        }
    }

    /// The unique name that created `id`.
    pub(crate) fn owner(&self, id: u32) -> Option<&str> {
        self.owners.get(&id).map(String::as_str)
    }

    pub(crate) fn record(&mut self, id: u32, sender: Option<&str>) {
        let Some(sender) = sender else { return };
        if self.owners.len() >= MAX_TRACKED_IDS && !self.owners.contains_key(&id) {
            self.owners.clear();
        }
        self.owners.insert(id, sender.to_owned());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncates_on_char_boundary() {
        let s = sanitize_text("aäää", 4, true);
        assert_eq!(s, "aä");
        assert!(s.len() <= 4);
        assert_eq!(
            sanitize_text(&"x".repeat(10_000), MAX_BODY_BYTES, true).len(),
            4096
        );
    }

    #[test]
    fn strips_control_characters() {
        assert_eq!(
            sanitize_text("a\tb\x1b[31mc\0d\r\ne", 100, true),
            "a b[31mcd\ne"
        );
        assert_eq!(sanitize_text("a\nb", 100, false), "ab");
    }

    #[test]
    fn replace_only_for_creating_sender() {
        let mut tracker = SenderTracker::default();
        assert!(!tracker.may_replace(1, Some(":1.5")));
        tracker.record(1, Some(":1.5"));
        assert!(tracker.may_replace(1, Some(":1.5")));
        assert!(!tracker.may_replace(1, Some(":1.9")));
        assert!(!tracker.may_replace(1, None));
    }

    #[test]
    fn actions_come_in_pairs_with_a_separate_default() {
        let words: Vec<String> = [
            "default", "", "open", "Öffnen", "x", "", "y\tz", "Y\tZ", "odd",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let (actions, default) = parse_actions(&words, 3);
        assert!(default);
        let keys: Vec<_> = actions
            .iter()
            .map(|a| (a.key.as_str(), a.label.as_str()))
            .collect();
        assert_eq!(keys, [("open", "Öffnen"), ("y\tz", "Y Z")]);
        let many: Vec<String> = (0..20).map(|i| format!("k{}", i / 2)).collect();
        assert_eq!(parse_actions(&many, 3).0.len(), 3);
        let long = vec!["k".repeat(MAX_KEY_BYTES + 1), "Lang".into()];
        assert!(parse_actions(&long, 3).0.is_empty());
    }

    #[test]
    fn tracker_is_bounded() {
        let mut tracker = SenderTracker::default();
        for id in 0..(MAX_TRACKED_IDS as u32 * 3) {
            tracker.record(id, Some(":1.1"));
        }
        assert!(tracker.owners.len() <= MAX_TRACKED_IDS);
    }
}

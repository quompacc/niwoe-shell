//! Intake limits for notifications from arbitrary D-Bus clients: bounded
//! text, no control characters, and replace-by-id only for the sender that
//! created the notification.

use std::collections::HashMap;

pub(crate) const MAX_APP_BYTES: usize = 64;
pub(crate) const MAX_SUMMARY_BYTES: usize = 256;
pub(crate) const MAX_BODY_BYTES: usize = 4096;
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
    fn tracker_is_bounded() {
        let mut tracker = SenderTracker::default();
        for id in 0..(MAX_TRACKED_IDS as u32 * 3) {
            tracker.record(id, Some(":1.1"));
        }
        assert!(tracker.owners.len() <= MAX_TRACKED_IDS);
    }
}

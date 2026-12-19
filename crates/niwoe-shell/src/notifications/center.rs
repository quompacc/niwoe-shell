//! What the shell shows of the notifications: toasts below the bar and the
//! history behind the bell, with unread entries and "Nicht stören"
//! (DESIGN.md, "Benachrichtigungen").
//!
//! Every notification lands in the history. A toast shows it until it
//! expires or is dismissed; critical ones stay until dismissed. With
//! "Nicht stören" no toast appears, the history still fills.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use super::state::{Notification, Urgency};

const TOKENS: niwoe_tokens::Notifications = niwoe_tokens::Notifications::DEFAULT;

#[derive(Debug, Clone)]
pub struct Entry {
    pub notification: Notification,
    pub unread: bool,
}

#[derive(Debug, Default)]
pub struct NotificationCenter {
    /// Oldest first; at most `history_limit` entries.
    history: VecDeque<Entry>,
    /// Ids of the entries shown as toasts, oldest first.
    toasts: VecDeque<u32>,
    dnd: bool,
}

impl NotificationCenter {
    /// Take in a notification. A known id (the sender's `replaces_id`)
    /// replaces its entry in place.
    pub fn push(&mut self, mut notification: Notification) {
        if notification.urgency == Urgency::Critical {
            notification.expires_in = None;
        }
        let id = notification.id;
        let entry = Entry {
            notification,
            unread: true,
        };
        if let Some(slot) = self.history.iter_mut().find(|e| e.notification.id == id) {
            *slot = entry;
        } else {
            self.history.push_back(entry);
            while self.history.len() > TOKENS.history_limit {
                if let Some(old) = self.history.pop_front() {
                    self.toasts.retain(|t| *t != old.notification.id);
                }
            }
        }
        if !self.dnd {
            self.toasts.retain(|t| *t != id);
            self.toasts.push_back(id);
        }
    }

    /// The sender withdrew the notification.
    pub fn close(&mut self, id: u32) {
        self.remove(id);
    }

    /// Hide a toast; the entry stays in the history, read.
    pub fn dismiss(&mut self, id: u32) {
        self.toasts.retain(|t| *t != id);
        if let Some(entry) = self.history.iter_mut().find(|e| e.notification.id == id) {
            entry.unread = false;
        }
    }

    /// Remove an entry from the history (and its toast).
    pub fn remove(&mut self, id: u32) {
        self.history.retain(|e| e.notification.id != id);
        self.toasts.retain(|t| *t != id);
    }

    pub fn clear(&mut self) {
        self.history.clear();
        self.toasts.clear();
    }

    /// Take every toast off screen; the history and its unread marks stay.
    pub fn hide_toasts(&mut self) {
        self.toasts.clear();
    }

    /// Drop expired toasts; true when one went.
    pub fn expire(&mut self, now: Instant) -> bool {
        let before = self.toasts.len();
        let history = &self.history;
        self.toasts.retain(|id| {
            history
                .iter()
                .find(|e| e.notification.id == *id)
                .is_some_and(|e| !e.notification.is_expired(now))
        });
        self.toasts.len() != before
    }

    /// Opening the history reads everything; its toasts give way to it.
    pub fn open_history(&mut self) {
        for entry in &mut self.history {
            entry.unread = false;
        }
        self.toasts.clear();
    }

    pub fn set_dnd(&mut self, on: bool) {
        self.dnd = on;
        if on {
            self.toasts.clear();
        }
    }

    pub fn dnd(&self) -> bool {
        self.dnd
    }

    pub fn unread(&self) -> usize {
        self.history.iter().filter(|e| e.unread).count()
    }

    pub fn has_toasts(&self) -> bool {
        !self.toasts.is_empty()
    }

    /// Toasts, newest first.
    pub fn toasts(&self) -> impl Iterator<Item = &Notification> {
        self.toasts.iter().rev().filter_map(|id| {
            self.history
                .iter()
                .find(|e| e.notification.id == *id)
                .map(|e| &e.notification)
        })
    }

    /// History entries, newest first.
    pub fn history(&self) -> impl Iterator<Item = &Entry> {
        self.history.iter().rev()
    }

    /// When a toast next needs a redraw: the next step of its
    /// remaining-time bar or its end.
    pub fn next_deadline(&self, now: Instant) -> Option<Instant> {
        self.toasts()
            .filter_map(|n| n.expires_in.map(|ttl| (n.created_at, ttl)))
            .map(|(start, ttl)| {
                let step = progress_step(ttl);
                let elapsed = now.saturating_duration_since(start);
                let steps = (elapsed.as_nanos() / step.as_nanos().max(1)) as u32 + 1;
                (start + step * steps).min(start + ttl)
            })
            .min()
    }
}

/// Duration of one step of the remaining-time bar.
fn progress_step(ttl: Duration) -> Duration {
    (ttl / TOKENS.progress_steps).max(Duration::from_millis(100))
}

/// Remaining share of a toast's time, in whole steps; `None` when it stays.
pub fn remaining(notification: &Notification, now: Instant) -> Option<f32> {
    let ttl = notification.expires_in?;
    let step = progress_step(ttl);
    let elapsed = now.saturating_duration_since(notification.created_at);
    let done = (elapsed.as_nanos() / step.as_nanos().max(1)) as f32 * step.as_secs_f32();
    Some((1.0 - done / ttl.as_secs_f32()).clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(id: u32, urgency: Urgency, now: Instant) -> Notification {
        Notification {
            id,
            app: "app".into(),
            title: format!("t{id}"),
            body: String::new(),
            urgency,
            created_at: now,
            expires_in: Some(Duration::from_secs(6)),
        }
    }

    #[test]
    fn every_notification_lands_in_the_history_and_counts_as_unread() {
        let now = Instant::now();
        let mut c = NotificationCenter::default();
        c.push(note(1, Urgency::Normal, now));
        c.push(note(2, Urgency::Normal, now));
        assert_eq!(c.unread(), 2);
        let toasts: Vec<u32> = c.toasts().map(|n| n.id).collect();
        assert_eq!(toasts, [2, 1], "newest first");
        c.open_history();
        assert_eq!(c.unread(), 0);
        assert!(!c.has_toasts());
        assert_eq!(c.history().count(), 2);
    }

    #[test]
    fn hiding_the_toasts_keeps_the_history_unread() {
        let now = Instant::now();
        let mut c = NotificationCenter::default();
        c.push(note(1, Urgency::Normal, now));
        c.push(note(2, Urgency::Critical, now));
        c.hide_toasts();
        assert!(!c.has_toasts());
        assert_eq!(c.history().count(), 2);
        assert_eq!(c.unread(), 2);
    }

    #[test]
    fn do_not_disturb_keeps_toasts_away_but_fills_the_history() {
        let now = Instant::now();
        let mut c = NotificationCenter::default();
        c.push(note(1, Urgency::Normal, now));
        c.set_dnd(true);
        assert!(!c.has_toasts());
        c.push(note(2, Urgency::Critical, now));
        assert!(!c.has_toasts());
        assert_eq!(c.unread(), 2);
    }

    #[test]
    fn toasts_expire_critical_ones_stay() {
        let now = Instant::now();
        let mut c = NotificationCenter::default();
        c.push(note(1, Urgency::Normal, now));
        c.push(note(2, Urgency::Critical, now));
        assert!(c.expire(now + Duration::from_secs(7)));
        let toasts: Vec<u32> = c.toasts().map(|n| n.id).collect();
        assert_eq!(toasts, [2]);
        assert_eq!(c.history().count(), 2);
        c.dismiss(2);
        assert!(!c.has_toasts());
        assert_eq!(c.unread(), 1);
    }

    #[test]
    fn replacing_keeps_one_entry_and_the_history_is_bounded() {
        let now = Instant::now();
        let mut c = NotificationCenter::default();
        c.push(note(1, Urgency::Normal, now));
        c.push(note(1, Urgency::Normal, now));
        assert_eq!(c.history().count(), 1);
        for id in 2..=(TOKENS.history_limit as u32 + 5) {
            c.push(note(id, Urgency::Normal, now));
        }
        assert_eq!(c.history().count(), TOKENS.history_limit);
        assert!(c.history().all(|e| e.notification.id > 5));
        c.remove(10);
        c.close(11);
        assert!(c.history().all(|e| !matches!(e.notification.id, 10 | 11)));
        c.clear();
        assert_eq!(c.history().count(), 0);
        assert!(!c.has_toasts());
    }

    #[test]
    fn the_remaining_time_bar_moves_in_steps() {
        let now = Instant::now();
        let mut c = NotificationCenter::default();
        let n = note(1, Urgency::Normal, now);
        c.push(n.clone());
        let step = Duration::from_secs(6) / TOKENS.progress_steps;
        assert_eq!(c.next_deadline(now), Some(now + step));
        assert_eq!(remaining(&n, now), Some(1.0));
        let later = now + step * 3 + step / 2;
        let left = remaining(&n, later).unwrap();
        assert!((left - (1.0 - 3.0 / TOKENS.progress_steps as f32)).abs() < 1e-3);
        assert_eq!(c.next_deadline(later), Some(now + step * 4));
        let critical = Notification {
            expires_in: None,
            ..n
        };
        assert_eq!(remaining(&critical, now), None);
    }
}

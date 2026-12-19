//! Notifications: toasts, history and the click targets of their surface.

pub(crate) struct NotificationUi {
    /// Toasts, history, unread entries and "Nicht stören".
    pub(crate) center: crate::notifications::NotificationCenter,
    pub(crate) history_open: bool,
    /// Whether the notification surface carries a buffer.
    pub(crate) mapped: bool,
    /// Click targets of the notification surface, surface-local.
    pub(crate) hits: Vec<(crate::Rect, crate::notification_view::NoteHit)>,
    pub(crate) dirty: bool,
}

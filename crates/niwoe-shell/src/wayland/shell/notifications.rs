//! Notifications: toasts and the click targets of their surface. The side
//! panel lists what came in.

pub(crate) struct NotificationUi {
    /// Toasts, history, unread entries and "Nicht stören".
    pub(crate) center: crate::notifications::NotificationCenter,
    /// Whether the notification surface carries a buffer.
    pub(crate) mapped: bool,
    /// Click targets of the notification surface, surface-local.
    pub(crate) hits: Vec<(crate::Rect, crate::notification_view::NoteHit)>,
    pub(crate) dirty: bool,
    /// Back to the D-Bus thread: signals, shell notices with a picture.
    pub(crate) link: Option<crate::notifications::Link>,
}

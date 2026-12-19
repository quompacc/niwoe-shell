// Notifications in the shell: toasts and history on the notification
// surface, the bell in the bar. The surface is mapped while it shows
// something and redrawn only on an event or the next step of a toast's
// remaining-time bar.

impl NiwoeShell {
    /// Whether the notification surface has anything to show.
    pub(crate) fn notification_surface_wanted(&self) -> bool {
        self.notification_history_open || self.notification_center.has_toasts()
    }

    /// Draw the notification surface, or unmap it when it shows nothing.
    /// Unmapping only a mapped surface: it re-arms the layer, and doing
    /// that again on its configure would loop.
    fn show_notifications(&mut self, qh: &QueueHandle<Self>, reason: RepaintReason) {
        if self.notification_surface_wanted() {
            self.draw_notification_popup(qh, reason);
        } else if self.notification_mapped {
            self.unmap_notification_popup(CommitReason::UnknownOther);
        }
    }

    /// After an event: show what is due and time the next toast step.
    pub(crate) fn refresh_notifications(&mut self, qh: &QueueHandle<Self>, reason: RepaintReason) {
        self.show_notifications(qh, reason);
        self.reschedule_tick();
    }

    pub(crate) fn notification_arrived(
        &mut self,
        qh: &QueueHandle<Self>,
        notification: crate::notifications::Notification,
    ) {
        self.notification_center.push(notification);
        if self.notification_history_open {
            // The open list reads the newcomer right away.
            self.notification_center.open_history();
        }
        self.refresh_notifications(qh, RepaintReason::Ipc);
        self.draw_panel(qh, RepaintReason::Ipc);
    }

    pub(crate) fn notification_closed(&mut self, qh: &QueueHandle<Self>, id: u32) {
        self.notification_center.close(id);
        self.refresh_notifications(qh, RepaintReason::Ipc);
        self.draw_panel(qh, RepaintReason::Ipc);
    }

    pub(crate) fn toggle_notification_history(&mut self, qh: &QueueHandle<Self>) {
        self.notification_history_open = !self.notification_history_open;
        // Like the other windows of the bar, the open history takes the
        // keyboard, so Esc closes it. Toasts never take it.
        self.surfaces.notification.layer
            .set_keyboard_interactivity(if self.notification_history_open {
                KeyboardInteractivity::Exclusive
            } else {
                KeyboardInteractivity::None
            });
        if self.notification_history_open {
            self.notification_center.open_history();
        }
        self.refresh_notifications(qh, RepaintReason::Pointer);
        self.draw_panel(qh, RepaintReason::Pointer);
    }

    pub(crate) fn close_notification_history(&mut self, qh: &QueueHandle<Self>) {
        if self.notification_history_open {
            self.toggle_notification_history(qh);
        }
    }

    /// A click on the notification surface.
    pub(crate) fn handle_notification_click(&mut self, qh: &QueueHandle<Self>, x: f64, y: f64) {
        use crate::notification_view::NoteHit;
        let Some(hit) = crate::notification_view::hit(&self.notification_hits, x, y) else {
            return;
        };
        match hit {
            NoteHit::Open => {
                if !self.notification_history_open {
                    self.toggle_notification_history(qh);
                }
                return;
            }
            NoteHit::Dismiss(id) => self.notification_center.dismiss(id),
            NoteHit::Remove(id) => self.notification_center.remove(id),
            NoteHit::ClearAll => self.notification_center.clear(),
            NoteHit::ToggleDnd => {
                let on = !self.notification_center.dnd();
                self.notification_center.set_dnd(on);
            }
            NoteHit::Card => return,
        }
        self.refresh_notifications(qh, RepaintReason::Pointer);
        self.draw_panel(qh, RepaintReason::Pointer);
    }

    /// Timer: drop expired toasts, move the remaining-time bars on.
    pub(crate) fn tick_notifications(&mut self, qh: &QueueHandle<Self>, now: std::time::Instant) {
        let expired = self.notification_center.expire(now);
        // Inside the tick the timer re-arms itself from `next_deadline`.
        if expired || (self.notification_center.has_toasts() && !self.notification_history_open) {
            self.show_notifications(qh, RepaintReason::Clock);
        }
    }
}

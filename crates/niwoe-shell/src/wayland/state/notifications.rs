// Notifications in the shell: toasts and history on the notification
// surface, the bell in the bar. The surface is mapped while it shows
// something and redrawn only on an event or the next step of a toast's
// remaining-time bar.

impl NiwoeShell {
    /// Whether the notification surface has anything to show.
    pub(crate) fn notification_surface_wanted(&self) -> bool {
        self.notifications.history_open || self.notifications.center.has_toasts()
    }

    /// Draw the notification surface, or unmap it when it shows nothing.
    /// Unmapping only a mapped surface: it re-arms the layer, and doing
    /// that again on its configure would loop.
    fn show_notifications(&mut self, qh: &QueueHandle<Self>, reason: RepaintReason) {
        if self.notification_surface_wanted() {
            if !self.notifications.mapped {
                self.place_notifications();
            }
            self.draw_notification_popup(qh, reason);
        } else if self.notifications.mapped {
            self.unmap_notification_popup(CommitReason::UnknownOther);
        }
    }

    /// Put the surface on the monitor it opens on; it is drawn once niri
    /// has configured it.
    fn place_notifications(&mut self) {
        if self.place_popup(Popup::Notification) {
            self.notifications.mapped = false;
            self.surfaces.notification.layer.commit();
        }
    }

    /// After an event: show what is due and time the next toast step.
    pub(crate) fn refresh_notifications(&mut self, qh: &QueueHandle<Self>, reason: RepaintReason) {
        self.send_notification_signals();
        self.show_notifications(qh, reason);
        self.reschedule_tick();
    }

    /// Tell the senders what happened to their notifications.
    fn send_notification_signals(&mut self) {
        let link = self.notifications.link.as_ref();
        for signal in self.notifications.center.take_signals() {
            if let Some(link) = link {
                link.signal(signal);
            }
        }
    }

    pub(crate) fn notification_arrived(
        &mut self,
        qh: &QueueHandle<Self>,
        notification: crate::notifications::Notification,
    ) {
        self.notifications.center.push(notification);
        if self.notifications.history_open {
            // The open list reads the newcomer right away.
            self.notifications.center.open_history();
        }
        self.refresh_notifications(qh, RepaintReason::Ipc);
        self.draw_panel(qh, RepaintReason::Ipc);
    }

    /// A notice from the shell itself, e.g. when a program it should start
    /// is missing. It has one fixed id, so a repeated notice replaces the
    /// previous one instead of piling up.
    pub(crate) fn shell_notice(&mut self, qh: &QueueHandle<Self>, (title, body): (&str, &str)) {
        tracing::warn!(title, body, "shell notice");
        let notice = crate::notifications::Notification::new(
            crate::notifications::state::SHELL_NOTICE_ID,
            "NIWOE",
            title,
            body,
            crate::notifications::state::expires_in_from_timeout(-1),
        );
        self.notification_arrived(qh, notice);
    }

    /// A notice about a saved file, with the buttons t!("Open") and "Ordner
    /// zeigen"; with `picture`, the file is shown in it once a worker has
    /// decoded it.
    pub(crate) fn file_notice(
        &mut self,
        qh: &QueueHandle<Self>,
        (app, title, body): (&str, &str, &str),
        file: std::path::PathBuf,
        picture: bool,
    ) {
        use crate::notifications::state::{Action, SHELL_NOTICE_ID};
        tracing::info!(title, file = %file.display(), "shell notice");
        let mut notice = crate::notifications::Notification::new(
            SHELL_NOTICE_ID,
            app,
            title,
            body,
            crate::notifications::state::expires_in_from_timeout(-1),
        );
        notice.actions = vec![
            Action {
                key: "open".into(),
                label: t!("Open").into(),
            },
            Action {
                key: "folder".into(),
                label: t!("Show folder").into(),
            },
        ];
        notice.file = Some(file.clone());
        match &self.notifications.link {
            Some(link) if picture => link.notice_with_picture(notice, file),
            _ => self.notification_arrived(qh, notice),
        }
    }

    /// The user chose action `index` of notification `id` (or its default
    /// action with `None`).
    fn invoke_notification_action(&mut self, qh: &QueueHandle<Self>, id: u32, index: Option<usize>) {
        let key = match index {
            None => "default".to_owned(),
            Some(index) => {
                let entry = self
                    .notifications
                    .center
                    .history()
                    .find(|e| e.notification.id == id);
                match entry.and_then(|e| e.live_actions().get(index)) {
                    Some(action) => action.key.clone(),
                    None => return,
                }
            }
        };
        let Some(notification) = self.notifications.center.invoke(id, &key) else {
            return;
        };
        self.notifications.focus = None;
        if id != crate::notifications::state::SHELL_NOTICE_ID {
            return;
        }
        let Some(file) = notification.file else {
            return;
        };
        let Some((program, args)) = crate::notification_parts::open_command(&key, &file) else {
            return;
        };
        let Some(command) = crate::launcher::app_command(&program, &args, false) else {
            return self.open_failed(qh, &file);
        };
        if program == "gio" {
            // `gio open` ends once the program is started; a failure means
            // no program is set for the file, which the user should hear.
            let (later, path) = (qh.clone(), file.clone());
            let started = self.capture.run_checked(command, move |shell, ok| {
                if !ok {
                    shell.open_failed(&later, &path);
                }
            });
            if !started {
                self.open_failed(qh, &file);
            }
        } else if !crate::spawn::detached_logged(command, &program) {
            self.open_failed(qh, &file);
        }
    }

    /// No program opened the file: "Öffnen mit" from the portal, with
    /// the store's programs for its type; the notice only without it.
    fn open_failed(&mut self, qh: &QueueHandle<Self>, file: &std::path::Path) {
        let (later, path) = (qh.clone(), file.to_path_buf());
        let asked = self.capture.loop_handle().is_some_and(|handle| {
            crate::open_with::ask(handle, file.to_path_buf(), move |shell| {
                shell.no_program(&later, &path)
            })
        });
        if !asked {
            self.no_program(qh, file);
        }
    }

    fn no_program(&mut self, qh: &QueueHandle<Self>, file: &std::path::Path) {
        let body = file.display().to_string();
        self.shell_notice(qh, (t!("No app found to open it"), &body));
    }

    pub(crate) fn notification_closed(&mut self, qh: &QueueHandle<Self>, id: u32) {
        self.notifications.center.close(id);
        self.refresh_notifications(qh, RepaintReason::Ipc);
        self.draw_panel(qh, RepaintReason::Ipc);
    }

    pub(crate) fn toggle_notification_history(&mut self, qh: &QueueHandle<Self>) {
        self.notifications.history_open = !self.notifications.history_open;
        // Toasts may be up on another monitor: the history opens here.
        if self.notifications.history_open {
            self.place_notifications();
        }
        // Like the other windows of the bar, the open history takes the
        // keyboard, so Esc closes it. Toasts never take it.
        self.surfaces.notification.layer.set_keyboard_interactivity(
            if self.notifications.history_open {
                KeyboardInteractivity::Exclusive
            } else {
                KeyboardInteractivity::None
            },
        );
        if self.notifications.history_open {
            self.notifications.center.open_history();
        }
        self.notifications.focus = None;
        self.refresh_notifications(qh, RepaintReason::Pointer);
        self.draw_panel(qh, RepaintReason::Pointer);
    }

    /// A key in the open history: Tab and the arrows walk the buttons,
    /// Enter and Space press the one the keyboard is on.
    pub(crate) fn notification_history_key(
        &mut self,
        qh: &QueueHandle<Self>,
        key: smithay_client_toolkit::seat::keyboard::Keysym,
    ) {
        use smithay_client_toolkit::seat::keyboard::Keysym as K;
        let forward = match key {
            K::Tab | K::Right | K::Down => true,
            K::ISO_Left_Tab | K::Left | K::Up => false,
            K::Return | K::KP_Enter | K::space => {
                if let Some((id, index)) = self.notifications.focus {
                    self.invoke_notification_action(qh, id, Some(index));
                    self.toggle_notification_history(qh);
                }
                return;
            }
            _ => return,
        };
        self.notifications.focus = crate::notification_parts::next_focus(
            &self.notifications.hits,
            self.notifications.focus,
            forward,
        );
        self.refresh_notifications(qh, RepaintReason::Keyboard);
    }

    pub(crate) fn close_notification_history(&mut self, qh: &QueueHandle<Self>) {
        if self.notifications.history_open {
            self.toggle_notification_history(qh);
        }
    }

    /// A click on the notification surface.
    pub(crate) fn handle_notification_click(&mut self, qh: &QueueHandle<Self>, x: f64, y: f64) {
        use crate::notification_view::NoteHit;
        let Some(hit) = crate::notification_view::hit(&self.notifications.hits, x, y) else {
            return;
        };
        match hit {
            NoteHit::Open => {
                if !self.notifications.history_open {
                    self.toggle_notification_history(qh);
                }
                return;
            }
            NoteHit::Dismiss(id) => self.notifications.center.dismiss(id),
            NoteHit::Remove(id) => self.notifications.center.remove(id),
            NoteHit::ClearAll => self.notifications.center.clear(),
            NoteHit::ToggleDnd => {
                let on = !self.notifications.center.dnd();
                self.notifications.center.set_dnd(on);
            }
            NoteHit::Card => return,
            NoteHit::Action(id, index) => {
                self.invoke_notification_action(qh, id, Some(usize::from(index)));
                if self.notifications.history_open {
                    self.toggle_notification_history(qh);
                    return;
                }
            }
            NoteHit::Default(id) => self.invoke_notification_action(qh, id, None),
        }
        self.refresh_notifications(qh, RepaintReason::Pointer);
        self.draw_panel(qh, RepaintReason::Pointer);
    }

    /// Timer: drop expired toasts, move the remaining-time bars on.
    pub(crate) fn tick_notifications(&mut self, qh: &QueueHandle<Self>, now: std::time::Instant) {
        let expired = self.notifications.center.expire(now);
        self.send_notification_signals();
        // Inside the tick the timer re-arms itself from `next_deadline`.
        if expired || (self.notifications.center.has_toasts() && !self.notifications.history_open) {
            self.show_notifications(qh, RepaintReason::Clock);
        }
    }
}

impl AppState {
    pub fn new(theme: ThemeConfig, pam_tx: cchannel::Sender<PamResult>) -> Self {
        Self {
            running: true,
            theme,
            compositor: None,
            shm: None,
            seat: None,
            layer_shell: None,
            xkb_ctx: xkb::Context::new(xkb::CONTEXT_NO_FLAGS),
            xkb_state: None,
            active: None,
            popup: None,
            queued: VecDeque::new(),
            pam_tx,
        }
    }

    pub fn ensure_required_globals(&self) -> Result<(), Box<dyn std::error::Error>> {
        if self.compositor.is_none() {
            return Err("Wayland compositor global is unavailable".into());
        }
        if self.shm.is_none() {
            return Err("Wayland shared-memory global is unavailable".into());
        }
        if self.seat.is_none() {
            return Err("Wayland seat global is unavailable".into());
        }
        if self.layer_shell.is_none() {
            return Err("Wayland layer-shell global is unavailable".into());
        }
        Ok(())
    }

    pub fn on_auth_request(&mut self, req: AuthRequest, qh: &QueueHandle<Self>) {
        // First come, first served: while a dialog is open, further
        // requests wait in order; beyond MAX_QUEUED they are declined.
        if self.active.is_some() {
            if self.queued.len() < MAX_QUEUED {
                info!(action_id = %req.action_id, "polkit: dialog open, queueing request");
                self.queued.push_back(req);
            } else {
                warn!(action_id = %req.action_id, "polkit: too many waiting requests, declining");
                let _ = req.reply.send(Outcome::Cancelled);
            }
            return;
        }
        // Refresh the theme from disk on every auth request so live
        // theme switches in the shell (config rewrite) take effect on
        // the next popup, not on next agent restart.
        self.reload_theme();
        let identity = req.identities.first().cloned().unwrap_or(Identity {
            uid: 0,
            username: "root".to_string(),
        });
        info!(
            action_id = %req.action_id,
            identity = %identity.username,
            "polkit: opening auth popup"
        );
        let details = crate::details::sections(&req.action_id, &req.details, ui::CONTENT_W);
        self.active = Some(ActiveAuth {
            message: crate::details::sanitize(&req.message),
            details,
            action_id: req.action_id,
            cookie: req.cookie,
            identity,
            password: password::new(),
            status: ui::Status::Idle,
            retries: 0,
            shown_at: None,
            reply: Some(req.reply),
        });
        self.ensure_popup(qh);
        // First draw arrives via the layer_surface Configure event.
    }

    fn reload_theme(&mut self) {
        let config = NiwoeConfig::load();
        let mut manager = ThemeManager::new();
        if !config.general.theme.is_empty() && config.general.theme != manager.current().name {
            if let Err(err) = manager.set_theme(&config.general.theme) {
                warn!(
                    "polkit: failed to reload theme {:?}: {} (keeping previous)",
                    config.general.theme, err
                );
                return;
            }
        }
        let new_name = manager.current().name.clone();
        self.theme = manager.current().config.clone();
        debug!(theme = %new_name, "polkit: theme reloaded");
    }

    pub fn on_cancel_from_polkit(&mut self, cookie: String, qh: &QueueHandle<Self>) {
        // A waiting request is just dropped; its BeginAuthentication has
        // already returned.
        self.queued.retain(|req| req.cookie != cookie);
        if let Some(active) = &self.active {
            if active.cookie == cookie {
                debug!(action_id = %active.action_id, "polkit: external cancel; closing popup");
                self.finish(Outcome::Cancelled, qh);
            }
        }
    }

    pub fn on_pam_result(&mut self, result: PamResult, qh: &QueueHandle<Self>) {
        let Some(active) = self.active.as_mut() else {
            return;
        };
        if active.cookie != result.cookie {
            return;
        }
        if result.ok {
            let uid = active.identity.uid;
            let username = active.identity.username.clone();
            info!(uid, username = %username, "polkit: PAM success");
            self.finish(Outcome::Authenticated { uid, username }, qh);
        } else {
            active.retries += 1;
            active.status = ui::Status::Failed;
            password::clear(&mut active.password);
            warn!(retries = active.retries, "polkit: PAM failure");
            if active.retries >= 3 {
                info!("polkit: too many failures; declining");
                self.finish(Outcome::Cancelled, qh);
            }
            // caller redraws via draw(&qh) after on_pam_result returns
        }
    }

    fn finish(&mut self, outcome: Outcome, qh: &QueueHandle<Self>) {
        if let Some(mut active) = self.active.take() {
            if let Some(reply) = active.reply.take() {
                let _ = reply.send(outcome);
            }
        }
        self.destroy_popup();
        // Open the next waiting request whose caller is still waiting.
        while let Some(next) = self.queued.pop_front() {
            if !next.reply.is_closed() {
                self.on_auth_request(next, qh);
                break;
            }
        }
    }

    fn ensure_popup(&mut self, qh: &QueueHandle<Self>) {
        if self.popup.is_some() {
            return;
        }
        let Some(compositor) = self.compositor.clone() else {
            warn!("polkit: no compositor global yet");
            return;
        };
        let Some(layer_shell) = self.layer_shell.clone() else {
            warn!("polkit: no layer_shell global yet");
            return;
        };
        let height = self
            .active
            .as_ref()
            .map_or_else(|| ui::card_height(&[]), |a| ui::card_height(&a.details));
        let surface = compositor.create_surface(qh, ());
        let layer_surface = layer_shell.get_layer_surface(
            &surface,
            None, // any output (the compositor picks the focused one)
            zwlr_layer_shell_v1::Layer::Overlay,
            "niwoe-polkit".to_string(),
            qh,
            (),
        );
        layer_surface.set_size(POPUP_W, height);
        layer_surface
            .set_keyboard_interactivity(zwlr_layer_surface_v1::KeyboardInteractivity::Exclusive);
        // No anchor → centered by the compositor.
        surface.commit();
        self.popup = Some(PopupSurface {
            surface,
            layer_surface,
            width: POPUP_W,
            height,
            configured: false,
            shm_ptr: std::ptr::null_mut(),
            shm_size: 0,
            buffer: None,
        });
    }

    fn destroy_popup(&mut self) {
        if let Some(mut p) = self.popup.take() {
            if let Some(buf) = p.buffer.take() {
                buf.destroy();
            }
            if !p.shm_ptr.is_null() {
                unsafe { libc::munmap(p.shm_ptr as *mut c_void, p.shm_size) };
            }
            p.layer_surface.destroy();
            p.surface.destroy();
        }
    }

    /// Render path that has access to a real QueueHandle.
    pub fn draw(&mut self, qh: &QueueHandle<Self>) {
        let (w, h) = match self.popup.as_ref() {
            Some(p) if p.configured => (p.width, p.height),
            _ => return,
        };
        let stride = (w * 4) as i32;
        let size = (stride as u32 * h) as usize;

        // (Re)allocate shm if needed
        if self
            .popup
            .as_ref()
            .map(|p| p.shm_size != size || p.buffer.is_none())
            .unwrap_or(false)
        {
            // Tear down old buffer
            {
                let p = self.popup.as_mut().unwrap();
                if let Some(buf) = p.buffer.take() {
                    buf.destroy();
                }
                if !p.shm_ptr.is_null() {
                    unsafe { libc::munmap(p.shm_ptr as *mut c_void, p.shm_size) };
                    p.shm_ptr = std::ptr::null_mut();
                    p.shm_size = 0;
                }
            }
            let owned_fd = match create_anonymous_shm() {
                Ok(fd) => fd,
                Err(err) => {
                    warn!(%err, "shared-memory file creation failed");
                    return;
                }
            };
            unsafe {
                if libc::ftruncate(owned_fd.as_raw_fd(), size as i64) < 0 {
                    warn!("ftruncate failed");
                    return;
                }
            }
            let ptr = unsafe {
                libc::mmap(
                    std::ptr::null_mut(),
                    size,
                    libc::PROT_READ | libc::PROT_WRITE,
                    libc::MAP_SHARED,
                    owned_fd.as_raw_fd(),
                    0,
                )
            };
            if ptr == libc::MAP_FAILED {
                warn!("mmap failed");
                return;
            }
            let shm = self.shm.as_ref().unwrap();
            let pool = shm.create_pool(owned_fd.as_fd(), size as i32, qh, ());
            let buf = pool.create_buffer(
                0,
                w as i32,
                h as i32,
                stride,
                wl_shm::Format::Argb8888,
                qh,
                (),
            );
            pool.destroy();
            let p = self.popup.as_mut().unwrap();
            p.shm_ptr = ptr as *mut u8;
            p.shm_size = size;
            p.buffer = Some(buf);
        }

        let popup = self.popup.as_ref().unwrap();
        let active = match &self.active {
            Some(a) => a,
            None => return,
        };

        let pixels: &mut [u8] = unsafe { std::slice::from_raw_parts_mut(popup.shm_ptr, size) };
        let view = ui::View {
            title: "Authentifizierung erforderlich",
            message: if active.message.is_empty() {
                "Eine Anwendung benötigt Administratorrechte."
            } else {
                active.message.as_str()
            },
            username: &active.identity.username,
            password_len: active.password.chars().count(),
            status: active.status,
            hint: "Enter zum Bestätigen · Esc zum Abbrechen",
            details: &active.details,
        };
        ui::render(pixels, w, h, &self.theme, &view);

        if let Some(buf) = &popup.buffer {
            popup.surface.attach(Some(buf), 0, 0);
            popup.surface.damage_buffer(0, 0, w as i32, h as i32);
            popup.surface.commit();
            if let Some(active) = self.active.as_mut() {
                active.shown_at.get_or_insert_with(Instant::now);
            }
        }
    }

    fn handle_key(&mut self, linux_key: u32, qh: &QueueHandle<Self>) -> bool {
        let Some(active) = self.active.as_mut() else {
            return false;
        };
        // Keys typed for another window right before the dialog appeared
        // must not become (part of) the password or submit it: they are
        // dropped, not queued.
        if !accepts_keys(active.shown_at, Instant::now()) {
            return false;
        }
        let keycode = linux_key + 8;
        let Some(xkb_state) = self.xkb_state.as_ref() else {
            return false;
        };
        let keysym = xkb_state.key_get_one_sym(keycode.into());
        match keysym {
            xkb::Keysym::Return | xkb::Keysym::KP_Enter => {
                // One helper per attempt: Enter while checking is ignored.
                if active.password.is_empty() || active.status == ui::Status::Checking {
                    return false;
                }
                active.status = ui::Status::Checking;
                let username = active.identity.username.clone();
                let cookie = active.cookie.clone();
                let password = std::mem::replace(&mut active.password, password::new());
                // Stash for redraw: show "Checking" but keep password
                // count at 0. We took it out so the user can keep
                // typing while PAM is running; on failure we wipe.
                let cookie_for_helper = cookie.clone();
                let tx = self.pam_tx.clone();
                std::thread::spawn(move || {
                    let ok = crate::auth::authenticate_via_helper(
                        &username,
                        &cookie_for_helper,
                        &password,
                    );
                    let _ = tx.send(PamResult { cookie, ok });
                });
                true
            }
            xkb::Keysym::Escape => {
                self.finish(Outcome::Cancelled, qh);
                true
            }
            xkb::Keysym::BackSpace => {
                password::backspace(&mut active.password);
                if active.status == ui::Status::Failed {
                    active.status = ui::Status::Idle;
                }
                true
            }
            _ => {
                // Zeroed on drop like the password itself.
                let utf8 = Zeroizing::new(xkb_state.key_get_utf8(keycode.into()));
                if utf8.is_empty() || utf8.chars().any(|c| c.is_control()) {
                    return false;
                }
                // Input beyond the fixed buffer is refused, never reallocated.
                let mut added = false;
                for ch in utf8.chars() {
                    if !password::push(&mut active.password, ch) {
                        break;
                    }
                    added = true;
                }
                if added {
                    if active.status == ui::Status::Failed {
                        active.status = ui::Status::Idle;
                    }
                    true
                } else {
                    false
                }
            }
        }
    }
}

/// Keys count only after the dialog has been on screen for [`KEY_GRACE`].
fn accepts_keys(shown_at: Option<Instant>, now: Instant) -> bool {
    shown_at.is_some_and(|shown| now.saturating_duration_since(shown) >= KEY_GRACE)
}

// ── Registry ────────────────────────────────────────────────────────────────

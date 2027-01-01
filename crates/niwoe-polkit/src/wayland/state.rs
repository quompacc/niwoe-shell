impl AppState {
    pub fn new(theme: ThemeConfig, pam_tx: cchannel::Sender<PamResult>) -> Self {
        Self {
            running: true,
            theme,
            compositor: None,
            shm: None,
            seat: None,
            layer_shell: None,
            scales: ScaleManager::default(),
            mouse: Mouse::default(),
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
                self.queued.push_back(Waiting::Auth(req));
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
        // The password of the one who sits here, when that counts.
        // SAFETY: geteuid always succeeds.
        let me = unsafe { libc::geteuid() };
        let own = req.identities.iter().find(|who| who.uid == me);
        let first = own.or(req.identities.first()).cloned();
        let identity = first.unwrap_or(Identity {
            uid: 0,
            username: "root".to_string(),
            shown: "root".to_string(),
        });
        info!(
            action_id = %req.action_id,
            identity = %identity.username,
            "polkit: opening auth popup"
        );
        let wording = crate::wording::describe(
            &req.action_id,
            &req.message,
            crate::wording::catalog_name,
        );
        let (title, message) = ui::heading(&wording.title, &wording.paragraphs);
        self.active = Some(ActiveAuth {
            title,
            message,
            subline: identity.shown.clone(),
            action_id: req.action_id,
            cookie: req.cookie,
            identity,
            password: password::new(),
            status: ui::Status::Idle,
            touch: false,
            answer: None,
            retries: 0,
            shown_at: None,
            reply: Some(req.reply),
            line: Line::default(),
            asked: None,
            wrong: t!("Wrong password").to_owned(),
        });
        self.ensure_popup(qh);
        // First draw arrives via the layer_surface Configure event.
    }

    /// Another program's question, in line with polkit's.
    pub fn on_question(&mut self, question: Question, qh: &QueueHandle<Self>) {
        if self.active.is_some() {
            if self.queued.len() < MAX_QUEUED {
                self.queued.push_back(Waiting::Ask(question));
            } else {
                warn!(id = %question.id, "too many waiting questions, declining");
            }
            return;
        }
        self.reload_theme();
        info!(id = %question.id, kind = ?question.kind, "opening the dialog for a program");
        let (title, message) = ui::heading(&question.title, &question.paragraphs);
        let status = match question.wrong.is_empty() {
            true => ui::Status::Idle,
            false => ui::Status::Failed,
        };
        self.active = Some(ActiveAuth {
            title,
            message,
            subline: ui::subline(&question.subline),
            action_id: question.id.clone(),
            cookie: question.id,
            identity: Identity {
                uid: 0,
                username: String::new(),
                shown: String::new(),
            },
            password: password::new(),
            status,
            touch: false,
            answer: None,
            retries: 0,
            shown_at: None,
            reply: None,
            line: Line::default(),
            asked: Some(Asked {
                kind: question.kind,
                first: None,
                reply: question.reply,
            }),
            wrong: ui::subline(&question.wrong),
        });
        self.ensure_popup(qh);
    }

    /// The typed password, or yes, to the program that asked.
    fn answer_program(&mut self, qh: &QueueHandle<Self>) -> bool {
        let Some(active) = self.active.as_mut() else {
            return false;
        };
        let Some(mut asked) = active.asked.take() else {
            return false;
        };
        if active.password.is_empty() && asked.kind != Kind::Confirm {
            active.asked = Some(asked);
            return false;
        }
        let password = std::mem::replace(&mut active.password, password::new());
        match typed(asked.kind, &mut asked.first, password) {
            Typed::Answer(password) => {
                let _ = asked.reply.send(Answer::Yes(password));
                self.finish(Outcome::Authenticated, qh);
                return true;
            }
            Typed::Again => {
                active.status = ui::Status::Idle;
                active.subline = ui::subline(t!("Once more, please"));
            }
            Typed::Differs => {
                active.status = ui::Status::Failed;
                active.wrong = ui::subline(t!("The two passwords differ"));
                active.subline = ui::subline(t!("Type the new password"));
            }
        }
        active.asked = Some(asked);
        true
    }

    fn reload_theme(&mut self) {
        let config = NiwoeConfig::load();
        config.apply();
        let mut manager = ThemeManager::new().for_access(config.general.access);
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
        self.queued.retain(|waiting| waiting.id() != cookie);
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
        let ok = match result.said {
            Said::Seen => {
                if active.status != ui::Status::Checking {
                    self.ask_key();
                }
                return;
            }
            Said::Touch => {
                active.touch = true;
                return;
            }
            Said::Password => {
                active.touch = false;
                return;
            }
            Said::Done(ok) => ok,
        };
        (active.touch, active.answer) = (false, None);
        if ok {
            let identity = &active.identity;
            info!(uid = identity.uid, username = %identity.username, "polkit: PAM success");
            self.finish(Outcome::Authenticated, qh);
        } else {
            active.retries += 1;
            active.status = ui::Status::Failed;
            password::clear(&mut active.password);
            warn!(retries = active.retries, "polkit: PAM failure");
            if active.retries >= 3 {
                info!("polkit: too many failures; declining");
                self.finish(Outcome::Cancelled, qh);
            } else {
                self.ask_key();
            }
            // caller redraws via draw(&qh) after on_pam_result returns
        }
    }

    fn finish(&mut self, outcome: Outcome, qh: &QueueHandle<Self>) {
        if let Some(mut active) = self.active.take() {
            active.line.hang_up();
            if let Some(reply) = active.reply.take() {
                let _ = reply.send(outcome);
            }
        }
        self.destroy_popup();
        // Open the next waiting request whose caller is still waiting.
        while let Some(next) = self.queued.pop_front() {
            if next.given_up() {
                continue;
            }
            match next {
                Waiting::Auth(req) => self.on_auth_request(req, qh),
                Waiting::Ask(question) => self.on_question(question, qh),
            }
            break;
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
        let (width, height) = self.active.as_ref().map_or_else(
            || ui::surface_size(1),
            |a| ui::surface_size(a.message.len()),
        );
        let surface = compositor.create_surface(qh, ());
        let layer_surface = layer_shell.get_layer_surface(
            &surface,
            None, // any output (the compositor picks the focused one)
            zwlr_layer_shell_v1::Layer::Overlay,
            "niwoe-polkit".to_string(),
            qh,
            (),
        );
        let scale = self.scales.surface(&surface, qh);
        // The dialog is small: every offered text size fits.
        let zoom = if scale.free_size() {
            niwoe_ui::Zoom::fitting(
                self.theme.fonts.text_percent,
                &niwoe_config::Access::TEXT_SIZES,
                (0, 0),
                std::iter::empty(),
            )
        } else {
            niwoe_ui::Zoom::NONE
        };
        let out = |v: i32| zoom.outward(v);
        layer_surface.set_size(out(width as i32) as u32, out(height as i32) as u32);
        // The shadow margin takes no clicks: they go to what lies below.
        let region = compositor.create_region(qh, ());
        let pad = ui::SHADOW_PAD;
        region.add(
            out(pad),
            out(pad),
            out(width as i32 - 2 * pad),
            out(height as i32 - 2 * pad),
        );
        surface.set_input_region(Some(&region));
        region.destroy();
        layer_surface
            .set_keyboard_interactivity(zwlr_layer_surface_v1::KeyboardInteractivity::Exclusive);
        // No anchor → centered by the compositor.
        surface.commit();
        self.popup = Some(PopupSurface {
            scale,
            zoom,
            surface,
            layer_surface,
            width,
            height,
            configured: false,
            awaited: false,
            shm: None,
            buffer: None,
        });
    }

    fn destroy_popup(&mut self) {
        if let Some(mut p) = self.popup.take() {
            if let Some(buf) = p.buffer.take() {
                buf.destroy();
            }
            p.shm = None;
            drop(p.scale);
            p.layer_surface.destroy();
            p.surface.destroy();
        }
    }

    /// Render path that has access to a real QueueHandle.
    pub fn draw(&mut self, qh: &QueueHandle<Self>) {
        let (width, height, scale) = match self.popup.as_ref() {
            Some(p) if p.configured => {
                let scale = p
                    .zoom
                    .drawing(niwoe_ui::Scale::from_steps(p.scale.steps()));
                (p.width, p.height, scale)
            }
            _ => return,
        };
        let _scale = niwoe_ui::scale::enter(scale);
        let (w, h) = (scale.len(width), scale.len(height));
        let size = niwoe_ui::scale::canvas_bytes(width, height);

        // (Re)allocate shm if needed
        if self
            .popup
            .as_ref()
            .map(|p| p.shm.as_ref().map(niwoe_sys::shm::Mapping::len) != Some(size) || p.buffer.is_none())
            .unwrap_or(false)
        {
            // Tear down old buffer
            let p = self.popup.as_mut().unwrap();
            if let Some(buf) = p.buffer.take() {
                buf.destroy();
            }
            p.shm = None;
            let shm = self.shm.as_ref().unwrap();
            match niwoe_sys::shm::create_buffer(shm, c"niwoe-polkit", w, h, qh) {
                Ok((mapping, buf)) => {
                    p.shm = Some(mapping);
                    p.buffer = Some(buf);
                }
                Err(err) => {
                    warn!(%err, "shared-memory buffer creation failed");
                    return;
                }
            }
        }

        let Some(popup) = self.popup.as_mut() else {
            return;
        };
        let active = match &self.active {
            Some(a) => a,
            None => return,
        };

        let Some(pixels) = popup.shm.as_mut().map(niwoe_sys::shm::Mapping::as_mut_slice) else {
            return;
        };
        let view = ui::View {
            title: &active.title,
            subline: &active.subline,
            message: &active.message,
            password_len: active.password.chars().count(),
            status: active.status,
            touch: active.touch,
            wrong: &active.wrong,
            confirm: active.asked.as_ref().is_some_and(|asked| asked.kind == Kind::Confirm),
        };
        ui::render(pixels, width, height, &self.theme, &view);

        if let Some(buf) = &popup.buffer {
            let output = niwoe_ui::Scale::from_steps(popup.scale.steps());
            let shown = popup.zoom.shown(output, width, height);
            popup.scale.apply_part(shown.size, shown.part);
            popup.surface.attach(Some(buf), 0, 0);
            popup.surface.damage_buffer(0, 0, w as i32, h as i32);
            if !std::mem::replace(&mut popup.awaited, true) {
                popup.surface.frame(qh, active.cookie.clone());
            }
            popup.surface.commit();
        }
    }

    /// The dialog of `cookie` is on the screen. Behind the lock screen the
    /// compositor does not say so, and nobody shall touch the key or type
    /// for what is not seen. The key, too, waits for [`KEY_GRACE`]: a second
    /// touch may still be meant for the dialog before.
    fn on_shown(&mut self, cookie: &str) {
        let Some(active) = self.active.as_mut().filter(|a| a.cookie == cookie) else {
            return;
        };
        active.shown_at = Some(Instant::now());
        let (tx, cookie) = (self.pam_tx.clone(), cookie.to_owned());
        std::thread::spawn(move || {
            std::thread::sleep(KEY_GRACE);
            let said = Said::Seen;
            let _ = tx.send(PamResult { cookie, said });
        });
    }

    /// Hands the password on, by Enter or the arrow. Whether it did.
    fn submit(&mut self, qh: &QueueHandle<Self>) -> bool {
        let Some(active) = self.active.as_mut() else {
            return false;
        };
        // A click meant for what was here a moment ago does not count either.
        if !accepts_keys(active.shown_at, Instant::now()) {
            return false;
        }
        if active.asked.is_some() {
            return self.answer_program(qh);
        }
        // One helper per attempt: another while checking is ignored.
        if active.password.is_empty() || active.status == ui::Status::Checking {
            return false;
        }
        active.status = ui::Status::Checking;
        let password = std::mem::replace(&mut active.password, password::new());
        // Stash for redraw: show "Checking" but keep password
        // count at 0. We took it out so the user can keep
        // typing while PAM is running; on failure we wipe.
        match active.answer.take() {
            // Taken once the key gave up waiting.
            Some(answer) => {
                let _ = answer.send(password);
            }
            None => {
                let (answer, given) = mpsc::channel();
                let _ = answer.send(password);
                self.attempt(given);
            }
        }
        true
    }

    /// With a YubiKey enrolled PAM is asked at once: a touch may do.
    fn ask_key(&mut self) {
        let Some(active) = self.active.as_mut() else {
            return;
        };
        if active.asked.is_some() || !niwoe_sys::yubikey::opens_rights(&active.identity.username) {
            return;
        }
        let (answer, given) = mpsc::channel();
        active.answer = Some(answer);
        self.attempt(given);
    }

    /// One attempt on a thread; it takes the password from `given`, and ends
    /// when nobody can send one any more.
    fn attempt(&self, given: mpsc::Receiver<Zeroizing<String>>) {
        let Some(active) = &self.active else {
            return;
        };
        let (username, cookie) = (active.identity.username.clone(), active.cookie.clone());
        let (tx, line) = (self.pam_tx.clone(), active.line.clone());
        std::thread::spawn(move || {
            let say = |said| {
                let cookie = cookie.clone();
                let _ = tx.send(PamResult { cookie, said });
            };
            let password = || {
                say(Said::Password);
                given.recv().ok()
            };
            let touch = || say(Said::Touch);
            let ok = crate::auth::authenticate_via_helper(&username, &cookie, &line, password, touch);
            say(Said::Done(ok));
        });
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
            xkb::Keysym::Return | xkb::Keysym::KP_Enter => self.submit(qh),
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
                let confirm = active.asked.as_ref().is_some_and(|asked| asked.kind == Kind::Confirm);
                if confirm {
                    return false;
                }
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

// ── Lock surface creation ─────────────────────────────────────────────────────

fn create_lock_surface(
    state: &mut AppState,
    output_name: u32,
    output: wl_output::WlOutput,
    qh: &QueueHandle<AppState>,
) {
    let compositor = state.compositor.as_ref().unwrap();
    let lock = state.lock.as_ref().unwrap();
    let surface = compositor.create_surface(qh, ());
    let lock_surface = lock.get_lock_surface(&surface, &output, qh, ());
    // ext-session-lock forbids committing before the first configure has been
    // acknowledged. The configure handler schedules the initial render, whose
    // buffer attach performs the first surface commit.
    let scale = state.scales.surface(&surface, qh);
    state.lock_surfaces.push(LockSurface {
        scale,
        zoom: niwoe_ui::Zoom::NONE,
        configured: false,
        output_name,
        output,
        surface,
        lock_surface,
        given: (0, 0),
        width: 1,
        height: 1,
        needs_render: false,
        background: None,
        picture: None,
        cover: 0,
        shm: None,
        buffer: None,
    });
}

fn render_surface(state: &mut AppState, idx: usize, qh: &QueueHandle<AppState>) {
    let ls = &mut state.lock_surfaces[idx];
    let (w, h) = ls.pixels();
    if w == 0 || h == 0 {
        return;
    }
    let _scale = niwoe_ui::scale::enter(ls.scale());
    let output_size = (w as usize) * (h as usize) * 4;
    if ls.shm.as_ref().map(niwoe_sys::shm::Mapping::len) != Some(output_size) {
        ls.drop_buffer();
        let shm = state.shm.as_ref().unwrap();
        match niwoe_sys::shm::create_buffer(shm, c"niwoe-lock-shm", w, h, qh) {
            Ok((mapping, buf)) => {
                ls.shm = Some(mapping);
                ls.buffer = Some(buf);
            }
            Err(error) => {
                tracing::error!(%error, "cannot render lock surface without shared memory");
                ls.needs_render = false;
                state.finished = true;
                state.running = false;
                return;
            }
        }
    }

    // The background once per size: blurred picture, card cover, shadow.
    if !ls.has_background() {
        let Some(mut bg) = backdrop::render(&state.source, w, h, &state.style.palette) else {
            tracing::error!("lock background {w}x{h} not created");
            ls.needs_render = false;
            return;
        };
        let layout = scene::Layout::new(ls.width, ls.height);
        let (x, y, cw, ch) = layout.card;
        ls.cover = niwoe_tokens::glass_alpha(state.style.palette, backdrop::backdrop_in(&bg, x, y, cw, ch));
        scene::bake_shadow(&mut bg, &layout, &state.style);
        ls.background = Some(bg);
        ls.picture = Pixmap::new(w, h);
        tracing::info!(cover = ls.cover, "lock background {w}x{h} ready");
    }
    let (Some(bg), Some(picture)) = (ls.background.as_ref(), ls.picture.as_mut()) else {
        ls.needs_render = false;
        return;
    };
    let (time, date) = state
        .clock
        .map(|now| (now.time(), now.date()))
        .unwrap_or_default();
    let scene = scene::Scene {
        time: &time,
        date: &date,
        user: &state.username,
        since: &state.locked_since,
        password_len: state.password.chars().count(),
        status: state.status,
        caps_lock: state.caps_lock,
        layout: &state.layout,
        link: state.link,
        power: &state.power,
    };
    scene::paint(&mut picture.as_mut(), bg, &state.style, &scene, ls.cover);

    // RGBA → BGRA (wl_shm ARGB8888 is BGRA in memory); the picture is opaque.
    let Some(dst) = ls.shm.as_mut().map(niwoe_sys::shm::Mapping::as_mut_slice) else {
        return;
    };
    for (out, px) in dst
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(picture.data().as_chunks::<4>().0)
    {
        *out = [px[2], px[1], px[0], px[3]];
    }

    let buf = ls.buffer.as_ref().unwrap();
    let shown = ls.zoom.shown_in(ls.output_scale(), ls.given, ls.width, ls.height);
    ls.scale.apply_part(shown.size, shown.part);
    ls.surface.attach(Some(buf), 0, 0);
    ls.surface.damage_buffer(0, 0, w as i32, h as i32);
    ls.surface.commit();
    ls.needs_render = false;
}

// ── Main ──────────────────────────────────────────────────────────────────────

/// The name PAM checks the password for: always the account of this
/// process's real user id, never `$USER`, which anyone starting the lock can
/// set. Empty when the account cannot be found (no unlock is possible then,
/// as with any wrong name).
fn get_username() -> String {
    let name = user_name(unsafe { libc::getuid() });
    if name.is_none() {
        tracing::error!("no account for this user id; the lock cannot be unlocked");
    }
    name.unwrap_or_default()
}

fn user_name(uid: libc::uid_t) -> Option<String> {
    let mut size = 1024;
    loop {
        let mut buf = vec![0 as libc::c_char; size];
        let mut pwd: libc::passwd = unsafe { std::mem::zeroed() };
        let mut found: *mut libc::passwd = std::ptr::null_mut();
        // Safety: every pointer refers to a live local of the given size.
        let rc = unsafe { libc::getpwuid_r(uid, &mut pwd, buf.as_mut_ptr(), size, &mut found) };
        if rc == libc::ERANGE && size < 1 << 20 {
            size *= 4;
            continue;
        }
        if rc != 0 || found.is_null() || pwd.pw_name.is_null() {
            return None;
        }
        // Safety: getpwuid_r succeeded, pw_name points into `buf`.
        let name = unsafe { std::ffi::CStr::from_ptr(pwd.pw_name) };
        return name.to_str().ok().filter(|n| !n.is_empty()).map(str::to_owned);
    }
}

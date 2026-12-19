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
    state.lock_surfaces.push(LockSurface {
        output_name,
        output,
        surface,
        lock_surface,
        width: 1,
        height: 1,
        needs_render: false,
        background: None,
        picture: None,
        cover: 0,
        shm_ptr: std::ptr::null_mut(),
        shm_size: 0,
        buffer: None,
    });
}

fn render_surface(state: &mut AppState, idx: usize, qh: &QueueHandle<AppState>) {
    let ls = &mut state.lock_surfaces[idx];
    let (w, h) = (ls.width, ls.height);
    if w == 0 || h == 0 {
        return;
    }
    let output_size = (w as usize) * (h as usize) * 4;
    if ls.shm_ptr.is_null() || ls.shm_size != output_size {
        if !ls.shm_ptr.is_null() {
            unsafe { libc::munmap(ls.shm_ptr as *mut _, ls.shm_size) };
        }
        ls.buffer = None;
        let shm = state.shm.as_ref().unwrap();
        match create_shm_buffer(shm, w, h, qh) {
            Some((ptr, sz, buf)) => {
                ls.shm_ptr = ptr;
                ls.shm_size = sz;
                ls.buffer = Some(buf);
            }
            None => {
                tracing::error!("cannot render lock surface without shared memory");
                ls.needs_render = false;
                state.finished = true;
                state.running = false;
                return;
            }
        }
    }

    // The background once per size: blurred picture, card cover, shadow.
    let size_changed = ls
        .background
        .as_ref()
        .is_none_or(|bg| (bg.width(), bg.height()) != (w, h));
    if size_changed {
        let Some(mut bg) = backdrop::render(&state.source, w, h, &state.style.palette) else {
            tracing::error!("lock background {w}x{h} not created");
            ls.needs_render = false;
            return;
        };
        let layout = scene::Layout::new(w, h);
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
    let dst = unsafe { std::slice::from_raw_parts_mut(ls.shm_ptr, ls.shm_size) };
    for (out, px) in dst
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(picture.data().as_chunks::<4>().0)
    {
        *out = [px[2], px[1], px[0], px[3]];
    }

    let buf = ls.buffer.as_ref().unwrap();
    ls.surface.attach(Some(buf), 0, 0);
    ls.surface.damage_buffer(0, 0, w as i32, h as i32);
    ls.surface.commit();
    ls.needs_render = false;
}

// ── Main ──────────────────────────────────────────────────────────────────────

fn get_username() -> String {
    if let Ok(u) = std::env::var("USER") {
        if !u.is_empty() {
            return u;
        }
    }
    // Fallback: getpwuid
    unsafe {
        let uid = libc::getuid();
        let pw = libc::getpwuid(uid);
        if !pw.is_null() {
            let name = (*pw).pw_name;
            if !name.is_null() {
                if let Ok(s) = std::ffi::CStr::from_ptr(name).to_str() {
                    return s.to_string();
                }
            }
        }
    }
    "user".to_string()
}

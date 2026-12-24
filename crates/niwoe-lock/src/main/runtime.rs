fn main() -> std::process::ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::from_default_env()
                .add_directive("niwoe_lock=info".parse().unwrap()),
        )
        .with_writer(niwoe_sys::stdio::QuietStdout::default)
        .log_internal_errors(false)
        .init();
    no_core_dumps();
    if !niwoe_sys::heap::release_large_frees() {
        tracing::warn!("mallopt refused: the freed wallpaper may stay resident");
    }
    // `-f`: the started process returns once the session is locked.
    if detach::wanted(std::env::args().skip(1)) {
        if let Some(code) = detach::detach() {
            return code;
        }
    }
    niwoe_guard::run("niwoe-lock", run_lock, guard::decide)
}

/// The lock holds the password in memory: no core dump may write it to
/// disk and no other process of the user may read it through ptrace or
/// /proc. Both settings are inherited by the guard's forked children.
fn no_core_dumps() {
    let none = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // Safety: plain syscalls on this process with valid arguments.
    unsafe {
        if libc::prctl(libc::PR_SET_DUMPABLE, 0, 0, 0, 0) != 0 {
            tracing::warn!("PR_SET_DUMPABLE: {}", std::io::Error::last_os_error());
        }
        if libc::setrlimit(libc::RLIMIT_CORE, &none) != 0 {
            tracing::warn!("RLIMIT_CORE: {}", std::io::Error::last_os_error());
        }
    }
}

/// One lock: lock every output, then wait for the right password. Returns
/// the exit code: 0 unlocked, [`guard::REFUSED`],
/// [`guard::NO_COMPOSITOR`], or 1.
fn run_lock() -> u8 {
    // The faces are looked up while the lock connects; it waits for them
    // a moment at most, and draws with the built-in face without them.
    let (style, ui_font, text_percent) = load_style();
    let fonts = niwoe_scene::fonts::start(&ui_font);
    let conn = match Connection::connect_to_env() {
        Ok(conn) => conn,
        Err(error) => {
            tracing::error!("no Wayland compositor: {error}");
            return guard::NO_COMPOSITOR;
        }
    };
    let mut event_queue = conn.new_event_queue();
    let qh = event_queue.handle();

    let (username, shown_name) = names();
    let mut state = AppState {
        running: true,
        compositor: None,
        shm: None,
        scales: Default::default(),
        seat: None,
        keyboard: None,
        lock_manager: None,
        lock: None,
        session_locked: false,
        finished: false,
        refused: false,
        pending_outputs: Vec::new(),
        lock_surfaces: Vec::new(),
        xkb_ctx: xkb::Context::new(xkb::CONTEXT_NO_FLAGS),
        xkb_state: None,
        password: password::new(),
        username,
        shown_name,
        status: LockStatus::Idle,
        auth_rx: None,
        auth_wake: Wake::new().expect("wake pipe"),
        style,
        text_percent,
        source: backdrop::Source::load(),
        clock: clock::Now::local(),
        locked_since: String::new(),
        caps_lock: false,
        layout: String::new(),
        link: niwoe_sysfs::Link::read(),
        power: scene::power_label(&niwoe_sysfs::BatterySnapshot::poll()),
    };
    state.locked_since = state
        .clock
        .map(|now| niwoe_i18n::t!("Locked since {time}", time = now.time()))
        .unwrap_or_default();
    let timer = clock::MinuteTimer::new()
        .inspect_err(|error| tracing::warn!("no clock timer: {error}"))
        .ok();

    let display = conn.display();
    display.get_registry(&qh, ());
    if let Err(error) = event_queue.roundtrip(&mut state) {
        tracing::error!("compositor gone: {error}");
        return guard::NO_COMPOSITOR;
    }

    let Some(lock_manager) = state.lock_manager.take() else {
        tracing::error!("compositor does not support ext_session_lock_manager_v1");
        return guard::NO_COMPOSITOR;
    };

    fonts.install(niwoe_scene::fonts::BUDGET);
    let lock = lock_manager.lock(&qh, ());
    state.lock = Some(lock);

    // Create a lock surface for each output discovered so far
    let outputs = std::mem::take(&mut state.pending_outputs);
    let n = outputs.len();
    for (name, output) in outputs {
        create_lock_surface(&mut state, name, output, &qh);
    }
    if n == 0 {
        tracing::warn!("no outputs found — locking without surfaces");
    }

    event_queue.roundtrip(&mut state).expect("lock roundtrip");
    tracing::info!("lock surfaces created for {} output(s)", n);

    // Main event loop
    loop {
        // Check auth result
        let auth_done = if let Some(ref rx) = state.auth_rx {
            match rx.try_recv() {
                Ok(true) => Some(true),
                Ok(false) => Some(false),
                Err(mpsc::TryRecvError::Empty) => None,
                Err(mpsc::TryRecvError::Disconnected) => Some(false),
            }
        } else {
            None
        };

        if let Some(success) = auth_done {
            state.auth_rx = None;
            if success {
                if let Some(ref lock) = state.lock {
                    lock.unlock_and_destroy();
                }
                state.lock = None;
                // Wait until niri has handled the unlock: a lock client that
                // ends with the request still unsent leaves the session
                // locked for good (seen after a monitor change).
                if let Err(error) = event_queue.roundtrip(&mut state) {
                    tracing::error!("unlock not confirmed: {error}");
                    state.finished = true;
                    break;
                }
                tracing::info!("session unlocked — exiting");
                break;
            } else {
                state.status = LockStatus::Failed;
                password::clear(&mut state.password);
                state.mark_all_dirty();
            }
        }

        // Render any dirty surfaces
        let surface_count = state.lock_surfaces.len();
        for i in 0..surface_count {
            if state.lock_surfaces[i].needs_render {
                render_surface(&mut state, i, &qh);
            }
        }
        if state.lock_surfaces.iter().all(LockSurface::has_background) {
            state.source.release_picture();
        }

        if !state.running {
            break;
        }

        // Sleep until Wayland or the PAM thread has something. A prepared read
        // must exist before polling; readiness alone does not move Wayland
        // messages into the event queue.
        let _ = conn.flush();
        let Some(read_guard) = event_queue.prepare_read() else {
            if let Err(e) = event_queue.dispatch_pending(&mut state) {
                tracing::error!("dispatch error: {}", e);
                state.finished = true;
                break;
            }
            continue;
        };
        let wl_fd = read_guard.connection_fd().as_raw_fd();
        let mut fds = [
            libc::pollfd {
                fd: wl_fd,
                events: libc::POLLIN,
                revents: 0,
            },
            libc::pollfd {
                fd: state.auth_wake.fd(),
                events: libc::POLLIN,
                revents: 0,
            },
            // A negative fd is ignored by poll.
            libc::pollfd {
                fd: timer.as_ref().map_or(-1, |t| t.fd()),
                events: libc::POLLIN,
                revents: 0,
            },
        ];
        let poll_result = unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as libc::nfds_t, -1) };
        if fds[1].revents & libc::POLLIN != 0 {
            state.auth_wake.drain();
        }
        if let Some(timer) = timer.as_ref().filter(|_| fds[2].revents & libc::POLLIN != 0) {
            timer.drain();
            state.clock = clock::Now::local();
            // Read with the clock: the lock wakes once a minute anyway.
            state.link = niwoe_sysfs::Link::read();
            state.power = scene::power_label(&niwoe_sysfs::BatterySnapshot::poll());
            state.mark_all_dirty();
        }

        if poll_result > 0 && fds[0].revents & libc::POLLIN != 0 {
            match read_guard.read() {
                Ok(_) => {}
                // Nothing complete to read yet (or another reader took it):
                // not an error, the lock must stay up.
                Err(wayland_client::backend::WaylandError::Io(e))
                    if e.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(e) => {
                    tracing::error!("Wayland socket read error: {}", e);
                    state.finished = true;
                    break;
                }
            }
        } else {
            drop(read_guard);
        }

        if let Err(e) = event_queue.dispatch_pending(&mut state) {
            tracing::error!("dispatch error: {}", e);
            state.finished = true;
            break;
        }
    }

    // Clean up shm mappings
    for ls in &mut state.lock_surfaces {
        ls.shm = None;
    }

    if state.refused {
        guard::REFUSED
    } else if state.finished {
        1
    } else {
        0
    }
}

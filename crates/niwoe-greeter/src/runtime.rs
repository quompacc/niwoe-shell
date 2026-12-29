//! The login's main loop: Wayland, greetd's socket and the minute timer
//! in one `poll`. It sleeps until one of them has something, or until
//! greetd's answer is overdue; it draws nothing while nothing changes.

use std::os::fd::AsRawFd;
use std::time::Instant;

use wayland_client::{Connection, EventQueue};
use xkbcommon::xkb;

use crate::config::{Look, Settings};
use crate::flow::Flow;
use crate::transition::Transition;
use crate::users::{self, Memory};
use crate::view::View;
use crate::wayland::{self, AppState, Backend, Exit};
use crate::{control, sessions, NO_COMPOSITOR};
use niwoe_scene::{clock, Style};

/// Run the login until a session is started or the compositor is gone;
/// returns the exit code.
pub fn run(settings: &Settings, greetd_socket: Option<std::path::PathBuf>) -> u8 {
    let conn = match Connection::connect_to_env() {
        Ok(conn) => conn,
        Err(error) => {
            tracing::error!("no Wayland compositor: {error}");
            return NO_COMPOSITOR;
        }
    };
    let mut queue = conn.new_event_queue();
    let qh = queue.handle();
    let Ok(mut state) = new_state(settings, greetd_socket) else {
        return 1;
    };
    conn.display().get_registry(&qh, ());
    if let Err(error) = queue.roundtrip(&mut state) {
        tracing::error!("compositor gone: {error}");
        return NO_COMPOSITOR;
    }
    if state.layer_shell.is_none() || state.compositor.is_none() || state.shm.is_none() {
        tracing::error!("the compositor lacks wl_compositor, wl_shm or zwlr_layer_shell_v1");
        return NO_COMPOSITOR;
    }
    state.globals_known = true;
    for (name, output) in std::mem::take(&mut state.pending_outputs) {
        state.add_screen(name, output, &qh);
    }
    if let Err(error) = queue.roundtrip(&mut state) {
        tracing::error!("compositor gone: {error}");
        return NO_COMPOSITOR;
    }
    niwoe_guard::report();
    tracing::info!(
        screens = state.screens.len(),
        users = state.view.users.len(),
        "login up"
    );

    let exit = event_loop(&mut state, &conn, &mut queue);
    for screen in &mut state.screens {
        screen.shm = None;
    }
    match exit {
        // main() ends the greeter's niri after the guard.
        Exit::Session | Exit::Closed => 0,
        Exit::Compositor => NO_COMPOSITOR,
        Exit::Failed => 1,
    }
}

fn new_state(
    settings: &Settings,
    greetd_socket: Option<std::path::PathBuf>,
) -> Result<AppState, ()> {
    let look = Look::load(&settings.config);
    let accounts = users::read();
    let users: Vec<String> = accounts.iter().map(|user| user.name.clone()).collect();
    let uids: Vec<u32> = accounts.iter().map(|user| user.uid).collect();
    let memory = if settings.preview {
        Memory::at(None)
    } else {
        Memory::system()
    };
    let last = memory.recall(&users);
    if users.is_empty() {
        tracing::error!("no user to log in found in /etc/passwd");
    }
    let shown = accounts.into_iter().map(|user| user.shown).collect();
    let mut view = View::new(users, shown, last.as_deref());
    if sessions::offered(&settings.session) {
        let last = view.users.iter().map(|u| sessions::recall(&memory, u));
        view.offer(last.collect());
    }
    // The mode of the user on the card from the first picture on (the
    // wordmark's colour during the move); the background follows from
    // the worker.
    let uid = uids.get(view.user).copied();
    let store = std::path::Path::new(niwoe_wallpaper::login_look::STORE);
    let theme = crate::look::theme_for(&look, uid, store);
    niwoe_tokens::corners::set_square(crate::look::square_for(&look, uid, store));
    let (style, ui_font) = Style::load_with_font(&theme, Default::default());
    // Inter like the shell and the lock, the clock in Inter Light; the
    // built-in face when they are missing or fontconfig is slow.
    niwoe_scene::fonts::load(&ui_font);
    // The move from the boot picture only after a boot, not after a
    // logout (no boot picture before it then).
    let transition = settings.transition && memory.first_in_boot();
    let worker = match crate::look::Worker::new() {
        Ok(worker) => worker,
        Err(error) => {
            tracing::error!(%error, "no pipe for the look worker");
            return Err(());
        }
    };
    Ok(AppState {
        exit: None,
        compositor: None,
        shm: None,
        scales: Default::default(),
        seat: None,
        layer_shell: None,
        cursor_shapes: None,
        cursor_device: None,
        pointer: None,
        pointer_on: None,
        cursor_moved: false,
        cursor_hidden: None,
        globals_known: false,
        pending_outputs: Vec::new(),
        screens: Vec::new(),
        xkb_ctx: xkb::Context::new(xkb::CONTEXT_NO_FLAGS),
        xkb_state: None,
        layout: String::new(),
        view,
        uids,
        worker,
        shown_generation: u64::MAX,
        flow: Flow::new(settings.session.clone(), Vec::new()),
        start: settings.session.clone(),
        backend: match greetd_socket {
            Some(socket) => Backend::Greetd {
                socket,
                client: None,
            },
            None => Backend::Preview,
        },
        deadline: None,
        memory,
        style,
        system_look: look,
        clock: clock::Now::local(),
        transition: Transition::new(transition),
        content_generation: 0,
    })
}

fn event_loop(state: &mut AppState, conn: &Connection, queue: &mut EventQueue<AppState>) -> Exit {
    let qh = queue.handle();
    let timer = clock::MinuteTimer::new()
        .inspect_err(|error| tracing::warn!("no clock timer: {error}"))
        .ok();
    loop {
        wayland::render_dirty(state, conn, &qh);
        if let Some(exit) = state.exit {
            return exit;
        }
        if conn.flush().is_err() {
            return Exit::Compositor;
        }
        let Some(read_guard) = queue.prepare_read() else {
            if queue.dispatch_pending(state).is_err() {
                return Exit::Compositor;
            }
            continue;
        };
        let greetd_fd = match &state.backend {
            Backend::Greetd {
                client: Some(client),
                ..
            } => client.fd(),
            _ => -1,
        };
        let mut fds = [
            pollfd(read_guard.connection_fd().as_raw_fd()),
            // A negative fd is ignored by poll.
            pollfd(greetd_fd),
            pollfd(timer.as_ref().map_or(-1, |t| t.fd())),
            pollfd(state.worker.fd()),
        ];
        let timeout = state.deadline.map_or(-1, |deadline| {
            let left = deadline.saturating_duration_since(Instant::now());
            left.as_millis().min(i32::MAX as u128) as i32
        });
        // SAFETY: valid pollfds on the stack.
        let ready = unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as libc::nfds_t, timeout) };
        if ready < 0 && std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted {
            tracing::error!("poll: {}", std::io::Error::last_os_error());
            return Exit::Failed;
        }
        if fds[0].revents & libc::POLLIN != 0 {
            match read_guard.read() {
                Ok(_) => {}
                Err(wayland_client::backend::WaylandError::Io(e))
                    if e.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(error) => {
                    tracing::error!("Wayland socket: {error}");
                    return Exit::Compositor;
                }
            }
        } else {
            drop(read_guard);
            if fds[0].revents & (libc::POLLHUP | libc::POLLERR) != 0 {
                tracing::error!("compositor hung up");
                return Exit::Compositor;
            }
        }
        if let Err(error) = queue.dispatch_pending(state) {
            tracing::error!("dispatch: {error}");
            return Exit::Compositor;
        }
        if fds[1].revents & (libc::POLLIN | libc::POLLHUP | libc::POLLERR) != 0 {
            control::greetd_ready(state);
        }
        control::check_deadline(state, Instant::now());
        if fds[3].revents & libc::POLLIN != 0 {
            if let Some(ready) = state.worker.take() {
                wayland::apply_look(state, ready);
            }
        }
        if let Some(timer) = timer
            .as_ref()
            .filter(|_| fds[2].revents & libc::POLLIN != 0)
        {
            timer.drain();
            state.clock = clock::Now::local();
            state.content_changed();
        }
    }
}

fn pollfd(fd: i32) -> libc::pollfd {
    libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    }
}

/// End the greeter's own niri, so greetd can start the session (greetd
/// waits for the greeter command, which is that niri, to exit).
///
/// Asked to quit, niri switches the screens off and then puts back what was
/// on them before it: three seconds of black with NVIDIA, for nothing, as
/// the session takes the screens next. It holds nothing worth saving, so it
/// is ended on the spot; the kernel gives the screens free.
pub fn end_compositor() {
    let path = match niwoe_niri::socket_path() {
        Ok(path) => path,
        Err(error) => return tracing::warn!(%error, "niri not ended"),
    };
    match serving(&path).and_then(kill) {
        Ok(()) => return tracing::info!("ended niri"),
        Err(error) => tracing::warn!(%error, "niri not ended, asking it to quit"),
    }
    let quit = niwoe_niri::Action::Quit {
        skip_confirmation: true,
    };
    if let Err(error) = niwoe_niri::run_action(&path, quit) {
        tracing::warn!(%error, "niri not asked to quit");
    }
}

/// The process behind a socket, from the kernel.
fn serving(path: &std::path::Path) -> std::io::Result<libc::pid_t> {
    let socket = std::os::unix::net::UnixStream::connect(path)?;
    let mut peer = libc::ucred {
        pid: 0,
        uid: 0,
        gid: 0,
    };
    let mut size = std::mem::size_of_val(&peer) as libc::socklen_t;
    // SAFETY: `peer` and `size` are valid for writing, and `size` tells how
    // large `peer` is.
    let result = unsafe {
        libc::getsockopt(
            socket.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            (&raw mut peer).cast(),
            &mut size,
        )
    };
    if result != 0 {
        return Err(std::io::Error::last_os_error());
    }
    // 0 and below would mean whole groups of processes
    if peer.pid <= 1 {
        return Err(std::io::Error::other("no process behind the socket"));
    }
    Ok(peer.pid)
}

fn kill(pid: libc::pid_t) -> std::io::Result<()> {
    // SAFETY: a plain system call.
    if unsafe { libc::kill(pid, libc::SIGKILL) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_process_behind_a_socket_is_found() {
        let path = std::env::temp_dir().join(format!("niwoe-serving-{}", std::process::id()));
        let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
        let found = super::serving(&path);
        drop(listener);
        let gone = super::serving(&path);
        std::fs::remove_file(&path).unwrap();
        assert_eq!(found.unwrap() as u32, std::process::id());
        assert!(gone.is_err());
    }
}

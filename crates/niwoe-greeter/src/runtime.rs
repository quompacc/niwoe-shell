//! The login's main loop: Wayland, greetd's socket and the minute timer
//! in one `poll`. It sleeps until one of them has something, or until
//! greetd's answer is overdue; it draws nothing while nothing changes.

use std::os::fd::AsRawFd;
use std::time::Instant;

use wayland_client::{Connection, EventQueue};
use xkbcommon::xkb;

use crate::config::{Look, Settings};
use crate::flow::Flow;
use crate::picture::Marks;
use crate::transition::Transition;
use crate::users::{self, Memory};
use crate::view::View;
use crate::wayland::{self, AppState, Backend, Exit};
use crate::{control, NO_COMPOSITOR};
use niwoe_scene::{backdrop, clock, Style};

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
    let mut state = new_state(settings, greetd_socket);
    conn.display().get_registry(&qh, ());
    if let Err(error) = queue.roundtrip(&mut state) {
        tracing::error!("compositor gone: {error}");
        return NO_COMPOSITOR;
    }
    if state.layer_shell.is_none() || state.compositor.is_none() || state.shm.is_none() {
        tracing::error!("the compositor lacks wl_compositor, wl_shm or zwlr_layer_shell_v1");
        return NO_COMPOSITOR;
    }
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

fn new_state(settings: &Settings, greetd_socket: Option<std::path::PathBuf>) -> AppState {
    let look = Look::load(&settings.config);
    let style = Style::load(&look.theme);
    let users = users::read();
    let memory = if settings.preview {
        Memory::at(None)
    } else {
        Memory::system()
    };
    let last = memory.recall(&users);
    if users.is_empty() {
        tracing::error!("no user to log in found in /etc/passwd");
    }
    AppState {
        exit: None,
        compositor: None,
        shm: None,
        seat: None,
        layer_shell: None,
        cursor_shapes: None,
        cursor_device: None,
        pointer: None,
        pointer_on: None,
        pending_outputs: Vec::new(),
        screens: Vec::new(),
        xkb_ctx: xkb::Context::new(xkb::CONTEXT_NO_FLAGS),
        xkb_state: None,
        layout: String::new(),
        view: View::new(users, last.as_deref()),
        flow: Flow::new(settings.session.clone(), Vec::new()),
        backend: match greetd_socket {
            Some(socket) => Backend::Greetd {
                socket,
                client: None,
            },
            None => Backend::Preview,
        },
        deadline: None,
        memory,
        marks: Marks::new(&style),
        style,
        source: backdrop::Source {
            path: look.wallpaper,
            mode: look.mode,
            theme_name: look.theme,
            ..backdrop::Source::default()
        },
        clock: clock::Now::local(),
        transition: Transition::new(settings.transition),
        content_generation: 0,
    }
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
pub fn quit_compositor() {
    let result = niwoe_niri::socket_path().and_then(|path| {
        niwoe_niri::run_action(
            &path,
            niwoe_niri::Action::Quit {
                skip_confirmation: true,
            },
        )
    });
    match result {
        Ok(()) => tracing::info!("asked niri to quit"),
        Err(error) => tracing::warn!(%error, "niri not asked to quit"),
    }
}

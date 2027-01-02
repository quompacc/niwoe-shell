//! The shell's own control socket for `niwoe-ctl`.
//!
//! niri key bindings start `niwoe-ctl`, which writes one command line to
//! `$XDG_RUNTIME_DIR/niwoe/shell.sock`. The listener sits in the calloop
//! event loop, so nothing wakes up until a command arrives.

use niwoe_i18n::t;
use std::fs::File;
use std::io::{Read, Write};
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::time::{Duration, Instant};

use niwoe_ctl::{Command, LaunchTarget, VolumeChange};
use smithay_client_toolkit::reexports::calloop::{
    generic::Generic, EventLoop, Interest, Mode, PostAction,
};

use crate::default_apps::DefaultAppCategory;
use crate::wayland::NiwoeShell;

/// Bind the socket and serve it from the event loop. Without a runtime dir,
/// or while another shell holds the socket, the shell runs without it.
pub(crate) fn insert_source(
    event_loop: &mut EventLoop<'_, NiwoeShell>,
    qh: wayland_client::QueueHandle<NiwoeShell>,
) {
    let Some((listener, lock)) = bind() else {
        return;
    };
    let source = Generic::new(listener, Interest::READ, Mode::Level);
    let inserted = event_loop
        .handle()
        .insert_source(source, move |_, listener, shell| {
            // Held as long as the socket is served.
            let _held = &lock;
            loop {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let result =
                            read_command(&mut stream).and_then(|c| shell.run_control(&qh, c));
                        if let Err(error) = &result {
                            tracing::warn!("niwoe-ctl command failed: {error}");
                        }
                        let _ = stream.write_all(niwoe_ctl::reply_line(&result).as_bytes());
                        crate::redraw_after_ipc(shell, &qh);
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                    Err(e) => {
                        tracing::warn!("control socket accept failed: {e}");
                        break;
                    }
                }
            }
            Ok(PostAction::Continue)
        });
    if let Err(error) = inserted {
        tracing::warn!("control socket not added to the event loop: {error}");
    }
}

/// Take `shell.sock.lock` next to the socket: only its holder may replace
/// a socket file, so two shells starting at once cannot unlink each
/// other's live socket. The kernel releases the lock when a shell dies.
fn lock_socket(dir: &Path) -> std::io::Result<Option<File>> {
    niwoe_sys::single_instance::try_lock(&dir.join("shell.sock.lock"))
}

fn bind() -> Option<(UnixListener, File)> {
    let Some(path) = niwoe_ctl::socket_path() else {
        tracing::warn!("XDG_RUNTIME_DIR unset; running without the control socket");
        return None;
    };
    let dir = path.parent()?;
    if let Err(error) = std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)
    {
        tracing::warn!("control socket directory {}: {error}", dir.display());
        return None;
    }
    let lock = match lock_socket(dir) {
        Ok(Some(lock)) => lock,
        Ok(None) => {
            tracing::warn!(
                "another shell serves {}; not taking it over",
                path.display()
            );
            return None;
        }
        Err(error) => {
            tracing::warn!("control socket lock in {}: {error}", dir.display());
            return None;
        }
    };
    if path.exists() {
        if UnixStream::connect(&path).is_ok() {
            tracing::warn!(
                "another shell serves {}; not taking it over",
                path.display()
            );
            return None;
        }
        // Left over from a shell that did not exit cleanly.
        let _ = std::fs::remove_file(&path);
    }
    let listener = match UnixListener::bind(&path) {
        Ok(listener) => listener,
        Err(error) => {
            tracing::warn!("control socket {}: {error}", path.display());
            return None;
        }
    };
    let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    if let Err(error) = listener.set_nonblocking(true) {
        tracing::warn!("control socket stays blocking: {error}");
        return None;
    }
    tracing::info!("control socket ready at {}", path.display());
    Some((listener, lock))
}

/// Longest a client may take for its whole command line. The event loop
/// waits for it, so a client that trickles bytes is dropped in time.
const READ_DEADLINE: Duration = Duration::from_millis(250);

/// Read one line within [`READ_DEADLINE`] in total.
fn read_command(stream: &mut UnixStream) -> Result<Command, String> {
    stream.set_nonblocking(false).map_err(|e| e.to_string())?;
    let deadline = Instant::now() + READ_DEADLINE;
    let mut buffer = [0u8; niwoe_ctl::MAX_LINE];
    let mut used = 0;
    while used < buffer.len() && !buffer[..used].contains(&b'\n') {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(t!("The command did not arrive in time").into());
        }
        stream
            .set_read_timeout(Some(left))
            .map_err(|e| e.to_string())?;
        match stream.read(&mut buffer[used..]) {
            Ok(0) => break,
            Ok(n) => used += n,
            Err(e) => return Err(t!("The command is not readable: {error}", error = e)),
        }
    }
    let line = std::str::from_utf8(&buffer[..used]).map_err(|_| t!("The command is not UTF-8"))?;
    let line = line
        .split_once('\n')
        .map(|(line, _)| line)
        .ok_or(t!("The command is too long or has no line end"))?;
    Command::parse(line.split_whitespace())
}

impl NiwoeShell {
    pub(crate) fn run_control(
        &mut self,
        qh: &wayland_client::QueueHandle<NiwoeShell>,
        command: Command,
    ) -> Result<(), String> {
        match command {
            // The Hub begins with the search.
            Command::HubToggle | Command::SearchToggle => self.toggle_launcher(),
            Command::ClipboardToggle => self.toggle_clipboard(qh),
            Command::QuickSettingsToggle => self.toggle_status_menu(qh, false),
            Command::SettingsOpen => self.open_settings_category(qh, self.settings.category),
            // The side panel has both.
            Command::NotificationsToggle => self.toggle_status_menu(qh, false),
            Command::Volume(change) => self.change_volume(change)?,
            Command::BrightnessIs(percent) => self.brightness_changed(qh, percent),
            Command::Lock => {
                if !self.lock_session() {
                    return Err(t!("niwoe-lock could not be started").into());
                }
            }
            // Without a taskbar niri would not show where it went.
            Command::WindowMinimize
                if !crate::bar_place::compact() && !crate::session_env::on_niwoe() => {}
            Command::WindowMinimize => self.minimize_focused(),
            Command::Launch(target) => self.launch_default_app(
                qh,
                match target {
                    LaunchTarget::Terminal => None,
                    LaunchTarget::Browser => Some(DefaultAppCategory::WebBrowser),
                    LaunchTarget::Files => Some(DefaultAppCategory::FileManager),
                },
            ),
            Command::Screenshot(what) => self.screenshot(what)?,
            // The file manager's "Als Hintergrundbild einstellen".
            Command::WallpaperReload => {
                let config = niwoe_config::NiwoeConfig::load();
                if let Some(w) = config.wallpaper_override() {
                    self.apply_wallpaper(qh, w.path, w.mode);
                }
            }
            Command::StoreOpen => self.open_store(qh, self.store.section),
            // From the file dialog's "Öffnen mit" (another process).
            Command::StoreSearch(query) => {
                self.open_store(qh, crate::store::Section::Discover);
                self.store.query = query;
                self.draw_store(qh, crate::wayland::RepaintReason::Ipc);
            }
            Command::StoreProgram(package) => {
                self.open_store(qh, crate::store::Section::Discover);
                self.open_store_program(qh, &package);
            }
        }
        Ok(())
    }

    fn change_volume(&mut self, change: VolumeChange) -> Result<(), String> {
        let current = crate::audio::AudioSnapshot::poll()
            .default_output
            .ok_or(t!("No audio output"))?
            .volume_percent
            .unwrap_or(50);
        match change {
            VolumeChange::Up(step) => crate::audio::set_volume(
                crate::audio::Flow::Out,
                current.saturating_add(step).min(100),
            ),
            VolumeChange::Down(step) => {
                crate::audio::set_volume(crate::audio::Flow::Out, current.saturating_sub(step))
            }
            VolumeChange::Mute => crate::audio::toggle_mute(crate::audio::Flow::Out),
        }
        self.audio.snapshot = crate::audio::AudioSnapshot::poll();
        self.audio.osd_pending = true;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair() -> (UnixStream, UnixStream) {
        UnixStream::pair().unwrap()
    }

    #[test]
    fn a_command_line_is_read_and_parsed() {
        let (mut client, mut server) = pair();
        client.write_all(b"volume -10\n").unwrap();
        assert_eq!(
            read_command(&mut server),
            Ok(Command::Volume(VolumeChange::Down(10)))
        );
    }

    #[test]
    fn an_endless_line_is_refused() {
        let (mut client, mut server) = pair();
        client.write_all(&[b'a'; niwoe_ctl::MAX_LINE]).unwrap();
        assert!(read_command(&mut server).is_err());
    }

    #[test]
    fn a_trickling_client_is_cut_off_at_the_total_deadline() {
        let (mut client, mut server) = pair();
        let writer = std::thread::spawn(move || {
            for _ in 0..20 {
                if client.write_all(b"v").is_err() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        });
        let started = Instant::now();
        assert!(read_command(&mut server).is_err());
        assert!(started.elapsed() < READ_DEADLINE * 2);
        drop(server);
        writer.join().unwrap();
    }

    #[test]
    fn only_one_shell_holds_the_socket_lock() {
        let dir = std::env::temp_dir().join(format!("niwoe-ctl-lock-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let first = lock_socket(&dir).unwrap().expect("first shell");
        assert!(lock_socket(&dir).unwrap().is_none());
        drop(first);
        assert!(lock_socket(&dir).unwrap().is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_silent_client_times_out() {
        let (_client, mut server) = pair();
        assert!(read_command(&mut server).is_err());
    }
}

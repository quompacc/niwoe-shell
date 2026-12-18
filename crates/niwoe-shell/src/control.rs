//! The shell's own control socket for `niwoe-ctl`.
//!
//! niri key bindings start `niwoe-ctl`, which writes one command line to
//! `$XDG_RUNTIME_DIR/niwoe/shell.sock`. The listener sits in the calloop
//! event loop, so nothing wakes up until a command arrives.

use std::io::{Read, Write};
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::time::Duration;

use niwoe_ctl::{Command, LaunchTarget, VolumeChange};
use smithay_client_toolkit::reexports::calloop::{
    generic::Generic, EventLoop, Interest, Mode, PostAction,
};

use crate::default_apps::DefaultAppCategory;
use crate::wayland::{CommitReason, NiwoeShell};

/// Bind the socket and serve it from the event loop. Without a runtime dir,
/// or while another shell holds the socket, the shell runs without it.
pub(crate) fn insert_source(
    event_loop: &mut EventLoop<'_, NiwoeShell>,
    qh: wayland_client::QueueHandle<NiwoeShell>,
) {
    let Some(listener) = bind() else {
        return;
    };
    let source = Generic::new(listener, Interest::READ, Mode::Level);
    let inserted = event_loop
        .handle()
        .insert_source(source, move |_, listener, shell| {
            loop {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let result = read_command(&mut stream).and_then(|c| shell.run_control(c));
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

fn bind() -> Option<UnixListener> {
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
    Some(listener)
}

/// Read one line; a client that stalls is dropped after a short wait.
fn read_command(stream: &mut UnixStream) -> Result<Command, String> {
    stream.set_nonblocking(false).map_err(|e| e.to_string())?;
    stream
        .set_read_timeout(Some(Duration::from_millis(200)))
        .map_err(|e| e.to_string())?;
    let mut buffer = [0u8; niwoe_ctl::MAX_LINE];
    let mut used = 0;
    while used < buffer.len() && !buffer[..used].contains(&b'\n') {
        match stream.read(&mut buffer[used..]) {
            Ok(0) => break,
            Ok(n) => used += n,
            Err(e) => return Err(format!("Befehl nicht lesbar: {e}")),
        }
    }
    let line = std::str::from_utf8(&buffer[..used]).map_err(|_| "Befehl ist kein UTF-8")?;
    let line = line
        .split_once('\n')
        .map(|(line, _)| line)
        .ok_or("Befehl zu lang oder ohne Zeilenende")?;
    Command::parse(line.split_whitespace())
}

impl NiwoeShell {
    pub(crate) fn run_control(&mut self, command: Command) -> Result<(), String> {
        match command {
            Command::HubToggle => self.toggle_launcher(),
            Command::QuickSettingsToggle => self.toggle_network_popup(CommitReason::Input),
            Command::SettingsOpen => self.open_system_settings_from_ipc(),
            Command::Volume(change) => self.change_volume(change)?,
            Command::Lock => {
                if !self.lock_session() {
                    return Err("niwoe-lock konnte nicht gestartet werden".into());
                }
            }
            Command::Launch(target) => self.launch_default_app(match target {
                LaunchTarget::Terminal => None,
                LaunchTarget::Browser => Some(DefaultAppCategory::WebBrowser),
                LaunchTarget::Files => Some(DefaultAppCategory::FileManager),
            }),
        }
        Ok(())
    }

    fn change_volume(&mut self, change: VolumeChange) -> Result<(), String> {
        let current = crate::audio::AudioSnapshot::poll()
            .default_output
            .ok_or("Kein Audioausgang")?
            .volume_percent
            .unwrap_or(50);
        match change {
            VolumeChange::Up(step) => {
                crate::audio::set_default_sink_volume(current.saturating_add(step).min(100))
            }
            VolumeChange::Down(step) => {
                crate::audio::set_default_sink_volume(current.saturating_sub(step))
            }
            VolumeChange::Mute => crate::audio::toggle_default_sink_mute(),
        }
        self.audio_snapshot = crate::audio::AudioSnapshot::poll();
        self.volume_osd_pending = true;
        self.audio_dirty = self.audio_popup_open;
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
    fn a_silent_client_times_out() {
        let (_client, mut server) = pair();
        assert!(read_command(&mut server).is_err());
    }
}

//! What happens around the window: NIWOE's settings change (inotify), the
//! computer goes to sleep (logind).

use std::os::fd::AsFd;

use niwoe_client::dialog::{block_on, next};
use niwoe_sys::inotify::{self, Change, Followed};
use smithay_client_toolkit::reexports::calloop::channel::Sender;
use smithay_client_toolkit::reexports::calloop::generic::Generic;
use smithay_client_toolkit::reexports::calloop::{Interest, LoopHandle, Mode, PostAction};
use zbus::{MatchRule, MessageStream};

use super::{in_thread, Got, Ui};

/// `None` when the user has no watches left: the look then stays.
pub fn settings(handle: &LoopHandle<'static, Ui>) -> Option<Followed> {
    let made = || -> Result<Followed, String> {
        let followed = Followed::new(Some(&niwoe_config::config_directory()));
        let followed = followed.map_err(|e| e.to_string())?;
        let fd = followed.events().map_err(|e| e.to_string())?;
        let source = Generic::new(fd, Interest::READ, Mode::Level);
        let inserted = handle.insert_source(source, |_, fd, ui| {
            let mut changed = false;
            inotify::each(fd.as_fd(), |event| {
                let change = ui.watch.as_mut().and_then(|w| w.change(event));
                changed |= change == Some(Change::Settings);
            });
            if changed {
                ui.restyle();
            }
            Ok(PostAction::Continue)
        });
        inserted.map_err(|e| e.to_string())?;
        Ok(followed)
    };
    made().inspect_err(|e| tracing::warn!("inotify: {e}")).ok()
}

/// Lock whenever the computer goes to sleep.
pub fn sleep(got: Sender<Got>) {
    in_thread("sleep", move || {
        let listened = block_on(async move {
            let bus = zbus::Connection::system().await?;
            let rule = MatchRule::builder()
                .msg_type(zbus::message::Type::Signal)
                .sender("org.freedesktop.login1")?
                .interface("org.freedesktop.login1.Manager")?
                .member("PrepareForSleep")?
                .build();
            let mut signals = MessageStream::for_match_rule(rule, &bus, Some(4)).await?;
            // Before it, and when it is awake again: both lock.
            while let Some(signal) = next(&mut signals).await {
                signal?;
                if got.send(Got::Sleep).is_err() {
                    break;
                }
            }
            Ok(())
        });
        if let Err(e) = listened {
            tracing::warn!("not locked before sleep: {e}");
        }
    });
}

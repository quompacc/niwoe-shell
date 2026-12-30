//! The clipboard. What is copied is marked as a secret, so NIWOE's history
//! and others that know the mark do not keep it, and it is taken back
//! after a while. Reading and writing go through pipes in short threads: a
//! program that hangs never stops the window.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use niwoe_client::clip::{hand, receive_text, TEXTS};
use smithay_client_toolkit::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay_client_toolkit::reexports::calloop::RegistrationToken;
use wayland_client::protocol::{
    wl_data_device::WlDataDevice,
    wl_data_offer::WlDataOffer,
    wl_data_source::{self, WlDataSource},
};
use wayland_client::{Connection, Dispatch, QueueHandle};
use zeroize::Zeroizing;

use super::{Got, Ui};

/// What was copied can be pasted for so long.
pub const KEPT: Duration = Duration::from_secs(20);
const MAX_BYTES: usize = 4096;
/// Clipboard histories do not keep what has this type with "secret" in it
/// (KeePassXC, KDE; NIWOE's in `niwoe-shell`).
const HINT: &str = "x-kde-passwordManagerHint";

/// Text that is wiped after it was handed over.
struct Secreted(Zeroizing<String>);

impl AsRef<[u8]> for Secreted {
    fn as_ref(&self) -> &[u8] {
        self.0.as_bytes()
    }
}

/// What a source hands out, until it is taken back.
pub type Secret = Arc<Mutex<Option<Zeroizing<String>>>>;

#[derive(Default)]
pub struct Clipboard {
    pub device: Option<WlDataDevice>,
    offer: Option<WlDataOffer>,
    own: Option<(WlDataSource, Secret)>,
    ends: Option<RegistrationToken>,
}

fn empty(secret: &Secret) {
    let mut held = secret.lock().unwrap_or_else(|e| e.into_inner());
    *held = None;
}

impl Ui {
    pub(super) fn ask_clipboard(&self) {
        let got = self.got.clone();
        receive_text(
            self.clipboard.offer.as_ref(),
            &TEXTS,
            MAX_BYTES,
            move |bytes| {
                let bytes = Zeroizing::new(bytes);
                if let Ok(text) = std::str::from_utf8(&bytes) {
                    let _ = got.send(Got::Pasted(Zeroizing::new(text.to_owned())));
                }
            },
        );
        self.wl.flush();
    }

    pub(super) fn copy(&mut self, text: Zeroizing<String>) {
        self.take_back();
        let (Some(data), Some(device)) = (&self.wl.data, &self.clipboard.device) else {
            return;
        };
        let secret: Secret = Arc::new(Mutex::new(Some(text)));
        let source = data.create_data_source(&self.wl.qh, Arc::clone(&secret));
        for mime in TEXTS.into_iter().chain([HINT]) {
            source.offer(mime.to_owned());
        }
        device.set_selection(Some(&source), self.serial);
        self.wl.flush();
        self.clipboard.own = Some((source, secret));
        let timer = Timer::from_duration(KEPT);
        let ends = self.handle.insert_source(timer, |_, _, ui| {
            ui.clipboard.ends = None;
            ui.take_back();
            TimeoutAction::Drop
        });
        self.clipboard.ends = ends.ok();
    }

    /// Empty the clipboard, if what is in it is ours. The compositor may
    /// refuse that while another window has the keyboard; then it finds
    /// nothing here any more.
    pub(super) fn take_back(&mut self) {
        if let Some(ends) = self.clipboard.ends.take() {
            self.handle.remove(ends);
        }
        if let Some((source, secret)) = self.clipboard.own.take() {
            empty(&secret);
            if let Some(device) = &self.clipboard.device {
                device.set_selection(None, self.serial);
            }
            source.destroy();
            self.wl.flush();
        }
    }
}

impl niwoe_client::clip::Pastes for Ui {
    fn offer(&mut self) -> &mut Option<WlDataOffer> {
        &mut self.clipboard.offer
    }
}

niwoe_client::pastes!(Ui);

impl Dispatch<WlDataSource, Secret> for Ui {
    fn event(
        state: &mut Self,
        source: &WlDataSource,
        event: wl_data_source::Event,
        secret: &Secret,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_data_source::Event::Send { mime_type, fd } => {
                let held = secret.lock().unwrap_or_else(|e| e.into_inner());
                let text = match mime_type == HINT {
                    true => Some(Zeroizing::new("secret".to_owned())),
                    false => held.clone(),
                };
                drop(held);
                hand(fd, Secreted(text.unwrap_or_default()));
            }
            wl_data_source::Event::Cancelled => {
                // Something else is in the clipboard now.
                empty(secret);
                let ours = |own: &mut (WlDataSource, Secret)| own.0 == *source;
                if state.clipboard.own.take_if(ours).is_some() {
                    if let Some(ends) = state.clipboard.ends.take() {
                        state.handle.remove(ends);
                    }
                }
                source.destroy();
            }
            _ => {}
        }
    }
}

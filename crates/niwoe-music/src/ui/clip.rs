//! The clipboard of the text fields. Reading and writing go through pipes
//! in short threads: a program that hangs never stops the window.

use std::sync::Arc;

use niwoe_client::clip::{hand, receive_text, TEXTS};
use smithay_client_toolkit::reexports::calloop::channel::Sender;
use wayland_client::protocol::{
    wl_data_device::WlDataDevice,
    wl_data_offer::WlDataOffer,
    wl_data_source::{self, WlDataSource},
};
use wayland_client::{Connection, Dispatch, QueueHandle};

use super::Ui;

const MAX_BYTES: usize = 64 * 1024;

pub struct Clipboard {
    pub device: Option<WlDataDevice>,
    offer: Option<WlDataOffer>,
    /// Of the last key: the compositor asks for it when something is copied.
    pub serial: u32,
    pub texts: Sender<String>,
}

impl Clipboard {
    pub fn new(texts: Sender<String>) -> Clipboard {
        Clipboard {
            device: None,
            offer: None,
            serial: 0,
            texts,
        }
    }
}

impl Ui {
    pub(super) fn ask_clipboard(&self) {
        let texts = self.clipboard.texts.clone();
        receive_text(
            self.clipboard.offer.as_ref(),
            &TEXTS,
            MAX_BYTES,
            move |bytes| {
                if let Ok(text) = String::from_utf8(bytes) {
                    let _ = texts.send(text);
                }
            },
        );
        self.wl.flush();
    }

    pub(super) fn copy(&self, text: String) {
        let (Some(data), Some(device)) = (&self.wl.data, &self.clipboard.device) else {
            return;
        };
        let source = data.create_data_source(&self.wl.qh, Arc::<str>::from(text));
        for mime in TEXTS {
            source.offer(mime.to_owned());
        }
        device.set_selection(Some(&source), self.clipboard.serial);
        self.wl.flush();
    }
}

impl niwoe_client::clip::Pastes for Ui {
    fn offer(&mut self) -> &mut Option<WlDataOffer> {
        &mut self.clipboard.offer
    }
}

niwoe_client::pastes!(Ui);

impl Dispatch<WlDataSource, Arc<str>> for Ui {
    fn event(
        _: &mut Self,
        source: &WlDataSource,
        event: wl_data_source::Event,
        text: &Arc<str>,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_data_source::Event::Send { fd, .. } => {
                hand(fd, text.to_string());
            }
            wl_data_source::Event::Cancelled => source.destroy(),
            _ => {}
        }
    }
}

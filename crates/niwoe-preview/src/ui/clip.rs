//! The clipboard, for text. Reading and writing go through pipes in short
//! threads: a program that hangs never stops the window.

use std::sync::Arc;

use niwoe_client::clip::{hand, receive_text, TEXTS};
use wayland_client::protocol::wl_data_source::{self, WlDataSource};
use wayland_client::{Connection, Dispatch, QueueHandle};

use super::{Got, Ui};

const MAX_BYTES: usize = 32 << 20;
/// What a source hands out.
type Wares = Arc<Vec<u8>>;

impl Ui {
    pub(super) fn ask_clipboard(&self) {
        let got = self.got.clone();
        receive_text(self.wl.offer.as_ref(), &TEXTS, MAX_BYTES, move |bytes| {
            let text = String::from_utf8_lossy(&bytes).into_owned();
            let _ = got.send(Got::Pasted(text));
        });
        self.wl.flush();
    }

    pub(super) fn copy(&mut self, text: String) {
        let (Some(data), Some(device)) = (&self.wl.data, &self.wl.clipboard) else {
            return;
        };
        let source = data.create_data_source(&self.wl.qh, Arc::new(text.into_bytes()));
        for mime in TEXTS {
            source.offer(mime.to_owned());
        }
        device.set_selection(Some(&source), self.serial);
        self.wl.flush();
    }
}

niwoe_client::pastes!(Ui);

impl Dispatch<WlDataSource, Wares> for Ui {
    fn event(
        _: &mut Self,
        source: &WlDataSource,
        event: wl_data_source::Event,
        wares: &Wares,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_data_source::Event::Send { fd, .. } => {
                hand(fd, wares.to_vec());
            }
            wl_data_source::Event::Cancelled => source.destroy(),
            _ => {}
        }
    }
}

//! Pasting into the fields. What comes may be a password: it is wiped.

use niwoe_client::clip::{receive_text, TEXTS};
use zeroize::Zeroizing;

use super::{Got, Ui};

const MAX_BYTES: usize = 4096;

impl Ui {
    pub(super) fn ask_clipboard(&self) {
        let got = self.got.clone();
        let offer = self.wl.offer.as_ref();
        receive_text(offer, &TEXTS, MAX_BYTES, move |bytes| {
            let bytes = Zeroizing::new(bytes);
            if let Ok(text) = std::str::from_utf8(&bytes) {
                let _ = got.send(Got::Pasted(Zeroizing::new(text.to_owned())));
            }
        });
        self.wl.flush();
    }
}

niwoe_client::pastes!(Ui);

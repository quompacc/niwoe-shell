//! Pasting into the fields. What comes may be a password: it is wiped.

use niwoe_client::clip::{receive_text, TEXTS};
use zeroize::Zeroizing;

use super::{Got, Ui};

const MAX_BYTES: usize = 4096;
/// Into a mail.
const MAX_TEXT: usize = 1 << 20;

impl Ui {
    pub(super) fn ask_clipboard(&self) {
        let got = self.got.clone();
        let offer = self.wl.offer.as_ref();
        let most = match self.app.desk.writing.is_some() {
            true => MAX_TEXT,
            false => MAX_BYTES,
        };
        receive_text(offer, &TEXTS, most, move |bytes| {
            let bytes = Zeroizing::new(bytes);
            if let Ok(text) = std::str::from_utf8(&bytes) {
                let _ = got.send(Got::Pasted(Zeroizing::new(text.to_owned())));
            }
        });
        self.wl.flush();
    }
}

niwoe_client::pastes!(Ui);
niwoe_client::copies!(Ui);

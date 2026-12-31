//! niwoe-mail – NIWOE's mail program. One process, as the user, without
//! any privilege. Docs: `docs/mail.md`.

mod ui;

fn main() {
    niwoe_client::choose::if_asked();
    // Nothing of a mail or a server's answer is ever logged.
    niwoe_client::start::log("mail.log");
    niwoe_sys::panic_log::install_silent("niwoe-mail", "mail-panic.log");
    let failed = |e: String| {
        tracing::error!("{e}");
        eprintln!("niwoe-mail: {e}");
        std::process::exit(1);
    };
    if let Err(e) = niwoe_sys::limits::keep_to_itself() {
        failed(format!("memory is not protected: {e}"));
    }
    let words = std::env::args().skip(1).collect();
    if let Err(e) = ui::run(words) {
        failed(e);
    }
}

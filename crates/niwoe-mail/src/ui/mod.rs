//! The window and its event loop. The network is asked on threads.

mod app;
mod clip;
mod place;
#[cfg(test)]
mod preview;
mod render;
mod setup;
#[cfg(test)]
mod tests;

use niwoe_client::keyboard::Keyboard;
use niwoe_client::look::Look;
use niwoe_client::pane::{Kind, Pane};
use niwoe_client::program::{self, channel_to, Other, Parts, Program, Scroll};
use niwoe_client::start::in_thread;
use niwoe_client::wl::Wl;
use niwoe_i18n::t;
use niwoe_mail::accounts::{Account, Accounts};
use niwoe_mail::address::Address;
use niwoe_mail::net::{self, Trouble};
use niwoe_mail::server::{self, Setup};
use niwoe_mail::{find, secret};
use niwoe_scene::keys::Key;
use smithay_client_toolkit::reexports::calloop::channel::Sender;
use smithay_client_toolkit::reexports::calloop::{EventLoop, LoopHandle};
use zeroize::Zeroizing;

use app::{Action, App, M};

const APP_ID: &str = "org.niwoe.Mail";
const WINDOW: Kind = Kind {
    app_id: APP_ID,
    memory: c"niwoe-mail",
    size: (M.width, M.height),
    min: (M.min_width, M.min_height),
    glass: true,
};

/// Answers of the threads. A number says which question it is for: the
/// user may have gone back meanwhile.
enum Got {
    Pasted(Zeroizing<String>),
    Found(u32, Option<Setup>),
    /// Logging in at this server now.
    At(u32, server::Kind),
    Tried(u32, Result<Account, NotAdded>),
}

enum NotAdded {
    Server(server::Kind, Trouble),
    /// The keyring did not take the password.
    Keyring,
}

struct Ui {
    running: bool,
    handle: LoopHandle<'static, Ui>,
    wl: Wl<Ui>,
    window: Pane,
    app: App,
    keyboard: Keyboard,
    got: Sender<Got>,
    pointer: (f64, f64),
    /// The last press of a button or key.
    serial: u32,
    /// The question that is waited for.
    asked: u32,
}

pub fn run() -> Result<(), String> {
    let look = Look::load();
    let mut event_loop: EventLoop<'static, Ui> = EventLoop::try_new().map_err(|e| e.to_string())?;
    let handle = event_loop.handle();
    let got = channel_to(&handle, Ui::got)?;
    let accounts = Accounts::load();
    if let Err(e) = &accounts {
        tracing::warn!("mail.toml: {e}");
    }
    let (wl, queue) = Wl::connect()?;
    let mut ui = Ui {
        running: true,
        window: Pane::open(&wl, WINDOW, &look),
        wl,
        app: App::new(accounts),
        keyboard: Keyboard::default(),
        got,
        pointer: (0.0, 0.0),
        serial: 0,
        asked: 0,
        handle,
    };
    ui.window.set_title(t!("Mail"));
    program::run(&mut ui, queue, &mut event_loop)
}

/// Log in, and only when both servers agree keep the password.
fn add(
    id: u32,
    setup: Setup,
    address: &Address,
    password: &str,
    at: impl FnMut(server::Kind),
) -> Result<Account, NotAdded> {
    net::try_out(&setup, password, at).map_err(|(kind, why)| {
        tracing::info!("not logged in, {kind:?}: {why:?}");
        NotAdded::Server(kind, why)
    })?;
    let label = format!("NIWOE Mail: {}", address.whole());
    let password = net::as_meant(&setup, password);
    secret::keep(&id.to_string(), &label, &password).map_err(|e| {
        tracing::warn!("keyring: {e}");
        NotAdded::Keyring
    })?;
    Ok(setup::account(id, address, setup))
}

impl Ui {
    fn got(&mut self, got: Got) {
        match got {
            Got::Pasted(text) => {
                if let Some(draft) = &mut self.app.setup {
                    draft.pasted(&text);
                }
            }
            Got::Found(asked, found) if asked == self.asked => {
                if let Some(draft) = &mut self.app.setup {
                    draft.searched(found);
                }
            }
            Got::At(asked, kind) if asked == self.asked => {
                if let Some(draft) = self.app.setup.as_mut().filter(|d| d.busy()) {
                    draft.stage = setup::Stage::Trying(kind);
                }
            }
            Got::Tried(asked, tried) => self.tried(asked, tried),
            _ => return,
        }
        self.redraw();
    }

    fn tried(&mut self, asked: u32, tried: Result<Account, NotAdded>) {
        let draft = self.app.setup.as_mut();
        let waits = draft.filter(|d| d.busy() && asked == self.asked);
        match (tried, waits) {
            (Ok(account), Some(_)) => {
                let id = account.id;
                self.app.added(account);
                if let Err(e) = self.app.accounts.save() {
                    tracing::warn!("mail.toml: {e}");
                    self.app.accounts.all.pop();
                    forget(id);
                    self.app.unsaved();
                }
            }
            // Nobody wants it any more.
            (Ok(account), None) => forget(account.id),
            (Err(NotAdded::Server(kind, why)), Some(draft)) => draft.failed(kind, why),
            (Err(NotAdded::Keyring), Some(draft)) => draft.not_kept(),
            (Err(_), None) => {}
        }
    }

    fn apply(&mut self, action: Action, serial: Option<u32>) {
        match action {
            Action::None => return,
            Action::Redraw => {}
            Action::Close => self.running = false,
            Action::Move => self.window.grab(&self.wl, self.app.frame, serial),
            Action::Frame(button) => self.window.ask(self.app.frame, button),
            Action::Paste => self.ask_clipboard(),
            Action::Find(address) => {
                self.asked += 1;
                let (asked, got) = (self.asked, self.got.clone());
                in_thread("find", move || {
                    let _ = got.send(Got::Found(asked, find::find(&address)));
                });
            }
            Action::Try(setup, address) => {
                let Some(draft) = &self.app.setup else { return };
                self.asked += 1;
                let (asked, got) = (self.asked, self.got.clone());
                let password = Zeroizing::new(draft.password.to_string());
                // Never the number of one that was given up: its password
                // may still be on the way out.
                let id = self.app.accounts.next_id() + asked;
                in_thread("log in", move || {
                    let at = |kind| {
                        let _ = got.send(Got::At(asked, kind));
                    };
                    let tried = add(id, *setup, &address, &password, at);
                    let _ = got.send(Got::Tried(asked, tried));
                });
            }
            Action::Removed(id) => {
                if let Err(e) = self.app.accounts.save() {
                    tracing::warn!("mail.toml: {e}");
                }
                forget(id);
            }
        }
        self.redraw();
    }
}

fn forget(id: u32) {
    in_thread("forget", move || {
        if let Err(e) = secret::forget(&id.to_string()) {
            tracing::warn!("keyring: {e}");
        }
    });
}

impl Program for Ui {
    fn parts(&mut self) -> Parts<'_, Ui> {
        Parts {
            wl: &mut self.wl,
            pane: &mut self.window,
            keyboard: &mut self.keyboard,
            handle: &self.handle,
            buttons: &mut self.app.frame,
            serial: &mut self.serial,
        }
    }

    fn running(&self) -> bool {
        self.running
    }

    fn resized(&mut self, width: i32, height: i32) {
        self.app.resize(width, height);
    }

    fn close(&mut self) {
        self.running = false;
    }

    fn draw(&mut self) {
        let app = &self.app;
        self.window.draw(&self.wl, |on| {
            render::render(on.pixels, on.width, on.height, app, on.style, on.ground);
        });
        self.wl.flush();
    }

    fn pointer_moved(&mut self, x: f64, y: f64) {
        self.pointer = (x, y);
        if self.app.moved(x, y) {
            self.redraw();
        }
    }

    fn pointer_left(&mut self) {
        if self.app.touch.away() {
            self.redraw();
        }
    }

    fn button(&mut self, serial: u32, _: u32, pressed: bool) {
        let (x, y) = self.pointer;
        let action = match pressed {
            true => self.app.press(x, y, self.keyboard.mods()),
            false => self.app.release(x, y),
        };
        self.apply(action, Some(serial));
    }

    fn other_button(&mut self, which: Other, pressed: bool) {
        // Back is the card's way back; nothing here has a menu yet.
        if pressed && which == Other::Back && self.app.setup.is_some() {
            self.typed(Key::Escape, String::new());
        }
    }

    fn scrolled(&mut self, _: Scroll) {}

    fn typed(&mut self, key: Key, text: String) {
        // It may be a letter of a password.
        let text = Zeroizing::new(text);
        let action = self.app.key(key, self.keyboard.mods(), &text);
        self.apply(action, None);
    }
}

niwoe_client::program!(Ui);

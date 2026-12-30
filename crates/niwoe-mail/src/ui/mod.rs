//! The window and its event loop. The network is asked on threads.

mod app;
mod art;
mod clip;
mod input;
mod mails;
mod page;
mod place;
#[cfg(test)]
mod preview;
mod render;
mod render_mails;
mod setup;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_art;
#[cfg(test)]
mod tests_mails;
mod tools;

use niwoe_client::keyboard::Keyboard;
use niwoe_client::look::Look;
use niwoe_client::pane::{Kind, Pane};
use niwoe_client::program::{self, channel_to, Other, Parts, Program};
use niwoe_client::start::in_thread;
use niwoe_client::wl::Wl;
use niwoe_i18n::t;
use niwoe_mail::accounts::{Account, Accounts};
use niwoe_mail::address::Address;
use niwoe_mail::net::{self, Trouble};
use niwoe_mail::post::{News, Post};
use niwoe_mail::server::{self, Setup};
use niwoe_mail::{find, secret, web};
use niwoe_scene::keys::Key;
use smithay_client_toolkit::reexports::calloop::channel::Sender;
use smithay_client_toolkit::reexports::calloop::{EventLoop, LoopHandle};
use std::process::Command;
use wayland_protocols::wp::cursor_shape::v1::client::wp_cursor_shape_device_v1::Shape;
use zeroize::Zeroizing;

use app::{Action, App, Target, M};
use mails::Want;
use render_mails::Scratch;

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
    News(News),
    Drawn(u32, Option<web::Drawn>),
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
    /// Fetches the mail; `None` while the accounts cannot be read.
    post: Option<Post>,
    scratch: Scratch,
    keyboard: Keyboard,
    got: Sender<Got>,
    pointer: (f64, f64),
    /// The last press of a button or key.
    serial: u32,
    /// The question that is waited for.
    asked: u32,
    /// So many pictures of mails were asked for.
    drawings: u32,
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
        post: post(&accounts, &got),
        app: App::new(accounts),
        scratch: Scratch::default(),
        keyboard: Keyboard::default(),
        got,
        pointer: (0.0, 0.0),
        serial: 0,
        asked: 0,
        drawings: 0,
        handle,
    };
    ui.window.set_title(t!("Mail"));
    program::run(&mut ui, queue, &mut event_loop)
}

/// Not when the accounts cannot be read: the mail of accounts that are not
/// there is thrown away.
fn post(accounts: &Result<Accounts, String>, got: &Sender<Got>) -> Option<Post> {
    let accounts = accounts.as_ref().ok()?;
    let got = got.clone();
    let post = Post::start(move |news| {
        let _ = got.send(Got::News(news));
    });
    let post = post.map_err(|e| tracing::warn!("post: {e}")).ok()?;
    post.accounts(&accounts.all);
    Some(post)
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
            Got::News(news) => self.app.heard(news),
            Got::Drawn(turn, drawn) => self.app.mails.drew(turn, drawn),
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
                self.staff();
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
            Action::Again => self.post.iter().for_each(Post::again),
            Action::Anew => self.post.iter().for_each(Post::anew),
            Action::Removed(id) => {
                if let Err(e) = self.app.accounts.save() {
                    tracing::warn!("mail.toml: {e}");
                }
                forget(id);
                self.staff();
            }
        }
        self.redraw();
    }

    /// Pass on what the lists and the open mail need.
    fn ask(&mut self) {
        let wants = self.app.wants();
        for want in wants {
            if let Want::Open(address) = want {
                let mut command = Command::new("xdg-open");
                command.arg(address);
                self.launch(command);
                continue;
            }
            let Some(post) = &self.post else { continue };
            match want {
                Want::List(scope, count) => post.list(scope, count),
                Want::Older(scope) => post.older(scope),
                Want::Read(id) => post.read(id),
                Want::Change(id, change) => post.change(id, change),
                Want::Open(_) => {}
            }
        }
        self.picture();
    }

    /// Have the open mail drawn, if it has a design.
    fn picture(&mut self) {
        let colors = art::colors(self.window.palette());
        let Some((key, order)) = self.app.mails.picture(colors) else {
            return;
        };
        self.drawings += 1;
        let (turn, got) = (self.drawings, self.got.clone());
        let drawing = web::draw(order, move |drawn| {
            let _ = got.send(Got::Drawn(turn, drawn));
        });
        let drawing = drawing.inspect_err(|e| tracing::warn!("draw a mail: {e}"));
        let failed = drawing.is_err();
        self.app.mails.asked(key, turn, drawing.ok());
        if failed {
            self.app.mails.drew(turn, None);
        }
    }

    /// The accounts are others now.
    fn staff(&self) {
        if let Some(post) = &self.post {
            post.accounts(&self.app.accounts.all);
        }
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
        self.app.arrange();
        self.ask();
        let (app, scratch) = (&self.app, &mut self.scratch);
        self.window
            .picture(&self.wl, scratch, |bytes, w, h, frame| {
                render::render(bytes, w, h, app, frame);
            });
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

    fn cursor(&self) -> Shape {
        match self.app.touch.over {
            Target::Link(_) => Shape::Pointer,
            _ => Shape::Default,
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
        if pressed && which == Other::Right {
            let (x, y) = self.pointer;
            let action = self.app.right(x, y);
            return self.apply(action, None);
        }
        // Back leaves the card or the open mail.
        let leaves = self.app.setup.is_some() || self.app.mails.chosen.is_some();
        if pressed && which == Other::Back && leaves {
            self.typed(Key::Escape, String::new());
        }
    }

    fn wheel(&mut self, steps: f64) -> bool {
        let (x, y) = self.pointer;
        self.app.wheel(steps, x, y)
    }

    fn typed(&mut self, key: Key, text: String) {
        // It may be a letter of a password.
        let text = Zeroizing::new(text);
        let action = self.app.key(key, self.keyboard.mods(), &text);
        self.apply(action, None);
    }
}

niwoe_client::program!(Ui);

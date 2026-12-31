//! The window and its event loop. The network is asked on threads.

mod app;
mod art;
mod behind;
mod clip;
mod desk;
mod files;
mod input;
mod mails;
mod naming;
mod page;
mod place;
#[cfg(test)]
mod preview;
mod render;
mod render_mails;
mod render_writing;
mod search;
mod setup;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_art;
#[cfg(test)]
mod tests_mails;
#[cfg(test)]
mod tests_search;
#[cfg(test)]
mod tests_text;
#[cfg(test)]
mod tests_writing;
mod text;
mod tools;
mod writing;

use niwoe_client::background::{self, Asked, Start};
use niwoe_client::clip::copy_text;
use niwoe_client::keyboard::Keyboard;
use niwoe_client::look::Look;
use niwoe_client::pane::{Kind, Pane};
use niwoe_client::program::{self, channel_to, Other, Parts, Program};
use niwoe_client::start::in_thread;
use niwoe_client::wl::Wl;
use niwoe_i18n::t;
use niwoe_mail::accounts::{Account, Accounts};
use niwoe_mail::address::Address;
use niwoe_mail::letter::Letter;
use niwoe_mail::net::{self, Trouble};
use niwoe_mail::post::{Goal, News, Post};
use niwoe_mail::server::{self, Setup};
use niwoe_mail::{find, secret, web};
use niwoe_mime::user_dirs;
use niwoe_scene::keys::Key;
use niwoe_scene::window::Button;
use smithay_client_toolkit::reexports::calloop::channel::Sender;
use smithay_client_toolkit::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay_client_toolkit::reexports::calloop::{EventLoop, LoopHandle};
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;
use wayland_protocols::wp::cursor_shape::v1::client::wp_cursor_shape_device_v1::Shape;
use zeroize::Zeroizing;

use app::{Action, App, Target, M};
use mails::Want;
use render_mails::Scratch;

/// So long after a change it is kept.
const KEEP: Duration = Duration::from_secs(2);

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
    /// This file is to go along with a letter.
    File(i64, PathBuf),
    /// This file of a mail is to be kept there.
    Place(i64, u32, PathBuf),
    /// The user could not be asked for one.
    NoDialog,
    Asked(Asked),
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
    /// What is written is kept in a moment.
    keeps: bool,
    /// The window goes as soon as the last mail is out.
    ends: bool,
    /// How it is called back once its window is gone.
    behind: behind::Behind,
    /// A letter from a link, until the database is open.
    begins: Option<Letter>,
}

/// `words`: `--background`, or a `mailto:` link.
pub fn run(mut words: Vec<String>) -> Result<(), String> {
    let look = Look::load();
    let mut event_loop: EventLoop<'static, Ui> = EventLoop::try_new().map_err(|e| e.to_string())?;
    let handle = event_loop.handle();
    let got = channel_to(&handle, Ui::got)?;
    let quietly = words.iter().any(|w| w == background::QUIETLY);
    words.retain(|w| w != background::QUIETLY);
    let asks = got.clone();
    let asked = move |asked| drop(asks.send(Got::Asked(asked)));
    let entries = behind::entries();
    let behind = match background::start(behind::about(), words.clone(), entries, asked) {
        Start::Here(behind) => behind,
        Start::Elsewhere => return Ok(()),
    };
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
        keeps: false,
        ends: false,
        behind,
        begins: None,
        handle,
    };
    ui.window.set_title(t!("Mail"));
    if quietly {
        if !ui.stays() {
            return Ok(());
        }
        ui.put_away();
    }
    if let Some(word) = words.first() {
        ui.link(word);
    }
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
                } else if self.app.naming.is_some() || self.app.mails.search.on {
                    let line = text.trim().chars().filter(|c| !c.is_control());
                    let line = line.collect::<String>();
                    match &mut self.app.naming {
                        Some((_, field)) => field.insert(&line),
                        None => self.app.search_pasted(&line),
                    }
                } else if let Some(writing) = &mut self.app.desk.writing {
                    writing.pasted(&text);
                    self.app.after_typing();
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
            Got::News(mut news) => {
                if let News::Read(_, Ok(mail)) = &mut news {
                    // Without the engine its text is all there is to say.
                    mail.web = mail.web.take().filter(|_| web::is_there());
                }
                if let News::Arrived(new) = &news {
                    self.arrived(new);
                }
                let counts = matches!(news, News::Shelves(..));
                self.app.heard(news);
                if counts {
                    self.count();
                }
                if let Some(letter) = self.begins.take_if(|_| self.app.desk.ready) {
                    self.app.write_new(letter);
                }
                if self.ends && !self.app.sends() {
                    self.running = false;
                }
            }
            Got::Asked(asked) => self.asked(asked),
            Got::NoDialog => self.app.note = Some(t!("The file dialog does not open.")),
            Got::File(letter, file) => {
                if let Some(post) = &self.post {
                    post.attach(letter, vec![file]);
                }
                let writing = self.app.desk.writing.as_mut();
                if let Some(writing) = writing.filter(|w| w.id == letter) {
                    writing.reads = true;
                }
            }
            Got::Place(mail, part, path) => {
                if let Some(post) = &self.post {
                    post.take(mail, part, Goal::Keep(path));
                }
            }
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
            Action::Close => return self.close(),
            Action::Move => self.window.grab(&self.wl, self.app.frame, serial),
            Action::Frame(Button::Minimize) if self.stays() => return self.put_away(),
            Action::Frame(button) => self.window.ask(self.app.frame, button),
            Action::Paste => self.ask_clipboard(),
            Action::Copy(text) => copy_text(&self.wl, self.serial, &text),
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
            if let Want::Copy(text) = want {
                copy_text(&self.wl, self.serial, &text);
                continue;
            }
            if let Want::Start(path) = want {
                for command in niwoe_client::launch::opening(&[path]) {
                    self.launch(command);
                }
                continue;
            }
            let Some(post) = &self.post else { continue };
            match want {
                Want::List(scope, count) => post.list(scope, count),
                Want::Older(scope) => post.older(scope),
                Want::Find(query, also, count) => post.find(query, also, count),
                Want::Further(query) => post.find_further(query),
                Want::Read(id) => post.read(id),
                Want::Pictures(id) => post.read_with_pictures(id),
                Want::Change(id, change) => post.change(id, change),
                Want::Save(letter) => post.save(letter),
                Want::OpenLetter(id) => post.open_letter(id),
                Want::DropLetter(id) => post.drop_letter(id),
                Want::Answer(mail, how, id, own) => post.answer(mail, how, id, own),
                Want::Send(letter, from) => post.send(letter, from),
                Want::Detach(letter, file) => post.detach(letter, file),
                Want::Attach(letter) => {
                    let file = || niwoe_client::choose::file(t!("Attach a file"), None);
                    choose(self.got.clone(), file, move |file| Got::File(letter, file));
                }
                Want::Accounts => {
                    if let Err(e) = self.app.accounts.save() {
                        tracing::warn!("mail.toml: {e}");
                    }
                }
                Want::Show(mail, part) => post.take(mail, part, Goal::Show),
                Want::Keep(mail, part, name) => {
                    let got = self.got.clone();
                    let place = move || {
                        let dir = user_dirs::folder("XDG_DOWNLOAD_DIR", "Downloads");
                        niwoe_client::choose::place(t!("Save the attachment"), &dir, &name)
                    };
                    choose(got, place, move |path| Got::Place(mail, part, path));
                }
                Want::Open(_) | Want::Start(_) | Want::Copy(_) => {}
            }
        }
    }

    /// Keep what is written a moment after it was: not every letter.
    fn keep_soon(&mut self) {
        let dirty = self.app.desk.writing.as_ref().is_some_and(|w| w.dirty);
        if self.keeps || !dirty {
            return;
        }
        let timer = Timer::from_duration(KEEP);
        let set = self.handle.insert_source(timer, |_, _, ui| {
            ui.keeps = false;
            ui.app.keep_letter();
            ui.redraw();
            TimeoutAction::Drop
        });
        self.keeps = set.is_ok();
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

    fn quit(&mut self) {
        self.app.named();
        self.app.leave_letter();
        self.ask();
        // Sending is not broken off; whoever closes once more means it.
        if self.app.sends() && !self.ends {
            self.ends = true;
            self.app.note = Some(t!("A mail is still being sent. Then the window closes."));
            self.redraw();
            return;
        }
        if let Some(post) = &self.post {
            post.settle();
        }
        self.running = false;
    }

    /// The accounts are others now.
    fn staff(&self) {
        if let Some(post) = &self.post {
            post.accounts(&self.app.accounts.all);
        }
    }
}

/// The user is asked for a path; the dialog blocks its thread.
fn choose(
    got: Sender<Got>,
    ask: impl FnOnce() -> std::io::Result<Option<PathBuf>> + Send + 'static,
    answer: impl FnOnce(PathBuf) -> Got + Send + 'static,
) {
    in_thread("choose", move || match ask() {
        Ok(Some(path)) => drop(got.send(answer(path))),
        Ok(None) => {}
        Err(e) => {
            tracing::warn!("file dialog: {e}");
            let _ = got.send(Got::NoDialog);
        }
    });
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
        match self.stays() {
            true => self.put_away(),
            false => self.quit(),
        }
    }

    fn draw(&mut self) {
        self.app.arrange();
        self.ask();
        self.picture();
        self.keep_soon();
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
            _ if self.app.over_text() => Shape::Text,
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
        let leaves = self.app.setup.is_some()
            || self.app.desk.writing.is_some()
            || self.app.mails.chosen.is_some();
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

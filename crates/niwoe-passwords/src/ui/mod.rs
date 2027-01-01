//! The window and its event loop. Everything sleeps until something
//! happens: input, an answer of a thread, the seconds of a code in sight.

mod app;
mod behind;
mod card;
mod clip;
mod crumbs;
mod edit;
mod expiry;
mod folders;
mod form;
mod keys;
mod new;
mod page;
mod pick;
#[cfg(test)]
mod preview;
mod rekey;
mod render;
mod render_form;
mod render_new;
mod render_page;
mod render_rekey;
mod render_setup;
mod reopen;
mod setup;
mod sheet;
mod stick;
#[cfg(test)]
pub mod tests;
#[cfg(test)]
mod tests_crumbs;
#[cfg(test)]
mod tests_folders;
#[cfg(test)]
mod tests_new;
#[cfg(test)]
mod tests_rekey;
mod tools;
mod watch;
mod work;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use niwoe_client::background::{self, Asked, Background, Start};
use niwoe_client::keyboard::Keyboard;
use niwoe_client::look::Look;
use niwoe_client::pane::{Kind, Pane};
use niwoe_client::program::{self, channel_to, Other, Parts, Program};
use niwoe_client::start::in_thread;
use niwoe_client::wl::Wl;
use niwoe_i18n::t;
use niwoe_scene::keys::Key;
use niwoe_scene::window::Button;
use niwoe_sys::inotify::Followed;
use niwoe_sys::local_time;
use niwoe_vault::touch::{Sealed, Trouble};
use niwoe_vault::Vault;
use render::Scratch;
use smithay_client_toolkit::reexports::calloop::channel::Sender;
use smithay_client_toolkit::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay_client_toolkit::reexports::calloop::{EventLoop, LoopHandle, RegistrationToken};
use zeroize::Zeroizing;

use crate::settings::Settings;
use app::{Action, App, State, M};
use clip::Clipboard;
use edit::Saved;

pub const APP_ID: &str = "org.niwoe.Passwords";
/// The window itself.
const WINDOW: Kind = Kind {
    app_id: APP_ID,
    memory: c"niwoe-passwords",
    size: (M.width, M.height),
    min: (M.min_width, M.min_height),
};

/// Answers of the threads.
pub enum Got {
    /// And what came of changes that waited at home.
    Opened(
        Result<(Box<Vault>, Result<bool, niwoe_vault::NotTaken>), niwoe_vault::Error>,
        Zeroizing<String>,
    ),
    /// The password is sealed for the next time, and the names of all keys.
    Sealed(u32, PathBuf, Result<Sealed, Trouble>, Vec<String>),
    /// What the key gave back for a touch.
    Touched(u32, Result<Zeroizing<String>, Trouble>),
    /// If not, whether what was typed waits at home, and whether something
    /// did before.
    Saved(Result<Saved, (niwoe_vault::Error, bool, bool)>),
    Pasted(Zeroizing<String>),
    /// The user chose a file, or none.
    Database(Option<PathBuf>),
    KeyFile(Option<PathBuf>),
    /// The YubiKeys that are plugged in.
    Sticks(Result<Vec<niwoe_vault::stick::Found>, niwoe_vault::stick::Error>),
    /// One was set up, and whether it was checked.
    StickSetUp(Result<bool, niwoe_vault::stick::Error>),
    /// The same for a new database or another key.
    NewKey(Option<PathBuf>),
    /// Where a new database shall be.
    Place(Option<PathBuf>),
    /// It was made there, with this key file.
    Made(
        Result<Box<Vault>, niwoe_vault::Error>,
        PathBuf,
        Option<PathBuf>,
    ),
    /// The new key file could not be made.
    NoKey(std::io::Error),
    /// Files cannot be chosen now.
    NoDialog,
    /// From outside the window.
    Asked(Asked),
    /// The computer goes to sleep, or woke up.
    Sleep,
}

pub struct Ui {
    running: bool,
    handle: LoopHandle<'static, Ui>,
    wl: Wl<Ui>,
    window: Pane,
    scratch: Scratch,
    app: App,
    keyboard: Keyboard,
    clipboard: Clipboard,
    got: Sender<Got>,
    watch: Option<Followed>,
    pointer: (f64, f64),
    /// The last press of a button or key.
    serial: u32,
    /// Counts the seconds of a code in sight.
    ticking: bool,
    /// Takes the word at the lower edge away.
    telling: Option<RegistrationToken>,
    idle: Option<RegistrationToken>,
    /// A file dialog is open.
    asking: bool,
    /// A thread writes the database; also while it is locked again.
    saving: bool,
    /// The window goes once that is done.
    closing: bool,
    /// Looks whether a YubiKey waits to be touched.
    touching: bool,
    /// How it is called back once its window is gone.
    behind: Option<Background>,
}

/// Where older versions of a database go once it is written.
fn kept() -> PathBuf {
    let state = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from);
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let state = state
        .filter(|p| p.is_absolute())
        .or(home.map(|h| h.join(".local/state")))
        .unwrap_or_else(|| "/".into());
    state.join("niwoe/passwords")
}

pub fn run(database: Option<PathBuf>) -> Result<(), String> {
    let failed = |e: &dyn std::fmt::Display| e.to_string();
    let look = Look::load();
    let mut event_loop: EventLoop<'static, Ui> = EventLoop::try_new().map_err(|e| failed(&e))?;
    let handle = event_loop.handle();
    let got = channel_to(&handle, Ui::got)?;
    let words = database
        .iter()
        .filter_map(|d| d.to_str().map(str::to_owned));
    let asks = got.clone();
    let asked = move |asked| drop(asks.send(Got::Asked(asked)));
    let entries = behind::entries(&Settings::load());
    let behind = match background::start(behind::about(), words.collect(), entries, asked) {
        Start::Here(behind) => behind,
        Start::Elsewhere => return Ok(()),
    };
    let mut settings = Settings::load();
    if let Some(database) = database {
        if settings.database.as_ref() != Some(&database) {
            (settings.key_file, settings.yubikey) = (None, None);
        }
        settings.database = Some(database);
    }
    let (wl, queue) = Wl::connect()?;
    let mut ui = Ui {
        running: true,
        window: Pane::open(&wl, WINDOW, &look),
        scratch: Default::default(),
        wl,
        app: App::new(settings),
        keyboard: Keyboard::default(),
        clipboard: Clipboard::default(),
        got: got.clone(),
        watch: watch::folders(&handle),
        pointer: (0.0, 0.0),
        serial: 0,
        ticking: false,
        telling: None,
        idle: None,
        asking: false,
        saving: false,
        closing: false,
        touching: false,
        behind,
        handle: handle.clone(),
    };
    ui.window.set_title(t!("Passwords"));
    watch::sleep(got);
    program::run(&mut ui, queue, &mut event_loop)?;
    ui.take_back();
    Ok(())
}

impl Ui {
    /// Draw again with every second while a code is in sight.
    fn tick(&mut self) {
        if self.ticking || !self.window.is_shown() || !self.app.counts() {
            return;
        }
        let timer = Timer::from_duration(to_next_second());
        let started = self.handle.insert_source(timer, |_, _, ui| {
            if ui.window.is_shown() && ui.app.counts() {
                // On another workspace no picture is asked for: this then
                // only marks the window as to be drawn.
                ui.ticking = true;
                ui.redraw();
                return TimeoutAction::ToDuration(to_next_second());
            }
            ui.ticking = false;
            TimeoutAction::Drop
        });
        self.ticking = started.is_ok();
    }

    fn got(&mut self, got: Got) {
        match got {
            Got::Opened(opened, password) => {
                // Locked again, or another file chosen, while it was read.
                let waits = matches!(&self.app.state, State::Locked(l) if l.busy);
                if !waits {
                    return;
                }
                match opened {
                    Ok((vault, waited)) => {
                        self.app.settings.save();
                        let said = work::waited(&waited);
                        self.app.open(*vault);
                        self.alive();
                        if let Some(said) = said {
                            self.tell(said);
                        }
                        self.seal(password);
                    }
                    Err(e) => {
                        // It has another password now.
                        if matches!(e, niwoe_vault::Error::WrongKey) && self.app.reopens() {
                            self.app.reopen.forget();
                        }
                        self.app.failed(&e);
                    }
                }
            }
            Got::Saved(saved) => self.saved(saved),
            Got::Pasted(text) => self.app.pasted(&text),
            Got::Database(path) => {
                self.asking = false;
                if let Some(path) = path {
                    self.app.reopen.stop();
                    self.app.lock();
                    if self.app.settings.database.as_ref() != Some(&path) {
                        self.app.settings.key_file = None;
                        self.app.settings.yubikey = None;
                    }
                    self.app.settings.database = Some(path);
                }
            }
            Got::KeyFile(path) => {
                self.asking = false;
                if path.is_some() {
                    self.app.settings.key_file = path;
                }
            }
            Got::Sticks(found) => self.app.found_sticks(found),
            Got::StickSetUp(done) => self.app.stick_set_up(done),
            Got::NewKey(path) => {
                self.asking = false;
                self.app.new_key(path);
            }
            Got::Place(path) => {
                self.asking = false;
                if let Some(path) = path {
                    self.make(path);
                }
            }
            Got::Made(made, path, key_file) => self.made(made, path, key_file),
            Got::NoKey(e) => {
                self.asking = false;
                tracing::warn!("no key file made: {e}");
                self.app.file_trouble(work::not_made(&e.into()));
            }
            Got::NoDialog => {
                self.asking = false;
                let said = t!("Files cannot be chosen at the moment");
                self.app.file_trouble(said.into());
            }
            Got::Sealed(round, path, sealed, known) => {
                if known != self.app.settings.keys {
                    self.app.settings.keys = known;
                    self.app.settings.save();
                }
                if let Some(said) = self.app.sealed(round, path, sealed) {
                    self.tell(said);
                }
            }
            Got::Touched(round, answer) => {
                let action = self.app.touched_again(round, answer);
                self.apply(action, None);
            }
            Got::Asked(asked) => self.asked(asked),
            Got::Sleep => self.lock(),
        }
        self.redraw();
    }

    /// Forget the database, the pictures of it and what was copied.
    fn lock(&mut self) {
        // Nobody may be there to ask: what was typed is kept, and what was
        // before is in the history.
        if let Some(job) = self.app.unsaved() {
            self.save(job, true);
        }
        if self.app.lock() {
            self.scratch.forget();
            self.window.forget();
            self.take_back();
            // Memory that is free again goes back to the system.
            niwoe_sys::heap::trim();
        }
        if let Some(idle) = self.idle.take() {
            self.handle.remove(idle);
        }
    }

    fn idle_time(&self) -> Duration {
        Duration::from_secs(60 * self.app.settings.lock_after.minutes())
    }

    /// Somebody is here: the time until it locks begins anew.
    fn alive(&mut self) {
        if let Some(idle) = self.idle.take() {
            self.handle.remove(idle);
        }
        if matches!(self.app.state, State::Locked(_)) {
            return;
        }
        let timer = Timer::from_duration(self.idle_time());
        let idle = self.handle.insert_source(timer, |_, _, ui| {
            ui.idle = None;
            ui.lock();
            ui.redraw();
            TimeoutAction::Drop
        });
        self.idle = idle.ok();
    }

    fn apply(&mut self, action: Action, serial: Option<u32>) {
        match action {
            Action::None => return,
            Action::Redraw => {}
            Action::Close if self.stays() => return self.put_away(),
            Action::Close => self.quit(),
            Action::Frame(Button::Minimize) if self.behind.is_some() => return self.put_away(),
            Action::Save(job) => self.save(job, false),
            Action::Tell(what) => self.tell(what),
            Action::Move => self.window.grab(&self.wl, self.app.frame, serial),
            Action::Frame(button) => self.window.ask(self.app.frame, button),
            Action::Copy(text, name) => {
                self.copy(text);
                let seconds = clip::KEPT.as_secs();
                self.tell(t!(
                    "{name} copied · deleted in {seconds} s",
                    name = name,
                    seconds = seconds
                ));
            }
            Action::Paste => self.ask_clipboard(),
            Action::Web(address) => {
                let mut command = Command::new("xdg-open");
                command.arg(address);
                self.launch(command);
            }
            Action::Unlock => self.unlock(),
            Action::AskTouch => self.ask_touch(),
            Action::Keep => self.app.settings.save(),
            Action::Lock => self.lock(),
            Action::PickDatabase => {
                let near = self.app.settings.database.clone();
                self.pick(t!("Choose database"), near, Got::Database);
            }
            Action::PickPlace => {
                let near = self.app.settings.database.clone();
                let near = near.as_deref().and_then(Path::parent);
                let home = std::env::var_os("HOME").map(PathBuf::from);
                let dir = near.map(Path::to_owned).filter(|d| d.is_dir()).or(home);
                let name = format!("{}.kdbx", t!("Passwords"));
                self.ask(Got::Place, move || {
                    let dir = dir.unwrap_or_else(|| "/".into());
                    niwoe_client::choose::place(t!("New database"), &dir, &name)
                });
            }
            Action::FindStick => self.find_stick(),
            Action::SetUpStick(store) => self.set_up_stick(store),
            Action::MakeKey => self.make_key(),
            Action::PickKey => {
                let near = self.app.settings.database.clone();
                let then = match &self.app.state {
                    State::Locked(l) if l.new.is_none() => Got::KeyFile,
                    _ => Got::NewKey,
                };
                self.pick(t!("Choose key file"), near, then);
            }
        }
        self.redraw();
    }

    fn quit(&mut self) {
        // The second time without waiting: a server may never answer.
        if self.closing {
            self.running = false;
            return;
        }
        if let Some(job) = self.app.unsaved() {
            self.save(job, true);
        }
        self.closing = self.saving;
        self.running = self.saving;
    }

    fn tell(&mut self, told: String) {
        if let Some(token) = self.telling.take() {
            self.handle.remove(token);
        }
        // A long one takes longer to read
        let told_for = told.chars().count() as u64 * 70;
        self.app.told = Some(told);
        let timer = Timer::from_duration(Duration::from_millis(M.told.max(told_for)));
        let token = self.handle.insert_source(timer, |_, _, ui| {
            ui.telling = None;
            ui.app.told = None;
            ui.redraw();
            TimeoutAction::Drop
        });
        self.telling = token.ok();
    }

    fn restyle(&mut self) {
        self.window.set_look(&Look::load());
        self.app.refresh();
        self.redraw();
    }
}

fn to_next_second() -> Duration {
    let since = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    Duration::from_secs(1) - Duration::from_nanos(since.subsec_nanos().into())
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

    fn rearrange(&mut self) {
        self.app.arrange();
    }

    fn close(&mut self) {
        self.apply(Action::Close, None);
    }

    fn touched(&mut self) {
        self.alive();
    }

    fn other_button(&mut self, which: Other, pressed: bool) {
        // Everything an entry can do is a button in sight: no menu.
        if pressed && which == Other::Back {
            let action = self.app.go_back();
            self.apply(action, None);
        }
    }

    fn draw(&mut self) {
        self.app.now = local_time::unix_now().max(0) as u64;
        let app = &mut self.app;
        let scratch = &mut self.scratch;
        self.window
            .picture(&self.wl, scratch, |bytes, w, h, frame| {
                render::render(bytes, w, h, app, frame);
            });
        self.tick();
    }

    fn pointer_moved(&mut self, x: f64, y: f64) {
        self.pointer = (x, y);
        if self.app.moved(self.pointer.0, self.pointer.1) {
            self.redraw();
        }
    }

    fn pointer_left(&mut self) {
        if self.app.left() {
            self.redraw();
        }
    }

    fn button(&mut self, serial: u32, _: u32, pressed: bool) {
        let (x, y) = self.pointer;
        let action = if pressed {
            self.app.press(x, y, self.keyboard.mods())
        } else {
            self.app.release(x, y)
        };
        self.apply(action, Some(serial));
    }

    fn wheel(&mut self, steps: f64) -> bool {
        let (x, y) = self.pointer;
        self.app.wheel(steps, x, y)
    }

    fn typed(&mut self, key: Key, text: String) {
        // It may be a letter of the master password.
        let text = Zeroizing::new(text);
        let action = self.app.key(key, self.keyboard.mods(), &text);
        self.apply(action, None);
    }
}

niwoe_client::program!(Ui);

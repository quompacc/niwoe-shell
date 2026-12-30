//! The window and its event loop. Everything sleeps until something
//! happens: input, an answer of a thread, the seconds of a code in sight.

mod app;
mod area;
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
mod window;
mod wl;
mod work;

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use niwoe_client::keyboard::Keyboard;
use niwoe_client::window as frame;
use niwoe_i18n::t;
use niwoe_scene::keys::{repeats, Key};
use niwoe_scene::window::Button;
use niwoe_scene::Style;
use niwoe_sys::activation::TOKEN;
use niwoe_sys::inotify::Followed;
use niwoe_sys::local_time;
use niwoe_vault::Vault;
use smithay_client_toolkit::reexports::calloop::channel::{channel, Event, Sender};
use smithay_client_toolkit::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay_client_toolkit::reexports::calloop::{EventLoop, LoopHandle, RegistrationToken};
use smithay_client_toolkit::reexports::calloop_wayland_source::WaylandSource;
use zeroize::Zeroizing;

use crate::settings::Settings;
use app::{Action, App, State, M};
use clip::Clipboard;
use edit::Saved;
use window::Window;
use wl::Wl;

pub const APP_ID: &str = "org.niwoe.Passwords";
/// Without a key or a click for so long it locks.
const IDLE: Duration = Duration::from_secs(5 * 60);

/// Answers of the threads.
pub enum Got {
    Opened(Result<Box<Vault>, niwoe_vault::Error>),
    Saved(Result<Saved, niwoe_vault::Error>),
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
    /// The computer goes to sleep, or woke up.
    Sleep,
}

pub struct Ui {
    running: bool,
    presses: frame::Presses,
    handle: LoopHandle<'static, Ui>,
    wl: Wl,
    window: Window,
    app: App,
    keyboard: Keyboard,
    clipboard: Clipboard,
    got: Sender<Got>,
    watch: Option<Followed>,
    pointer: (f64, f64),
    /// The last press of a button or key.
    serial: u32,
    starting: Vec<Command>,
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
}

fn in_thread(name: &str, work: impl FnOnce() + Send + 'static) {
    if let Err(e) = std::thread::Builder::new().name(name.into()).spawn(work) {
        tracing::warn!("{name}: {e}");
    }
}

/// The look from NIWOE's settings and the user's text size.
fn look() -> (Style, u32) {
    let config = niwoe_config::NiwoeConfig::load();
    config.apply();
    let access = config.general.access;
    let mut themes = niwoe_config::ThemeManager::new().for_access(access);
    let name = match config.general.theme.trim() {
        "" => "dark",
        name => name,
    };
    if let Err(e) = themes.set_theme(name) {
        tracing::warn!(theme = name, "{e}");
    }
    let theme = &themes.current().config;
    niwoe_scene::fonts::load(&theme.fonts.ui);
    (Style::from_theme(theme), theme.fonts.text_percent)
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
    let look = look();
    let mut event_loop: EventLoop<'static, Ui> = EventLoop::try_new().map_err(|e| failed(&e))?;
    let handle = event_loop.handle();
    let (got, answers) = channel();
    handle
        .insert_source(answers, |event, _, ui: &mut Ui| {
            if let Event::Msg(got) = event {
                ui.got(got);
            }
        })
        .map_err(|e| failed(&e))?;
    let mut settings = Settings::load();
    if let Some(database) = database {
        if settings.database.as_ref() != Some(&database) {
            (settings.key_file, settings.yubikey) = (None, None);
        }
        settings.database = Some(database);
    }
    let (wl, mut queue) = Wl::connect()?;
    let conn = wl.conn.clone();
    let mut ui = Ui {
        running: true,
        presses: Default::default(),
        window: Window::open(&wl, look),
        wl,
        app: App::new(settings),
        keyboard: Keyboard::default(),
        clipboard: Clipboard::default(),
        got: got.clone(),
        watch: watch::folders(&handle),
        pointer: (0.0, 0.0),
        serial: 0,
        starting: Vec::new(),
        ticking: false,
        telling: None,
        idle: None,
        asking: false,
        saving: false,
        closing: false,
        touching: false,
        handle: handle.clone(),
    };
    ui.window.set_title(t!("Passwords"));
    watch::sleep(got);
    // Whether the compositor blurs is known before the first picture.
    queue.roundtrip(&mut ui).map_err(|e| failed(&e))?;
    WaylandSource::new(conn, queue)
        .insert(handle)
        .map_err(|e| failed(&e))?;
    while ui.running {
        event_loop
            .dispatch(None, &mut ui)
            .map_err(|e| format!("event loop: {e}"))?;
    }
    ui.take_back();
    Ok(())
}

impl Ui {
    fn redraw(&mut self) {
        self.window.dirty = true;
        self.draw();
    }

    fn draw(&mut self) {
        self.app.now = local_time::unix_now().max(0) as u64;
        self.window.draw(&self.wl, &mut self.app);
        self.wl.flush();
        self.tick();
    }

    /// Draw again with every second while a code is in sight.
    fn tick(&mut self) {
        if self.ticking || !self.app.counts() {
            return;
        }
        let timer = Timer::from_duration(to_next_second());
        let started = self.handle.insert_source(timer, |_, _, ui| {
            if ui.app.counts() {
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
            Got::Opened(opened) => {
                // Locked again, or another file chosen, while it was read.
                let waits = matches!(&self.app.state, State::Locked(l) if l.busy);
                if !waits {
                    return;
                }
                match opened {
                    Ok(vault) => {
                        self.app.settings.save();
                        self.app.open(*vault);
                        self.alive();
                    }
                    Err(e) => self.app.failed(&e),
                }
            }
            Got::Saved(saved) => self.saved(saved),
            Got::Pasted(text) => self.app.pasted(&text),
            Got::Database(path) => {
                self.asking = false;
                if let Some(path) = path {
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
            Got::Sleep => self.lock(),
        }
        self.redraw();
    }

    /// Forget the database, the pictures of it and what was copied.
    fn lock(&mut self) {
        // Nobody may be there to ask: what was typed is kept, and what was
        // before is in the history.
        if let Some(job) = self.app.unsaved() {
            self.save(job);
        }
        if self.app.lock() {
            self.window.forget();
            self.take_back();
            // Memory that is free again goes back to the system.
            niwoe_sys::heap::trim();
        }
        if let Some(idle) = self.idle.take() {
            self.handle.remove(idle);
        }
    }

    /// Somebody is here: the time until it locks begins anew.
    fn alive(&mut self) {
        if let Some(idle) = self.idle.take() {
            self.handle.remove(idle);
        }
        if matches!(self.app.state, State::Locked(_)) {
            return;
        }
        let timer = Timer::from_duration(IDLE);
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
            // The second time without waiting: a server may never answer.
            Action::Close if self.closing => self.running = false,
            Action::Close => {
                if let Some(job) = self.app.unsaved() {
                    self.save(job);
                }
                self.closing = self.saving;
                self.running = self.saving;
            }
            Action::Save(job) => self.save(job),
            Action::Tell(what) => self.tell(what),
            // The second press on the free ground fills the screen.
            Action::Move if self.app.frame.fill && self.presses.twice() => {
                frame::ask(&self.window.toplevel, self.app.frame, Button::Fill);
            }
            Action::Move => {
                if let (Some(seat), Some(serial)) = (&self.wl.seat, serial) {
                    self.window.toplevel._move(seat, serial);
                }
            }
            Action::Frame(button) => {
                frame::ask(&self.window.toplevel, self.app.frame, button);
            }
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
                    crate::choose::place(t!("New database"), &dir, &name)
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

    fn tell(&mut self, told: String) {
        if let Some(token) = self.telling.take() {
            self.handle.remove(token);
        }
        self.app.told = Some(told);
        let timer = Timer::from_duration(Duration::from_millis(M.told));
        let token = self.handle.insert_source(timer, |_, _, ui| {
            ui.telling = None;
            ui.app.told = None;
            ui.redraw();
            TimeoutAction::Drop
        });
        self.telling = token.ok();
    }

    /// Start a program once the compositor lets it come to the front.
    fn launch(&mut self, command: Command) {
        self.starting.push(command);
        let (seat, serial) = (self.wl.seat.as_ref(), self.serial);
        let surface = &self.window.surface;
        if !self.wl.activation.ask(&self.wl.qh, seat, serial, surface) {
            self.start(None);
        }
    }

    fn start(&mut self, token: Option<&str>) {
        for mut command in self.starting.drain(..) {
            match token {
                Some(token) => command.env(TOKEN, token),
                None => command.env_remove(TOKEN),
            };
            command
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            std::os::unix::process::CommandExt::process_group(&mut command, 0);
            match command.spawn() {
                Ok(mut child) => in_thread("wait", move || drop(child.wait())),
                Err(e) => tracing::warn!("{:?}: {e}", command.get_program()),
            }
        }
    }

    fn restyle(&mut self) {
        self.window.set_look(look());
        self.app.refresh();
        self.redraw();
    }

    fn pointer_moved(&mut self, x: f64, y: f64) {
        self.window.point(&self.wl, self.app.frame.free(), x, y);
        self.pointer = self.window.zoom.point((x, y));
        if self.app.moved(self.pointer.0, self.pointer.1) {
            self.redraw();
        }
    }

    fn pointer_left(&mut self) {
        if self.app.left() {
            self.redraw();
        }
    }

    fn button(&mut self, serial: u32, pressed: bool) {
        self.alive();
        let (x, y) = self.pointer;
        if pressed && self.window.resize(&self.wl, serial) {
            return;
        }
        let action = if pressed {
            self.app.press(x, y, self.keyboard.mods())
        } else {
            self.app.release(x, y)
        };
        self.apply(action, Some(serial));
    }

    fn wheel(&mut self, steps: f64) {
        self.alive();
        let (x, y) = self.pointer;
        if self.app.wheel(steps, x, y) {
            self.redraw();
        }
    }

    fn key_pressed(&mut self, key: u32) {
        self.alive();
        let Some((k, text)) = self.keyboard.press(key) else {
            return;
        };
        if repeats(k) {
            self.keyboard.start_repeat(&self.handle, key, Ui::key_again);
        } else {
            self.keyboard.stop_repeat(&self.handle, None);
        }
        self.typed(k, text);
    }

    fn key_again(&mut self, key: u32) {
        let (k, text) = self.keyboard.translate(key);
        self.typed(k, text);
    }

    fn typed(&mut self, key: Key, text: String) {
        // It may be a letter of the master password.
        let text = Zeroizing::new(text);
        let action = self.app.key(key, self.keyboard.mods(), &text);
        self.apply(action, None);
    }
}

fn to_next_second() -> Duration {
    let since = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    Duration::from_secs(1) - Duration::from_nanos(since.subsec_nanos().into())
}

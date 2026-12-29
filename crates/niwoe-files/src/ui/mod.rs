//! The window and its event loop. Everything sleeps until something
//! happens: input, an answer of the worker, a change on the disk.

mod act;
mod app;
#[cfg(test)]
mod app_tests;
mod ask;
mod card;
mod carry;
mod clip;
pub mod columns;
mod connect;
#[cfg(test)]
mod connect_tests;
mod context;
mod drag;
mod errand;
mod halves;
mod layout;
mod menu;
mod over;
mod pick;
mod point;
#[cfg(test)]
mod preview_tests;
mod render;
mod render_details;
mod render_files;
mod watch;
mod window;
mod wl;
mod work;
#[cfg(test)]
mod work_tests;

use niwoe_client::window as frame;
use niwoe_scene::window::Button;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use niwoe_folder::browser::{Browser, View};
use niwoe_folder::previewer::{Previewer, Request};
use niwoe_folder::worker::{self, Done, Job, Worker};
use niwoe_scene::keys::{self, Key};
use niwoe_scene::Style;
use smithay_client_toolkit::reexports::calloop::channel::{channel, Event, Sender};
use smithay_client_toolkit::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay_client_toolkit::reexports::calloop::{EventLoop, LoopHandle, RegistrationToken};
use smithay_client_toolkit::reexports::calloop_wayland_source::WaylandSource;

use crate::open::Start;
use crate::settings::Settings;
use app::{Action, App};
use clip::Clipboard;
use errand::Got;
pub use niwoe_client::dialog::next;
use niwoe_client::keyboard::Keyboard;
use watch::Watch;
use window::Window;
use wl::Wl;

pub const APP_ID: &str = "org.niwoe.Files";
/// Work that is told to stop usually has within this time.
const LEAVE: Duration = Duration::from_secs(2);
const HOLD: Duration = Duration::from_millis(niwoe_tokens::Files::DEFAULT.hold);

pub struct Ui {
    running: bool,
    presses: frame::Presses,
    handle: LoopHandle<'static, Ui>,
    wl: Wl,
    window: Window,
    app: App,
    worker: Worker,
    previewer: Previewer,
    keyboard: Keyboard,
    clipboard: Clipboard,
    drag: drag::Drag,
    /// Answers of threads: what was read, chosen, added up.
    got: Sender<Got>,
    events: Sender<crate::ops::Event>,
    tasks: u32,
    /// Takes away the word that something can be undone.
    telling: Option<RegistrationToken>,
    /// Of each half.
    watches: Vec<(u32, Watch)>,
    /// The other half is at work: not to be drawn, no title of the window.
    aside: bool,
    titled: String,
    pointer: (f64, f64),
    /// The last press of a button or key.
    serial: u32,
    starting: VecDeque<Start>,
    /// While a folder is read its predecessor stays in sight, for a moment
    /// at most: no flicker between two folders.
    held: Option<RegistrationToken>,
    /// Its work is told to stop, then it goes.
    leaving: bool,
}

/// The look from NIWOE's settings, the user's text size and the icon theme.
fn look() -> ((Style, u32), String) {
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
    let look = (Style::from_theme(theme), theme.fonts.text_percent);
    (look, theme.icons.theme.clone())
}

pub fn run(home: PathBuf, dir: PathBuf, name: Option<Box<str>>) -> Result<(), String> {
    let failed = |e: &dyn std::fmt::Display| e.to_string();
    let (look, icon_theme) = look();
    let mut event_loop: EventLoop<'static, Ui> = EventLoop::try_new().map_err(|e| failed(&e))?;
    let handle = event_loop.handle();

    /// A channel whose messages reach `f` in the event loop.
    fn wire<T: 'static>(
        handle: &LoopHandle<'static, Ui>,
        f: impl Fn(&mut Ui, T) + 'static,
    ) -> Result<Sender<T>, String> {
        let (send, receive) = channel();
        handle
            .insert_source(receive, move |event, _, ui| {
                if let Event::Msg(message) = event {
                    f(ui, message);
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(send)
    }
    let done = wire(&handle, Ui::done)?;
    let worker = Worker::spawn(done.clone());
    let previewer = Previewer::spawn(done);
    let got = wire(&handle, Ui::got)?;
    let events = wire(&handle, |ui, event| {
        let action = ui.app.event(event);
        ui.apply(action, None);
        ui.tell();
    })?;
    watch::mounts(wire(&handle, |ui, ()| ui.read_places())?);

    let (wl, mut queue) = Wl::connect()?;
    let mut app = App::new(Settings::load(), home, dir.clone());
    match name {
        Some(name) => app.browser.reveal_in(dir, name),
        None => app.browser.start(),
    };
    app.icons.set_theme(&icon_theme);
    let conn = wl.conn.clone();
    let mut ui = Ui {
        running: true,
        presses: Default::default(),
        window: Window::open(&wl, look),
        wl,
        app,
        worker,
        previewer,
        keyboard: Keyboard::default(),
        clipboard: Clipboard::default(),
        drag: drag::Drag::default(),
        got,
        events,
        tasks: 0,
        telling: None,
        watches: Vec::new(),
        aside: false,
        titled: String::new(),
        pointer: (0.0, 0.0),
        serial: 0,
        starting: VecDeque::new(),
        held: None,
        leaving: false,
        handle: handle.clone(),
    };
    ui.read_places();
    ui.follow_devices();
    ui.read();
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
    Ok(())
}

impl Ui {
    /// The window was closed and its work told to stop. A server that is
    /// gone can hold that up for good: then at least the window goes.
    fn leave_soon(&mut self) {
        if !self.app.work.leaving || std::mem::replace(&mut self.leaving, true) {
            return;
        }
        let timer = Timer::from_duration(LEAVE);
        let _ = self.handle.insert_source(timer, |_, _, ui| {
            ui.window.hide();
            ui.wl.flush();
            TimeoutAction::Drop
        });
    }

    /// Something changed: draw as soon as the compositor wants a picture.
    fn redraw(&mut self) {
        self.window.dirty = true;
        self.draw();
    }

    fn draw(&mut self) {
        if self.held.is_some() || self.window.hidden {
            return;
        }
        let scale = self.window.scale();
        self.ask_previews(scale);
        self.app.swap();
        if self.app.other.is_some() {
            self.ask_previews(scale);
        }
        self.app.swap();
        self.window.draw(&self.wl, &mut self.app);
        self.wl.flush();
    }

    fn ask_previews(&mut self, scale: niwoe_ui::Scale) {
        self.app.want_icons(&self.worker, scale);
        let (window, generation) = (self.app.id, self.app.browser.generation);
        for want in self.app.wanted(scale) {
            self.previewer.send(Request {
                window,
                generation,
                latest: Arc::clone(&self.app.browser.latest),
                key: want.key,
                path: want.path,
                mime: want.mime,
                mtime: want.mtime,
                size: want.size,
                px: want.px,
            });
        }
    }

    /// Do `f` with the half `id` as the open one. One that is gone needs
    /// nothing any more.
    fn in_half(&mut self, id: u32, f: impl FnOnce(&mut Ui)) {
        if self.app.id == id {
            return f(self);
        }
        if self.app.other.as_ref().is_none_or(|o| o.id != id) {
            return;
        }
        self.app.swap();
        self.aside = true;
        f(self);
        self.aside = false;
        self.app.swap();
        self.app.arrange();
    }

    /// Ask for what the browser wants to show.
    fn read(&mut self) {
        self.keep_watches();
        let b = &self.app.browser;
        let (window, generation) = (self.app.id, b.generation);
        let latest = Arc::clone(&b.latest);
        let filters = Arc::clone(&b.filters);
        let home = self.app.home.clone();
        if self.app.in_net() && b.view == View::Folder {
            self.read_net(generation);
            return self.reading();
        }
        self.worker.send(match &b.view {
            View::Folder => Job::List {
                window,
                generation,
                latest,
                dir: b.dir.clone(),
                filters,
            },
            View::Search { text, root } => Job::Search {
                window,
                generation,
                latest,
                root: root.clone(),
                text: text.clone(),
                hidden: b.show_hidden,
                filters,
                home,
            },
            View::Trash => Job::Trash {
                window,
                generation,
                latest,
                home,
            },
            View::Recent => Job::Recent {
                window,
                generation,
                latest,
                filters,
                home,
            },
        });
        // The new one is followed once it answered.
        let watch = self.watches.iter_mut().find(|w| w.0 == window);
        if let Some((_, watch)) = watch {
            watch.followed.only(&b.dir);
        }
        self.reading();
    }

    fn title(&mut self) {
        let title = self.app.window_title();
        if self.titled != title {
            self.window.set_title(&title);
            self.titled = title;
        }
    }

    /// The new folder is on its way.
    fn reading(&mut self) {
        if !self.aside {
            self.title();
        }
        self.app.arrange();
        if self.held.is_none() {
            self.held = self
                .handle
                .insert_source(Timer::from_duration(HOLD), |_, _, ui| {
                    ui.held = None;
                    ui.redraw();
                    TimeoutAction::Drop
                })
                .ok();
        }
    }

    /// The open folder changed on the disk.
    fn read_again(&mut self) {
        if matches!(self.app.browser.view, View::Folder | View::Trash) {
            self.app.browser.reload();
            self.read();
        }
    }

    fn read_places(&mut self) {
        self.read_known();
        self.worker.send(Job::Setup {
            window: 0,
            app_id: String::new(),
            theme: Arc::from(""),
            size: 0,
        });
    }

    fn done(&mut self, done: Done) {
        let half = match &done {
            Done::Listed { window, .. }
            | Done::Counted { window, .. }
            | Done::Preview { window, .. } => *window,
            _ => self.app.id,
        };
        let mut changed = false;
        self.in_half(half, |ui| changed = ui.done_here(done));
        if changed {
            self.redraw();
        }
    }

    fn done_here(&mut self, done: Done) -> bool {
        let listed = matches!(done, Done::Listed { .. });
        let read = match &done {
            Done::Listed {
                last: true,
                error: None,
                seen,
                ..
            } => Some(*seen),
            _ => None,
        };
        if !self.app.done(done) {
            return false;
        }
        if let Some(seen) = read {
            self.follow(seen);
        }
        // Both halves have something to show, or nothing more to come.
        let shows = |b: &Browser| !b.loading || !b.visible.is_empty();
        let other = self.app.other.as_ref();
        if listed && shows(&self.app.browser) && other.is_none_or(|o| shows(&o.browser)) {
            if let Some(token) = self.held.take() {
                self.handle.remove(token);
            }
        }
        true
    }

    /// Follow the folder that was just read; `seen` is when it had changed
    /// last before that.
    fn follow(&mut self, seen: Option<(i64, i64)>) {
        let id = self.app.id;
        let Some((_, watch)) = self.watches.iter_mut().find(|w| w.0 == id) else {
            return;
        };
        let b = &self.app.browser;
        let new = match (&b.view, niwoe_folder::trash::home()) {
            (View::Trash, Some(trash)) => watch.followed.follow(&trash.join("files")),
            (View::Folder, _) if !self.app.in_net() => watch.followed.follow(&b.dir),
            _ => false,
        };
        // Something came while it was read, before it was followed.
        if new && seen.is_some() && worker::stamp(&b.dir) != seen {
            self.read_soon(id);
        }
    }

    fn restyle(&mut self) {
        let (look, icon_theme) = look();
        self.window.set_look(look);
        self.app.icons.set_theme(&icon_theme);
        self.app.arrange();
        self.redraw();
    }

    fn apply(&mut self, action: Action, serial: Option<u32>) {
        self.leave_soon();
        match action {
            Action::None => return,
            // Perhaps the other half is the open one now.
            Action::Redraw => {
                self.keep_watches();
                self.title();
            }
            Action::Read => self.read(),
            Action::ReadBoth => {
                self.read();
                if let Some(id) = self.app.other.as_ref().map(|o| o.id) {
                    self.in_half(id, Ui::read);
                }
            }
            Action::Close => {
                if self.app.may_close() {
                    self.running = false;
                }
            }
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
            Action::Open(files) => self.launch(Start::Files(files)),
            Action::Window(dir) => self.launch(Start::Window(dir)),
            Action::Copy(text) => self.copy(text),
            Action::Paste => self.ask_clipboard(),
            Action::Do(errand) => self.errand(errand),
        }
        self.redraw();
    }

    /// Start a program once the compositor lets it come to the front.
    fn launch(&mut self, start: Start) {
        self.starting.push_back(start);
        let (seat, serial) = (self.wl.seat.as_ref(), self.serial);
        let surface = &self.window.surface;
        if !self.wl.activation.ask(&self.wl.qh, seat, serial, surface) {
            self.start(None);
        }
    }

    fn start(&mut self, token: Option<&str>) {
        if let Some(start) = self.starting.pop_front() {
            start.run(token);
        }
    }

    fn pointer_moved(&mut self, x: f64, y: f64) {
        self.window.point(&self.wl, self.app.frame.free(), x, y);
        self.pointer = self.window.zoom.point((x, y));
        if let Some(paths) = self.app.carries(self.pointer.0, self.pointer.1) {
            self.carry(paths);
            return self.redraw();
        }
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
        let (x, y) = self.pointer;
        if pressed && self.window.resize(&self.wl, serial) {
            return;
        }
        let mods = self.keyboard.mods();
        let action = if pressed {
            self.app.press(x, y, mods)
        } else {
            self.app.release(x, y, mods)
        };
        self.apply(action, Some(serial));
    }

    /// The middle button and the mouse's own for back and forward.
    fn other_button(&mut self, which: wl::Other) {
        let (x, y) = self.pointer;
        self.app.enter(x, y);
        let action = match which {
            wl::Other::Right => self.app.right(x, y),
            wl::Other::Middle => self.app.middle(x, y),
            wl::Other::Back => self.app.back(),
            wl::Other::Forward => self.app.forward(),
        };
        self.apply(action, None);
    }

    fn wheel(&mut self, steps: f64) {
        let (x, y) = self.pointer;
        if self.app.wheel(steps, x, y) {
            self.redraw();
        }
    }

    fn key_pressed(&mut self, key: u32) {
        let Some((k, text)) = self.keyboard.press(key) else {
            return;
        };
        if keys::repeats(k) {
            self.keyboard.start_repeat(&self.handle, key, Ui::key_again);
        } else {
            self.keyboard.stop_repeat(&self.handle, None);
        }
        self.typed(k, &text);
    }

    fn key_again(&mut self, key: u32) {
        let (k, text) = self.keyboard.translate(key);
        self.typed(k, &text);
    }

    fn typed(&mut self, key: Key, text: &str) {
        let action = self.app.key(key, self.keyboard.mods(), text);
        self.apply(action, None);
    }
}

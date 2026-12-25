//! The window and its event loop. Everything sleeps until something
//! happens: input, an answer of the worker, a change on the disk.

mod act;
mod app;
#[cfg(test)]
mod app_tests;
mod clip;
mod keyboard;
mod layout;
mod menu;
#[cfg(test)]
mod preview_tests;
mod render;
mod render_files;
mod watch;
mod window;
mod wl;

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use niwoe_folder::browser::View;
use niwoe_folder::previewer::{Previewer, Request};
use niwoe_folder::worker::{Done, Job, Worker};
use niwoe_scene::keys;
use niwoe_scene::Style;
use smithay_client_toolkit::reexports::calloop::channel::{channel, Event, Sender};
use smithay_client_toolkit::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay_client_toolkit::reexports::calloop::{EventLoop, LoopHandle, RegistrationToken};
use smithay_client_toolkit::reexports::calloop_wayland_source::WaylandSource;

use crate::open::Start;
use crate::settings::Settings;
use app::{Action, App};
use clip::Clipboard;
use keyboard::Keyboard;
use watch::Watch;
use window::Window;
use wl::Wl;

pub const APP_ID: &str = "org.niwoe.Files";
const HOLD: Duration = Duration::from_millis(niwoe_tokens::Files::DEFAULT.hold);

pub struct Ui {
    running: bool,
    handle: LoopHandle<'static, Ui>,
    wl: Wl,
    window: Window,
    app: App,
    worker: Worker,
    previewer: Previewer,
    keyboard: Keyboard,
    clipboard: Clipboard,
    watch: Option<Watch>,
    pointer: (f64, f64),
    /// The last press of a button or key.
    serial: u32,
    starting: VecDeque<Start>,
    /// While a folder is read its predecessor stays in sight, for a moment
    /// at most: no flicker between two folders.
    held: Option<RegistrationToken>,
}

/// The look from NIWOE's settings, and the user's text size.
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

pub fn run(home: PathBuf, dir: PathBuf, name: Option<Box<str>>) -> Result<(), String> {
    let failed = |e: &dyn std::fmt::Display| e.to_string();
    let look = look();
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
    let worker = Worker::spawn(done.clone()).map_err(|e| failed(&e))?;
    let previewer = Previewer::spawn(done).map_err(|e| failed(&e))?;
    let texts = wire(&handle, |ui, text: String| {
        let action = ui.app.paste(&text);
        ui.apply(action, None);
    })?;
    watch::mounts(wire(&handle, |ui, ()| ui.read_places())?);

    let (wl, mut queue) = Wl::connect()?;
    let mut app = App::new(Settings::load(), home, dir.clone());
    match name {
        Some(name) => app.browser.reveal_in(dir, name),
        None => app.browser.start(),
    };
    let conn = wl.conn.clone();
    let mut ui = Ui {
        running: true,
        window: Window::open(&wl, look),
        wl,
        app,
        worker,
        previewer,
        keyboard: Keyboard::default(),
        clipboard: Clipboard::new(texts),
        watch: Watch::new(&handle),
        pointer: (0.0, 0.0),
        serial: 0,
        starting: VecDeque::new(),
        held: None,
        handle: handle.clone(),
    };
    ui.read_places();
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
    /// Something changed: draw as soon as the compositor wants a picture.
    fn redraw(&mut self) {
        self.window.dirty = true;
        self.draw();
    }

    fn draw(&mut self) {
        if self.held.is_some() {
            return;
        }
        let scale = self.window.scale();
        let generation = self.app.browser.generation;
        for want in self.app.wanted(scale) {
            self.previewer.send(Request {
                window: 0,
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
        self.window.draw(&self.wl, &self.app);
        self.wl.flush();
    }

    /// Ask for what the browser wants to show.
    fn read(&mut self) {
        let b = &self.app.browser;
        let (window, generation) = (0, b.generation);
        let latest = Arc::clone(&b.latest);
        let filters = Arc::clone(&b.filters);
        let home = self.app.home.clone();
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
            View::Recent => Job::Recent {
                window,
                generation,
                latest,
                filters,
                home,
            },
        });
        if let Some(watch) = self.watch.as_mut() {
            watch.follow(&b.dir);
        }
        self.window.set_title(&self.app.window_title());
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
        if self.app.browser.view == View::Folder {
            self.app.browser.reload();
            self.read();
        }
    }

    fn read_places(&mut self) {
        self.worker.send(Job::Setup {
            window: 0,
            app_id: String::new(),
            theme: Arc::from(""),
            size: 0,
        });
    }

    fn done(&mut self, done: Done) {
        let listed = matches!(done, Done::Listed { .. });
        if !self.app.done(done) {
            return;
        }
        if listed && (!self.app.browser.loading || !self.app.browser.visible.is_empty()) {
            if let Some(token) = self.held.take() {
                self.handle.remove(token);
            }
        }
        self.redraw();
    }

    fn restyle(&mut self) {
        self.window.set_look(look());
        self.app.arrange();
        self.redraw();
    }

    fn apply(&mut self, action: Action, serial: Option<u32>) {
        match action {
            Action::None => return,
            Action::Redraw => {}
            Action::Read => self.read(),
            Action::Close => self.running = false,
            Action::Move => {
                if let (Some(seat), Some(serial)) = (&self.wl.seat, serial) {
                    self.window.toplevel._move(seat, serial);
                }
            }
            Action::Open(files) => self.launch(Start::Files(files)),
            Action::Window(dir) => self.launch(Start::Window(dir)),
            Action::Copy(text) => self.copy(text),
            Action::Paste => self.ask_clipboard(),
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
        self.window.point(&self.wl, x, y);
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
        let action = match which {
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
        let (k, _) = self.keyboard.translate(key);
        if keys::repeats(k) {
            self.keyboard.start_repeat(&self.handle, key);
        } else {
            self.keyboard.stop_repeat(&self.handle, None);
        }
        self.key(key);
    }

    fn key(&mut self, key: u32) {
        let (k, text) = self.keyboard.translate(key);
        let action = self.app.key(k, self.keyboard.mods(), &text);
        self.apply(action, None);
    }
}

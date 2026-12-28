//! The window and its event loop. Everything sleeps until something
//! happens; while a song plays a timer moves the time once a second, and
//! only as long as the compositor shows the window.

mod act;
mod app;
mod clip;
mod folder;
mod layout;
mod menu;
#[cfg(test)]
mod preview_tests;
mod render;
mod render_main;
mod watch;
mod window;
mod wl;

use niwoe_client::window as frame;
use niwoe_scene::window::Button;
use std::path::PathBuf;
use std::time::Duration;

use niwoe_scene::keys::{self, Key};
use niwoe_scene::Style;
use smithay_client_toolkit::reexports::calloop::channel::{channel, Event, Sender};
use smithay_client_toolkit::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay_client_toolkit::reexports::calloop::{EventLoop, LoopHandle, RegistrationToken};
use smithay_client_toolkit::reexports::calloop_wayland_source::WaylandSource;

use crate::covers::Covers;
use crate::player::{Change, Player, Said};
use crate::scan::{Found, Scanner};
use crate::store::{self, Settings};
use crate::youtube;
use app::{Action, App};
use clip::Clipboard;
use layout::Target;
use niwoe_client::keyboard::Keyboard;
use watch::Watch;
use window::Window;
use wl::Wl;

pub const APP_ID: &str = "org.niwoe.Music";

pub struct Ui {
    running: bool,
    presses: frame::Presses,
    handle: LoopHandle<'static, Ui>,
    wl: Wl,
    window: Window,
    app: App,
    covers: Covers,
    scanner: Scanner,
    keyboard: Keyboard,
    clipboard: Clipboard,
    watch: Option<Watch>,
    pointer: (f64, f64),
    tick: Option<RegistrationToken>,
    hits: Sender<youtube::Answer>,
    folders: Sender<Option<PathBuf>>,
    choosing: bool,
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

pub fn run() -> Result<(), String> {
    let failed = |e: &dyn std::fmt::Display| e.to_string();
    let look = look();
    let settings = Settings::load();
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
    let said = wire(&handle, Ui::said)?;
    let covers = Covers::spawn(wire(&handle, |ui, ready| {
        if ui.covers.take(ready) {
            ui.redraw();
        }
    })?)
    .map_err(|e| failed(&e))?;
    let scanner = Scanner::spawn(wire(&handle, Ui::found)?).map_err(|e| failed(&e))?;
    let hits = wire(&handle, |ui, answer| {
        ui.app.tube_answers(answer);
        ui.redraw();
    })?;
    let folders = wire(&handle, Ui::folder_chosen)?;
    let texts = wire(&handle, |ui, text: String| {
        let action = ui.app.paste(&text);
        ui.apply(action, None);
    })?;

    let (wl, mut queue) = Wl::connect()?;
    let player = Player::new(said, settings.volume, settings.shuffle);
    let app = App::new(settings, store::load_lists(), player);
    let conn = wl.conn.clone();
    let mut ui = Ui {
        running: true,
        presses: Default::default(),
        window: Window::open(&wl, look),
        wl,
        app,
        covers,
        scanner,
        keyboard: Keyboard::default(),
        clipboard: Clipboard::new(texts),
        watch: Watch::new(&handle),
        pointer: (0.0, 0.0),
        tick: None,
        hits,
        folders,
        choosing: false,
        handle: handle.clone(),
    };
    // Whether the compositor blurs is known before the first picture.
    queue.roundtrip(&mut ui).map_err(|e| failed(&e))?;
    WaylandSource::new(conn, queue)
        .insert(handle)
        .map_err(|e| failed(&e))?;
    ui.scanner.read(&ui.app.settings.folders);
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
        self.covers.begin();
        self.window.draw(&self.wl, &self.app, &mut self.covers);
        self.wl.flush();
        self.count_seconds();
    }

    /// The next step of the time, while it runs and can be seen.
    fn count_seconds(&mut self) {
        if self.tick.is_some() || !self.app.player.runs() || self.window.unseen() {
            return;
        }
        let time = self.app.player.time();
        let left = Duration::from_secs_f64((1.02 - time.fract()).max(0.02));
        self.tick = self
            .handle
            .insert_source(Timer::from_duration(left), |_, _, ui| {
                ui.tick = None;
                ui.redraw();
                TimeoutAction::Drop
            })
            .ok();
    }

    fn said(&mut self, said: Said) {
        match self.app.player.said(said) {
            Change::Nothing => return,
            Change::Redraw => {}
            Change::Song => self.app.arrange(),
            Change::Failed => self.app.failed = true,
        }
        self.redraw();
    }

    fn found(&mut self, found: Found) {
        match found {
            Found::Library(library, away) => {
                self.covers.forget_missing();
                self.app.found(library, away);
            }
            Found::Done => {
                self.app.reading = false;
                let app = &self.app;
                let roots = &app.settings.folders;
                let new = self.watch.as_mut().map(|w| w.follow(&app.library, roots));
                if new == Some(true) {
                    // Something may have come in before the watch was set.
                    self.read_soon();
                }
            }
        }
        self.redraw();
    }

    fn folder_chosen(&mut self, folder: Option<PathBuf>) {
        self.choosing = false;
        let Some(folder) = folder else { return };
        let folders = &mut self.app.settings.folders;
        if !folders.contains(&folder) {
            folders.push(folder);
            self.app.settings.save();
            self.app.reading = true;
            self.app.refresh();
            self.scanner.read(&self.app.settings.folders);
        }
        self.redraw();
    }

    fn restyle(&mut self) {
        self.window.set_look(look());
        self.app.refresh();
        self.redraw();
    }

    fn apply(&mut self, action: Action, serial: Option<u32>) {
        match action {
            Action::None => return,
            Action::Redraw => {}
            Action::Close => self.running = false,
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
            Action::Copy(text) => self.copy(text),
            Action::Paste => self.ask_clipboard(),
            Action::Read => self.scanner.read(&self.app.settings.folders),
            Action::ChooseFolder => {
                if !self.choosing {
                    self.choosing = folder::pick(self.folders.clone());
                }
            }
            Action::SearchTube(query, number) => {
                youtube::search(&query, number, self.hits.clone());
            }
        }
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
        let (x, y) = self.pointer;
        if pressed && self.window.resize(&self.wl, serial) {
            return;
        }
        let action = if pressed {
            let shift = self.keyboard.mods().shift;
            self.app.press(x, y, shift)
        } else {
            self.app.release(x, y)
        };
        self.apply(action, Some(serial));
    }

    fn context(&mut self) {
        let (x, y) = self.pointer;
        let action = self.app.context(x, y);
        self.apply(action, None);
    }

    /// The mouse's own button for going back.
    fn button_back(&mut self) {
        let hover = self.app.hover;
        if hover != Target::None && self.app.go_back() {
            self.redraw();
        }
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
        if keys::repeats(k) && k != Key::Space {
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

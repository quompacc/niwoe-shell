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

use std::path::PathBuf;
use std::time::Duration;

use niwoe_scene::keys::{self, Key};
use smithay_client_toolkit::reexports::calloop::channel::Sender;
use smithay_client_toolkit::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay_client_toolkit::reexports::calloop::{EventLoop, LoopHandle, RegistrationToken};

use crate::covers::Covers;
use crate::player::{Change, Player, Said};
use crate::scan::{Found, Scanner};
use crate::store::{self, Settings};
use crate::youtube;
use app::{Action, App};
use clip::Clipboard;
use layout::Target;
use niwoe_client::keyboard::Keyboard;
use niwoe_client::look::Look;
use niwoe_client::pane::{Kind, Pane};
use niwoe_client::program::{self, channel_to, Other, Parts, Program, Scroll};
use niwoe_client::wl::Wl;
use niwoe_tokens::Music;
use render::Frame;
use watch::Watch;
use wayland_client::protocol::wl_seat::WlSeat;

pub const APP_ID: &str = "org.niwoe.Music";
const M: Music = Music::DEFAULT;
/// The window itself.
const WINDOW: Kind = Kind {
    app_id: APP_ID,
    memory: c"niwoe-music",
    size: (M.width, M.height),
    min: (M.min_width, M.min_height),
    glass: true,
};

pub struct Ui {
    running: bool,
    handle: LoopHandle<'static, Ui>,
    wl: Wl<Ui>,
    window: Pane,
    scratch: Option<tiny_skia::Pixmap>,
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

pub fn run() -> Result<(), String> {
    let failed = |e: &dyn std::fmt::Display| e.to_string();
    let look = Look::load();
    let settings = Settings::load();
    let mut event_loop: EventLoop<'static, Ui> = EventLoop::try_new().map_err(|e| failed(&e))?;
    let handle = event_loop.handle();

    let said = channel_to(&handle, Ui::said)?;
    let covers = Covers::spawn(channel_to(&handle, |ui, ready| {
        if ui.covers.take(ready) {
            ui.redraw();
        }
    })?)
    .map_err(|e| failed(&e))?;
    let scanner = Scanner::spawn(channel_to(&handle, Ui::found)?).map_err(|e| failed(&e))?;
    let hits = channel_to(&handle, |ui, answer| {
        ui.app.tube_answers(answer);
        ui.redraw();
    })?;
    let folders = channel_to(&handle, Ui::folder_chosen)?;
    let texts = channel_to(&handle, |ui, text: String| {
        let action = ui.app.paste(&text);
        ui.apply(action, None);
    })?;

    let (wl, queue) = Wl::connect()?;
    let player = Player::new(said, settings.volume, settings.shuffle);
    let app = App::new(settings, store::load_lists(), player);
    let mut ui = Ui {
        running: true,
        window: Pane::open(&wl, WINDOW, &look),
        scratch: Default::default(),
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
    ui.scanner.read(&ui.app.settings.folders);
    program::run(&mut ui, queue, &mut event_loop)?;
    Ok(())
}

impl Ui {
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
        self.window.set_look(&Look::load());
        self.app.refresh();
        self.redraw();
    }

    fn apply(&mut self, action: Action, serial: Option<u32>) {
        match action {
            Action::None => return,
            Action::Redraw => {}
            Action::Close => self.running = false,
            Action::Move => self.window.grab(&self.wl, self.app.frame, serial),
            Action::Frame(button) => self.window.ask(self.app.frame, button),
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
}

impl Program for Ui {
    fn parts(&mut self) -> Parts<'_, Ui> {
        Parts {
            wl: &mut self.wl,
            pane: &mut self.window,
            keyboard: &mut self.keyboard,
            handle: &self.handle,
            buttons: &mut self.app.frame,
            serial: &mut self.clipboard.serial,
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
        self.running = false;
    }

    // The space key pauses, once.
    fn repeats(&self, key: Key) -> bool {
        keys::repeats(key) && key != Key::Space
    }

    fn other_button(&mut self, which: Other, pressed: bool) {
        if !pressed {
            return;
        }
        match which {
            Other::Right => {
                let (x, y) = self.pointer;
                let action = self.app.context(x, y);
                self.apply(action, None);
            }
            Other::Back => {
                if self.app.hover != Target::None && self.app.go_back() {
                    self.redraw();
                }
            }
            // Nothing opens in a second window, and no way leads on.
            Other::Middle | Other::Forward => {}
        }
    }

    fn seated(&mut self, seat: &WlSeat) {
        if self.clipboard.device.is_none() {
            let data = self.wl.data.as_ref();
            self.clipboard.device = data.map(|d| d.get_data_device(seat, &self.wl.qh, ()));
        }
    }

    fn draw(&mut self) {
        self.covers.begin();
        let (app, covers) = (&self.app, &mut self.covers);
        let scratch = &mut self.scratch;
        self.window.draw(&self.wl, |on| {
            let mut frame = Frame {
                style: on.style,
                ground: on.ground,
                covers,
                scratch,
            };
            render::render(on.pixels, on.width, on.height, app, &mut frame);
        });
        self.wl.flush();
        self.count_seconds();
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
            let shift = self.keyboard.mods().shift;
            self.app.press(x, y, shift)
        } else {
            self.app.release(x, y)
        };
        self.apply(action, Some(serial));
    }

    fn scrolled(&mut self, scroll: Scroll) {
        if scroll.sideways {
            return;
        }
        let (x, y) = self.pointer;
        if self.app.wheel(scroll.steps(), x, y) {
            self.redraw();
        }
    }

    fn typed(&mut self, key: Key, text: String) {
        let action = self.app.key(key, self.keyboard.mods(), &text);
        self.apply(action, None);
    }
}

niwoe_client::program!(Ui);

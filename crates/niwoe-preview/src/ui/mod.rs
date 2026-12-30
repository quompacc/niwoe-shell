//! The window and its event loop. Everything sleeps until something
//! happens: input, an answer of a thread, a change on the disk.

mod clip;
mod open;
mod pick;
mod print;
mod watch;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use niwoe_folder::crew::{Crew, Rule};
use niwoe_i18n::t;
use niwoe_scene::keys;
use smithay_client_toolkit::reexports::calloop::channel::Sender;
use smithay_client_toolkit::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay_client_toolkit::reexports::calloop::{EventLoop, LoopHandle, RegistrationToken};
use wayland_protocols::wp::cursor_shape::v1::client::wp_cursor_shape_device_v1::Shape as Cursor;

use crate::app::{Action, App, Picture, M};
use crate::faces::Faces;
use crate::file::{self, Loaded, Saved};
use crate::libre;
use crate::model::Shown;
use crate::office;
use crate::pdf::{self, Opened, Text};
use crate::point::Shape;
use crate::sheets::Wanted;
use crate::solid;
use clip::Clipboard;
use niwoe_client::keyboard::Keyboard;
use niwoe_client::look::Look;
use niwoe_client::pane::{Kind, Pane};
use niwoe_client::program::{self, channel_to, Other, Parts, Program, Scroll};
use niwoe_client::start::in_thread;
use niwoe_client::wl::Wl;
use niwoe_tokens::Preview;
use open::{load, opener};
pub use open::{own_picture, picture, PICTURE_PX};
use watch::Watch;
use wayland_client::protocol::wl_seat::WlSeat;

pub const APP_ID: &str = "org.niwoe.Preview";
/// The window itself.
const WINDOW: Kind = Kind {
    app_id: APP_ID,
    memory: c"niwoe-preview",
    size: (M.width, M.height),
    min: (M.min_width, M.min_height),
    glass: false,
};
/// How often the text moves on while it is selected past the edge.
const PULL: Duration = Duration::from_millis(40);
/// The window waits this long for the size of a PDF's first page.
const FIRST: Duration = Duration::from_millis(250);

/// Pictures of a text: a page can name hundreds, and large ones.
const PICTURES: Rule = Rule {
    name: "pictures",
    usual: 2,
    patience: Duration::from_secs(15),
    most: 4,
    newest_first: false,
};

/// Answers of the threads.
enum Got {
    Loaded(Result<Loaded, String>),
    /// It is a PDF.
    Opened(Result<Opened, String>),
    /// Texts of its pages, from this one on.
    Texts(u32, usize, Vec<Text>),
    Drawn(Wanted, Option<tiny_skia::Pixmap>),
    /// It is a 3D body.
    Solid(Result<solid::Opened, String>),
    Viewed(Shown),
    /// It is a text or a table of an office program.
    Office(Result<office::Opened, String>),
    /// Printing was asked for; why it did not work.
    Printed(Result<(), String>),
    Saved(Result<Saved, String>),
    Pasted(String),
    /// Where to save, if the user chose a place.
    Picked(Result<Option<PathBuf>, String>),
    Pictured(String, Picture),
}

pub struct Ui {
    running: bool,
    handle: LoopHandle<'static, Ui>,
    wl: Wl<Ui>,
    window: Pane,
    app: App,
    keyboard: Keyboard,
    clipboard: Clipboard,
    got: Sender<Got>,
    watch: Option<Watch>,
    /// Reads the pictures of a text, a few at a time.
    pictures: Crew<Box<dyn FnOnce() + Send>>,
    /// The last press of a button or key.
    serial: u32,
    /// Waits for the compositor's leave to come to the front.
    starting: Vec<Command>,
    pulling: bool,
    /// Takes the word at the lower edge away.
    telling: Option<(String, RegistrationToken)>,
    /// The dialog for a name is open.
    asking: bool,
}

/// As high as the first page of a PDF is at its width.
fn sheet_size((w, h): (f32, f32)) -> (i32, i32) {
    let high = (M.sheet_width as f32 * h / w).round() as i32;
    (M.sheet_width, high.max(M.min_height))
}

pub fn run(path: Option<PathBuf>) -> Result<(), String> {
    let failed = |e: &dyn std::fmt::Display| e.to_string();
    let mut event_loop: EventLoop<'static, Ui> = EventLoop::try_new().map_err(|e| failed(&e))?;
    let handle = event_loop.handle();
    let got = channel_to(&handle, Ui::got)?;
    // Read while the window opens.
    let sheet = path.clone().and_then(|path| load(path, got.clone()));
    let look = Look::load();
    let faces = Faces::load(&look.font).ok_or("no font")?;
    let (wl, queue) = Wl::connect()?;
    let office = path.as_deref().is_some_and(office::is);
    let mut app = App::new(path, faces);
    app.office = office && libre::is_there();
    let mut ui = Ui {
        running: true,
        window: Pane::open(&wl, WINDOW, &look),
        wl,
        app,
        keyboard: Keyboard::default(),
        clipboard: Clipboard::default(),
        got,
        watch: watch::new(&handle),
        pictures: Crew::new(PICTURES, || {
            Box::new(|work: Box<dyn FnOnce() + Send>| work())
        }),
        serial: 0,
        starting: Vec::new(),
        pulling: false,
        telling: None,
        asking: false,
        handle: handle.clone(),
    };
    if let Some(size) = sheet.and_then(|s| s.recv_timeout(FIRST).ok()) {
        ui.window.open_with(sheet_size(size));
    }
    ui.renamed();
    program::run(&mut ui, queue, &mut event_loop)?;
    Ok(())
}

impl Ui {
    fn got(&mut self, got: Got) {
        let action = match got {
            Got::Loaded(loaded) => {
                self.app.loaded(loaded);
                Action::Redraw
            }
            Got::Opened(opened) => {
                let there = opened.is_ok();
                self.app.opened(opened);
                if there {
                    self.read_texts();
                }
                Action::Redraw
            }
            Got::Texts(turn, first, texts) => {
                self.app.told_texts(turn, first, texts);
                match self.app.search.is_some() {
                    true => Action::Redraw,
                    false => Action::None,
                }
            }
            Got::Drawn(wanted, image) => {
                self.app.drawn(wanted, image);
                Action::Redraw
            }
            Got::Solid(opened) => {
                self.app.opened_solid(opened);
                Action::Redraw
            }
            Got::Office(opened) => {
                self.app.opened_office(opened);
                Action::Redraw
            }
            Got::Viewed(shown) => match self.app.viewed(shown) {
                true => Action::Redraw,
                false => Action::View,
            },
            Got::Printed(Ok(())) => Action::None,
            Got::Printed(Err(e)) => {
                self.app.told = Some(t!("Not printed: {error}", error = e));
                Action::Redraw
            }
            Got::Saved(saved) => self.app.saved(saved),
            Got::Pasted(text) => {
                self.app.pasted(&text);
                Action::Redraw
            }
            Got::Picked(picked) => {
                self.asking = false;
                match picked {
                    Ok(Some(path)) => {
                        let action = self.app.save_to(path);
                        self.renamed();
                        action
                    }
                    Ok(None) => {
                        self.app.not_saved();
                        Action::None
                    }
                    Err(e) => {
                        self.app.not_saved();
                        self.app.told = Some(e);
                        Action::Redraw
                    }
                }
            }
            Got::Pictured(address, picture) => {
                self.app.pictured(address, picture);
                Action::Redraw
            }
        };
        self.apply(action, None);
    }

    fn read_texts(&self) {
        let turn = self.app.sheets.as_ref().map_or(0, |s| s.turn);
        let (path, got) = (self.app.path.clone(), self.got.clone());
        in_thread("texts", move || {
            pdf::texts(&path.unwrap_or_default(), |first, texts| {
                got.send(Got::Texts(turn, first, texts)).is_ok()
            });
        });
    }

    /// The window shows another file now.
    fn renamed(&mut self) {
        self.window.set_title(&self.app.title());
        self.follow();
    }

    fn follow(&mut self) {
        let dir = self.app.path.as_deref().and_then(Path::parent);
        if let (Some(watch), Some(dir)) = (self.watch.as_mut(), dir) {
            watch.followed.follow(dir);
        }
    }

    /// The next picture of a body.
    fn draw_view(&mut self) {
        if let Some(wanted) = self.app.wanted_view() {
            let (ink, got) = (Preview::body_ink(self.window.palette()), self.got.clone());
            in_thread("view", move || {
                let _ = got.send(Got::Viewed(wanted.draw(ink)));
            });
        }
    }

    /// The word at the lower edge goes after a while.
    fn tell(&mut self) {
        let told = self.app.told.as_deref();
        if told == self.telling.as_ref().map(|t| t.0.as_str()) {
            return;
        }
        if let Some((_, token)) = self.telling.take() {
            self.handle.remove(token);
        }
        let Some(told) = told.map(str::to_owned) else {
            return;
        };
        let timer = Timer::from_duration(Duration::from_millis(M.told));
        let token = self.handle.insert_source(timer, |_, _, ui| {
            ui.telling = None;
            ui.app.told = None;
            ui.redraw();
            TimeoutAction::Drop
        });
        self.telling = token.ok().map(|token| (told, token));
    }

    fn apply(&mut self, action: Action, serial: Option<u32>) {
        match action {
            Action::None => return self.tell(),
            Action::Redraw => {}
            Action::View => {
                self.tell();
                return self.draw_view();
            }
            Action::Close => self.running = false,
            Action::Move => self.window.grab(&self.wl, self.app.frame, serial),
            Action::Frame(button) => self.window.ask(self.app.frame, button),
            Action::Copy(text) => self.copy(text),
            Action::Paste => self.ask_clipboard(),
            Action::Save => {
                if let Some((path, text, format)) = self.app.writes() {
                    let got = self.got.clone();
                    in_thread("save", move || {
                        let saved = file::save(&path, &text, format);
                        let _ = got.send(Got::Saved(saved));
                    });
                }
            }
            Action::SaveAs => {
                if !std::mem::replace(&mut self.asking, true) {
                    let got = self.got.clone();
                    let path = self.app.path.clone();
                    let name = self.app.name.clone();
                    pick::name(path, name, move |picked| {
                        let _ = got.send(Got::Picked(picked));
                    });
                }
            }
            Action::Load => {
                if let Some(path) = self.app.path.clone() {
                    load(path, self.got.clone());
                }
            }
            Action::Print => {
                if let Some(path) = self.app.path.clone() {
                    let got = self.got.clone();
                    print::file(path, self.app.name.clone(), move |done| {
                        let _ = got.send(Got::Printed(done));
                    });
                }
            }
            Action::Office => {
                let path = self.app.path.clone().unwrap_or_default();
                match libre::command(&path) {
                    Some(command) => self.launch(command),
                    None => in_thread("store", libre::store),
                }
            }
            Action::Follow(address) => {
                let mut command = Command::new("xdg-open");
                command.arg(address);
                self.launch(command);
            }
            Action::File(path) => {
                if let Some(command) = opener(&path) {
                    self.launch(command);
                }
            }
        }
        self.tell();
        self.redraw();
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
        for command in self.starting.drain(..) {
            niwoe_client::start::run(command, token);
        }
    }

    fn restyle(&mut self) {
        let look = Look::load();
        if let Some(faces) = Faces::load(&look.font) {
            self.app.faces = faces;
            self.app.cell = 0.0;
        }
        self.window.set_look(&look);
        self.app.recoloured();
        self.redraw();
    }

    fn follow_pull(&mut self) {
        if self.pulling || !self.app.pulls() {
            return;
        }
        let timer = Timer::from_duration(PULL);
        let started = self.handle.insert_source(timer, |_, _, ui| {
            if ui.app.pulled() {
                ui.redraw();
                return TimeoutAction::ToDuration(PULL);
            }
            ui.pulling = false;
            TimeoutAction::Drop
        });
        self.pulling = started.is_ok();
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
            serial: &mut self.serial,
        }
    }

    fn running(&self) -> bool {
        self.running
    }

    fn resized(&mut self, width: i32, height: i32) {
        self.app.resize(width as f32, height as f32);
    }

    fn close(&mut self) {
        self.apply(Action::Close, None);
    }

    fn may_start(&mut self, token: &str) {
        self.start(Some(token));
    }

    fn cursor(&self) -> Cursor {
        match self.app.shape() {
            Shape::Arrow => Cursor::Default,
            Shape::Text => Cursor::Text,
            Shape::Hand => Cursor::Pointer,
        }
    }

    fn repeats(&self, key: keys::Key) -> bool {
        keys::repeats(key) || key == keys::Key::Enter
    }

    fn seated(&mut self, seat: &WlSeat) {
        if self.clipboard.device.is_none() {
            let data = self.wl.data.as_ref();
            self.clipboard.device = data.map(|d| d.get_data_device(seat, &self.wl.qh, ()));
        }
    }

    fn draw(&mut self) {
        let app = &mut self.app;
        self.window.draw(&self.wl, |on| {
            app.rescale(on.scale);
            crate::render::render(on.pixels, app, on.style);
        });
        for (address, path) in self.app.wanted() {
            let got = self.got.clone();
            let own = self.app.wanted_picture(&address);
            self.pictures.send(Box::new(move || {
                let picture = match own {
                    Some(own) => own_picture(&own),
                    None => picture(path.as_deref()),
                };
                let _ = got.send(Got::Pictured(address, picture));
            }));
        }
        if let Some(wanted) = self.app.wanted_sheet() {
            let (path, got) = (self.app.path.clone(), self.got.clone());
            in_thread("page", move || {
                let image = pdf::draw(&path.unwrap_or_default(), wanted.page, wanted.dots);
                let _ = got.send(Got::Drawn(wanted, image));
            });
        }
        self.draw_view();
        self.wl.flush();
    }

    fn pointer_moved(&mut self, x: f64, y: f64) {
        let action = self.app.moved(x, y);
        let serial = self.serial;
        if action != Action::None {
            self.apply(action, Some(serial));
        }
        self.follow_pull();
    }

    fn pointer_left(&mut self) {
        if self.app.left() {
            self.redraw();
        }
    }

    fn button(&mut self, serial: u32, time: u32, pressed: bool) {
        let (x, y) = self.app.pointer;
        let action = if pressed {
            self.app.press(x, y, time, self.keyboard.mods())
        } else {
            self.app.release(x, y)
        };
        self.apply(action, Some(serial));
    }

    fn other_button(&mut self, which: Other, pressed: bool) {
        // One file has no way back.
        if matches!(which, Other::Back | Other::Forward) {
            return;
        }
        let action = self.app.side_button(pressed);
        self.apply(action, None);
    }

    /// By steps of a wheel, or by pixels of a touchpad.
    fn scrolled(&mut self, scroll: Scroll) {
        let (sideways, value) = (scroll.sideways, scroll.by);
        let steps = scroll.wheel.then(|| scroll.steps());
        let by = match steps {
            Some(steps) => steps as f32 * M.wheel_rows as f32 * self.app.line_height(),
            None => value as f32,
        };
        let mods = self.keyboard.mods();
        if self.app.model.is_some() {
            if !sideways && self.app.card.is_none() {
                let steps = steps.unwrap_or(value / 40.0) as f32;
                let (x, y) = self.app.pointer;
                let by = M.zoom_step.powf(-steps);
                let action = self.app.zoom_solid(by, (x as f32, y as f32));
                self.apply(action, None);
            }
            return;
        }
        if mods.ctrl && !sideways && self.app.sheets.is_some() {
            // One step of a wheel is one step larger or smaller.
            let steps = steps.unwrap_or(value / 40.0) as f32;
            let by = M.zoom_step.powf(-steps);
            let y = self.app.pointer.1 as f32;
            let action = self.app.zoomed(Some(by), y);
            return self.apply(action, None);
        }
        let sideways = sideways || mods.shift;
        if self.app.scrolled(sideways, by) {
            self.redraw();
        }
    }

    fn typed(&mut self, key: keys::Key, text: String) {
        let action = self.app.key(key, self.keyboard.mods(), &text);
        self.apply(action, None);
    }
}

niwoe_client::program!(Ui);

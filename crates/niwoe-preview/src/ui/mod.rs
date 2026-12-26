//! The window and its event loop. Everything sleeps until something
//! happens: input, an answer of a thread, a change on the disk.

mod clip;
mod keyboard;
mod pick;
mod print;
mod watch;
mod window;
mod wl;

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::Receiver;
use std::time::Duration;

use niwoe_folder::preview::{self, Preview};
use niwoe_i18n::t;
use niwoe_scene::{keys, Style};
use niwoe_sys::activation::TOKEN;
use smithay_client_toolkit::reexports::calloop::channel::{channel, Event, Sender};
use smithay_client_toolkit::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay_client_toolkit::reexports::calloop::{EventLoop, LoopHandle, RegistrationToken};
use smithay_client_toolkit::reexports::calloop_wayland_source::WaylandSource;
use wayland_protocols::wp::cursor_shape::v1::client::wp_cursor_shape_device_v1::Shape as Cursor;

use crate::app::{Action, App, Picture, M};
use crate::faces::Faces;
use crate::file::{self, Loaded, Saved};
use crate::model::Shown;
use crate::pdf::{self, Opened, Text};
use crate::point::Shape;
use crate::sheets::Wanted;
use crate::solid;
use clip::Clipboard;
use keyboard::Keyboard;
use watch::Watch;
use window::Window;
use wl::Wl;

pub const APP_ID: &str = "org.niwoe.Preview";
/// How often the text moves on while it is selected past the edge.
const PULL: Duration = Duration::from_millis(40);
/// The longer side pictures of a page are read at.
const PICTURE_PX: u32 = 1536;
/// The window waits this long for the size of a PDF's first page.
const FIRST: Duration = Duration::from_millis(250);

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
    wl: Wl,
    window: Window,
    app: App,
    keyboard: Keyboard,
    clipboard: Clipboard,
    got: Sender<Got>,
    watch: Option<Watch>,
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

fn in_thread(name: &str, work: impl FnOnce() + Send + 'static) {
    if let Err(e) = std::thread::Builder::new().name(name.into()).spawn(work) {
        tracing::warn!("{name}: {e}");
    }
}

/// The look from NIWOE's settings, the user's text size and the font.
fn look() -> (Style, u32, String) {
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
    let style = Style::from_theme(theme);
    (style, theme.fonts.text_percent, theme.fonts.ui.clone())
}

pub fn run(path: Option<PathBuf>) -> Result<(), String> {
    let failed = |e: &dyn std::fmt::Display| e.to_string();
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
    // Read while the window opens.
    let sheet = path.clone().and_then(|path| load(path, got.clone()));
    let (style, percent, font) = look();
    let faces = Faces::load(&font).ok_or("no font")?;
    let (wl, mut queue) = Wl::connect()?;
    let conn = wl.conn.clone();
    let mut ui = Ui {
        running: true,
        window: Window::open(&wl, (style, percent)),
        wl,
        app: App::new(path, faces),
        keyboard: Keyboard::default(),
        clipboard: Clipboard::default(),
        got,
        watch: Watch::new(&handle),
        serial: 0,
        starting: Vec::new(),
        pulling: false,
        telling: None,
        asking: false,
        handle: handle.clone(),
    };
    if let Some(size) = sheet.and_then(|s| s.recv_timeout(FIRST).ok()) {
        ui.window.want_sheet(size);
    }
    ui.renamed();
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

/// For a PDF the size of the first page comes ahead.
fn load(path: PathBuf, got: Sender<Got>) -> Option<Receiver<(f32, f32)>> {
    if solid::is(&path) {
        in_thread("load", move || {
            drop(got.send(Got::Solid(solid::open(&path))))
        });
        return None;
    }
    if !pdf::is(&path) {
        in_thread("load", move || {
            drop(got.send(Got::Loaded(file::load(&path))))
        });
        return None;
    }
    let (first, size) = std::sync::mpsc::channel();
    in_thread("load", move || {
        if let Some(size) = pdf::first(&path) {
            let _ = first.send(size);
        }
        drop(got.send(Got::Opened(pdf::open(&path))))
    });
    Some(size)
}

/// A picture of the page, from this machine only.
fn picture(path: Option<&Path>) -> Picture {
    let Some((path, meta)) = path.and_then(|p| Some((p, std::fs::metadata(p).ok()?))) else {
        return Picture::Missing;
    };
    let name = path.to_string_lossy().to_ascii_lowercase();
    let mime = match name.rsplit('.').next() {
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("svg") => "image/svg+xml",
        _ => return Picture::Missing,
    };
    match preview::make(path, mime, 0, meta.len(), PICTURE_PX) {
        Preview::Image {
            image,
            width,
            height,
        } if width > 0 && height > 0 => Picture::There(image, width as f32, height as f32),
        _ => Picture::Missing,
    }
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
        let dir = self.app.path.as_deref().and_then(Path::parent);
        if let (Some(watch), Some(dir)) = (self.watch.as_mut(), dir) {
            watch.follow(dir);
        }
    }

    fn redraw(&mut self) {
        self.window.dirty = true;
        self.draw();
    }

    fn draw(&mut self) {
        self.window.draw(&self.wl, &mut self.app);
        for (address, path) in self.app.wanted() {
            let got = self.got.clone();
            in_thread("picture", move || {
                let picture = picture(path.as_deref());
                let _ = got.send(Got::Pictured(address, picture));
            });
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

    /// The next picture of a body.
    fn draw_view(&mut self) {
        if let Some(wanted) = self.app.wanted_view() {
            let (ink, got) = (self.window.body_ink(), self.got.clone());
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
            Action::Move => {
                if let (Some(seat), Some(serial)) = (&self.wl.seat, serial) {
                    self.window.toplevel._move(seat, serial);
                }
            }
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
        let (style, percent, font) = look();
        if let Some(faces) = Faces::load(&font) {
            self.app.faces = faces;
            self.app.cell = 0.0;
        }
        self.window.set_look((style, percent));
        self.app.recoloured();
        self.redraw();
    }

    fn cursor(&mut self) {
        let shape = match self.app.shape() {
            Shape::Arrow => Cursor::Default,
            Shape::Text => Cursor::Text,
            Shape::Hand => Cursor::Pointer,
        };
        self.wl.set_cursor(shape);
    }

    fn pointer_moved(&mut self, x: f64, y: f64) {
        let edge = self.window.point(x, y);
        let (x, y) = self.window.zoom.point((x, y));
        let action = self.app.moved(x, y);
        match edge {
            Some(shape) => self.wl.set_cursor(shape),
            None => self.cursor(),
        }
        let serial = self.serial;
        if action != Action::None {
            self.apply(action, Some(serial));
        }
        self.follow_pull();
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

    fn pointer_left(&mut self) {
        if self.app.left() {
            self.redraw();
        }
    }

    fn button(&mut self, serial: u32, time: u32, pressed: bool) {
        if pressed && self.window.resize(&self.wl, serial) {
            return;
        }
        let (x, y) = self.app.pointer;
        let action = if pressed {
            self.app.press(x, y, time, self.keyboard.mods())
        } else {
            self.app.release(x, y)
        };
        self.apply(action, Some(serial));
        self.cursor();
    }

    fn side_button(&mut self, pressed: bool) {
        let action = self.app.side_button(pressed);
        self.apply(action, None);
    }

    /// By steps of a wheel, or by pixels of a touchpad.
    fn scrolled(&mut self, sideways: bool, value: f64, steps: Option<f64>) {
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
            self.cursor();
            self.redraw();
        }
    }

    fn key_pressed(&mut self, key: u32) {
        let Some((k, text)) = self.keyboard.press(key) else {
            return;
        };
        if keys::repeats(k) || k == keys::Key::Enter {
            self.keyboard.start_repeat(&self.handle, key);
        } else {
            self.keyboard.stop_repeat(&self.handle, None);
        }
        self.typed(k, &text);
    }

    fn key_again(&mut self, key: u32) {
        let (k, text) = self.keyboard.translate(key);
        self.typed(k, &text);
    }

    fn typed(&mut self, key: keys::Key, text: &str) {
        let action = self.app.key(key, self.keyboard.mods(), text);
        self.apply(action, None);
    }
}

/// How a file that a page links to is opened: texts here, everything else
/// is shown in its folder. Nothing is started by a click in a text.
fn opener(path: &Path) -> Option<Command> {
    let meta = std::fs::metadata(path).ok()?;
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let text = meta.is_file() && (pdf::is(path) || solid::is(path) || file::load(path).is_ok());
    if text && !name.ends_with(".desktop") {
        let own = std::env::current_exe().unwrap_or_else(|_| "niwoe-preview".into());
        let mut command = Command::new(own);
        command.arg("--").arg(path);
        return Some(command);
    }
    let mut command = Command::new("niwoe-files");
    if !meta.is_dir() {
        command.arg("--select");
    }
    command.arg(path);
    Some(command)
}

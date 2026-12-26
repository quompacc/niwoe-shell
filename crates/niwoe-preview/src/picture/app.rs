//! One window, the picture in it, what input does to them.
//!
//! Event-driven: the loop sleeps until input, a finished job or a timer
//! (hiding the controls, a moving picture's next frame, the end of a
//! resize). Nothing is drawn while nothing changes.

use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::time::Duration;

use niwoe_i18n::t;
use niwoe_scene::Style;
use niwoe_sys::hidpi::SurfaceScale;
use niwoe_tokens::{Color, Viewer};
use smithay_client_toolkit::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay_client_toolkit::reexports::calloop::{LoopHandle, RegistrationToken};
use wayland_client::protocol::{wl_buffer::WlBuffer, wl_surface::WlSurface};
use wayland_protocols::xdg::shell::client::{xdg_surface::XdgSurface, xdg_toplevel::XdgToplevel};

use crate::faces::Faces;
use crate::picture::controls::{note, Said};
use crate::picture::decode::Picture;
use crate::picture::folder;
use crate::picture::keys::Keys;
use crate::picture::paint::drawn;
use crate::picture::pointer::Pointer;
use crate::picture::raster::Raster;
use crate::picture::surface::{Buffer, Layer, Retired};
use crate::picture::view::{follow, Grip, Room, View};
use crate::picture::wl::Wl;
use crate::picture::worker::{fitting, Done, Job, Worker};

/// Not the preview's own: the window rule of pictures (no edge, for the
/// picture is the window) goes by it. The shell takes both for one program.
pub const APP_ID: &str = "org.niwoe.Viewer";
const V: Viewer = Viewer::DEFAULT;
/// A resize is over when no new size came for this long.
const SETTLED: Duration = Duration::from_millis(120);
/// A Wayland message holds 4096 bytes; a longer title would end the
/// connection.
const MAX_TITLE: usize = 512;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Configure {
    pub size: (i32, i32),
    pub fullscreen: bool,
    pub maximized: bool,
    pub resizing: bool,
}

/// What the window shows.
pub(crate) enum Shows {
    Nothing,
    Note,
    Picture(Box<Shown>),
}

pub(crate) struct Shown {
    pub picture: Picture,
    pub view: View,
    /// The picture's own pixels, made when they are needed.
    own: Option<Buffer>,
    /// The picture at the window's size.
    fitted: Option<Buffer>,
    /// The buffer on the surface is `fitted`.
    on_fitted: bool,
    frame: usize,
}

pub struct App {
    pub running: bool,
    pub handle: LoopHandle<'static, App>,
    pub wl: Wl,
    pub keys: Keys,
    pub pending: Configure,
    pub bounds: (i32, i32),
    pub(crate) pointer: Pointer,
    pub(crate) style: Style,
    pub(crate) faces: Faces,
    pub(crate) worker: Worker,
    pub(crate) files: Vec<PathBuf>,
    pub(crate) at: usize,
    pub(crate) ticket: u64,
    surface: WlSurface,
    pub(crate) scale: SurfaceScale,
    _xdg: XdgSurface,
    pub(crate) toplevel: XdgToplevel,
    ground: Option<(Color, Buffer)>,
    image: Layer,
    pub(crate) bar: Layer,
    pub(crate) retired: Retired,
    pub(crate) shows: Shows,
    pub(crate) size: (i32, i32),
    /// The size outside the whole screen.
    free: (i32, i32),
    /// The longer side the user dragged the window to.
    chosen: Option<i32>,
    pub(crate) now: Configure,
    configured: bool,
    pub(crate) grip: Option<Grip>,
    pub(crate) said: Option<Said>,
    settle: Option<RegistrationToken>,
    hide: Option<RegistrationToken>,
    play: Option<RegistrationToken>,
    /// The time of the picture on show is over.
    due: bool,
    /// The compositor has shown it. Where nobody sees the window it does
    /// not, and the film stands still.
    pub(crate) seen: bool,
}

impl App {
    pub fn new(
        handle: LoopHandle<'static, App>,
        wl: Wl,
        worker: Worker,
        (style, faces): (Style, Faces),
        files: Vec<PathBuf>,
    ) -> App {
        let surface = wl.compositor.create_surface(&wl.qh, ());
        let scale = wl.scales.surface(&surface, &wl.qh);
        let xdg = wl.wm_base.get_xdg_surface(&surface, &wl.qh, ());
        let toplevel = xdg.get_toplevel(&wl.qh, ());
        toplevel.set_app_id(APP_ID.into());
        toplevel.set_min_size(V.min_width, V.min_height);
        let image = Layer::new(&wl, &surface);
        let bar = Layer::new(&wl, &surface);
        surface.commit();
        if let [one] = files.as_slice() {
            worker.send(Job::List(one.clone()));
        }
        App {
            running: true,
            handle,
            keys: Keys::default(),
            pending: Configure::default(),
            bounds: (0, 0),
            pointer: Pointer::default(),
            style,
            faces,
            worker,
            files,
            at: 0,
            ticket: 0,
            surface,
            scale,
            _xdg: xdg,
            toplevel,
            ground: None,
            image,
            bar,
            retired: Retired::default(),
            shows: Shows::Nothing,
            size: (V.note_width, V.note_height),
            free: (V.note_width, V.note_height),
            chosen: None,
            now: Configure::default(),
            configured: false,
            grip: None,
            said: None,
            settle: None,
            hide: None,
            play: None,
            due: false,
            seen: true,
            wl,
        }
    }

    fn factor(&self) -> f64 {
        f64::from(self.scale.steps()) / 120.0
    }

    pub(crate) fn whole(&self) -> bool {
        self.now.fullscreen || self.now.maximized
    }

    pub(crate) fn room(&self) -> Room {
        Room {
            scale: self.factor(),
            bounds: self.bounds,
            chosen: self.chosen,
            fixed: self.whole().then_some(self.size),
        }
    }

    pub(crate) fn view(&mut self) -> Option<&mut View> {
        match &mut self.shows {
            Shows::Picture(shown) => Some(&mut shown.view),
            _ => None,
        }
    }

    pub(crate) fn zoomed(&self) -> bool {
        matches!(&self.shows, Shows::Picture(s) if s.view.zoomed())
    }

    pub(crate) fn window(&self) -> (i32, i32) {
        self.size
    }

    // ── The compositor's side ──

    pub fn configured(&mut self) {
        let (new, old) = (self.pending, self.now);
        self.now = new;
        let first = !std::mem::replace(&mut self.configured, true);
        if first {
            // Scale and bounds are known: now the picture can be measured.
            if new.fullscreen || new.maximized {
                self.size = new.size;
            }
            self.load();
            // An empty folder may have said so already.
            self.show();
            return;
        }
        let size = if new.fullscreen || new.maximized {
            new.size
        } else if old.fullscreen || old.maximized || new.size == (0, 0) {
            self.free
        } else if new.size == old.size || new.size == self.size {
            self.size
        } else {
            let grip = self.grip.filter(|_| new.resizing);
            let size = follow(self.natural(), new.size, grip);
            if new.resizing {
                self.chosen = Some(size.0.max(size.1));
            }
            size
        };
        if !new.resizing && old.resizing {
            self.grip = None;
        }
        if size.0 > 0 && size.1 > 0 {
            self.resize(size);
        }
        self.show();
    }

    fn natural(&self) -> (f64, f64) {
        match &self.shows {
            Shows::Picture(s) => s.picture.natural(self.factor()),
            _ => (f64::from(self.size.0), f64::from(self.size.1)),
        }
    }

    fn resize(&mut self, size: (i32, i32)) {
        if !self.whole() {
            self.free = size;
        }
        self.size = size;
        let factor = self.factor();
        if let Some(view) = self.view() {
            view.resize(size, factor);
        }
        self.sharpen_later();
    }

    pub fn rescaled(&mut self, surface: &WlSurface) {
        if surface != &self.surface || !self.configured {
            return;
        }
        self.said = None;
        self.resize(self.size);
        self.show();
    }

    pub fn buffer_released(&mut self, buffer: &WlBuffer) {
        self.retired.released(buffer);
        let shown = match &self.shows {
            Shows::Picture(s) => [s.own.as_ref(), s.fitted.as_ref()],
            _ => [None, None],
        };
        let layers = [&self.image, &self.bar].map(|l| l.shown.as_ref());
        for b in shown.into_iter().chain(layers).flatten() {
            if &b.buffer == buffer {
                b.busy.store(false, Ordering::Relaxed);
            }
        }
    }

    // ── Files ──

    /// A folder was opened; its pictures are not listed yet.
    fn folder(&self) -> bool {
        self.files.get(self.at).is_some_and(|f| f.is_dir())
    }

    pub(crate) fn load(&mut self) {
        let Some(path) = self.files.get(self.at).filter(|_| !self.folder()) else {
            return;
        };
        self.ticket = self.worker.ticket();
        self.worker.send(Job::Load {
            path: path.clone(),
            room: self.room(),
            ticket: self.ticket,
        });
        let name: String = folder::name(path)
            .chars()
            .filter(|c| !c.is_control())
            .scan(0, |len, c| {
                *len += c.len_utf8();
                (*len <= MAX_TITLE).then_some(c)
            })
            .collect();
        self.toplevel.set_title(name);
    }

    pub fn done(&mut self, done: Done) {
        match done {
            Done::List(files, at) => {
                let folder = self.folder();
                if files.is_empty() {
                    self.take(None);
                } else {
                    self.files = files;
                    self.at = at;
                }
                if folder && self.configured {
                    self.load();
                }
                self.show();
            }
            Done::Picture { ticket, picture } if ticket == self.ticket => {
                self.take(picture);
                self.picture_changed();
                self.show();
            }
            Done::Fit { ticket, raster } if ticket == self.ticket => {
                self.take_fitted(&raster);
                self.show();
            }
            Done::Picture { .. } | Done::Fit { .. } => {}
        }
    }

    fn take(&mut self, picture: Option<(Picture, (i32, i32), Option<Raster>)>) {
        self.stop(|app| &mut app.play);
        let before = self.size;
        let old = std::mem::replace(&mut self.shows, Shows::Note);
        let empty = matches!(old, Shows::Nothing);
        if let Shows::Picture(old) = old {
            self.retired.put(old.own);
            self.retired.put(old.fitted);
        }
        if let Some((picture, window, fitted)) = picture {
            // The whole screen may have come or gone meanwhile.
            let window = if self.whole() { self.size } else { window };
            self.size = window;
            let first = &picture.frames[0].raster;
            let view = View::new((first.w, first.h), window, self.factor());
            let fitted = fitted.and_then(|r| Buffer::of(&self.wl, &r));
            self.shows = Shows::Picture(Box::new(Shown {
                view,
                own: None,
                fitted,
                on_fitted: false,
                frame: 0,
                picture,
            }));
            self.next_frame_later();
        }
        if !self.whole() {
            self.free = self.size;
            if !empty {
                recentre(before, self.size);
            }
        }
        // The new picture's buffer is not on the surface yet.
        self.retired.put(self.image.shown.take());
        self.attach();
    }

    fn take_fitted(&mut self, raster: &Raster) {
        let Shows::Picture(shown) = &mut self.shows else {
            return;
        };
        if fitting(&shown.view) != Some((raster.w, raster.h)) {
            return;
        }
        let new = Buffer::of(&self.wl, raster);
        self.retired.put(std::mem::replace(&mut shown.fitted, new));
        self.attach();
    }

    /// Ask for the picture at the window's size once it holds still.
    fn sharpen_later(&mut self) {
        self.after(
            SETTLED,
            |app| &mut app.settle,
            |app| {
                let Shows::Picture(s) = &app.shows else {
                    return;
                };
                let Some(size) = fitting(&s.view).filter(|_| s.picture.frames.len() == 1) else {
                    return;
                };
                if s.fitted.as_ref().is_none_or(|b| (b.w, b.h) != size) {
                    app.worker.send(Job::Fit {
                        raster: s.picture.frames[0].raster.clone(),
                        size,
                        ticket: app.ticket,
                    });
                }
            },
        );
    }

    /// Once it is time and the last one was seen.
    pub(crate) fn next_frame(&mut self) {
        let Shows::Picture(s) = &mut self.shows else {
            return;
        };
        if !self.seen || !std::mem::take(&mut self.due) || s.picture.frames.len() < 2 {
            return;
        }
        self.seen = false;
        s.frame = (s.frame + 1) % s.picture.frames.len();
        self.retired.put(s.own.take());
        self.attach();
        self.show();
        self.next_frame_later();
    }

    fn next_frame_later(&mut self) {
        self.due = false;
        let Shows::Picture(s) = &self.shows else {
            return;
        };
        if s.picture.frames.len() < 2 {
            return;
        }
        let ms = s.picture.frames[s.frame].ms;
        let wait = Duration::from_millis(u64::from(ms));
        self.after(
            wait,
            |app| &mut app.play,
            |app| {
                app.due = true;
                app.next_frame();
            },
        );
    }

    // ── Drawing ──

    /// Put the right buffer on the picture's surface.
    fn attach(&mut self) {
        match &mut self.shows {
            Shows::Nothing => {}
            Shows::Note => {
                let (size, style) = (self.size, &self.style);
                let name = self.files.get(self.at).map(|f| folder::name(f));
                let name = name.unwrap_or_default();
                let said = if self.folder() {
                    t!("No pictures in “{name}”", name = name)
                } else {
                    t!("“{name}” cannot be shown", name = name)
                };
                let drawn = drawn(&self.wl, self.scale.steps(), size, |out| {
                    note(out, size, &said, style)
                });
                if let Some(b) = &drawn {
                    self.image.place(Some(b), (0, 0, size.0, size.1), None);
                }
                self.retired
                    .put(std::mem::replace(&mut self.image.shown, drawn));
            }
            Shows::Picture(s) => {
                // Zoomed in, or shown at least at its size: its own pixels.
                let fits = fitting(&s.view).is_some() && s.fitted.is_some();
                if !fits && s.own.is_none() {
                    s.own = Buffer::of(&self.wl, &s.picture.frames[s.frame].raster);
                }
                s.on_fitted = fits;
                let buffer = if fits { &s.fitted } else { &s.own };
                place(&self.image, s, buffer.as_ref());
            }
        }
    }

    /// Everything that changed goes out in one commit.
    pub fn show(&mut self) {
        if !self.configured || matches!(self.shows, Shows::Nothing) {
            return;
        }
        match &self.shows {
            Shows::Picture(s) => {
                let fits = fitting(&s.view).is_some() && s.fitted.is_some();
                if fits == s.on_fitted {
                    place(&self.image, s, None);
                } else {
                    self.attach();
                }
            }
            _ if self.image.shown.as_ref().is_some_and(|b| {
                let len = |v: i32| (f64::from(v) * self.factor()).round() as u32;
                (b.w, b.h) != (len(self.size.0), len(self.size.1))
            }) =>
            {
                self.attach();
            }
            _ => {}
        }
        self.show_controls();
        let color = match &self.shows {
            Shows::Picture(s) if !s.picture.frames[0].raster.opaque => Viewer::SEE_THROUGH,
            Shows::Picture(_) if self.now.fullscreen => Viewer::STAGE,
            _ => self.style.palette.background,
        };
        if self.ground.as_ref().is_none_or(|(c, _)| *c != color) {
            if let Some(mut b) = Buffer::new(&self.wl, 1, 1) {
                b.bytes().copy_from_slice(&[color.b, color.g, color.r, 255]);
                self.surface.attach(Some(&b.buffer), 0, 0);
                self.surface.damage_buffer(0, 0, 1, 1);
                // One pixel: kept until the next, long after it was read.
                if let Some((_, old)) = self.ground.replace((color, b)) {
                    old.buffer.destroy();
                }
            }
        }
        self.scale.apply(self.size.0 as u32, self.size.1 as u32);
        if !self.seen {
            self.surface.frame(&self.wl.qh, ());
        }
        self.surface.commit();
    }

    // ── Timers ──

    pub(crate) fn hide_later(&mut self) {
        let wait = Duration::from_millis(V.hide_after);
        self.after(wait, |app| &mut app.hide, App::pointer_rested);
    }

    fn stop(&mut self, slot: fn(&mut App) -> &mut Option<RegistrationToken>) {
        if let Some(token) = slot(self).take() {
            self.handle.remove(token);
        }
    }

    /// Run `then` once after `wait`; a timer still running in `slot` starts
    /// anew.
    fn after(
        &mut self,
        wait: Duration,
        slot: fn(&mut App) -> &mut Option<RegistrationToken>,
        then: fn(&mut App),
    ) {
        self.stop(slot);
        let timer = Timer::from_duration(wait);
        let token = self.handle.insert_source(timer, move |_, _, app| {
            *slot(app) = None;
            then(app);
            TimeoutAction::Drop
        });
        *slot(self) = token.ok();
    }
}

/// The picture where its view says; `buffer` only when it is a new one.
fn place(layer: &Layer, s: &Shown, buffer: Option<&Buffer>) {
    let on = if s.on_fitted { &s.fitted } else { &s.own };
    let Some(on) = on else { return };
    let placed = s.view.placed();
    let (x, y, w, h) = placed.source;
    let (kx, ky) = (
        f64::from(on.w) / s.view.image.0,
        f64::from(on.h) / s.view.image.1,
    );
    layer.place(buffer, placed.area, Some((x * kx, y * ky, w * kx, h * ky)));
}

/// The compositor keeps a window's upper left corner when it changes its
/// size; the next picture should appear where the last one was.
fn recentre(before: (i32, i32), after: (i32, i32)) {
    use niwoe_niri::{Action, PositionChange};
    if before == after {
        return;
    }
    let half = |a: i32, b: i32| PositionChange::AdjustFixed(f64::from(a - b) / 2.0);
    let (x, y) = (half(before.0, after.0), half(before.1, after.1));
    std::thread::spawn(move || {
        let Ok(path) = niwoe_niri::socket_path() else {
            return;
        };
        let pid = std::process::id() as i32;
        let id = niwoe_niri::windows(&path).ok().and_then(|all| {
            let own = all.iter().find(|w| w.pid == Some(pid) && w.is_floating);
            own.map(|w| w.id)
        });
        if let Some(id) = id {
            let _ =
                niwoe_niri::run_action(&path, Action::MoveFloatingWindow { id: Some(id), x, y });
        }
    });
}

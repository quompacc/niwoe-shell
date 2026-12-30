//! One dialog window: an `xdg_toplevel` with app ID `org.niwoe.Portal`,
//! tied to the app's window over xdg-foreign v2 when the app sent a
//! handle (niri then opens it floating and centred over its parent), with
//! the blur behind its glass asked for over ext-background-effect. What
//! it shows and does lives in [`Dialog`].

use niwoe_i18n::t;
use niwoe_ui::Zoom;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use niwoe_scene::Style;
use niwoe_sys::hidpi::SurfaceScale;
use niwoe_tokens::FileDialog;
use tiny_skia::Pixmap;
use wayland_client::protocol::{wl_buffer::WlBuffer, wl_surface::WlSurface};
use wayland_client::QueueHandle;
use wayland_protocols::ext::background_effect::v1::client::ext_background_effect_surface_v1::ExtBackgroundEffectSurfaceV1;
use wayland_protocols::xdg::dialog::v1::client::xdg_dialog_v1::XdgDialogV1;
use wayland_protocols::xdg::foreign::zv2::client::zxdg_imported_v2::ZxdgImportedV2;
use wayland_protocols::xdg::shell::client::{xdg_surface::XdgSurface, xdg_toplevel::XdgToplevel};

use super::chooser::Chooser;
use super::dialog::Dialog;
use super::host::Host;
use super::render::{self, Frame};
use super::render_files::Names;
use super::wl::Wl;
use super::Ui;
use crate::files::icons::Icons;
use crate::portal::{Answer, Ask, Kind, Parent};

pub const APP_ID: &str = "org.niwoe.Portal";

struct Buffer {
    mapping: niwoe_sys::shm::Mapping,
    buffer: WlBuffer,
    width: u32,
    height: u32,
    /// Held by the compositor until it sends `release`.
    busy: bool,
}

pub struct Window {
    pub id: u32,
    pub handle: String,
    pub app_id: String,
    reply: Option<tokio::sync::oneshot::Sender<Answer>>,
    pub surface: WlSurface,
    surface_scale: SurfaceScale,
    /// The user's text size: the dialog counts in its own pixels, the
    /// compositor in larger numbers (`niwoe_ui::zoom`).
    pub zoom: Zoom,
    xdg_surface: XdgSurface,
    pub toplevel: XdgToplevel,
    imported: Option<ZxdgImportedV2>,
    effect: Option<ExtBackgroundEffectSurfaceV1>,
    dialog_role: Option<XdgDialogV1>,
    pub style: Style,
    ground: niwoe_tokens::Color,
    pub dialog: Dialog,
    pub width: i32,
    pub height: i32,
    /// Size from the last toplevel configure (0 = ours to choose) and
    /// niri's bounds for it.
    pub pending: (i32, i32),
    pub bounds: (i32, i32),
    pub configured: bool,
    blur_size: (i32, i32),
    buffers: Vec<Buffer>,
    scratch: Option<Pixmap>,
    names: Names,
    pub dirty: bool,
    /// The parent is set after the first frame (see [`Window::open`]).
    parent_later: bool,
    /// When the first frame went out.
    shown_at: Option<Instant>,
}

/// Input counts only after the dialog was on screen this long: a program
/// can open it while the user types or clicks elsewhere, and that Enter or
/// click must not hand out files.
const INPUT_GRACE: Duration = Duration::from_millis(400);

fn accepts_input(shown_at: Option<Instant>, now: Instant) -> bool {
    shown_at.is_some_and(|shown| now.saturating_duration_since(shown) >= INPUT_GRACE)
}

/// Longest title and parent handle passed on: a Wayland message holds
/// 4096 bytes, and a longer one ends the connection.
const MAX_TITLE: usize = 512;
const MAX_HANDLE: usize = 1024;

impl Window {
    /// `host`: the asking window as niri sees it; `start`: the folder to
    /// open in when the app names none (the program's last one).
    #[allow(clippy::too_many_arguments)]
    pub fn open(
        ask: Ask,
        id: u32,
        wl: &Wl,
        (style, text_percent): (Style, u32),
        qh: &QueueHandle<Ui>,
        home: PathBuf,
        host: Option<&Host>,
        start: Option<PathBuf>,
    ) -> Window {
        let surface = wl.compositor.create_surface(qh, id);
        let xdg_surface = wl.wm_base.get_xdg_surface(&surface, qh, id);
        let toplevel = xdg_surface.get_toplevel(qh, id);
        let title = title_of(&ask);
        tracing::info!(
            id,
            app_id = %ask.app_id,
            kind = ?ask.kind,
            filters = ask.options.filters.len(),
            choices = ask.choices.len(),
            multiple = ask.options.multiple,
            directory = ask.options.directory,
            "opening dialog window"
        );
        toplevel.set_app_id(APP_ID.into());
        toplevel.set_title(title.clone());
        let d = FileDialog::DEFAULT;
        let surface_scale = wl.scales.surface(&surface, qh);
        // Without a limit until niri tells how much room there is.
        let zoom = if surface_scale.free_size() {
            let sizes = &niwoe_config::Access::TEXT_SIZES;
            Zoom::fitting(text_percent, sizes, (0, 0), std::iter::empty())
        } else {
            Zoom::NONE
        };
        let (min_w, min_h) = min_size(ask.kind == Kind::ChooseApp);
        toplevel.set_min_size(zoom.outward(min_w), zoom.outward(min_h));
        // niri centres a dialog over its parent when it maps; over a
        // narrow parent that would push it to the screen's edge. Then it
        // maps alone (niri centres it on the screen) and gets its parent
        // right after, which only ties the stacking.
        let want_w = if ask.kind == Kind::ChooseApp {
            d.chooser_width
        } else {
            d.width
        };
        let parent_now = host.is_none_or(|h| h.width >= f64::from(zoom.outward(want_w)));
        let imported = match (&ask.parent, wl.importer.as_ref()) {
            (Parent::Wayland(handle), Some(importer)) if handle.len() <= MAX_HANDLE => {
                let imported = importer.import_toplevel(handle.clone(), qh, id);
                if parent_now {
                    imported.set_parent_of(&surface);
                }
                Some(imported)
            }
            _ => None,
        };
        // niri has no xdg-dialog yet; the request waits for the day it has.
        let dialog_role = wl.dialogs.as_ref().map(|manager| {
            let dialog = manager.get_xdg_dialog(&toplevel, qh, ());
            if ask.options.modal {
                dialog.set_modal();
            }
            dialog
        });
        let effect = wl
            .effects
            .as_ref()
            .map(|manager| manager.get_background_effect(&surface, qh, ()));
        surface.commit();
        let ground = niwoe_tokens::WindowBar::ground(style.palette, wl.blur);
        let mut dialog = Dialog::new(title, &ask.options, home);
        dialog.scale = zoom.drawing(niwoe_ui::Scale::from_steps(surface_scale.steps()));
        if let Some(dir) = start.filter(|_| ask.options.current_folder.is_none()) {
            dialog.browser.dir = dir;
        }
        match ask.kind {
            Kind::Open => {}
            Kind::Save => dialog.for_saving(&ask.options, false),
            Kind::SaveFiles => dialog.for_saving(&ask.options, true),
            Kind::ChooseApp => {
                let o = &ask.options;
                let mime = o.content_type.clone().unwrap_or_default();
                let name = o.filename.clone().unwrap_or_default();
                let mut chooser = Chooser::new(name, mime, ask.choices.clone());
                chooser.last = o.last_choice.clone();
                dialog.chooser = Some(Box::new(chooser));
            }
        }
        tracing::info!(
            id,
            parent = imported.is_some(),
            blur = wl.blur,
            cover = ground.a,
            "dialog window opened"
        );
        Window {
            id,
            handle: ask.handle,
            app_id: ask.app_id,
            reply: Some(ask.reply),
            surface,
            surface_scale,
            zoom,
            xdg_surface,
            toplevel,
            imported,
            effect,
            dialog_role,
            style,
            ground,
            dialog,
            width: 0,
            height: 0,
            pending: (0, 0),
            bounds: (0, 0),
            configured: false,
            blur_size: (0, 0),
            buffers: Vec::new(),
            scratch: None,
            names: Names::default(),
            dirty: true,
            parent_later: !parent_now,
            shown_at: None,
        }
    }

    /// The parent's handle was not valid (or the app went away): the
    /// dialog stays, now without a parent.
    pub fn parent_gone(&mut self) {
        if let Some(imported) = self.imported.take() {
            tracing::info!(id = self.id, "parent window handle not valid");
            imported.destroy();
        }
    }

    /// Answer the call; the window is closed by [`Window::destroy`].
    pub fn answer(&mut self, answer: Answer) {
        if let Some(reply) = self.reply.take() {
            let _ = reply.send(answer);
        }
    }

    pub fn accepts_input(&self) -> bool {
        accepts_input(self.shown_at, Instant::now())
    }

    pub fn destroy(mut self) {
        self.answer(Answer::Cancelled);
        if let Some(effect) = self.effect.take() {
            effect.destroy();
        }
        if let Some(imported) = self.imported.take() {
            imported.destroy();
        }
        if let Some(dialog) = self.dialog_role.take() {
            dialog.destroy();
        }
        drop(self.surface_scale);
        self.toplevel.destroy();
        self.xdg_surface.destroy();
        self.surface.destroy();
        for buffer in self.buffers.drain(..) {
            buffer.buffer.destroy();
        }
    }

    fn output_scale(&self) -> niwoe_ui::Scale {
        niwoe_ui::Scale::from_steps(self.surface_scale.steps())
    }

    /// The output's scale changed: everything is measured and drawn again.
    /// Returns whether icons and previews are too small now.
    pub fn rescale(&mut self) -> bool {
        let before = self.dialog.scale;
        let scale = self.zoom.drawing(self.output_scale());
        self.dialog.scale = scale;
        self.names = Names::default();
        if self.width > 0 {
            self.dialog.relayout();
        }
        self.dirty = true;
        scale > before
    }

    /// A smaller text size where niri's bounds have no room for the
    /// smallest dialog at this one.
    fn fit_zoom(&mut self) {
        let bounds = (self.bounds.0.max(0) as u32, self.bounds.1.max(0) as u32);
        if bounds.0 == 0 || bounds.1 == 0 {
            return;
        }
        let (w, h) = min_size(self.dialog.chooser.is_some());
        let zoom = Zoom::fitting(
            self.zoom.percent(),
            &niwoe_config::Access::TEXT_SIZES,
            (w as u32, h as u32),
            std::iter::once(bounds),
        );
        if zoom != self.zoom {
            self.zoom = zoom;
            self.toplevel.set_min_size(zoom.outward(w), zoom.outward(h));
            self.rescale();
        }
    }

    /// After `xdg_surface.configure`: take the size and draw.
    pub fn configure(&mut self, serial: u32, wl: &Wl, icons: &Icons) {
        self.xdg_surface.ack_configure(serial);
        let d = FileDialog::DEFAULT;
        self.fit_zoom();
        let own = |v: i32| self.zoom.inward(v.max(0) as u32) as i32;
        let bounds = (own(self.bounds.0), own(self.bounds.1));
        let (fit_w, fit_h) = if self.dialog.chooser.is_some() {
            d.chooser_within(bounds.0, bounds.1)
        } else {
            d.size_within(bounds.0, bounds.1)
        };
        let width = if self.pending.0 > 0 {
            own(self.pending.0)
        } else {
            fit_w
        };
        let height = if self.pending.1 > 0 {
            own(self.pending.1)
        } else {
            fit_h
        };
        if (width, height) != (self.width, self.height) {
            self.width = width;
            self.height = height;
            self.dialog.resize(width, height);
            self.dirty = true;
        }
        self.configured = true;
        self.draw(wl, &wl.qh, icons);
    }

    /// The compositor let go of `buffer`; draw what waited for it.
    pub fn released(&mut self, buffer: &WlBuffer, wl: &Wl, icons: &Icons) -> bool {
        let Some(b) = self.buffers.iter_mut().find(|b| &b.buffer == buffer) else {
            return false;
        };
        b.busy = false;
        self.draw(wl, &wl.qh, icons);
        true
    }

    /// Draw when something changed and a buffer is free. Two buffers at
    /// most; while both are held, the next release draws.
    pub fn draw(&mut self, wl: &Wl, qh: &QueueHandle<Ui>, icons: &Icons) {
        if !self.configured || !self.dirty || self.width <= 0 || self.height <= 0 {
            return;
        }
        let scale = self.dialog.scale;
        let _scale = niwoe_ui::scale::enter(scale);
        let (width, height) = (self.width as u32, self.height as u32);
        let (w, h) = (scale.len(width), scale.len(height));
        // Free buffers of an old size go.
        let mut i = 0;
        while i < self.buffers.len() {
            let b = &self.buffers[i];
            if !b.busy && (b.width, b.height) != (w, h) {
                self.buffers.swap_remove(i).buffer.destroy();
            } else {
                i += 1;
            }
        }
        let slot = match self
            .buffers
            .iter()
            .position(|b| !b.busy && (b.width, b.height) == (w, h))
        {
            Some(slot) => slot,
            None if self.buffers.len() < 2 => {
                match niwoe_sys::shm::create_buffer(&wl.shm, c"niwoe-portal", w, h, qh) {
                    Ok((mapping, buffer)) => {
                        self.buffers.push(Buffer {
                            mapping,
                            buffer,
                            width: w,
                            height: h,
                            busy: false,
                        });
                        self.buffers.len() - 1
                    }
                    Err(e) => {
                        tracing::warn!("shared-memory buffer: {e}");
                        return;
                    }
                }
            }
            None => return,
        };
        let frame = Frame {
            style: &self.style,
            icons,
            ground: self.ground,
        };
        let buffer = &mut self.buffers[slot];
        render::render(
            buffer.mapping.as_mut_slice(),
            width,
            height,
            &self.dialog,
            &frame,
            &mut self.scratch,
            &mut self.names,
        );
        buffer.busy = true;
        let wl_buffer = buffer.buffer.clone();
        self.set_blur(wl);
        let shown = self.zoom.shown(self.output_scale(), width, height);
        self.surface_scale.apply_part(shown.size, shown.part);
        self.surface.attach(Some(&wl_buffer), 0, 0);
        self.surface.damage_buffer(0, 0, w as i32, h as i32);
        self.surface.commit();
        self.dirty = false;
        self.shown_at.get_or_insert_with(Instant::now);
        if std::mem::take(&mut self.parent_later) {
            if let Some(imported) = self.imported.as_ref() {
                imported.set_parent_of(&self.surface);
            }
        }
    }

    /// Blur behind the rounded glass, set again only when the size changed.
    fn set_blur(&mut self, wl: &Wl) {
        let (Some(effect), true) = (self.effect.as_ref(), wl.blur) else {
            return;
        };
        if self.blur_size == (self.width, self.height) {
            return;
        }
        self.blur_size = (self.width, self.height);
        let region = wl.compositor.create_region(&wl.qh, ());
        let r = FileDialog::DEFAULT.corner_radius;
        for (x, y, w, h) in niwoe_ui::rounded_rects(self.width, self.height, r) {
            let ((x, w), (y, h)) = (self.zoom.span(x, w), self.zoom.span(y, h));
            region.add(x, y, w, h);
        }
        effect.set_blur_region(Some(&region));
        region.destroy();
    }
}

/// The smallest size of a dialog, in its own pixels.
fn min_size(choose_app: bool) -> (i32, i32) {
    let d = FileDialog::DEFAULT;
    if choose_app {
        (d.chooser_width, d.chooser_min_height)
    } else {
        (d.min_width, d.min_height)
    }
}

/// The title: the app's, else one for the kind of dialog.
fn title_of(ask: &Ask) -> String {
    let title = ask.title.trim();
    if !title.is_empty() {
        return title
            .chars()
            .filter(|c| !c.is_control())
            .scan(0, |len, c| {
                *len += c.len_utf8();
                (*len <= MAX_TITLE).then_some(c)
            })
            .collect();
    }
    match ask.kind {
        Kind::Open if ask.options.directory => t!("Choose a folder"),
        Kind::Open if ask.options.multiple => t!("Open files"),
        Kind::Open => t!("Open a file"),
        Kind::Save => t!("Save a file"),
        Kind::SaveFiles => t!("Save files"),
        Kind::ChooseApp => t!("Open with"),
    }
    .to_owned()
}

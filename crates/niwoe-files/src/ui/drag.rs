//! Carrying files with the pointer: out of this window, and what comes
//! over it from here or from another program.

use niwoe_client::program::Program;
use std::path::PathBuf;

use niwoe_folder::format;
use niwoe_scene::draw::symbol;
use niwoe_scene::kit::{round_fill, swap_channels, text_fit, Rect};
use niwoe_ui::effect::Symbol;
use niwoe_ui::Scale;
use wayland_client::protocol::wl_buffer::WlBuffer;
use wayland_client::protocol::wl_data_device_manager::DndAction;
use wayland_client::protocol::wl_data_offer::WlDataOffer;
use wayland_client::protocol::wl_data_source::WlDataSource;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{Proxy, WEnum};

use super::clip::{files_of, wares, MAX_BYTES};
use super::errand::Got;
use super::render::M;
use super::Ui;
use niwoe_client::clip::{has, receive, URIS};
use niwoe_scene::input::top_in;

/// Actions came with this version of the protocol.
const ACTIONS: u32 = 3;
/// The icon is drawn for screens of up to this scale.
const ICON_SCALE: i32 = 2;

#[derive(Default)]
pub struct Drag {
    /// Ours, on its way: what is carried, and the picture at the pointer.
    source: Option<WlDataSource>,
    paths: Vec<PathBuf>,
    icon: Option<(WlSurface, WlBuffer, niwoe_sys::shm::Mapping)>,
    /// Over this window: the offer and the serial of its entry.
    offer: Option<(WlDataOffer, u32)>,
    /// Let go here and being read.
    dropped: Option<WlDataOffer>,
    may_move: bool,
}

impl Ui {
    /// The pointer takes `paths` with it.
    pub(super) fn carry(&mut self, paths: Vec<PathBuf>) {
        let (Some(data), Some(device)) = (&self.wl.data, &self.clipboard.device) else {
            return;
        };
        let wares = wares(&paths, false);
        let types: Vec<&'static str> = wares.iter().map(|w| w.0).collect();
        let source = data.create_data_source(&self.wl.qh, wares);
        for mime in types {
            source.offer(mime.to_owned());
        }
        if source.version() >= ACTIONS {
            source.set_actions(DndAction::Copy | DndAction::Move);
        }
        let icon = self.icon(&paths);
        let surface = icon.as_ref().map(|i| &i.0);
        device.start_drag(Some(&source), &self.window.surface, surface, self.serial);
        if let Some((surface, buffer, _)) = &icon {
            surface.attach(Some(buffer), 0, 0);
            surface.damage_buffer(0, 0, i32::MAX, i32::MAX);
            surface.commit();
        }
        self.drag.icon = icon;
        self.drag.paths = paths;
        self.drag.source = Some(source);
        self.wl.flush();
    }

    /// The name, or how many, on a small card.
    fn icon(&self, paths: &[PathBuf]) -> Option<(WlSurface, WlBuffer, niwoe_sys::shm::Mapping)> {
        let _scale = niwoe_ui::scale::enter(Scale::from_steps(120 * ICON_SCALE as u32));
        let (w, h) = (M.carried as u32, M.carried_height as u32);
        let size = (niwoe_ui::scale::len(w), niwoe_ui::scale::len(h));
        let qh = &self.wl.qh;
        let made = niwoe_sys::shm::create_buffer(&self.wl.shm, c"niwoe-carry", size.0, size.1, qh);
        let (mut mapping, buffer) = made.ok()?;
        let bytes = mapping.as_mut_slice();
        bytes.fill(0);
        let p = self.window.palette();
        let label = match paths {
            [one] => one
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            more => format::count(more.len() as u32),
        };
        if let Some(mut out) = niwoe_ui::scale::canvas(bytes, w, h) {
            let out = &mut out;
            let r = Rect::new(0.0, 0.0, w as f32, h as f32);
            round_fill(out, r, M.radius as f32, p.surface_alt);
            let pad = M.place_pad as f32;
            symbol(out, Symbol::Copy, p.accent, M.icon, pad, r.middle());
            let x = 2.0 * pad + M.icon as f32;
            let top = top_in(r, M.text);
            text_fit(out, &label, M.text, x, top, r.w - x - pad, p.text);
        }
        swap_channels(bytes);
        let surface = self.wl.compositor.create_surface(qh, ());
        surface.set_buffer_scale(ICON_SCALE);
        Some((surface, buffer, mapping))
    }

    /// Our own drag ended, here or elsewhere.
    pub(super) fn carried_away(&mut self, source: &WlDataSource) {
        if self.drag.source.as_ref() != Some(source) {
            return;
        }
        self.drag.source = None;
        self.drag.paths.clear();
        if let Some((surface, buffer, _)) = self.drag.icon.take() {
            surface.destroy();
            buffer.destroy();
        }
    }

    pub(super) fn drag_entered(&mut self, offer: WlDataOffer, serial: u32, x: f64, y: f64) {
        self.drag_left();
        // A card or menu is open: nothing is taken.
        if !has(&offer, URIS) || !self.app.work.cards.is_empty() {
            offer.accept(serial, None);
            return offer.destroy();
        }
        if offer.version() < ACTIONS {
            self.drag.may_move = false;
        }
        self.app.work.context = None;
        self.drag.offer = Some((offer, serial));
        self.drag_moved(x, y);
    }

    /// What the other side lets be done with it.
    pub(super) fn drag_allows(&mut self, actions: WEnum<DndAction>) {
        let actions = actions.into_result().unwrap_or(DndAction::Copy);
        self.drag.may_move = actions.contains(DndAction::Move);
    }

    pub(super) fn drag_moved(&mut self, x: f64, y: f64) {
        self.pointer = self.window.zoom.point((x, y));
        let Some((offer, serial)) = &self.drag.offer else {
            return;
        };
        let (x, y) = self.pointer;
        let before = self.app.hovers();
        let onto = self.app.onto(x, y, &self.drag.paths);
        offer.accept(*serial, onto.as_ref().map(|_| URIS.to_owned()));
        if offer.version() >= ACTIONS {
            let (all, best) = match (&onto, self.drag.may_move) {
                (None, _) => (DndAction::empty(), DndAction::empty()),
                (Some(_), true) => (DndAction::Copy | DndAction::Move, DndAction::Move),
                (Some(_), false) => (DndAction::Copy, DndAction::Copy),
            };
            offer.set_actions(all, best);
        }
        if before != self.app.hovers() {
            self.redraw();
        }
        self.wl.flush();
    }

    pub(super) fn drag_left(&mut self) {
        if let Some((offer, _)) = self.drag.offer.take() {
            offer.destroy();
            self.app.unhover();
            self.redraw();
        }
    }

    pub(super) fn drag_dropped(&mut self) {
        let Some((offer, _)) = self.drag.offer.take() else {
            return;
        };
        let (x, y) = self.pointer;
        let onto = self.app.onto(x, y, &self.drag.paths);
        self.app.unhover();
        let Some(onto) = onto else {
            return offer.destroy();
        };
        let (got, may_move) = (self.got.clone(), self.drag.may_move);
        receive(&offer, URIS, MAX_BYTES, move |bytes| {
            let _ = got.send(Got::Dropped(files_of(&bytes).paths, onto, may_move));
        });
        self.drag.dropped = Some(offer);
        self.wl.flush();
        self.redraw();
    }

    /// What was let go here has been read.
    pub(super) fn end_drop(&mut self) {
        if let Some(offer) = self.drag.dropped.take() {
            if offer.version() >= ACTIONS {
                offer.finish();
            }
            offer.destroy();
        }
    }
}

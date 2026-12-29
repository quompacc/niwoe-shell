//! The windows of a program shown above the taskbar: opened by the pointer
//! (`task_pointer`), kept while it is on them, and followed as they change.

use std::sync::atomic::{AtomicBool, Ordering};

use smithay_client_toolkit::seat::pointer::{PointerEvent, PointerEventKind};
use smithay_client_toolkit::shell::wlr_layer::KeyboardInteractivity;
use smithay_client_toolkit::shell::WaylandSurface;

use super::task_pointer::hint_left;
use crate::bar_place::Along;
use crate::task_preview::TaskPreview;
use crate::tasks::TaskWindow;
use crate::wayland::layers::SHARED_POPUP;
use crate::wayland::shared_popup::SharedPopup;
use crate::wayland::{NiwoeShell, Popup, RepaintReason};

const LEFT_BUTTON: u32 = 0x110;
const MIDDLE_BUTTON: u32 = 0x112;
/// The compositor did not get the last word on them.
static MISSED: AtomicBool = AtomicBool::new(false);

impl NiwoeShell {
    /// Show these windows over the button in the `middle`. False when there
    /// are none, or the compositor has no pictures of them (niri).
    pub(super) fn show_preview(&mut self, windows: Vec<TaskWindow>, middle: i32, bar: i32) -> bool {
        if windows.is_empty() || !crate::session_env::on_niwoe() {
            return false;
        }
        self.place_popup(Popup::Shared);
        self.put_preview(TaskPreview::new(windows, middle, bar));
        true
    }

    fn put_preview(&mut self, preview: TaskPreview) {
        self.shared_popup = SharedPopup::Preview(Box::new(preview));
        self.place_preview();
        let layer = &self.surfaces.network.layer;
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        if self.surfaces.network.configured {
            self.draw_preview(RepaintReason::Pointer);
        } else {
            layer.commit();
        }
    }

    /// Its place and size; sent before its map and with a configure.
    pub(crate) fn place_preview(&mut self) {
        let Some(preview) = self.shared_popup.preview() else {
            return;
        };
        let (width, height) = preview.size();
        let left = hint_left(preview.middle, width as i32, preview.bar);
        let layer = &self.surfaces.network.layer;
        crate::bar_place::popup(layer, Along::Left(left - crate::POPUP_SHADOW_PAD));
        layer.set_exclusive_zone(0);
        layer.set_size(
            crate::popup_surface_w(width),
            crate::popup_surface_h(height),
        );
    }

    /// Windows closed or got another title.
    pub(crate) fn tend_preview(&mut self) {
        let Some(preview) = self.shared_popup.preview() else {
            return;
        };
        let known = &self.compositor.windows;
        let now = preview.windows.iter().filter_map(|shown| {
            let window = known.iter().find(|window| window.id == shown.id)?;
            Some(TaskWindow {
                id: window.id.clone(),
                title: window.title.clone(),
            })
        });
        let now: Vec<TaskWindow> = now.collect();
        if now.is_empty() {
            self.drop_hint();
        } else if now != preview.windows {
            let new = TaskPreview::new(now, preview.middle, preview.bar);
            self.put_preview(new);
        }
    }

    /// The pointer on the card: a click brings a window to the front, one
    /// on its button or with the middle one closes it.
    pub(crate) fn preview_pointer(&mut self, event: &PointerEvent) {
        let SharedPopup::Preview(preview) = &mut self.shared_popup else {
            return;
        };
        let pad = f64::from(crate::POPUP_SHADOW_PAD);
        let hit = match event.kind {
            PointerEventKind::Leave { .. } => None,
            _ => preview.hit(event.position.0 - pad, event.position.1 - pad),
        };
        let window = hit.and_then(|hit| preview.windows.get(hit.window));
        let id = window.map(|window| window.id.clone());
        let changed = std::mem::replace(&mut preview.hovered, hit) != hit;
        match event.kind {
            PointerEventKind::Press { button, .. } => {
                let (Some(hit), Some(id)) = (hit, id) else {
                    return;
                };
                if button == MIDDLE_BUTTON || (button == LEFT_BUTTON && hit.close) {
                    self.niri_close_window(&id);
                } else if button == LEFT_BUTTON {
                    self.niri_focus_window(&id);
                    self.drop_hint();
                }
            }
            PointerEventKind::Leave { .. } => self.leave_hint(),
            _ => self.bar.pointer.leave_at = None,
        }
        if changed && self.shared_popup.preview().is_some() {
            self.draw_preview(RepaintReason::Pointer);
        }
    }

    /// Tell the compositor which windows to lay on the card, and where.
    /// Called whenever the shared popup was drawn or is gone.
    pub(crate) fn tell_previews(&mut self) {
        let mut wanted = Vec::new();
        if let Some(preview) = self.shared_popup.preview() {
            let (width, height) = preview.size();
            let pad = f64::from(crate::POPUP_SHADOW_PAD);
            let all_w = f64::from(crate::popup_surface_w(width));
            let all_h = f64::from(crate::popup_surface_h(height));
            wanted.extend(preview.pictures().filter_map(|(window, place)| {
                let (x, y) = (f64::from(place.x) + pad, f64::from(place.y) + pad);
                let (w, h) = (f64::from(place.w), f64::from(place.h));
                Some(niwoe_niri::Preview {
                    id: window.id.parse().ok()?,
                    part: [x / all_w, y / all_h, w / all_w, h / all_h],
                })
            }));
        }
        let missed = MISSED.swap(false, Ordering::Relaxed);
        if wanted == self.bar.pointer.told && !missed {
            return;
        }
        self.bar.pointer.told.clone_from(&wanted);
        let Ok(path) = niwoe_niri::socket_path() else {
            return;
        };
        crate::wayland::orders::hand_over(path, move |path| {
            if let Err(error) = niwoe_niri::show_previews(path, SHARED_POPUP, &wanted) {
                tracing::warn!(%error, "no previews of windows");
                MISSED.store(true, Ordering::Relaxed);
            }
        });
    }
}

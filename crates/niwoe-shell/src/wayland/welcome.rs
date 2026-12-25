//! The question of the very first login, in place of the Hub that opens
//! then. It is asked once; what is chosen applies at once.

use super::{NiwoeShell, RepaintReason};
use crate::welcome_view::{hit, Spot};
use niwoe_config::{DesktopLayout, NiwoeConfig};
use smithay_client_toolkit::seat::{keyboard::Keysym, pointer::PointerEventKind};
use wayland_client::QueueHandle;

/// The question while it is open.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Welcome {
    hovered: Option<Spot>,
    /// The last left press was on this.
    pressed: Option<Spot>,
}

impl Welcome {
    pub(crate) fn hovered(self) -> Option<Spot> {
        self.hovered
    }
}

impl NiwoeShell {
    pub(crate) fn welcome_visible(&self) -> bool {
        self.launcher.welcome.is_some()
            && self.launcher.state.open
            && !self.control_center_visible()
    }

    /// Ask on the login that has no layout chosen yet. Asked counts as
    /// answered: whoever closes the card keeps what is there.
    pub(crate) fn ask_for_layout(&mut self) {
        if NiwoeConfig::layout_chosen() {
            return;
        }
        NiwoeConfig::save_layout(crate::bar_place::layout());
        self.launcher.welcome = Some(Welcome::default());
        self.launcher.dirty = true;
    }

    fn welcome_act(&mut self, qh: &QueueHandle<Self>, spot: Spot) {
        match spot {
            Spot::Layout(layout) => self.set_desktop_layout(qh, layout),
            // On to the Hub, which every login opens with.
            Spot::Done => {
                self.return_to_hub(qh);
                self.set_up_workspace_bar();
            }
        }
    }

    pub(crate) fn welcome_pointer(
        &mut self,
        qh: &QueueHandle<Self>,
        event: &PointerEventKind,
        (x, y): (f64, f64),
    ) -> bool {
        if !self.welcome_visible() {
            return false;
        }
        let spot = hit(x as i32, y as i32);
        let Some(welcome) = self.launcher.welcome.as_mut() else {
            return false;
        };
        match event {
            PointerEventKind::Motion { .. } if welcome.hovered != spot => {
                welcome.hovered = spot;
                self.draw_launcher(qh, RepaintReason::Pointer);
            }
            PointerEventKind::Press { button: 0x110, .. } => welcome.pressed = spot,
            PointerEventKind::Release { button: 0x110, .. } => {
                let pressed = welcome.pressed.take();
                if let Some(spot) = spot.filter(|_| pressed == spot) {
                    self.welcome_act(qh, spot);
                }
            }
            _ => {}
        }
        true
    }

    /// The arrows choose, Enter and Escape go on.
    pub(crate) fn welcome_key(&mut self, qh: &QueueHandle<Self>, keysym: Keysym) -> bool {
        if !self.welcome_visible() {
            return false;
        }
        match keysym {
            Keysym::Left => self.welcome_act(qh, Spot::Layout(DesktopLayout::Floating)),
            Keysym::Right => self.welcome_act(qh, Spot::Layout(DesktopLayout::Compact)),
            Keysym::Return | Keysym::KP_Enter | Keysym::Escape => self.welcome_act(qh, Spot::Done),
            _ => {}
        }
        true
    }
}

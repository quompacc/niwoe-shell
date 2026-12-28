use smithay_client_toolkit::seat::{Capability, SeatHandler, SeatState};
use wayland_client::{protocol::wl_seat, Connection, QueueHandle};

use crate::wayland::NiwoeShell;

impl SeatHandler for NiwoeShell {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seat_state
    }

    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}

    fn new_capability(
        &mut self,
        _conn: &Connection,
        qh: &QueueHandle<Self>,
        seat: wl_seat::WlSeat,
        capability: Capability,
    ) {
        self.clipboard.follow(&seat, qh);
        if capability == Capability::Keyboard && self.seat.keyboard.is_none() {
            self.seat.keyboard = self.seat_state.get_keyboard(qh, &seat, None).ok();
        }
        if capability == Capability::Pointer && self.seat.pointer.is_none() {
            self.seat.pointer = self.seat_state.get_pointer(qh, &seat).ok();
        }
    }

    fn remove_capability(
        &mut self,
        _conn: &Connection,
        _: &QueueHandle<Self>,
        _: wl_seat::WlSeat,
        capability: Capability,
    ) {
        if capability == Capability::Keyboard {
            if let Some(keyboard) = self.seat.keyboard.take() {
                keyboard.release();
            }
        }
        if capability == Capability::Pointer {
            self.page.forget_pointer();
            if let Some(pointer) = self.seat.pointer.take() {
                pointer.release();
            }
        }
    }

    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}

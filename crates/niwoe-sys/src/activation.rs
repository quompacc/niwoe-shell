//! Handing the focus on (`xdg_activation_v1`): a program that is running
//! already, such as a browser that gets another page, may only come to the
//! front with a token of the program that called it.

use wayland_client::globals::GlobalList;
use wayland_client::protocol::{wl_seat::WlSeat, wl_surface::WlSurface};
use wayland_client::{Dispatch, QueueHandle};
use wayland_protocols::xdg::activation::v1::client::{
    xdg_activation_token_v1::XdgActivationTokenV1, xdg_activation_v1::XdgActivationV1,
};

/// The variable a started program finds its token in.
pub const TOKEN: &str = "XDG_ACTIVATION_TOKEN";

#[derive(Debug, Clone, Default)]
pub struct Activation(Option<XdgActivationV1>);

impl Activation {
    pub fn bind<D>(globals: &GlobalList, qh: &QueueHandle<D>) -> Activation
    where
        D: Dispatch<XdgActivationV1, ()> + 'static,
    {
        Activation(globals.bind(qh, 1..=1, ()).ok())
    }

    /// Bring `surface` to the front with the `token` of whoever asked for it.
    pub fn activate(&self, token: String, surface: &WlSurface) -> bool {
        if let Some(activation) = &self.0 {
            activation.activate(token, surface);
        }
        self.0.is_some()
    }

    /// Ask for a token for a program about to start, after the input
    /// `serial` on `surface`; it comes as the event `Done`. `false` when
    /// the compositor has none to give.
    pub fn ask<D>(
        &self,
        qh: &QueueHandle<D>,
        seat: Option<&WlSeat>,
        serial: u32,
        surface: &WlSurface,
    ) -> bool
    where
        D: Dispatch<XdgActivationTokenV1, ()> + 'static,
    {
        let (Some(activation), Some(seat)) = (&self.0, seat) else {
            return false;
        };
        let token = activation.get_activation_token(qh, ());
        token.set_serial(serial, seat);
        token.set_surface(surface);
        token.commit();
        true
    }
}

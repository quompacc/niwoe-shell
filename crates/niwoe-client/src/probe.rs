//! What the compositor lets a window do, asked with one that is never
//! shown: for programs whose window is not ours, like the media player's.

use niwoe_scene::window::Buttons;
use smithay_client_toolkit::reexports::client::globals::{registry_queue_init, GlobalListContents};
use smithay_client_toolkit::reexports::client::protocol::{
    wl_compositor::WlCompositor, wl_registry::WlRegistry, wl_surface::WlSurface,
};
use smithay_client_toolkit::reexports::client::{
    delegate_noop, Connection, Dispatch, Proxy, QueueHandle,
};
use smithay_client_toolkit::reexports::protocols::xdg::shell::client::{
    xdg_surface::XdgSurface, xdg_toplevel::XdgToplevel, xdg_wm_base::XdgWmBase,
};

struct Probe(Buttons);

/// Only the close button when nobody answers.
pub fn buttons() -> Buttons {
    ask().unwrap_or_default()
}

fn ask() -> Option<Buttons> {
    let conn = Connection::connect_to_env().ok()?;
    let (globals, mut queue) = registry_queue_init::<Probe>(&conn).ok()?;
    let qh = queue.handle();
    let compositor: WlCompositor = globals.bind(&qh, 1..=4, ()).ok()?;
    let shell: XdgWmBase = globals.bind(&qh, 5..=6, ()).ok()?;
    let surface = compositor.create_surface(&qh, ());
    let role = shell.get_xdg_surface(&surface, &qh, ());
    let window = role.get_toplevel(&qh, ());
    // Without a picture it stays unseen; the answer comes all the same.
    surface.commit();
    let mut probe = Probe(Buttons::default());
    let answered = queue.roundtrip(&mut probe);
    window.destroy();
    role.destroy();
    surface.destroy();
    let _ = conn.flush();
    answered.ok().map(|_| probe.0)
}

impl Dispatch<XdgToplevel, ()> for Probe {
    fn event(
        probe: &mut Self,
        _: &XdgToplevel,
        event: <XdgToplevel as Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        crate::window::heard(&mut probe.0, &event);
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for Probe {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: <WlRegistry as Proxy>::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(Probe: WlCompositor);
delegate_noop!(Probe: ignore WlSurface);
delegate_noop!(Probe: ignore XdgSurface);
delegate_noop!(Probe: ignore XdgWmBase);

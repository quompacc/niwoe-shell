//! What a window and the compositor tell each other about its buttons.

use std::time::{Duration, Instant};

use niwoe_scene::window::{Button, Buttons};
use niwoe_tokens::WindowBar;
use smithay_client_toolkit::reexports::protocols::xdg::shell::client::xdg_toplevel::{
    Event, State, WmCapabilities, XdgToplevel,
};

/// Take from `event` what the window can do and how it is shown. Whether
/// the buttons are others now.
pub fn heard(buttons: &mut Buttons, event: &Event) -> bool {
    let before = *buttons;
    let has = |all: &[u8], what: u32| {
        let (all, _) = all.as_chunks::<4>();
        all.iter().any(|v| u32::from_ne_bytes(*v) == what)
    };
    match event {
        Event::WmCapabilities { capabilities } => {
            buttons.minimize = has(capabilities, WmCapabilities::Minimize as u32);
            buttons.fill = has(capabilities, WmCapabilities::Maximize as u32);
        }
        Event::Configure { states, .. } => {
            buttons.filled = has(states, State::Maximized as u32);
            buttons.whole = has(states, State::Fullscreen as u32);
        }
        _ => {}
    }
    *buttons != before
}

/// Ask the compositor for what `button` does. Closing is the program's.
pub fn ask(toplevel: &XdgToplevel, buttons: Buttons, button: Button) {
    match button {
        Button::Minimize => toplevel.set_minimized(),
        Button::Fill if buttons.filled => toplevel.unset_maximized(),
        Button::Fill => toplevel.set_maximized(),
        Button::Close => {}
    }
}

/// Tells a double click on the head of a window from two single ones.
#[derive(Debug, Default)]
pub struct Presses(Option<Instant>);

impl Presses {
    /// The head was pressed: whether for the second time in a row.
    pub fn twice(&mut self) -> bool {
        let within = Duration::from_millis(WindowBar::DEFAULT.double_click);
        let again = self.0.take().is_some_and(|at| at.elapsed() < within);
        if !again {
            self.0 = Some(Instant::now());
        }
        again
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(values: &[u32]) -> Vec<u8> {
        values.iter().flat_map(|v| v.to_ne_bytes()).collect()
    }

    #[test]
    fn the_buttons_follow_what_the_compositor_says() {
        let mut buttons = Buttons::default();
        let capabilities = bytes(&[WmCapabilities::Maximize as u32]);
        assert!(heard(&mut buttons, &Event::WmCapabilities { capabilities }));
        assert!(buttons.fill && !buttons.minimize);
        let configure = |states: &[u32]| Event::Configure {
            width: 0,
            height: 0,
            states: bytes(states),
        };
        let filled = configure(&[State::Activated as u32, State::Maximized as u32]);
        assert!(heard(&mut buttons, &filled) && buttons.filled);
        assert!(!heard(&mut buttons, &filled));
        assert!(heard(&mut buttons, &configure(&[])) && buttons.free());
    }

    #[test]
    fn a_third_press_starts_anew() {
        let mut presses = Presses::default();
        assert_eq!(
            [(); 4].map(|()| presses.twice()),
            [false, true, false, true]
        );
    }
}

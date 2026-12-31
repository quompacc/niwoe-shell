//! What NIWOE's windows share beside their drawing.
//!
//! A program with one window answers [`program::Program`]; the connection
//! ([`wl::Wl`]), the window ([`pane::Pane`]) and the loop come from here.

pub mod background;
pub mod choose;
pub mod clip;
pub mod dialog;
pub mod keyboard;
pub mod launch;
pub mod look;
pub mod pane;
pub mod probe;
pub mod program;
pub mod start;
pub mod window;
pub mod wl;

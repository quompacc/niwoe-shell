//! The NIWOE screenshot tool (approved draft "NIWOE Bildschirmfoto"): a
//! frozen picture of the screen, the choice of area, screen or window, and
//! the control bar. Its own process, like the lock and the polkit agent: a
//! crash takes no window and not the shell with it.
//!
//! The library holds what can be tested without a compositor: the
//! selection, the session, the bar's layout, the picture and saving.

pub mod bar;
pub mod frozen;
pub mod geometry;
pub mod magnifier;
pub mod paint;
pub mod picture;
pub mod save;
pub mod session;
pub mod symbols;
pub mod tiled;
pub mod upright;
pub mod windows;

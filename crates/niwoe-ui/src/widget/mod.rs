//! Widget abstractions for NIWOE UI.
//!
//! Contract:
//! - `paint` must stay allocation-free and side-effect free (`&self` only).
//! - `children` exposes a prebuilt tree assembled in setup/build phases.
//!   Heap allocation is allowed while building that tree, not while rendering.

pub mod base;
pub mod collection;
pub mod form;
pub mod form_list;
pub mod form_scroll;
pub mod form_slider;

pub use base::{Container, Widget};

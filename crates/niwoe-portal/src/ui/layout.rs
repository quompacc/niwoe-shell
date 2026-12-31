//! The parts of the window the pointer can be on, and where its title bar
//! is. Pure geometry; the rest is laid out by `chooser.rs`.

pub use niwoe_scene::kit::Rect;
use niwoe_tokens::FileDialog;

const D: FileDialog = FileDialog::DEFAULT;

/// A part of the window the pointer can be on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Target {
    #[default]
    None,
    /// The title row outside its buttons: drags the window.
    TitleBar,
    Close,
    Cancel,
    Accept,
    /// A program, the install pill of a store offer, "Alle Programme
    /// zeigen", a way to the store, "Immer … verwenden".
    App(usize),
    Offer(usize),
    ShowAll,
    StoreLink,
    Always,
}

/// The fixed parts of a `width`×`height` window.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Layout {
    pub width: f32,
    pub height: f32,
    pub title: Rect,
    pub close: Rect,
}

impl Layout {
    pub fn new(width: i32, height: i32) -> Layout {
        let (w, h) = (width as f32, height as f32);
        let bar = D.title_bar_height as f32;
        let side = D.close_size as f32;
        let x = w - D.close_margin as f32 - side;
        Layout {
            width: w,
            height: h,
            title: Rect::new(0.0, 0.0, w, bar),
            close: Rect::new(x, (bar - side) / 2.0, side, side),
        }
    }
}

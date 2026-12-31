//! The icons of file types, from the icon theme (Breeze in NIWOE), by type
//! and size. Missing ones are asked of the worker once. Kept while the
//! program runs.

use std::collections::HashMap;
use std::sync::Arc;

use niwoe_scene::draw::symbol;
use niwoe_scene::kit::{image, Rect};
use niwoe_tokens::{Color, Controls};
use niwoe_ui::effect::Symbol;
use tiny_skia::{Pixmap, PixmapMut};

use crate::worker::{Job, Worker};

/// Where an icon stands.
#[derive(Debug, Clone, Copy)]
pub enum Icon<'a> {
    Here(&'a Arc<Pixmap>),
    /// Asked for: nothing is drawn until it arrives.
    Coming,
    /// The theme has none.
    None,
}

enum State {
    Asked,
    /// `None`: the theme has none.
    Answered(Option<Arc<Pixmap>>),
}

#[derive(Default)]
pub struct Icons {
    theme: Arc<str>,
    /// By size.
    found: HashMap<u32, HashMap<Arc<str>, State>>,
}

impl Icons {
    /// A new icon theme (the mode changed): forget what was loaded.
    pub fn set_theme(&mut self, theme: &str) {
        if *self.theme != *theme {
            self.theme = Arc::from(theme);
            self.found.clear();
        }
    }

    pub fn theme(&self) -> Arc<str> {
        Arc::clone(&self.theme)
    }

    /// The icon for logical `size` at the current scale.
    pub fn get(&self, of: &str, size: u32) -> Icon<'_> {
        let at = self.found.get(&niwoe_ui::scale::len(size));
        match at.and_then(|m| m.get(of)) {
            Some(State::Answered(Some(icon))) => Icon::Here(icon),
            Some(State::Asked) => Icon::Coming,
            Some(State::Answered(None)) | None => Icon::None,
        }
    }

    /// Ask the worker for the icons at `size` physical pixels not yet known.
    pub fn want<'a>(&mut self, worker: &Worker, of: impl Iterator<Item = &'a str>, size: u32) {
        let at = self.found.entry(size).or_default();
        for one in of {
            if at.contains_key(one) {
                continue;
            }
            let of: Arc<str> = Arc::from(one);
            at.insert(Arc::clone(&of), State::Asked);
            worker.send(Job::Icon {
                theme: Arc::clone(&self.theme),
                of,
                size,
            });
        }
    }

    /// An icon arrived (`None`: the theme has none).
    pub fn arrived(&mut self, of: Arc<str>, size: u32, image: Option<Arc<Pixmap>>) {
        let at = self.found.entry(size).or_default();
        at.insert(of, State::Answered(image));
    }
}

/// The icon in the middle of `r`, or a symbol when the theme has none.
pub fn draw(
    out: &mut PixmapMut,
    icon: Icon<'_>,
    fallback: Symbol,
    color: Color,
    r: Rect,
    size: u32,
) {
    let side = size as f32;
    let (x, y) = (r.x + (r.w - side) / 2.0, r.middle() - side / 2.0);
    match icon {
        Icon::Here(icon) => image(out, icon, Rect::new(x, y, side, side)),
        Icon::Coming => {}
        Icon::None => {
            let s = (size * 2 / 3).max(Controls::SYMBOL_SIZE);
            let x = r.x + (r.w - s as f32) / 2.0;
            symbol(out, fallback, color, s, x, r.middle());
        }
    }
}

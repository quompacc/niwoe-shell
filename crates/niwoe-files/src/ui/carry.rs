//! What the pointer carries out of the files, and where it may be let go.
//! The protocol for it is in `drag.rs`.

use std::path::{Path, PathBuf};

use niwoe_folder::browser::View;
use niwoe_folder::Entry;
use niwoe_tokens::Files;

use super::app::App;
use super::layout::Target;
use crate::net;

const M: Files = Files::DEFAULT;

impl App {
    /// The pointer moved with the button down on an item: what it carries
    /// from now on.
    pub fn carries(&mut self, x: f64, y: f64) -> Option<Vec<PathBuf>> {
        let (px, py) = self.work.press?;
        if (x - px).hypot(y - py) < M.carry {
            return None;
        }
        self.work.press = None;
        self.work.alone = None;
        self.clicked = None;
        self.pressed = Target::None;
        if self.browser.view == View::Trash {
            return None;
        }
        Some(self.picked_paths()).filter(|p| !p.is_empty())
    }

    /// Where something let go at (x, y) would go. Marks the place.
    pub fn onto(&mut self, x: f64, y: f64, carried: &[PathBuf]) -> Option<Onto> {
        self.at_half(x, y, |app| app.onto_here(x, y, carried))
    }

    fn onto_here(&mut self, x: f64, y: f64, carried: &[PathBuf]) -> Option<Onto> {
        let target = self.hit(x, y);
        let b = &self.browser;
        let dir = match target {
            Target::Item(vis) => match b.entry(vis).filter(|e| e.dir) {
                Some(e) if b.view != View::Trash => Some(e.path_in(&b.dir)),
                _ => None,
            },
            Target::Place(i) => self.places.get(i).map(|p| p.path.clone()),
            Target::Crumb(i) => self.crumbs.get(i).map(|c| c.path.clone()),
            Target::Trash => {
                self.hover = target;
                return Some(Onto::Trash);
            }
            _ => None,
        };
        // Not into itself.
        let dir = dir.filter(|d| net::of_path(d).is_none());
        let dir = dir.filter(|d| !carried.iter().any(|c| d.starts_with(c)));
        self.hover = if dir.is_some() { target } else { Target::None };
        let ground = matches!(
            target,
            Target::Files | Target::Item(_) | Target::Head(_) | Target::Edge(_)
        );
        dir.or_else(|| (ground && self.takes_files()).then(|| self.browser.dir.clone()))
            .map(Onto::Folder)
    }

    /// Whether the clipboard's things in this entry wait to be moved.
    pub fn is_cut(&self, e: &Entry) -> bool {
        !self.work.cut.is_empty() && self.work.cut.contains(&e.path_in(&self.browser.dir))
    }
}

/// Where something carried is let go.
#[derive(Debug, Clone, PartialEq)]
pub enum Onto {
    Folder(PathBuf),
    Trash,
}

/// Whether to move what is carried: within a drive, else copy. Ctrl always
/// copies, Shift always moves.
pub fn moves(items: &[PathBuf], to: &Path, ctrl: bool, shift: bool) -> bool {
    use std::os::unix::fs::MetadataExt;
    if ctrl || shift {
        return shift && !ctrl;
    }
    let device = |p: &Path| std::fs::symlink_metadata(p).ok().map(|m| m.dev());
    let there = std::fs::metadata(to).ok().map(|m| m.dev());
    there.is_some() && items.iter().all(|i| device(i) == there)
}

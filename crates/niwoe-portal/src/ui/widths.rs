//! The widths of the list's columns: pulled with the pointer, and kept for
//! the next dialog (`~/.config/niwoe/file-dialog.toml`).

use std::path::PathBuf;

use niwoe_scene::columns::{edge_at, Pull, LEAST};
use niwoe_sys::atomic_file::{write_atomic, MODE_PRIVATE};
use niwoe_tokens::FileDialog;

use super::content::Columns;
use super::dialog::Dialog;
use super::layout::Target;
use niwoe_folder::browser::Sort;

const D: FileDialog = FileDialog::DEFAULT;
/// The name keeps at least this.
pub const NAME_LEAST: f32 = 160.0;

/// Date and size; the name takes the rest.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Widths {
    pub date: f32,
    pub size: f32,
}

impl Default for Widths {
    fn default() -> Self {
        Widths {
            date: D.date_width as f32,
            size: D.size_width as f32,
        }
    }
}

fn file() -> PathBuf {
    niwoe_config::config_directory().join("file-dialog.toml")
}

impl Widths {
    #[cfg_attr(test, allow(dead_code))]
    pub fn load() -> Widths {
        Widths::read(&std::fs::read_to_string(file()).unwrap_or_default())
    }

    /// As the user left them; in a test always the first ones.
    pub fn of_user() -> Widths {
        #[cfg(test)]
        return Widths::default();
        #[cfg(not(test))]
        Widths::load()
    }

    fn read(text: &str) -> Widths {
        let mut widths = Widths::default();
        for (key, value) in text.lines().filter_map(|line| line.split_once('=')) {
            let Ok(value) = value.trim().parse::<u16>() else {
                continue;
            };
            let value = f32::from(value).max(LEAST);
            match key.trim() {
                "date" => widths.date = value,
                "size" => widths.size = value,
                _ => {}
            }
        }
        widths
    }

    fn written(&self) -> String {
        format!("date = {}\nsize = {}\n", self.date as u16, self.size as u16)
    }

    #[cfg_attr(test, allow(dead_code))]
    fn save(&self) {
        if let Err(e) = write_atomic(&file(), self.written().as_bytes(), MODE_PRIVATE) {
            tracing::warn!("file-dialog.toml: {e}");
        }
    }
}

/// An edge in hand, and when one was pressed last (ms).
#[derive(Default)]
pub struct Pulling {
    pull: Option<Pull>,
    pressed: Option<u32>,
}

impl Dialog {
    /// The edge being pulled, or else the one under the pointer.
    pub fn hot_edge(&self) -> Option<usize> {
        match (&self.pulling.pull, self.hover) {
            (Some(pull), _) => Some(pull.edge),
            (None, Target::Edge(edge)) => Some(edge),
            _ => None,
        }
    }

    /// The head or the edge at `x` of their row.
    pub(super) fn head_at(&self, x: f32) -> Target {
        let c = &self.columns;
        if let Some(edge) = edge_at(c.edges(), x) {
            return Target::Edge(edge);
        }
        Target::Head(match x {
            _ if x >= c.date_x + c.date_w => Sort::Size,
            _ if x >= c.date_x => Sort::Modified,
            _ => Sort::Name,
        })
    }

    pub fn pointer_left(&mut self) -> bool {
        let changed = self.hover != Target::None || self.pressed != Target::None;
        self.hover = Target::None;
        self.pressed = Target::None;
        changed
    }

    pub fn is_pulling(&self) -> bool {
        self.pulling.pull.is_some()
    }

    fn place_columns(&mut self) {
        let room = self.content.viewport.w;
        self.columns = Columns::new(room, self.browser.multiple, self.widths);
    }

    fn keep_widths(&self) {
        #[cfg(not(test))]
        self.widths.save();
    }

    /// The second press in a row brings the first widths back.
    pub(super) fn press_edge(&mut self, edge: usize, x: f64, time: u32, twice: u32) {
        let last = self.pulling.pressed.take();
        if last.is_some_and(|t| time.wrapping_sub(t) < twice) {
            self.widths = Widths::default();
            self.place_columns();
            self.keep_widths();
            return;
        }
        self.pulling.pressed = Some(time);
        self.pulling.pull = Some(Pull::new(edge, x as f32, self.columns.widths()));
    }

    pub(super) fn pull_to(&mut self, x: f64) -> bool {
        let Some(pull) = &self.pulling.pull else {
            return false;
        };
        let to = pull.at(x as f32, NAME_LEAST);
        if to == self.columns.widths() {
            return false;
        }
        self.widths = Widths {
            date: to[1],
            size: to[2],
        };
        self.place_columns();
        self.pulling.pressed = None;
        true
    }

    /// Let go of the edge; whether there was one.
    pub(super) fn end_pull(&mut self) -> bool {
        let pulled = self.pulling.pull.take().is_some();
        if pulled {
            self.keep_widths();
        }
        pulled
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widths_come_back_as_written_and_odd_files_do_no_harm() {
        let own = Widths {
            date: 210.0,
            size: 64.0,
        };
        assert_eq!(Widths::read(&own.written()), own);
        assert_eq!(Widths::read("date = x\n[["), Widths::default());
        assert_eq!(Widths::read("size = 1").size, LEAST);
    }

    #[test]
    fn a_wide_date_never_takes_the_name_away() {
        let own = Widths {
            date: 5000.0,
            size: 80.0,
        };
        let c = Columns::new(600.0, false, own);
        assert_eq!(c.widths()[1], D.date_width as f32);
        assert!(c.name_w >= NAME_LEAST);
    }
}
